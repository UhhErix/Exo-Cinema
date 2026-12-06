use crate::events::HostMessage;
use crate::types::{
    AccountExportResult, AccountOutcome, AccountSyncStatus, AppInfoReply, ArtFetchResult,
    CacheBytes, CatalogCard, ExoAccountInfo, GlassRect, JellyfinAccount, LogsReply, MediaInfo,
    MediaVersion, NextEpisode, PlayResult, ProfileAvatarPath, ProfileState, RowDef, SavedResult,
    SyncItem, TitleDetail, UiMessage, UpdateState, ViewportRect, WatchData, WatchedResult,
};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::io;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::time::Duration;

#[derive(Debug)]
pub enum RpcError {
    Io(io::Error),
    Serde(serde_json::Error),
    Host(String),
    Timeout,
    Disconnected,
}

impl fmt::Display for RpcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "pipe i/o error: {e}"),
            Self::Serde(e) => write!(f, "json error: {e}"),
            Self::Host(msg) => write!(f, "{msg}"),
            Self::Timeout => write!(f, "rpc request timed out"),
            Self::Disconnected => write!(f, "cinema host disconnected"),
        }
    }
}

impl std::error::Error for RpcError {}

impl From<io::Error> for RpcError {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}

impl From<serde_json::Error> for RpcError {
    fn from(value: serde_json::Error) -> Self {
        Self::Serde(value)
    }
}

pub type EventHandler = Arc<dyn Fn(HostMessage) + Send + Sync>;

trait FrameWriter: Send + Sync {
    fn write_payload(&self, payload: &[u8]) -> io::Result<()>;
}

#[cfg(windows)]
struct WinPipeWriter {
    pipe: Arc<crate::pipe::PipeHandle>,
    write_gate: Mutex<crate::pipe::EventHandle>,
}

#[cfg(windows)]
impl FrameWriter for WinPipeWriter {
    fn write_payload(&self, payload: &[u8]) -> io::Result<()> {
        let ev = self
            .write_gate
            .lock()
            .map_err(|_| io::Error::other("write mutex poisoned"))?;
        self.pipe.write_frame_overlapped(&ev, payload)
    }
}

type PendingMap = Mutex<HashMap<u32, mpsc::Sender<Result<Value, String>>>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OutKind {
    Control,
    Request,
    Glass,
    Viewport,
    Stream,
}

struct OutJob {
    payload: Vec<u8>,
    pending_id: Option<u32>,
    kind: OutKind,
}

struct OutInner {
    jobs: VecDeque<OutJob>,
    closed: bool,
}

struct OutQueue {
    inner: Mutex<OutInner>,
    cond: Condvar,
    capacity: usize,
}

impl OutQueue {
    fn new(capacity: usize) -> Self {
        Self {
            inner: Mutex::new(OutInner {
                jobs: VecDeque::new(),
                closed: false,
            }),
            cond: Condvar::new(),
            capacity: capacity.max(1),
        }
    }

    fn push(&self, job: OutJob, pending: &PendingMap) -> Result<(), RpcError> {
        let kind = job.kind;
        let new_id = job.pending_id;
        let mut evicted: Vec<u32> = Vec::new();
        let mut closed = false;
        let mut drop_new = false;
        {
            let mut inner = self.inner.lock().map_err(|_| RpcError::Disconnected)?;
            if inner.closed {
                closed = true;
                if let Some(id) = new_id {
                    evicted.push(id);
                }
            } else {
                if kind == OutKind::Glass {
                    inner.jobs.retain(|j| j.kind != OutKind::Glass);
                }
                if kind == OutKind::Viewport {
                    inner.jobs.retain(|j| j.kind != OutKind::Viewport);
                }
                if inner.jobs.len() >= self.capacity {
                    if let Some(pos) = inner.jobs.iter().position(|j| {
                        matches!(j.kind, OutKind::Glass | OutKind::Viewport | OutKind::Stream)
                    }) {
                        inner.jobs.remove(pos);
                    } else if kind == OutKind::Request {
                        if let Some(pos) =
                            inner.jobs.iter().position(|j| j.kind == OutKind::Request)
                        {
                            if let Some(old) = inner.jobs.remove(pos)
                                && let Some(id) = old.pending_id
                            {
                                evicted.push(id);
                            }
                        } else {
                            drop_new = true;
                        }
                    } else {
                        drop_new = true;
                    }
                }
                if drop_new {
                    if let Some(id) = new_id {
                        evicted.push(id);
                    }
                } else {
                    inner.jobs.push_back(job);
                    self.cond.notify_one();
                }
            }
        }
        if closed {
            for id in evicted {
                resolve_pending_with(pending, id, "cinema host disconnected");
            }
            return Err(RpcError::Disconnected);
        }
        for id in &evicted {
            resolve_pending_with(pending, *id, "outbound queue overflow");
        }
        if drop_new && kind == OutKind::Request {
            return Err(RpcError::Host("outbound queue overflow".to_string()));
        }
        Ok(())
    }

