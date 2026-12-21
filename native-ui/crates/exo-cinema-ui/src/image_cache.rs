pub(crate) mod disk;

use cinema_rpc::CinemaRpcClient;
#[cfg(test)]
use rune::ImageId;
use rune::{Image, ImageCache, Waker};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::time::{Duration, Instant};

const FAILED_COOLDOWN: Duration = Duration::from_secs(60);
const MAX_RESOLVED_PATHS: usize = 2048;
const MAX_FAILED: usize = 512;
const FETCH_QUEUE_CAPACITY: usize = 256;
const FETCH_WORKERS: usize = 6;
const DEFAULT_MAX_BYTES: usize = 96 << 20;
const DEFAULT_MAX_ENTRIES: usize = 384;
const LRU_TOUCH_STRIDE: u64 = 32;

#[derive(Clone, Debug, PartialEq, Eq)]
struct ArtKey {
    url: Arc<str>,
    bucket: u32,
}

impl Hash for ArtKey {
    #[inline]
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.url.hash(state);
        self.bucket.hash(state);
    }
}

trait ArtKeyLookup {
    fn key_url(&self) -> &str;
    fn key_bucket(&self) -> u32;
}

impl ArtKeyLookup for ArtKey {
    #[inline]
    fn key_url(&self) -> &str {
        &self.url
    }
    #[inline]
    fn key_bucket(&self) -> u32 {
        self.bucket
    }
}

struct ArtKeyRef<'a>(&'a str, u32);

impl ArtKeyLookup for ArtKeyRef<'_> {
    #[inline]
    fn key_url(&self) -> &str {
        self.0
    }
    #[inline]
    fn key_bucket(&self) -> u32 {
        self.1
    }
}

impl PartialEq for dyn ArtKeyLookup + '_ {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.key_bucket() == other.key_bucket() && self.key_url() == other.key_url()
    }
}

impl Eq for dyn ArtKeyLookup + '_ {}

impl Hash for dyn ArtKeyLookup + '_ {
    #[inline]
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.key_url().hash(state);
        self.key_bucket().hash(state);
    }
}

impl<'a> std::borrow::Borrow<dyn ArtKeyLookup + 'a> for ArtKey {
    #[inline]
    fn borrow(&self) -> &(dyn ArtKeyLookup + 'a) {
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ArtRoom {
    Global,
    Browse,
    Detail,
    Player,
}

struct CachedImage {
    image: Image,
    room: ArtRoom,
    last_used: u64,
    bytes: usize,
}

struct FetchOutcome {
    key: ArtKey,
    room: ArtRoom,
    max_dim: f32,
    scale: f32,
    image: Option<Image>,
    generation: u64,
}

struct FetchJob {
    url: String,
    key: ArtKey,
    room: ArtRoom,
    max_dim: f32,
    scale: f32,
    generation: u64,
    client: CinemaRpcClient,
    decoder: Arc<ImageCache>,
    result_tx: mpsc::Sender<FetchOutcome>,
    waker: Option<Waker>,
}

struct FetchQueueInner {
    jobs: VecDeque<FetchJob>,
    queued: HashSet<ArtKey>,
    generation: u64,
}

struct FetchQueue {
    inner: Mutex<FetchQueueInner>,
    cond: Condvar,
    capacity: usize,
}

enum PushStatus {
    Duplicate,
    Enqueued { evicted: Option<ArtKey> },
}

impl FetchQueue {
    fn new(capacity: usize, generation: u64) -> Self {
        Self {
            inner: Mutex::new(FetchQueueInner {
                jobs: VecDeque::new(),
                queued: HashSet::new(),
                generation,
            }),
            cond: Condvar::new(),
            capacity: capacity.max(1),
        }
    }

    fn push(&self, job: FetchJob) -> PushStatus {
        let Ok(mut inner) = self.inner.lock() else {
            return PushStatus::Duplicate;
        };
        if inner.queued.contains(&job.key) {
            return PushStatus::Duplicate;
        }
        let mut evicted_key = None;
        if inner.jobs.len() >= self.capacity
            && let Some(evicted) = inner.jobs.pop_front()
        {
            inner.queued.remove(&evicted.key);
            evicted_key = Some(evicted.key);
        }
        inner.queued.insert(job.key.clone());
        inner.jobs.push_back(job);
        self.cond.notify_one();
        PushStatus::Enqueued {
            evicted: evicted_key,
        }
    }

    fn clear(&self) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.jobs.clear();
            inner.queued.clear();
            inner.generation = inner.generation.wrapping_add(1);
            self.cond.notify_all();
        }
    }

