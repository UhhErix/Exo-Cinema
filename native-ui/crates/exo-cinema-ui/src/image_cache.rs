#![allow(dead_code)]

use cinema_rpc::CinemaRpcClient;
use rune::{Image, ImageCache, ImageId, Waker};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::time::{Duration, Instant};

const FAILED_COOLDOWN: Duration = Duration::from_secs(60);
const MAX_RESOLVED_PATHS: usize = 2048;
const MAX_FAILED: usize = 512;
const FETCH_QUEUE_CAPACITY: usize = 256;
const FETCH_WORKERS: usize = 4;
const DEFAULT_MAX_BYTES: usize = 192 << 20;
const DEFAULT_MAX_ENTRIES: usize = 384;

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
    url: String,
    room: ArtRoom,
    max_dim: f32,
    scale: f32,
    path: Option<PathBuf>,
    generation: u64,
}

struct FetchJob {
    url: String,
    room: ArtRoom,
    max_dim: f32,
    scale: f32,
    generation: u64,
    client: CinemaRpcClient,
    result_tx: mpsc::Sender<FetchOutcome>,
    waker: Option<Waker>,
}

struct FetchQueueInner {
    jobs: VecDeque<FetchJob>,
    queued: HashSet<String>,
    generation: u64,
}

struct FetchQueue {
    inner: Mutex<FetchQueueInner>,
    cond: Condvar,
    capacity: usize,
}

impl FetchQueue {
    fn new(capacity: usize) -> Self {
        Self {
            inner: Mutex::new(FetchQueueInner {
                jobs: VecDeque::new(),
                queued: HashSet::new(),
                generation: 0,
            }),
            cond: Condvar::new(),
            capacity: capacity.max(1),
        }
    }

    fn push(&self, job: FetchJob) -> bool {
        let Ok(mut inner) = self.inner.lock() else {
            return false;
        };
        if inner.jobs.len() >= self.capacity || inner.queued.contains(&job.url) {
            return false;
        }
        inner.queued.insert(job.url.clone());
        inner.jobs.push_back(job);
        self.cond.notify_one();
        true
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
                    if let Some(job) = inner.jobs.pop_front() {
                        inner.queued.remove(&job.url);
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
            let path = job
                .client
                .jf_art_fetch(&job.url, Duration::from_secs(12))
                .ok()
                .and_then(|r| r.path)
                .map(PathBuf::from)
                .filter(|p| p.is_file());
            let _ = job.result_tx.send(FetchOutcome {
                url: job.url,
                room: job.room,
                max_dim: job.max_dim,
                scale: job.scale,
                path,
                generation,
            });
            if let Some(wake) = job.waker {
                wake();
            }
        }
    }
}

pub struct CinemaImageCache {
    decoder: ImageCache,
    waker: Option<Waker>,
    entries: HashMap<String, CachedImage>,
    order: BTreeMap<u64, String>,
    failed: HashMap<String, Instant>,
    in_flight: HashSet<String>,
    resolved_paths: HashMap<String, PathBuf>,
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
            decoder: ImageCache::new(noop),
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
        self.decoder = ImageCache::new(waker);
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
        let queue = Arc::new(FetchQueue::new(FETCH_QUEUE_CAPACITY));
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

    pub fn load_local_file(
        &mut self,
        key: &str,
        path: &std::path::Path,
        room: ArtRoom,
        max_dim: f32,
        scale: f32,
    ) -> Option<Image> {
        if let Some(img) = self.get_existing(key) {
            return Some(img);
        }
        if !path.is_file() {
            self.failed.insert(key.to_string(), Instant::now());
            self.trim_failed();
            return None;
        }
        let img = self.decoder.file_scaled(path, max_dim, scale);
        self.insert_image(key.to_string(), img.clone(), room, max_dim, scale);
        Some(img)
    }

    pub fn load_rgba(
        &mut self,
        key: &str,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
        room: ArtRoom,
    ) -> Image {
        if let Some(img) = self.get_existing(key) {
            return img;
        }
        let img = self.decoder.rgba(width, height, rgba);
        self.insert_image(
            key.to_string(),
            img.clone(),
            room,
            width.max(height) as f32,
            1.0,
        );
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
        if let Some(img) = self.get_existing(url) {
            return Some(img);
        }
        if let Some(path) = self.resolved_paths.get(url).cloned() {
            return self.load_local_file(url, &path, room, max_dim, scale);
        }
        let local_candidate = PathBuf::from(url);
        if local_candidate.is_absolute() && local_candidate.is_file() {
            self.resolved_paths
                .insert(url.to_string(), local_candidate.clone());
            self.trim_resolved_paths();
            return self.load_local_file(url, &local_candidate, room, max_dim, scale);
        }
        if let Some(failed_at) = self.failed.get(url)
            && failed_at.elapsed() < FAILED_COOLDOWN
        {
            return None;
        }
        if self.in_flight.contains(url) {
            return None;
        }
        let client = rpc?.clone();
        let queue = self.ensure_workers()?;
        let pushed = queue.push(FetchJob {
            url: url.to_string(),
            room,
            max_dim,
            scale,
            generation: self.generation,
            client,
            result_tx: self.result_tx.clone(),
            waker: self.waker.clone(),
        });
        if !pushed {
            return None;
        }
        self.in_flight.insert(url.to_string());
        None
    }

    pub fn image_id(&mut self, key: &str) -> Option<ImageId> {
        self.get_existing(key).map(|img| img.id())
    }

    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        while let Ok(outcome) = self.result_rx.try_recv() {
            self.in_flight.remove(&outcome.url);
            if outcome.generation != self.generation {
                continue;
            }
            if let Some(path) = outcome.path {
                self.resolved_paths
                    .insert(outcome.url.clone(), path.clone());
                self.trim_resolved_paths();
                let img = self
                    .decoder
                    .file_scaled(&path, outcome.max_dim, outcome.scale);
                self.insert_image(
                    outcome.url,
                    img,
                    outcome.room,
                    outcome.max_dim,
                    outcome.scale,
                );
                changed = true;
            } else {
                self.failed.insert(outcome.url, Instant::now());
                self.trim_failed();
            }
        }
        changed
    }

    pub fn evict_room(&mut self, room: ArtRoom) {
        let keys: Vec<String> = self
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
            self.decoder = ImageCache::new(waker);
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn get_existing(&mut self, key: &str) -> Option<Image> {
        let old_tick = self.entries.get(key)?.last_used;
        self.tick = self.tick.wrapping_add(1);
        let new_tick = self.tick;
        self.order.remove(&old_tick);
        self.order.insert(new_tick, key.to_string());
        let entry = self.entries.get_mut(key)?;
        entry.last_used = new_tick;
        Some(entry.image.clone())
    }

    fn insert_image(&mut self, key: String, image: Image, room: ArtRoom, max_dim: f32, scale: f32) {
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

    fn remove(&mut self, key: &str) {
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

fn estimate_bytes(max_dim: f32, scale: f32) -> usize {
    let side = (max_dim * scale.clamp(1.0, 2.5)).ceil().clamp(32.0, 2048.0) as usize;
    side.saturating_mul(side).saturating_mul(4)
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
            cache
                .resolved_paths
                .insert(format!("resolved-{index}"), PathBuf::from("x.jpg"));
        }
        cache.trim_resolved_paths();
        assert!(cache.resolved_paths.len() <= 2048);
        for index in 0..600 {
            cache
                .failed
                .insert(format!("failed-{index}"), Instant::now());
        }
        cache.trim_failed();
        assert!(cache.failed.len() <= 512);
    }
}