    fn pop(&self) -> Option<OutJob> {
        let mut inner = self.inner.lock().ok()?;
        loop {
            if inner.closed && inner.jobs.is_empty() {
                return None;
            }
            if let Some(job) = inner.jobs.pop_front() {
                return Some(job);
            }
            inner = self.cond.wait(inner).ok()?;
        }
    }

    fn close(&self) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.closed = true;
            self.cond.notify_all();
        }
    }

    #[allow(dead_code)]
    fn len(&self) -> usize {
        self.inner.lock().map(|g| g.jobs.len()).unwrap_or(0)
    }
}

fn resolve_pending_with(pending: &PendingMap, id: u32, message: &str) {
    if let Ok(mut map) = pending.lock()
        && let Some(tx) = map.remove(&id)
    {
        let _ = tx.send(Err(message.to_string()));
    }
}

struct Inner {
    queue: Arc<OutQueue>,
    next_id: AtomicU32,
    connected: AtomicBool,
    closing: AtomicBool,
    pending: Arc<PendingMap>,
    #[cfg(windows)]
    pipe: Arc<crate::pipe::PipeHandle>,
}

#[derive(Clone)]
pub struct CinemaRpcClient {
    inner: Arc<Inner>,
}

impl CinemaRpcClient {
    #[cfg(windows)]
    pub fn connect(
        pipe_name: &str,
        timeout: Duration,
        on_event: EventHandler,
    ) -> Result<Self, RpcError> {
        let pipe = crate::pipe::PipeHandle::connect(pipe_name, timeout)?;
        let write_ev = crate::pipe::EventHandle::new()?;
        let read_ev = crate::pipe::EventHandle::new()?;
        let pending: Arc<PendingMap> = Arc::new(Mutex::new(HashMap::new()));
        let queue = Arc::new(OutQueue::new(256));
        let inner = Arc::new(Inner {
            queue: Arc::clone(&queue),
            next_id: AtomicU32::new(1),
            connected: AtomicBool::new(true),
            closing: AtomicBool::new(false),
            pending: Arc::clone(&pending),
            pipe: Arc::clone(&pipe),
        });
        let writer_inner = Arc::clone(&inner);
        let writer_queue = Arc::clone(&queue);
        let writer_on_event = Arc::clone(&on_event);
        std::thread::Builder::new()
            .name("cinema-rpc-writer".into())
            .spawn(move || {
                let writer = WinPipeWriter {
                    pipe: Arc::clone(&writer_inner.pipe),
                    write_gate: Mutex::new(write_ev),
                };
                while let Some(job) = writer_queue.pop() {
                    if writer.write_payload(&job.payload).is_err() {
                        writer_inner.connected.store(false, Ordering::Release);
                        fail_all_pending(&writer_inner.pending);
                        if !writer_inner.closing.load(Ordering::Acquire) {
                            writer_on_event(HostMessage::Disconnected {});
                        }
                        break;
                    }
                }
            })?;
        let reader_inner = Arc::clone(&inner);
        let reader_pipe = Arc::clone(&pipe);
        std::thread::Builder::new()
            .name("cinema-rpc-reader".into())
            .spawn(move || {
                loop {
                    match reader_pipe.read_frame_overlapped(&read_ev) {
                        Ok(bytes) => {
                            if let Ok(msg) = serde_json::from_slice::<HostMessage>(&bytes) {
                                dispatch_host_message(&reader_inner.pending, &on_event, msg);
                            }
                        }
                        Err(_) => {
                            let was_connected =
                                reader_inner.connected.swap(false, Ordering::AcqRel);
                            reader_inner.queue.close();
                            fail_all_pending(&reader_inner.pending);
                            if was_connected && !reader_inner.closing.load(Ordering::Acquire) {
                                on_event(HostMessage::Disconnected {});
                            }
                            break;
                        }
                    }
                }
            })?;
        Ok(Self { inner })
    }

    #[cfg(not(windows))]
    pub fn connect(
        _pipe_name: &str,
        _timeout: Duration,
        _on_event: EventHandler,
    ) -> Result<Self, RpcError> {
        Err(RpcError::Io(io::Error::new(
            io::ErrorKind::Unsupported,
            "named pipes require windows",
        )))
    }

    pub fn is_connected(&self) -> bool {
        self.inner.connected.load(Ordering::Acquire)
    }

    pub fn close(&self) {
        self.inner.closing.store(true, Ordering::Release);
        self.inner.connected.store(false, Ordering::Release);
        self.inner.queue.close();
        #[cfg(windows)]
        {
            self.inner.pipe.cancel();
        }
        fail_all_pending(&self.inner.pending);
    }