    fn run(&self) {
        loop {
            let job = {
                let Ok(mut inner) = self.inner.lock() else {
                    return;
                };
                loop {
                    if let Some(job) = inner.jobs.pop_back() {
                        inner.queued.remove(&job.key);
                        if job.generation == inner.generation {
                            break job;
                        }
                        continue;
                    }
                    let Ok(guard) = self.cond.wait(inner) else {
                        return;
                    };
                    inner = guard;
                }
            };
            let generation = job.generation;
            let bucket = size_bucket(job.max_dim, job.scale);
            let bytes = disk::read(&job.url, bucket).or_else(|| {
                let path = job
                    .client
                    .jf_art_bucket(&job.url, bucket, Duration::from_secs(12))
                    .ok()?
                    .path?;
                std::fs::read(path).ok().filter(|b| !b.is_empty())
            });
            let image = bytes.map(|b| job.decoder.load_scaled(b, job.max_dim, job.scale));
            let _ = job.result_tx.send(FetchOutcome {
                key: job.key,
                room: job.room,
                max_dim: job.max_dim,
                scale: job.scale,
                image,
                generation,
            });
            if let Some(wake) = job.waker {
                wake();
            }
        }
    }
}

pub struct CinemaImageCache {
    decoder: Arc<ImageCache>,
    waker: Option<Waker>,
    entries: HashMap<ArtKey, CachedImage>,
    order: BTreeMap<u64, ArtKey>,
    failed: HashMap<ArtKey, Instant>,
    in_flight: HashSet<ArtKey>,
    resolved_paths: HashMap<ArtKey, PathBuf>,
    result_tx: mpsc::Sender<FetchOutcome>,
    result_rx: mpsc::Receiver<FetchOutcome>,
    queue: Option<Arc<FetchQueue>>,
    generation: u64,
    waker_installed: bool,
    total_bytes: usize,
    max_bytes: usize,
    max_entries: usize,
    tick: u64,
}

impl Default for CinemaImageCache {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_BYTES, DEFAULT_MAX_ENTRIES)
    }
}

impl CinemaImageCache {
    pub fn new(max_bytes: usize, max_entries: usize) -> Self {
        let (result_tx, result_rx) = mpsc::channel();
        let noop: Waker = Arc::new(|| {});
        Self {
            decoder: Arc::new(ImageCache::new(noop)),
            waker: None,
            entries: HashMap::new(),
            order: BTreeMap::new(),
            failed: HashMap::new(),
            in_flight: HashSet::new(),
            resolved_paths: HashMap::new(),
            result_tx,
            result_rx,
            queue: None,
            generation: 0,
            waker_installed: false,
            total_bytes: 0,
            max_bytes: max_bytes.max(1 << 20),
            max_entries: max_entries.max(8),
            tick: 0,
        }
    }

    pub fn install_waker(&mut self, waker: Waker) {
        self.waker = Some(waker.clone());
        self.waker_installed = true;
        self.generation = self.generation.wrapping_add(1);
        if let Some(ref queue) = self.queue {
            queue.clear();
        }
        self.in_flight.clear();
        self.decoder = Arc::new(ImageCache::new(waker));
        self.entries.clear();
        self.order.clear();
        self.total_bytes = 0;
    }

    pub fn ensure_waker(&mut self, waker: Waker) {
        if !self.waker_installed {
            self.install_waker(waker);
        }
    }