    pub fn send(&self, msg: &UiMessage) -> Result<(), RpcError> {
        if !self.is_connected() {
            return Err(RpcError::Disconnected);
        }
        let payload = serde_json::to_vec(msg)?;
        let (kind, pending_id) = match msg {
            UiMessage::Jf { id, .. } | UiMessage::App { id, .. } => (OutKind::Request, Some(*id)),
            UiMessage::Glass { .. } => (OutKind::Glass, None),
            UiMessage::Viewport { .. } => (OutKind::Viewport, None),
            UiMessage::Heartbeat {}
            | UiMessage::Ready { .. }
            | UiMessage::SyncPut { .. }
            | UiMessage::SyncSeed { .. } => (OutKind::Control, None),
            _ => (OutKind::Stream, None),
        };
        self.inner.queue.push(
            OutJob {
                payload,
                pending_id,
                kind,
            },
            &self.inner.pending,
        )
    }

    pub fn send_ready(&self, hwnd: u64) -> Result<(), RpcError> {
        self.send(&UiMessage::Ready { hwnd })
    }

    pub fn send_viewport(&self, rect: ViewportRect) -> Result<(), RpcError> {
        self.send(&UiMessage::viewport(rect))
    }

    pub fn send_heartbeat(&self) -> Result<(), RpcError> {
        self.send(&UiMessage::Heartbeat {})
    }

    pub fn send_mark(&self, what: impl Into<String>) -> Result<(), RpcError> {
        self.send(&UiMessage::Mark { what: what.into() })
    }

    pub fn send_toggle_pause(&self) -> Result<(), RpcError> {
        self.send(&UiMessage::TogglePause {})
    }

    pub fn send_seek(&self, to: f64, mode: Option<&str>) -> Result<(), RpcError> {
        self.send(&UiMessage::Seek {
            to,
            mode: mode.map(str::to_string),
        })
    }

    pub fn send_set(
        &self,
        name: impl Into<String>,
        value: impl Into<String>,
    ) -> Result<(), RpcError> {
        self.send(&UiMessage::Set {
            name: name.into(),
            value: value.into(),
        })
    }

    pub fn send_command(&self, args: Vec<String>) -> Result<(), RpcError> {
        self.send(&UiMessage::Command { args })
    }

    pub fn send_load(&self, url: impl Into<String>) -> Result<(), RpcError> {
        self.send(&UiMessage::Load { url: url.into() })
    }

    pub fn send_tracks(&self) -> Result<(), RpcError> {
        self.send(&UiMessage::Tracks {})
    }

    pub fn send_chapters(&self) -> Result<(), RpcError> {
        self.send(&UiMessage::Chapters {})
    }

    pub fn send_get(&self, name: impl Into<String>) -> Result<(), RpcError> {
        self.send(&UiMessage::Get { name: name.into() })
    }

    pub fn send_fullscreen(&self, on: bool) -> Result<(), RpcError> {
        self.send(&UiMessage::Fullscreen { on })
    }

    pub fn send_glass(&self, rects: Vec<GlassRect>, scale: f64, lift: f64) -> Result<(), RpcError> {
        self.send(&UiMessage::glass(rects, scale, lift))
    }

    pub fn send_peek(
        &self,
        t: f64,
        w: i32,
        h: i32,
        d: Option<f64>,
        v: Option<i32>,
    ) -> Result<(), RpcError> {
        self.send(&UiMessage::Peek { t, w, h, d, v })
    }

    pub fn send_peek_ahead(
        &self,
        d: f64,
        step: f64,
        w: i32,
        h: i32,
        v: Option<i32>,
    ) -> Result<(), RpcError> {
        self.send(&UiMessage::PeekAhead { d, step, w, h, v })
    }

    pub fn send_seek_intent(&self, t: f64) -> Result<(), RpcError> {
        self.send(&UiMessage::SeekIntent { t })
    }

    pub fn send_anime(&self, on: bool) -> Result<(), RpcError> {
        self.send(&UiMessage::Anime { on })
    }

    pub fn send_smooth(&self, on: bool) -> Result<(), RpcError> {
        self.send(&UiMessage::Smooth { on })
    }

    pub fn send_media(&self, info: MediaInfo) -> Result<(), RpcError> {
        self.send(&UiMessage::media(info))
    }

    pub fn send_sync_put(&self, item: SyncItem) -> Result<(), RpcError> {
        let item_type = item.kind.clone();
        self.send(&UiMessage::SyncPut {
            sync_type: item.kind,
            item_type,
            id: item.id,
            body: item.body,
        })
    }

    pub fn send_sync_seed(&self, items: Vec<SyncItem>) -> Result<(), RpcError> {
        self.send(&UiMessage::SyncSeed { items })
    }

    pub fn send_open_url(&self, url: impl Into<String>) -> Result<(), RpcError> {
        self.send(&UiMessage::OpenUrl { url: url.into() })
    }

    fn call_raw(
        &self,
        is_app: bool,
        op: &str,
        args: Option<Value>,
        timeout: Duration,
    ) -> Result<Value, RpcError> {
        if !self.is_connected() {
            return Err(RpcError::Disconnected);
        }
        let id = self.inner.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = mpsc::channel();
        {
            let mut guard = self
                .inner
                .pending
                .lock()
                .map_err(|_| RpcError::Disconnected)?;
            guard.insert(id, tx);
        }
        let msg = if is_app {
            UiMessage::App {
                id,
                op: op.to_string(),
                args,
            }
        } else {
            UiMessage::Jf {
                id,
                op: op.to_string(),
                args,
            }
        };
        if let Err(err) = self.send(&msg) {
            if let Ok(mut guard) = self.inner.pending.lock() {
                guard.remove(&id);
            }
            return Err(err);
        }
        match rx.recv_timeout(timeout) {
            Ok(Ok(val)) => Ok(val),
            Ok(Err(err)) => Err(RpcError::Host(err)),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if let Ok(mut guard) = self.inner.pending.lock() {
                    guard.remove(&id);
                }
                Err(RpcError::Timeout)
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(RpcError::Disconnected),
        }
    }

    pub fn call_jf<T: DeserializeOwned>(
        &self,
        op: &str,
        args: Option<Value>,
        timeout: Duration,
    ) -> Result<T, RpcError> {
        let val = self.call_raw(false, op, args, timeout)?;
        Ok(serde_json::from_value(val)?)
    }

    pub fn call_app<T: DeserializeOwned>(
        &self,
        op: &str,
        args: Option<Value>,
        timeout: Duration,
    ) -> Result<T, RpcError> {
        let val = self.call_raw(true, op, args, timeout)?;
        Ok(serde_json::from_value(val)?)
    }

    pub fn jf_rows(&self, timeout: Duration) -> Result<Vec<RowDef>, RpcError> {
        self.call_jf("rows", None, timeout)
    }

    pub fn jf_search(
        &self,
        term: &str,
        timeout: Duration,
    ) -> Result<Option<Vec<CatalogCard>>, RpcError> {
        self.call_jf("search", Some(json!({ "term": term })), timeout)
    }

    pub fn jf_watch(&self, timeout: Duration) -> Result<WatchData, RpcError> {
        self.call_jf("watch", None, timeout)
    }

    pub fn jf_stop(&self, timeout: Duration) -> Result<(), RpcError> {
        let _: Value = self.call_jf("stop", None, timeout)?;
        Ok(())
    }

    pub fn jf_cache_size(&self, timeout: Duration) -> Result<CacheBytes, RpcError> {
        self.call_jf("cache-size", None, timeout)
    }

    pub fn jf_cache_clear(&self, timeout: Duration) -> Result<CacheBytes, RpcError> {
        self.call_jf("cache-clear", None, timeout)
    }

    pub fn jf_account(&self, timeout: Duration) -> Result<Option<JellyfinAccount>, RpcError> {
        self.call_jf("jellyfin", None, timeout)
    }

    pub fn jf_connect(
        &self,
        server: &str,
        name: &str,
        password: &str,
        timeout: Duration,
    ) -> Result<JellyfinAccount, RpcError> {
        self.call_jf(
            "jellyfin-connect",
            Some(json!({ "server": server, "name": name, "password": password })),
            timeout,
        )
    }

    pub fn jf_sign_out(&self, timeout: Duration) -> Result<(), RpcError> {
        let _: Value = self.call_jf("jellyfin-sign-out", None, timeout)?;
        Ok(())
    }

    pub fn jf_catalog(
        &self,
        kind: &str,
        id: &str,
        skip: i32,
        timeout: Duration,
    ) -> Result<Vec<CatalogCard>, RpcError> {
        self.call_jf(
            "catalog",
            Some(json!({ "type": kind, "id": id, "skip": skip })),
            timeout,
        )
    }

    pub fn jf_meta(&self, id: &str, timeout: Duration) -> Result<TitleDetail, RpcError> {
        self.call_jf("meta", Some(json!({ "id": id })), timeout)
    }

    pub fn jf_seasons(&self, id: &str, timeout: Duration) -> Result<Value, RpcError> {
        self.call_jf("seasons", Some(json!({ "id": id })), timeout)
    }

    pub fn jf_episodes(
        &self,
        id: &str,
        season: Option<i32>,
        timeout: Duration,
    ) -> Result<Value, RpcError> {
        self.call_jf(
            "episodes",
            Some(json!({ "id": id, "season": season })),
            timeout,
        )
    }

    pub fn jf_sources(&self, id: &str, timeout: Duration) -> Result<Vec<MediaVersion>, RpcError> {
        self.call_jf("sources", Some(json!({ "id": id })), timeout)
    }