    fn ensure_workers(&mut self) -> Option<Arc<FetchQueue>> {
        if let Some(ref queue) = self.queue {
            return Some(Arc::clone(queue));
        }
        let queue = Arc::new(FetchQueue::new(FETCH_QUEUE_CAPACITY, self.generation));
        for index in 0..FETCH_WORKERS {
            let worker_queue = Arc::clone(&queue);
            std::thread::Builder::new()
                .name(format!("cinema-art-worker-{index}"))
                .spawn(move || worker_queue.run())
                .ok()?;
        }
        self.queue = Some(Arc::clone(&queue));
        Some(queue)
    }

    fn trim_resolved_paths(&mut self) {
        while self.resolved_paths.len() > MAX_RESOLVED_PATHS {
            let Some(key) = self.resolved_paths.keys().next().cloned() else {
                break;
            };
            self.resolved_paths.remove(&key);
        }
    }

    fn trim_failed(&mut self) {
        let now = Instant::now();
        self.failed
            .retain(|_, failed_at| now.duration_since(*failed_at) < FAILED_COOLDOWN);
        while self.failed.len() > MAX_FAILED {
            let Some(key) = self.failed.keys().next().cloned() else {
                break;
            };
            self.failed.remove(&key);
        }
    }

    #[cfg(test)]
    pub fn load_local_file(
        &mut self,
        key: &str,
        path: &std::path::Path,
        room: ArtRoom,
        max_dim: f32,
        scale: f32,
    ) -> Option<Image> {
        let lookup = ArtKeyRef(key, 0);
        if let Some(img) = self.get_existing(&lookup) {
            return Some(img);
        }
        let owned = ArtKey {
            url: Arc::from(key),
            bucket: 0,
        };
        if !path.is_file() {
            self.failed.insert(owned, Instant::now());
            self.trim_failed();
            return None;
        }
        let img = self.decoder.file(path, max_dim, scale);
        self.insert_image(owned, img.clone(), room, max_dim, scale);
        Some(img)
    }

    #[cfg(test)]
    pub fn load_rgba(
        &mut self,
        key: &str,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
        room: ArtRoom,
    ) -> Image {
        let lookup = ArtKeyRef(key, 0);
        if let Some(img) = self.get_existing(&lookup) {
            return img;
        }
        let owned = ArtKey {
            url: Arc::from(key),
            bucket: 0,
        };
        let img = self.decoder.rgba(width, height, rgba);
        self.insert_image(owned, img.clone(), room, width.max(height) as f32, 1.0);
        img
    }

    pub fn resolve_art(
        &mut self,
        url: &str,
        room: ArtRoom,
        max_dim: f32,
        scale: f32,
        rpc: Option<&CinemaRpcClient>,
    ) -> Option<Image> {
        if url.is_empty() {
            return None;
        }
        let bucket = size_bucket(max_dim, scale);
        let lookup = ArtKeyRef(url, bucket);
        if let Some(img) = self.get_existing(&lookup) {
            return Some(img);
        }
        let lookup_ref: &dyn ArtKeyLookup = &lookup;
        if let Some(path) = self.resolved_paths.get(lookup_ref).cloned() {
            if !path.is_file() {
                self.failed.insert(
                    ArtKey {
                        url: Arc::from(url),
                        bucket,
                    },
                    Instant::now(),
                );
                self.trim_failed();
                return None;
            }
            let img = self.decoder.file(&path, max_dim, scale);
            self.insert_image(
                ArtKey {
                    url: Arc::from(url),
                    bucket,
                },
                img.clone(),
                room,
                max_dim,
                scale,
            );
            return Some(img);
        }
        if let Some(failed_at) = self.failed.get(lookup_ref)
            && failed_at.elapsed() < FAILED_COOLDOWN
        {
            return None;
        }
        if self.in_flight.contains(lookup_ref) {
            return None;
        }
        let local_candidate = PathBuf::from(url);
        if local_candidate.is_absolute() && local_candidate.is_file() {
            let key = ArtKey {
                url: Arc::from(url),
                bucket,
            };
            self.resolved_paths
                .insert(key.clone(), local_candidate.clone());
            self.trim_resolved_paths();
            let img = self.decoder.file(&local_candidate, max_dim, scale);
            self.insert_image(key, img.clone(), room, max_dim, scale);
            return Some(img);
        }
        let client = rpc?.clone();
        let queue = self.ensure_workers()?;
        let key = ArtKey {
            url: Arc::from(url),
            bucket,
        };
        match queue.push(FetchJob {
            url: url.to_string(),
            key: key.clone(),
            room,
            max_dim,
            scale,
            generation: self.generation,
            client,
            decoder: self.decoder.clone(),
            result_tx: self.result_tx.clone(),
            waker: self.waker.clone(),
        }) {
            PushStatus::Duplicate => return None,
            PushStatus::Enqueued { evicted } => {
                if let Some(evicted_key) = evicted {
                    self.in_flight.remove(&evicted_key);
                }
            }
        }
        self.in_flight.insert(key);
        None
    }