    pub fn jf_play(
        &self,
        id: &str,
        resume: bool,
        source: Option<i32>,
        timeout: Duration,
    ) -> Result<Option<PlayResult>, RpcError> {
        self.call_jf(
            "play",
            Some(json!({ "id": id, "resume": resume, "source": source })),
            timeout,
        )
    }

    pub fn jf_next_episode(
        &self,
        id: &str,
        timeout: Duration,
    ) -> Result<Option<NextEpisode>, RpcError> {
        self.call_jf("next", Some(json!({ "id": id })), timeout)
    }

    pub fn jf_watched(
        &self,
        id: &str,
        on: bool,
        timeout: Duration,
    ) -> Result<WatchedResult, RpcError> {
        self.call_jf("played", Some(json!({ "id": id, "on": on })), timeout)
    }

    pub fn jf_favorite(
        &self,
        id: &str,
        on: bool,
        timeout: Duration,
    ) -> Result<SavedResult, RpcError> {
        self.call_jf("watch-save", Some(json!({ "id": id, "on": on })), timeout)
    }

    pub fn jf_progress(
        &self,
        id: &str,
        position: f64,
        paused: bool,
        timeout: Duration,
    ) -> Result<(), RpcError> {
        let _: Value = self.call_jf(
            "progress",
            Some(json!({ "id": id, "seconds": position, "position": position, "paused": paused })),
            timeout,
        )?;
        Ok(())
    }

    pub fn jf_art_fetch(&self, url: &str, timeout: Duration) -> Result<ArtFetchResult, RpcError> {
        self.call_jf("art-fetch", Some(json!({ "url": url })), timeout)
    }

    pub fn app_settings(&self, timeout: Duration) -> Result<AppInfoReply, RpcError> {
        self.call_app("settings", None, timeout)
    }

    pub fn app_set(
        &self,
        onboarded: Option<bool>,
        whats_new_seen: Option<&str>,
        account_offered: Option<bool>,
        timeout: Duration,
    ) -> Result<AppInfoReply, RpcError> {
        let mut obj = serde_json::Map::new();
        if let Some(v) = onboarded {
            obj.insert("onboarded".into(), Value::Bool(v));
        }
        if let Some(v) = whats_new_seen {
            obj.insert("whatsNewSeen".into(), Value::String(v.to_string()));
        }
        if let Some(v) = account_offered {
            obj.insert("accountOffered".into(), Value::Bool(v));
        }
        self.call_app("set", Some(Value::Object(obj)), timeout)
    }

    pub fn app_check_update(&self, timeout: Duration) -> Result<UpdateState, RpcError> {
        self.call_app("check-update", None, timeout)
    }

    pub fn app_open_check(&self, timeout: Duration) -> Result<Option<UpdateState>, RpcError> {
        self.call_app("open-check", None, timeout)
    }

    pub fn app_install_update(&self, timeout: Duration) -> Result<(), RpcError> {
        let _: Value = self.call_app("install-update", None, timeout)?;
        Ok(())
    }

    pub fn app_logs(&self, timeout: Duration) -> Result<LogsReply, RpcError> {
        self.call_app("logs", None, timeout)
    }

    pub fn app_open_link(&self, link: &str, timeout: Duration) -> Result<(), RpcError> {
        let _: Value = self.call_app("open", Some(json!({ "link": link })), timeout)?;
        Ok(())
    }

    pub fn app_account(&self, timeout: Duration) -> Result<ExoAccountInfo, RpcError> {
        self.call_app("account", None, timeout)
    }

    pub fn app_account_create(
        &self,
        email: &str,
        password: &str,
        timeout: Duration,
    ) -> Result<AccountOutcome, RpcError> {
        self.call_app(
            "account-create",
            Some(json!({ "email": email, "password": password })),
            timeout,
        )
    }

    pub fn app_account_signin(
        &self,
        email: &str,
        password: &str,
        timeout: Duration,
    ) -> Result<AccountOutcome, RpcError> {
        self.call_app(
            "account-signin",
            Some(json!({ "email": email, "password": password })),
            timeout,
        )
    }

    pub fn app_account_sync_status(
        &self,
        timeout: Duration,
    ) -> Result<AccountSyncStatus, RpcError> {
        self.call_app("account-sync-status", None, timeout)
    }

    pub fn app_account_sync_now(&self, timeout: Duration) -> Result<AccountSyncStatus, RpcError> {
        self.call_app("account-sync-now", None, timeout)
    }

    pub fn app_account_signout(&self, timeout: Duration) -> Result<Value, RpcError> {
        self.call_app("account-signout", None, timeout)
    }

    pub fn app_account_sessions(&self, timeout: Duration) -> Result<Value, RpcError> {
        self.call_app("account-sessions", None, timeout)
    }

    pub fn app_account_revoke(
        &self,
        device: &str,
        timeout: Duration,
    ) -> Result<AccountOutcome, RpcError> {
        self.call_app("account-revoke", Some(json!({ "device": device })), timeout)
    }

    pub fn app_account_password(
        &self,
        current: &str,
        password: &str,
        timeout: Duration,
    ) -> Result<AccountOutcome, RpcError> {
        self.call_app(
            "account-password",
            Some(json!({ "current": current, "password": password })),
            timeout,
        )
    }

    pub fn app_account_recovery(
        &self,
        password: &str,
        timeout: Duration,
    ) -> Result<AccountOutcome, RpcError> {
        self.call_app(
            "account-recovery",
            Some(json!({ "password": password })),
            timeout,
        )
    }

    pub fn app_account_delete(
        &self,
        password: &str,
        timeout: Duration,
    ) -> Result<AccountOutcome, RpcError> {
        self.call_app(
            "account-delete",
            Some(json!({ "password": password })),
            timeout,
        )
    }

    pub fn app_account_export(&self, timeout: Duration) -> Result<AccountExportResult, RpcError> {
        self.call_app("account-export", None, timeout)
    }

    pub fn app_account_reset(
        &self,
        email: &str,
        code: &str,
        password: &str,
        timeout: Duration,
    ) -> Result<AccountOutcome, RpcError> {
        self.call_app(
            "account-reset",
            Some(json!({ "email": email, "code": code, "password": password })),
            timeout,
        )
    }

    pub fn app_profile_get(&self, timeout: Duration) -> Result<ProfileState, RpcError> {
        self.call_app("profile-get", None, timeout)
    }

    pub fn app_profile_save(
        &self,
        profile: &ProfileState,
        timeout: Duration,
    ) -> Result<ProfileState, RpcError> {
        let args = serde_json::to_value(profile)?;
        self.call_app("profile-save", Some(args), timeout)
    }

    pub fn app_profile_avatar_path(
        &self,
        file: Option<&str>,
        timeout: Duration,
    ) -> Result<ProfileAvatarPath, RpcError> {
        self.call_app(
            "profile-avatar-path",
            Some(json!({ "file": file })),
            timeout,
        )
    }
}

fn dispatch_host_message(pending: &Arc<PendingMap>, on_event: &EventHandler, msg: HostMessage) {
    if let HostMessage::Reply(ref reply) = msg {
        let sender = pending
            .lock()
            .ok()
            .and_then(|mut map| map.remove(&reply.id));
        if let Some(tx) = sender {
            let outcome = if reply.ok {
                Ok(reply.data.clone().unwrap_or(Value::Null))
            } else {
                Err(reply
                    .error
                    .clone()
                    .unwrap_or_else(|| "unknown host error".to_string()))
            };
            let _ = tx.send(outcome);
            return;
        }
    }
    on_event(msg);
}