    #[cfg(test)]
    pub fn image_id(&mut self, key: &str) -> Option<ImageId> {
        self.get_existing(&ArtKeyRef(key, 0)).map(|img| img.id())
    }

    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        while let Ok(outcome) = self.result_rx.try_recv() {
            if outcome.generation != self.generation {
                continue;
            }
            self.in_flight.remove(&outcome.key);
            if let Some(img) = outcome.image {
                self.insert_image(
                    outcome.key,
                    img,
                    outcome.room,
                    outcome.max_dim,
                    outcome.scale,
                );
                changed = true;
            } else {
                self.failed.insert(outcome.key, Instant::now());
                self.trim_failed();
            }
        }
        changed
    }

    pub fn evict_room(&mut self, room: ArtRoom) {
        let keys: Vec<ArtKey> = self
            .entries
            .iter()
            .filter(|(_, e)| e.room == room)
            .map(|(k, _)| k.clone())
            .collect();
        for key in keys {
            self.remove(&key);
        }
    }

    pub fn clear(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        if let Some(ref queue) = self.queue {
            queue.clear();
        }
        self.in_flight.clear();
        self.entries.clear();
        self.order.clear();
        self.failed.clear();
        self.resolved_paths.clear();
        self.total_bytes = 0;
        if let Some(waker) = self.waker.clone() {
            self.decoder = Arc::new(ImageCache::new(waker));
        }
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    #[inline]
    fn get_existing(&mut self, key: &dyn ArtKeyLookup) -> Option<Image> {
        let entry = self.entries.get_mut(key)?;
        let image = entry.image.clone();
        if self.tick.wrapping_sub(entry.last_used) >= LRU_TOUCH_STRIDE {
            let old_tick = entry.last_used;
            self.tick = self.tick.wrapping_add(1);
            let new_tick = self.tick;
            entry.last_used = new_tick;
            if let Some(stored_key) = self.order.remove(&old_tick) {
                self.order.insert(new_tick, stored_key);
            }
        }
        Some(image)
    }

    fn insert_image(&mut self, key: ArtKey, image: Image, room: ArtRoom, max_dim: f32, scale: f32) {
        self.remove(&key);
        let est = estimate_bytes(max_dim, scale);
        self.tick = self.tick.wrapping_add(1);
        let tick = self.tick;
        self.order.insert(tick, key.clone());
        self.entries.insert(
            key,
            CachedImage {
                image,
                room,
                last_used: tick,
                bytes: est,
            },
        );
        self.total_bytes = self.total_bytes.saturating_add(est);
        self.evict_to_budget();
    }

    fn remove(&mut self, key: &ArtKey) {
        if let Some(old) = self.entries.remove(key) {
            self.order.remove(&old.last_used);
            self.total_bytes = self.total_bytes.saturating_sub(old.bytes);
        }
    }

    fn evict_to_budget(&mut self) {
        while self.entries.len() > self.max_entries || self.total_bytes > self.max_bytes {
            let victim = self
                .order
                .iter()
                .find(|(_, k)| {
                    self.entries
                        .get(*k)
                        .is_some_and(|e| e.room != ArtRoom::Global)
                })
                .map(|(_, k)| k.clone())
                .or_else(|| self.order.values().next().cloned());
            let Some(key) = victim else {
                break;
            };
            self.remove(&key);
        }
    }
}

fn size_bucket(max_dim: f32, scale: f32) -> u32 {
    let scale = if scale.is_finite() {
        scale.clamp(1.0, 2.5)
    } else {
        1.0
    };
    let effective = if max_dim.is_finite() {
        max_dim * scale
    } else {
        0.0
    };
    if effective <= 0.0 {
        return 1;
    }
    ((effective / 64.0).ceil() as u32).clamp(1, 32)
}

#[cfg(test)]
fn art_key(url: &str, max_dim: f32, scale: f32) -> String {
    format!("{url}#{}", size_bucket(max_dim, scale))
}

fn estimate_bytes(max_dim: f32, scale: f32) -> usize {
    let side = (max_dim * scale.clamp(1.0, 2.5)).ceil().clamp(32.0, 2048.0) as usize;
    side.saturating_mul(side).saturating_mul(3)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgba_insert_lookup_and_room_eviction() {
        let mut cache = CinemaImageCache::new(64 << 20, 16);
        let img = cache.load_rgba("demo-poster", 4, 4, vec![255; 64], ArtRoom::Browse);
        let _ = img.wait();
        assert_eq!(cache.len(), 1);
        assert!(cache.image_id("demo-poster").is_some());

        let g = cache.load_rgba("brand-logo", 4, 4, vec![200; 64], ArtRoom::Global);
        let _ = g.wait();
        cache.evict_room(ArtRoom::Browse);
        assert_eq!(cache.len(), 1);
        assert!(cache.image_id("brand-logo").is_some());
        assert!(cache.image_id("demo-poster").is_none());
    }

    #[test]
    fn posters_decode_as_jpeg_and_webp_the_formats_servers_send() {
        let dir =
            std::env::temp_dir().join(format!("exo-cinema-art-formats-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut cache = CinemaImageCache::new(64 << 20, 16);
        let files: [(&str, &[u8], [u32; 2]); 3] = [
            ("tiny.jpg", include_bytes!("test_art/tiny.jpg"), [2, 2]),
            (
                "tiny-lossy.webp",
                include_bytes!("test_art/tiny-lossy.webp"),
                [1, 1],
            ),
            (
                "tiny-lossless.webp",
                include_bytes!("test_art/tiny-lossless.webp"),
                [1, 1],
            ),
        ];
        for (name, bytes, size) in files {
            let path = dir.join(name);
            std::fs::write(&path, bytes).unwrap();
            let img = cache
                .load_local_file(name, &path, ArtRoom::Browse, 320.0, 1.0)
                .unwrap();
            assert_eq!(img.wait().map_err(|e| format!("{e:?}")), Ok(size), "{name}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_local_file_is_not_inserted() {
        let mut cache = CinemaImageCache::default();
        let res = cache.load_local_file(
            "missing",
            std::path::Path::new("C:\\nonexistent\\exo-cinema-missing.jpg"),
            ArtRoom::Player,
            320.0,
            1.0,
        );
        assert!(res.is_none());
        assert!(cache.is_empty());
    }

    #[test]
    fn resolved_and_failed_collections_stay_bounded() {
        let mut cache = CinemaImageCache::default();
        for index in 0..2100 {
            cache.resolved_paths.insert(
                ArtKey {
                    url: Arc::from(format!("resolved-{index}")),
                    bucket: 0,
                },
                PathBuf::from("x.jpg"),
            );
        }
        cache.trim_resolved_paths();
        assert!(cache.resolved_paths.len() <= 2048);
        for index in 0..600 {
            cache.failed.insert(
                ArtKey {
                    url: Arc::from(format!("failed-{index}")),
                    bucket: 0,
                },
                Instant::now(),
            );
        }
        cache.trim_failed();
        assert!(cache.failed.len() <= 512);
    }

    #[test]
    fn size_bucket_groups_close_sizes_and_separates_cardinal_ones() {
        assert_eq!(size_bucket(96.0, 1.0), 2);
        assert_eq!(size_bucket(128.0, 1.0), 2);
        assert_eq!(size_bucket(96.0, 2.0), 3);
        assert_eq!(size_bucket(250.0, 1.0), 4);
        assert_eq!(size_bucket(1700.0, 1.0), 27);
        assert_eq!(size_bucket(0.0, 1.0), 1);
        assert_eq!(size_bucket(99999.0, 1.0), 32);
        assert_eq!(size_bucket(f32::NAN, 1.0), 1);
        assert_eq!(art_key("u", 96.0, 1.0), "u#2");
        assert_ne!(art_key("u", 96.0, 1.0), art_key("u", 1700.0, 1.0));
    }

    #[test]
    fn same_url_at_a_larger_size_is_cached_separately() {
        let mut cache = CinemaImageCache::default();
        let path = std::env::temp_dir().join(format!(
            "exo-cinema-art-key-{}-sizes.jpg",
            std::process::id()
        ));
        std::fs::write(&path, b"not a real jpeg").unwrap();
        let url = path.to_string_lossy().into_owned();

        let small = cache.resolve_art(&url, ArtRoom::Detail, 96.0, 1.0, None);
        assert!(small.is_some());
        assert_eq!(cache.len(), 1);

        let small_again = cache.resolve_art(&url, ArtRoom::Detail, 120.0, 1.0, None);
        assert!(small_again.is_some());
        assert_eq!(cache.len(), 1);

        let hero = cache.resolve_art(&url, ArtRoom::Detail, 1700.0, 1.0, None);
        assert!(hero.is_some());
        assert_eq!(cache.len(), 2);
        assert!(
            cache
                .entries
                .contains_key(&ArtKeyRef(&url, size_bucket(96.0, 1.0)) as &dyn ArtKeyLookup)
        );
        assert!(
            cache
                .entries
                .contains_key(&ArtKeyRef(&url, size_bucket(1700.0, 1.0)) as &dyn ArtKeyLookup)
        );

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn poll_inserts_under_the_outcomes_bucketed_key() {
        let mut cache = CinemaImageCache::default();
        let path = std::env::temp_dir().join(format!(
            "exo-cinema-art-key-{}-poll.jpg",
            std::process::id()
        ));
        std::fs::write(&path, b"not a real jpeg").unwrap();
        let url = path.to_string_lossy().into_owned();
        let large_key = ArtKey {
            url: Arc::from(url.as_str()),
            bucket: size_bucket(1700.0, 1.0),
        };
        let small_key = ArtKey {
            url: Arc::from(url.as_str()),
            bucket: size_bucket(96.0, 1.0),
        };
        cache.in_flight.insert(large_key.clone());
        cache.in_flight.insert(small_key.clone());
        cache
            .result_tx
            .send(FetchOutcome {
                key: large_key.clone(),
                room: ArtRoom::Detail,
                max_dim: 1700.0,
                scale: 1.0,
                image: Some(cache.decoder.rgba(1, 1, vec![255; 4])),
                generation: cache.generation,
            })
            .unwrap();

        assert!(cache.poll());
        assert!(cache.entries.contains_key(&large_key));
        assert!(!cache.resolved_paths.contains_key(&large_key));
        assert!(!cache.in_flight.contains(&large_key));
        assert!(cache.in_flight.contains(&small_key));

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn install_waker_invalidates_stale_in_flight_outcomes() {
        let mut cache = CinemaImageCache::default();
        let stale_gen = cache.generation;
        let key = ArtKey {
            url: Arc::from("https://media.example.invalid/Items/1/Images/Primary?tag=a"),
            bucket: 4,
        };
        cache.in_flight.insert(key.clone());
        cache.install_waker(Arc::new(|| {}));
        assert!(cache.in_flight.is_empty());
        assert_ne!(cache.generation, stale_gen);
        cache
            .result_tx
            .send(FetchOutcome {
                key: key.clone(),
                room: ArtRoom::Browse,
                max_dim: 256.0,
                scale: 1.0,
                image: Some(cache.decoder.rgba(1, 1, vec![255; 4])),
                generation: stale_gen,
            })
            .unwrap();
        assert!(!cache.poll());
        assert!(cache.is_empty());
    }

    #[test]
    #[ignore = "workload benchmark"]
    fn bench_image_cache_hits() {
        let mut cache = CinemaImageCache::default();
        let urls: Vec<String> = (0..64)
            .map(|i| format!("https://media.example.invalid/Items/item-{i:04}/Images/Primary?tag=t{i}&maxWidth=1920"))
            .collect();
        for url in &urls {
            let key = ArtKey {
                url: Arc::from(url.as_str()),
                bucket: size_bucket(320.0, 1.0),
            };
            let img = cache.decoder.rgba(1, 1, vec![255; 4]);
            cache.insert_image(key, img, ArtRoom::Browse, 320.0, 1.0);
        }
        let t0 = Instant::now();
        let mut hits = 0usize;
        let ops = 200_000usize;
        for i in 0..ops {
            let url = &urls[i % urls.len()];
            if std::hint::black_box(cache.resolve_art(url, ArtRoom::Browse, 320.0, 1.0, None))
                .is_some()
            {
                hits += 1;
            }
        }
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(hits, ops);
        eprintln!(
            "[cinema-image-cache-bench] resolve_art_hit({ops})={ms:.2}ms ({:.3}us/op)",
            (ms * 1000.0) / ops as f64
        );
    }

    proptest::proptest! {
        #[test]
        fn prop_image_cache_maintains_accounting_and_global_protection_invariants(
            ops in proptest::collection::vec((0u8..7, 0usize..24, 0u8..4, 1u32..8), 1..60)
        ) {
            let mut cache = CinemaImageCache::new(16 << 20, 10);
            let rooms = [ArtRoom::Global, ArtRoom::Browse, ArtRoom::Detail, ArtRoom::Player];
            for (op, id, room_idx, bucket_scale) in ops {
                let url = format!("https://media.invalid/Items/{id}/Images/Primary?tag=t");
                let room = rooms[room_idx as usize];
                let dim = (bucket_scale as f32) * 64.0;
                match op {
                    0..=2 => {
                        let key = ArtKey {
                            url: Arc::from(url.as_str()),
                            bucket: size_bucket(dim, 1.0),
                        };
                        let img = cache.decoder.rgba(1, 1, vec![255; 4]);
                        cache.insert_image(key, img, room, dim, 1.0);
                    }
                    3 => {
                        let _ = cache.resolve_art(&url, room, dim, 1.0, None);
                    }
                    4 => {
                        cache.evict_room(room);
                    }
                    5 => {
                        cache.install_waker(Arc::new(|| {}));
                    }
                    _ => {
                        cache.clear();
                    }
                }
                let summed: usize = cache.entries.values().map(|e| e.bytes).sum();
                proptest::prop_assert_eq!(cache.total_bytes, summed);
                proptest::prop_assert_eq!(cache.entries.len(), cache.order.len());
                proptest::prop_assert!(cache.entries.len() <= cache.max_entries);
                proptest::prop_assert!(cache.total_bytes <= cache.max_bytes);
                for (tick, key) in &cache.order {
                    let entry = cache.entries.get(key).unwrap();
                    proptest::prop_assert_eq!(entry.last_used, *tick);
                }
            }
        }
    }
}