fn fail_all_pending(pending: &Arc<PendingMap>) {
    if let Ok(mut map) = pending.lock() {
        for (_, tx) in map.drain() {
            let _ = tx.send(Err("cinema host disconnected".to_string()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::{PeekPayload, UpdateProgressPayload};
    use crate::types::{MediaChapter, MediaTrack};

    #[test]
    fn evicted_outbound_request_resolves_pending_with_overflow() {
        let queue = OutQueue::new(2);
        let pending: Arc<PendingMap> = Arc::new(Mutex::new(HashMap::new()));
        let mut receivers = Vec::new();
        for id in [1u32, 2u32] {
            let (tx, rx) = mpsc::channel();
            pending.lock().unwrap().insert(id, tx);
            receivers.push(rx);
            queue
                .push(
                    OutJob {
                        payload: vec![id as u8],
                        pending_id: Some(id),
                        kind: OutKind::Request,
                    },
                    &pending,
                )
                .unwrap();
        }
        assert_eq!(queue.len(), 2);
        let (tx3, rx3) = mpsc::channel();
        pending.lock().unwrap().insert(3, tx3);
        queue
            .push(
                OutJob {
                    payload: vec![3],
                    pending_id: Some(3),
                    kind: OutKind::Request,
                },
                &pending,
            )
            .unwrap();
        let evicted = receivers[0].recv_timeout(Duration::from_secs(1)).unwrap();
        assert_eq!(evicted, Err("outbound queue overflow".to_string()));
        assert!(matches!(
            receivers[1].try_recv(),
            Err(mpsc::TryRecvError::Empty)
        ));
        let _ = rx3;
    }

    #[test]
    fn ui_messages_serialize_expected_wire_shapes() {
        let ready = serde_json::to_value(UiMessage::Ready { hwnd: 0x1234 }).unwrap();
        assert_eq!(ready["cmd"], "ready");
        assert_eq!(ready["hwnd"], 0x1234);

        let vp = serde_json::to_value(UiMessage::viewport(ViewportRect {
            x: 100,
            y: 50,
            w: 1920,
            h: 1080,
            scale: 1.5,
            playing: true,
            visible: true,
            minimized: false,
        }))
        .unwrap();
        assert_eq!(vp["cmd"], "viewport");
        assert_eq!(vp["w"], 1920);
        assert_eq!(vp["playing"], true);

        let glass = serde_json::to_value(UiMessage::glass(
            vec![GlassRect {
                x: 10.0,
                y: 20.0,
                w: 300.0,
                h: 64.0,
                r: 16.0,
                k: 1,
                a: 0.95,
            }],
            1.25,
            96.0,
        ))
        .unwrap();
        assert_eq!(glass["cmd"], "glass");
        assert_eq!(glass["rects"].as_array().unwrap().len(), 1);
        assert_eq!(glass["shapes"].as_array().unwrap().len(), 1);
        assert_eq!(glass["lift"], 96.0);
    }

    #[test]
    fn host_messages_deserialize_all_variants_and_aliases() {
        let hello: HostMessage = serde_json::from_str(
            r#"{"type":"hello","version":"2.0.0","videoHwnd":999,"bounds":{"x":10,"y":20,"w":1280,"h":720},"tuning":{"gpu":"RTX 4080","vendor":"nvidia"},"appInfo":{"version":"2.0.0","onboarded":true,"server":true}}"#,
        )
        .unwrap();
        match hello {
            HostMessage::Hello(payload) => {
                assert_eq!(payload.version.as_deref(), Some("2.0.0"));
                assert_eq!(payload.video_hwnd, Some(999));
                assert_eq!(
                    payload.tuning_summary().as_deref(),
                    Some("RTX 4080 (nvidia)")
                );
                let bounds = payload.bounds.as_ref().expect("bounds");
                assert_eq!(
                    (bounds.x, bounds.y, bounds.width, bounds.height),
                    (10, 20, 1280, 720)
                );
            }
            other => panic!("unexpected {other:?}"),
        }

        let play_res: PlayResult = serde_json::from_str(
            r#"{"item":{"id":"jf:1","type":"movie","name":"Sample","genres":null},"start":12.5}"#,
        )
        .unwrap();
        assert!(play_res.item.genres.is_empty());
        assert_eq!(play_res.start, 12.5);

        let sync_put = serde_json::to_value(UiMessage::SyncPut {
            sync_type: "setting".into(),
            item_type: "setting".into(),
            id: "material".into(),
            body: Some(json!("solid")),
        })
        .unwrap();
        assert_eq!(sync_put["cmd"], "sync-put");
        assert_eq!(sync_put["syncType"], "setting");
        assert_eq!(sync_put["itemType"], "setting");
        assert!(sync_put.get("type").is_none());

        let upd1: HostMessage = serde_json::from_str(
            r#"{"type":"update-progress","state":"downloading","percent":42}"#,
        )
        .unwrap();
        let upd2: HostMessage =
            serde_json::from_str(r#"{"type":"update","state":"downloading","percent":42}"#)
                .unwrap();
        assert_eq!(
            upd1,
            HostMessage::UpdateProgress(UpdateProgressPayload {
                state: "downloading".into(),
                percent: Some(42),
                message: None,
            })
        );
        assert_eq!(upd1, upd2);

        let peek: HostMessage = serde_json::from_str(
            r#"{"type":"peek","id":7,"time":123.5,"path":"C:\\cache\\p.jpg"}"#,
        )
        .unwrap();
        match peek {
            HostMessage::Peek(PeekPayload { id, path, .. }) => {
                assert_eq!(id, Some(7));
                assert_eq!(path.as_deref(), Some("C:\\cache\\p.jpg"));
            }
            other => panic!("unexpected {other:?}"),
        }

        let tracks: HostMessage = serde_json::from_str(
            r#"{"type":"tracks","list":[{"type":"audio","id":"1","lang":"eng","selected":true,"isDefault":true}]}"#,
        )
        .unwrap();
        assert_eq!(
            tracks,
            HostMessage::Tracks {
                list: vec![MediaTrack {
                    kind: "audio".into(),
                    id: "1".into(),
                    lang: Some("eng".into()),
                    selected: true,
                    is_default: true,
                    ..Default::default()
                }]
            }
        );

        let chapters: HostMessage =
            serde_json::from_str(r#"{"type":"chapters","list":[{"title":"Opening","time":85.0}]}"#)
                .unwrap();
        assert_eq!(
            chapters,
            HostMessage::Chapters {
                list: vec![MediaChapter {
                    title: Some("Opening".into()),
                    time: 85.0,
                }]
            }
        );

        let unknown: HostMessage =
            serde_json::from_str(r#"{"type":"future-message","foo":1}"#).unwrap();
        assert!(matches!(unknown, HostMessage::Unknown { .. }));
    }

    #[cfg(windows)]
    #[test]
    fn windows_named_pipe_loopback_roundtrips_requests_and_events() {
        use crate::pipe::{decode_frame_len, encode_frame};
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use std::ptr::{null, null_mut};
        use windows_sys::Win32::Foundation::{
            CloseHandle, ERROR_PIPE_CONNECTED, GetLastError, INVALID_HANDLE_VALUE,
        };
        use windows_sys::Win32::Storage::FileSystem::{PIPE_ACCESS_DUPLEX, ReadFile, WriteFile};
        use windows_sys::Win32::System::Pipes::{
            ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
            PIPE_TYPE_BYTE, PIPE_WAIT,
        };

        let pipe_name = format!(
            "exo-cinema-rpc-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let full = format!(r"\\.\pipe\{pipe_name}");
        let wide: Vec<u16> = OsStr::new(&full).encode_wide().chain(Some(0)).collect();

        let server_handle = unsafe {
            CreateNamedPipeW(
                wide.as_ptr(),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                1,
                65536,
                65536,
                0,
                null(),
            )
        };
        assert_ne!(server_handle, INVALID_HANDLE_VALUE);
        let server_addr = server_handle as usize;
        let (done_tx, done_rx) = mpsc::channel::<()>();

        let server = std::thread::spawn(move || {
            let h = server_addr as windows_sys::Win32::Foundation::HANDLE;
            let connected = unsafe { ConnectNamedPipe(h, null_mut()) };
            if connected == 0 {
                let err = unsafe { GetLastError() };
                assert_eq!(err, ERROR_PIPE_CONNECTED);
            }

            let read_one = |h| -> serde_json::Value {
                let mut hdr = [0u8; 4];
                let mut got = 0usize;
                while got < 4 {
                    let mut n = 0u32;
                    let ok = unsafe {
                        ReadFile(
                            h,
                            hdr[got..].as_mut_ptr(),
                            (4 - got) as u32,
                            &mut n,
                            null_mut(),
                        )
                    };
                    assert_ne!(ok, 0);
                    got += n as usize;
                }
                let len = decode_frame_len(hdr).unwrap();
                let mut body = vec![0u8; len];
                let mut pos = 0usize;
                while pos < len {
                    let mut n = 0u32;
                    let ok = unsafe {
                        ReadFile(
                            h,
                            body[pos..].as_mut_ptr(),
                            (len - pos) as u32,
                            &mut n,
                            null_mut(),
                        )
                    };
                    assert_ne!(ok, 0);
                    pos += n as usize;
                }
                serde_json::from_slice(&body).unwrap()
            };

            let write_one = |h, val: serde_json::Value| {
                let bytes = serde_json::to_vec(&val).unwrap();
                let frame = encode_frame(&bytes).unwrap();
                let mut sent = 0usize;
                while sent < frame.len() {
                    let mut n = 0u32;
                    let ok = unsafe {
                        WriteFile(
                            h,
                            frame[sent..].as_ptr(),
                            (frame.len() - sent) as u32,
                            &mut n,
                            null_mut(),
                        )
                    };
                    assert_ne!(ok, 0);
                    sent += n as usize;
                }
            };

            let m1 = read_one(h);
            assert_eq!(m1["cmd"], "ready");
            assert_eq!(m1["hwnd"], 42);
            write_one(
                h,
                json!({ "type": "hello", "version": "2.0.0", "videoHwnd": 77 }),
            );

            let m2 = read_one(h);
            assert_eq!(m2["cmd"], "jf");
            assert_eq!(m2["op"], "art-fetch");
            let id = m2["id"].as_u64().unwrap();
            write_one(
                h,
                json!({ "type": "reply", "id": id, "ok": true, "data": { "path": "C:\\cache\\poster.jpg" } }),
            );

            let _ = done_rx.recv_timeout(Duration::from_secs(2));
            unsafe {
                DisconnectNamedPipe(h);
                CloseHandle(h);
            }
        });

        let (ev_tx, ev_rx) = mpsc::channel();
        let client = CinemaRpcClient::connect(
            &pipe_name,
            Duration::from_secs(3),
            Arc::new(move |msg| {
                let _ = ev_tx.send(msg);
            }),
        )
        .expect("connect to test pipe");

        client.send_ready(42).expect("send ready");
        let hello = ev_rx.recv_timeout(Duration::from_secs(2)).expect("hello");
        match hello {
            HostMessage::Hello(h) => {
                assert_eq!(h.version.as_deref(), Some("2.0.0"));
                assert_eq!(h.video_hwnd, Some(77));
            }
            other => panic!("expected hello, got {other:?}"),
        }

        let art = client
            .jf_art_fetch(
                "https://server.invalid/Items/1/Images/Primary",
                Duration::from_secs(2),
            )
            .expect("art-fetch reply");
        assert_eq!(art.path.as_deref(), Some("C:\\cache\\poster.jpg"));

        let _ = done_tx.send(());
        client.close();
        server.join().expect("server thread");
    }
}
