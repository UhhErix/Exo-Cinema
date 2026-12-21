use crate::events::HostMessage;
use crate::types::{
    AppInfoReply, ArtFetchResult, CacheBytes, CatalogCard, CatalogPage, DeleteDataReply, GlassRect,
    JellyfinAccount, LogsReply, MediaInfo, MediaSegment, MediaVersion, NextEpisode, PlayResult,
    PrivacySwitches, RowDef, SavedResult, SyncItem, TitleDetail, UiMessage, UpdateState,
    ViewportRect, WatchData, WatchedResult, WhatsSentReply,
};
use serde::de::DeserializeOwned;
use serde_json::value::RawValue;
use serde_json::{Value, json};
use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::io;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex, Weak, mpsc};
use std::time::{Duration, Instant};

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
    fn write_payload(&self, payload: &[u8], should_abort: &dyn Fn() -> bool) -> io::Result<()>;
}

#[cfg(windows)]
struct WinPipeWriter {
    pipe: Arc<crate::pipe::PipeHandle>,
    write_gate: Mutex<crate::pipe::EventHandle>,
}

#[cfg(windows)]
impl FrameWriter for WinPipeWriter {
    fn write_payload(&self, frame: &[u8], should_abort: &dyn Fn() -> bool) -> io::Result<()> {
        let ev = self
            .write_gate
            .lock()
            .map_err(|_| io::Error::other("write mutex poisoned"))?;
        self.pipe
            .write_all_overlapped_event_driven(&ev, frame, should_abort)
    }
}

type PendingMap = Mutex<HashMap<u32, mpsc::Sender<Result<String, String>>>>;
const QUEUE_OVERFLOW: &str = "outbound queue overflow";
const UNDECODABLE: &str = "cinema host sent an undecodable reply";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OutKind {
    Control,
    Heartbeat,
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
                        matches!(
                            j.kind,
                            OutKind::Glass
                                | OutKind::Viewport
                                | OutKind::Stream
                                | OutKind::Heartbeat
                        )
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
            resolve_pending_with(pending, *id, QUEUE_OVERFLOW);
        }
        if drop_new && matches!(kind, OutKind::Request | OutKind::Control) {
            return Err(RpcError::Host(QUEUE_OVERFLOW.to_string()));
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

/// External-owner token for a CinemaRpcClient.
///
/// The reader and writer threads hold their own Arc<Inner> clones, so
/// dropping every client handle would never bring Inner to zero and
/// the threads would park on the pipe forever. Clients clone this
/// token instead, the threads never hold it, and it keeps only a
/// Weak<Inner>: when the last external clone drops, the token
/// upgrades the weak reference and runs the same teardown as close().
struct OwnerToken {
    inner: Weak<Inner>,
}

impl Drop for OwnerToken {
    fn drop(&mut self) {
        if let Some(inner) = self.inner.upgrade() {
            teardown(&inner);
        }
    }
}

/// Tears a connection down. Idempotent: close() and dropping the
/// last client clone both run it, in either order.
fn teardown(inner: &Inner) {
    inner.closing.store(true, Ordering::Release);
    inner.connected.store(false, Ordering::Release);
    inner.queue.close();
    #[cfg(windows)]
    {
        inner.pipe.cancel();
    }
    fail_all_pending(&inner.pending);
}

#[derive(Clone)]
pub struct CinemaRpcClient {
    inner: Arc<Inner>,
    // Held only so dropping the last client clone runs the teardown
    // in OwnerToken::drop; the threads must never hold this.
    _owner: Arc<OwnerToken>,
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
                    if writer_inner.closing.load(Ordering::Acquire) {
                        break;
                    }
                    let should_close = || writer_inner.closing.load(Ordering::Acquire);
                    if writer.write_payload(&job.payload, &should_close).is_err() {
                        disconnect(&writer_inner, &writer_on_event);
                        break;
                    }
                }
            })?;
        let reader_inner = Arc::clone(&inner);
        let reader_pipe = Arc::clone(&pipe);
        let reader_spawned = std::thread::Builder::new()
            .name("cinema-rpc-reader".into())
            .spawn(move || {
                let should_close = || reader_inner.closing.load(Ordering::Acquire);
                loop {
                    if should_close() {
                        break;
                    }
                    match reader_pipe.read_frame_overlapped_event_driven(&read_ev, &should_close) {
                        Ok(bytes) => {
                            if try_dispatch_fast_reply(&reader_inner.pending, &bytes) {
                                continue;
                            }
                            match serde_json::from_slice::<HostMessage>(&bytes) {
                                Ok(msg) => {
                                    dispatch_host_message(&reader_inner.pending, &on_event, msg);
                                }
                                Err(err) => {
                                    eprintln!(
                                        "cinema-rpc: dropping undecodable host message: {err}"
                                    );
                                    fail_undecodable_reply(&reader_inner.pending, &bytes);
                                }
                            }
                        }
                        Err(_) => {
                            disconnect(&reader_inner, &on_event);
                            break;
                        }
                    }
                }
            });
        if let Err(err) = reader_spawned {
            teardown(&inner);
            return Err(err.into());
        }
        let owner = Arc::new(OwnerToken {
            inner: Arc::downgrade(&inner),
        });
        Ok(Self {
            inner,
            _owner: owner,
        })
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
        teardown(&self.inner);
    }

    pub fn send(&self, msg: &UiMessage) -> Result<(), RpcError> {
        if !self.is_connected() {
            return Err(RpcError::Disconnected);
        }
        let mut frame = Vec::with_capacity(128);
        frame.extend_from_slice(&[0u8; 4]);
        serde_json::to_writer(&mut frame, msg)?;
        let payload_len = frame.len() - 4;
        if payload_len > crate::pipe::MAX_FRAME_BYTES {
            return Err(RpcError::Io(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("frame too large: {payload_len} bytes"),
            )));
        }
        frame[..4].copy_from_slice(&(payload_len as u32).to_le_bytes());
        let (kind, pending_id) = match msg {
            UiMessage::Jf { id, .. } | UiMessage::App { id, .. } => (OutKind::Request, Some(*id)),
            UiMessage::Glass { .. } => (OutKind::Glass, None),
            UiMessage::Viewport { .. } => (OutKind::Viewport, None),
            UiMessage::Heartbeat {} => (OutKind::Heartbeat, None),
            UiMessage::Ready { .. } | UiMessage::SyncPut { .. } => (OutKind::Control, None),
            _ => (OutKind::Stream, None),
        };
        self.inner.queue.push(
            OutJob {
                payload: frame,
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
        self.send(&UiMessage::Mark {
            what: what.into(),
            elapsed_ms: None,
            row: None,
        })
    }

    pub fn library_mark(&self, what: &str, row: Option<usize>, elapsed: Duration) {
        let _ = self.send(&UiMessage::Mark {
            what: what.into(),
            elapsed_ms: Some(elapsed.as_millis() as u64),
            row,
        });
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

    pub fn send_play_intent(&self, id: &str) -> Result<(), RpcError> {
        self.send(&UiMessage::PlayIntent { id: id.to_string() })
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

    pub fn send_open_url(&self, url: impl Into<String>) -> Result<(), RpcError> {
        self.send(&UiMessage::OpenUrl { url: url.into() })
    }

    fn call_raw(
        &self,
        is_app: bool,
        op: &str,
        args: Option<Value>,
        timeout: Duration,
    ) -> Result<String, RpcError> {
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
        let raw = self.call_raw(false, op, args, timeout)?;
        Ok(serde_json::from_str(&raw)?)
    }

    pub fn call_app<T: DeserializeOwned>(
        &self,
        op: &str,
        args: Option<Value>,
        timeout: Duration,
    ) -> Result<T, RpcError> {
        let raw = self.call_raw(true, op, args, timeout)?;
        Ok(serde_json::from_str(&raw)?)
    }

    fn library_read<T: DeserializeOwned>(
        &self,
        op: &str,
        args: Option<Value>,
        row: Option<usize>,
        timeout: Duration,
    ) -> Result<T, RpcError> {
        let start = Instant::now();
        self.call_jf(op, args, timeout).inspect_err(|err| {
            let kind = match err {
                RpcError::Timeout => "timeout",
                RpcError::Serde(_) => "decode",
                RpcError::Io(_) | RpcError::Disconnected => "transport",
                RpcError::Host(msg) if msg == QUEUE_OVERFLOW => "overflow",
                RpcError::Host(msg) if msg == UNDECODABLE => "decode",
                RpcError::Host(_) => return,
            };
            self.library_mark(&format!("{op}-{kind}"), row, start.elapsed());
        })
    }

    pub fn jf_rows(&self, timeout: Duration) -> Result<Vec<RowDef>, RpcError> {
        self.library_read("rows", None, None, timeout)
    }

    pub fn jf_search(
        &self,
        term: &str,
        timeout: Duration,
    ) -> Result<Option<Vec<CatalogCard>>, RpcError> {
        self.call_jf("search", Some(json!({ "term": term })), timeout)
    }

    pub fn jf_watch(&self, timeout: Duration) -> Result<WatchData, RpcError> {
        self.library_read("watch", None, None, timeout)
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

    pub fn saved_account(&self, timeout: Duration) -> Result<Option<JellyfinAccount>, RpcError> {
        self.call_jf("jellyfin", Some(json!({"local":true})), timeout)
    }

    pub fn jf_account(&self, timeout: Duration) -> Result<Option<JellyfinAccount>, RpcError> {
        self.library_read("jellyfin", None, None, timeout)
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

    /// The Jellyfin servers that answer on this network, by name.
    pub fn jf_discover(
        &self,
        timeout: Duration,
    ) -> Result<Vec<crate::types::FoundServer>, RpcError> {
        self.call_jf("discover", None, timeout)
    }

    /// The address checked to be a Jellyfin server, before any sign-in is sent to it.
    pub fn jf_probe(
        &self,
        server: &str,
        timeout: Duration,
    ) -> Result<crate::types::ServerProbe, RpcError> {
        self.call_jf("probe", Some(json!({ "server": server })), timeout)
    }

    /// A Quick Connect code from the server, for the person to approve on another screen.
    pub fn jf_quick_start(&self, server: &str, timeout: Duration) -> Result<String, RpcError> {
        #[derive(serde::Deserialize)]
        struct Started {
            code: String,
        }
        let started: Started =
            self.call_jf("quick-start", Some(json!({ "server": server })), timeout)?;
        Ok(started.code)
    }

    /// Whether the code was approved; once it is, the account is signed in and kept.
    pub fn jf_quick_check(&self, timeout: Duration) -> Result<crate::types::QuickCheck, RpcError> {
        self.call_jf("quick-check", None, timeout)
    }

    pub fn jf_quick_cancel(&self, timeout: Duration) -> Result<(), RpcError> {
        let _: Value = self.call_jf("quick-cancel", None, timeout)?;
        Ok(())
    }

    pub fn jf_catalog(
        &self,
        kind: &str,
        id: &str,
        sort: Option<&str>,
        skip: i32,
        row: usize,
        timeout: Duration,
    ) -> Result<CatalogPage, RpcError> {
        #[derive(serde::Deserialize)]
        #[serde(untagged)]
        enum Reply {
            Cards(Vec<CatalogCard>),
            Page(CatalogPage),
        }
        let mut args = json!({ "type": kind, "id": id, "skip": skip, "row": row });
        if let Some(sort) = sort {
            args["sort"] = json!(sort);
            args["paged"] = json!(true);
        }
        match self.library_read("catalog", Some(args), Some(row), timeout)? {
            Reply::Cards(items) => Ok(CatalogPage {
                items,
                next_skip: None,
            }),
            Reply::Page(page) => Ok(page),
        }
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

    pub fn jf_segments(&self, id: &str, timeout: Duration) -> Result<Vec<MediaSegment>, RpcError> {
        self.call_jf("segments", Some(json!({ "id": id })), timeout)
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

    pub fn jf_art_bucket(
        &self,
        url: &str,
        bucket: u32,
        timeout: Duration,
    ) -> Result<ArtFetchResult, RpcError> {
        self.call_jf(
            "art-fetch",
            Some(json!({ "url": url, "bucket":bucket })),
            timeout,
        )
    }

    pub fn app_settings(&self, timeout: Duration) -> Result<AppInfoReply, RpcError> {
        self.call_app("settings", None, timeout)
    }

    pub fn app_set(
        &self,
        onboarded: Option<bool>,
        whats_new_seen: Option<&str>,
        reports_on: Option<bool>,
        timeout: Duration,
    ) -> Result<AppInfoReply, RpcError> {
        let mut obj = serde_json::Map::new();
        if let Some(v) = onboarded {
            obj.insert("onboarded".into(), Value::Bool(v));
        }
        if let Some(v) = whats_new_seen {
            obj.insert("whatsNewSeen".into(), Value::String(v.to_string()));
        }
        if let Some(v) = reports_on {
            obj.insert("reportsOn".into(), Value::Bool(v));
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

    pub fn app_privacy(&self, timeout: Duration) -> Result<PrivacySwitches, RpcError> {
        self.call_app("privacy", None, timeout)
    }

    pub fn app_set_logs(
        &self,
        logs_on: bool,
        timeout: Duration,
    ) -> Result<PrivacySwitches, RpcError> {
        self.call_app("set", Some(json!({ "logsOn": logs_on })), timeout)
    }

    pub fn app_whats_sent(&self, timeout: Duration) -> Result<WhatsSentReply, RpcError> {
        self.call_app("whats-sent", None, timeout)
    }

    pub fn app_delete_data(&self, timeout: Duration) -> Result<DeleteDataReply, RpcError> {
        self.call_app("delete-data", None, timeout)
    }
}

#[cfg(windows)]
fn try_dispatch_fast_reply(pending: &Arc<PendingMap>, bytes: &[u8]) -> bool {
    if !bytes.starts_with(br#"{"type":"reply","#) {
        return false;
    }
    #[derive(serde::Deserialize)]
    struct FastReply<'a> {
        #[serde(rename = "type")]
        kind: &'a str,
        id: u32,
        #[serde(default)]
        ok: bool,
        #[serde(borrow)]
        data: Option<&'a RawValue>,
        error: Option<String>,
    }
    let Ok(reply) = serde_json::from_slice::<FastReply<'_>>(bytes) else {
        return false;
    };
    if reply.kind != "reply" {
        return false;
    }
    let sender = pending
        .lock()
        .ok()
        .and_then(|mut map| map.remove(&reply.id));
    let Some(tx) = sender else {
        return false;
    };
    let outcome = if reply.ok {
        Ok(reply
            .data
            .map(|v| v.get().to_owned())
            .unwrap_or_else(|| "null".to_string()))
    } else {
        Err(reply
            .error
            .unwrap_or_else(|| "unknown host error".to_string()))
    };
    let _ = tx.send(outcome);
    true
}

fn dispatch_host_message(pending: &Arc<PendingMap>, on_event: &EventHandler, msg: HostMessage) {
    if let HostMessage::Reply(reply) = msg {
        let sender = pending
            .lock()
            .ok()
            .and_then(|mut map| map.remove(&reply.id));
        if let Some(tx) = sender {
            let outcome = if reply.ok {
                let raw = reply
                    .data
                    .and_then(|v| serde_json::to_string(&v).ok())
                    .unwrap_or_else(|| "null".to_string());
                Ok(raw)
            } else {
                Err(reply
                    .error
                    .unwrap_or_else(|| "unknown host error".to_string()))
            };
            let _ = tx.send(outcome);
            return;
        }
        on_event(HostMessage::Reply(reply));
        return;
    }
    on_event(msg);
}

#[cfg(windows)]
fn disconnect(inner: &Inner, on_event: &EventHandler) {
    let was_closing = inner.closing.swap(true, Ordering::AcqRel);
    let was_connected = inner.connected.swap(false, Ordering::AcqRel);
    inner.queue.close();
    #[cfg(windows)]
    inner.pipe.cancel();
    fail_all_pending(&inner.pending);
    if was_connected && !was_closing {
        on_event(HostMessage::Disconnected {});
    }
}

#[cfg(windows)]
fn fail_undecodable_reply(pending: &Arc<PendingMap>, bytes: &[u8]) {
    let Ok(value) = serde_json::from_slice::<Value>(bytes) else {
        return;
    };
    if value.get("type").and_then(Value::as_str) != Some("reply") {
        return;
    }
    if let Some(id) = value.get("id").and_then(Value::as_u64)
        && let Ok(id) = u32::try_from(id)
    {
        resolve_pending_with(pending, id, UNDECODABLE);
    }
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
    fn control_job_dropped_on_full_queue_returns_overflow() {
        let queue = OutQueue::new(2);
        let pending: Arc<PendingMap> = Arc::new(Mutex::new(HashMap::new()));
        for payload in [1u8, 2] {
            queue
                .push(
                    OutJob {
                        payload: vec![payload],
                        pending_id: None,
                        kind: OutKind::Control,
                    },
                    &pending,
                )
                .unwrap();
        }
        let err = queue
            .push(
                OutJob {
                    payload: vec![3],
                    pending_id: None,
                    kind: OutKind::Control,
                },
                &pending,
            )
            .unwrap_err();
        assert!(
            matches!(&err, RpcError::Host(msg) if msg == "outbound queue overflow"),
            "a dropped control job must not report success: {err:?}"
        );
        assert_eq!(queue.len(), 2);
        assert_eq!(queue.pop().map(|j| j.payload), Some(vec![1]));
        assert_eq!(queue.pop().map(|j| j.payload), Some(vec![2]));
    }

    #[test]
    fn control_job_evicts_queued_heartbeat_on_full_queue() {
        let queue = OutQueue::new(2);
        let pending: Arc<PendingMap> = Arc::new(Mutex::new(HashMap::new()));
        queue
            .push(
                OutJob {
                    payload: vec![1],
                    pending_id: None,
                    kind: OutKind::Heartbeat,
                },
                &pending,
            )
            .unwrap();
        queue
            .push(
                OutJob {
                    payload: vec![2],
                    pending_id: None,
                    kind: OutKind::Control,
                },
                &pending,
            )
            .unwrap();
        // A SyncPut or Ready must make room by evicting the stale
        // heartbeat instead of being dropped behind it.
        queue
            .push(
                OutJob {
                    payload: vec![3],
                    pending_id: None,
                    kind: OutKind::Control,
                },
                &pending,
            )
            .unwrap();
        assert_eq!(queue.len(), 2);
        assert_eq!(queue.pop().map(|j| j.payload), Some(vec![2]));
        assert_eq!(queue.pop().map(|j| j.payload), Some(vec![3]));
    }

    #[test]
    fn push_after_queue_close_rejects_and_resolves_pending() {
        let queue = OutQueue::new(2);
        let pending: Arc<PendingMap> = Arc::new(Mutex::new(HashMap::new()));
        let (tx, rx) = mpsc::channel();
        pending.lock().unwrap().insert(7, tx);
        queue.close();
        let err = queue
            .push(
                OutJob {
                    payload: vec![7],
                    pending_id: Some(7),
                    kind: OutKind::Request,
                },
                &pending,
            )
            .unwrap_err();
        assert!(matches!(err, RpcError::Disconnected));
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(1)).unwrap(),
            Err("cinema host disconnected".to_string())
        );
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
        assert!(glass.get("shapes").is_none());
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
            id: "motion".into(),
            body: Some(json!("on")),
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

    #[test]
    fn dispatch_moves_reply_payload_to_its_caller() {
        use crate::events::ReplyPayload;

        let forwarded: Arc<Mutex<Vec<HostMessage>>> = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&forwarded);
        let on_event: EventHandler = Arc::new(move |msg: HostMessage| {
            sink.lock().unwrap().push(msg);
        });
        let pending: Arc<PendingMap> = Arc::new(Mutex::new(HashMap::new()));
        let (tx_ok, rx_ok) = mpsc::channel();
        let (tx_err, rx_err) = mpsc::channel();
        pending.lock().unwrap().insert(7, tx_ok);
        pending.lock().unwrap().insert(8, tx_err);

        dispatch_host_message(
            &pending,
            &on_event,
            HostMessage::Reply(ReplyPayload {
                id: 7,
                ok: true,
                data: Some(json!({ "rows": [1, 2, 3] })),
                error: None,
            }),
        );
        assert_eq!(
            rx_ok
                .recv()
                .unwrap()
                .map(|raw| serde_json::from_str::<Value>(&raw).unwrap()),
            Ok(json!({ "rows": [1, 2, 3] }))
        );

        dispatch_host_message(
            &pending,
            &on_event,
            HostMessage::Reply(ReplyPayload {
                id: 8,
                ok: false,
                data: None,
                error: Some("boom".into()),
            }),
        );
        assert_eq!(rx_err.recv().unwrap(), Err("boom".to_string()));

        dispatch_host_message(
            &pending,
            &on_event,
            HostMessage::Reply(ReplyPayload {
                id: 99,
                ok: false,
                data: None,
                error: Some("late".into()),
            }),
        );
        let seen = forwarded.lock().unwrap();
        assert_eq!(seen.len(), 1);
        assert!(matches!(
            &seen[0],
            HostMessage::Reply(ReplyPayload {
                id: 99,
                ok: false,
                ..
            })
        ));
    }

    #[test]
    fn privacy_replies_parse_the_hosts_shapes() {
        let sent: WhatsSentReply = serde_json::from_str(
            r#"{"ok":true,"pending":["{\"app\":\"cinema\"}"],"sent":["{\"app\":\"cinema\"}"],"extra":1}"#,
        )
        .unwrap();
        assert!(sent.ok);
        assert_eq!(sent.pending.len(), 1);
        assert_eq!(sent.sent.len(), 1);

        let empty: WhatsSentReply =
            serde_json::from_str(r#"{"ok":true,"pending":null,"sent":null}"#).unwrap();
        assert!(empty.pending.is_empty());
        assert!(empty.sent.is_empty());

        let switches: PrivacySwitches =
            serde_json::from_str(r#"{"reportsOn":true,"logsOn":false}"#).unwrap();
        assert!(switches.reports_on);
        assert!(!switches.logs_on);

        let deleted: DeleteDataReply = serde_json::from_str(
            r#"{"ok":true,"message":"Your data was deleted.","removed":["reports\\a.json","crash.log"]}"#,
        )
        .unwrap();
        assert!(deleted.ok);
        assert_eq!(deleted.message, "Your data was deleted.");
        assert_eq!(
            deleted.removed,
            vec!["reports\\a.json".to_string(), "crash.log".to_string()]
        );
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

            let m3 = read_one(h);
            assert_eq!(m3["cmd"], "jf");
            assert_eq!(m3["op"], "art-fetch");
            let malformed_id = m3["id"].as_u64().unwrap();
            write_one(
                h,
                json!({ "type": "reply", "id": malformed_id, "ok": true, "error": 123 }),
            );

            let m4 = read_one(h);
            assert_eq!(m4["cmd"], "jf");
            assert_eq!(m4["op"], "art-fetch");
            write_one(
                h,
                json!({ "type": "reply", "ok": true, "data": { "path": "C:\\cache\\poster.jpg" } }),
            );

            let m5 = read_one(h);
            assert_eq!(m5["cmd"], "jf");
            assert_eq!(m5["op"], "art-fetch");
            let id5 = m5["id"].as_u64().unwrap();
            write_one(
                h,
                json!({ "type": "reply", "id": id5, "ok": true, "data": { "path": "C:\\cache\\poster.jpg" } }),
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

        let oversized = client.send_sync_put(SyncItem {
            kind: "setting".into(),
            id: "huge".into(),
            body: Some(Value::String("a".repeat(crate::pipe::MAX_FRAME_BYTES + 1))),
        });
        assert!(
            matches!(&oversized, Err(RpcError::Io(e)) if e.kind() == io::ErrorKind::InvalidData),
            "oversized sync-put must be rejected for this caller only: {oversized:?}"
        );
        assert!(client.is_connected());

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

        let malformed = client.jf_art_fetch(
            "https://server.invalid/Items/2/Images/Primary",
            Duration::from_secs(2),
        );
        assert!(
            matches!(&malformed, Err(RpcError::Host(msg)) if msg == "cinema host sent an undecodable reply"),
            "undecodable reply must fail only its pending caller: {malformed:?}"
        );
        assert!(client.is_connected());

        let dropped = client.jf_art_fetch(
            "https://server.invalid/Items/3/Images/Primary",
            Duration::from_millis(300),
        );
        assert!(
            matches!(dropped, Err(RpcError::Timeout)),
            "reply without an id cannot resolve its caller: {dropped:?}"
        );
        assert!(client.is_connected());

        let after = client
            .jf_art_fetch(
                "https://server.invalid/Items/4/Images/Primary",
                Duration::from_secs(2),
            )
            .expect("art-fetch reply after malformed replies");
        assert_eq!(after.path.as_deref(), Some("C:\\cache\\poster.jpg"));
        assert!(client.is_connected());

        let _ = done_tx.send(());
        client.close();
        server.join().expect("server thread");
    }

    #[cfg(windows)]
    #[test]
    fn close_releases_the_pipe_so_the_reader_thread_exits() {
        use crate::pipe::encode_frame;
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
            "exo-cinema-rpc-close-test-{}-{}",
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
                4096,
                4096,
                0,
                null(),
            )
        };
        assert_ne!(server_handle, INVALID_HANDLE_VALUE);
        let server_addr = server_handle as usize;
        let (eof_tx, eof_rx) = mpsc::channel::<String>();
        let server = std::thread::spawn(move || {
            let h = server_addr as windows_sys::Win32::Foundation::HANDLE;
            let connected = unsafe { ConnectNamedPipe(h, null_mut()) };
            if connected == 0 {
                assert_eq!(unsafe { GetLastError() }, ERROR_PIPE_CONNECTED);
            }
            let hello = serde_json::to_vec(&json!({
                "type": "hello",
                "version": "2.0.0",
                "videoHwnd": 77
            }))
            .unwrap();
            let frame = encode_frame(&hello).unwrap();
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
            // Blocks until every client handle is closed. That only
            // happens once the reader and writer threads have exited
            // and dropped their pipe clones, so a prompt return here
            // proves close() did not leave a thread parked in a read.
            let mut buf = [0u8; 64];
            let outcome = loop {
                let mut n = 0u32;
                let ok =
                    unsafe { ReadFile(h, buf.as_mut_ptr(), buf.len() as u32, &mut n, null_mut()) };
                if ok == 0 {
                    break format!("error {}", unsafe { GetLastError() });
                }
                if n == 0 {
                    break "eof".to_string();
                }
            };
            let _ = eof_tx.send(outcome);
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

        // Closing right after a dispatch is the race from the finding:
        // the reader is between messages, about to start its next read.
        let hello = ev_rx.recv_timeout(Duration::from_secs(2)).expect("hello");
        assert!(matches!(hello, HostMessage::Hello(_)));
        client.close();
        drop(client);

        let outcome = eof_rx
            .recv_timeout(Duration::from_secs(3))
            .expect("pipe must be released promptly after close");
        assert!(
            outcome == "eof" || outcome.starts_with("error"),
            "{outcome}"
        );
        server.join().expect("server thread");
    }

    #[cfg(windows)]
    #[test]
    fn dropping_the_last_client_releases_the_pipe_without_close() {
        use crate::pipe::encode_frame;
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
            "exo-cinema-rpc-drop-test-{}-{}",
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
                4096,
                4096,
                0,
                null(),
            )
        };
        assert_ne!(server_handle, INVALID_HANDLE_VALUE);
        let server_addr = server_handle as usize;
        let (eof_tx, eof_rx) = mpsc::channel::<String>();
        let server = std::thread::spawn(move || {
            let h = server_addr as windows_sys::Win32::Foundation::HANDLE;
            let connected = unsafe { ConnectNamedPipe(h, null_mut()) };
            if connected == 0 {
                assert_eq!(unsafe { GetLastError() }, ERROR_PIPE_CONNECTED);
            }
            let hello = serde_json::to_vec(&json!({
                "type": "hello",
                "version": "2.0.0",
                "videoHwnd": 77
            }))
            .unwrap();
            let frame = encode_frame(&hello).unwrap();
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
            // Blocks until every client handle is closed. That only
            // happens once the reader and writer threads have exited
            // and dropped their pipe clones, so a prompt return here
            // proves dropping the clients did not leave a thread
            // parked in a read.
            let mut buf = [0u8; 64];
            let outcome = loop {
                let mut n = 0u32;
                let ok =
                    unsafe { ReadFile(h, buf.as_mut_ptr(), buf.len() as u32, &mut n, null_mut()) };
                if ok == 0 {
                    break format!("error {}", unsafe { GetLastError() });
                }
                if n == 0 {
                    break "eof".to_string();
                }
            };
            let _ = eof_tx.send(outcome);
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
        // Keeps Inner alive after the clients are gone so the test can
        // observe the teardown. It does not hold the owner token, so
        // it must not keep the connection (or the threads) alive.
        let inner_probe = Arc::clone(&client.inner);
        let clone = client.clone();

        let hello = ev_rx.recv_timeout(Duration::from_secs(2)).expect("hello");
        assert!(matches!(hello, HostMessage::Hello(_)));

        drop(client);
        // A surviving clone is still an external owner: no teardown yet.
        assert!(clone.is_connected());
        assert!(!inner_probe.closing.load(Ordering::Acquire));

        // No close() call: dropping the last clone must tear the
        // connection down synchronously, exactly as close() would.
        drop(clone);
        assert!(inner_probe.closing.load(Ordering::Acquire));
        assert!(!inner_probe.connected.load(Ordering::Acquire));
        drop(inner_probe);

        let outcome = eof_rx
            .recv_timeout(Duration::from_secs(3))
            .expect("pipe must be released promptly after the last client is dropped");
        assert!(
            outcome == "eof" || outcome.starts_with("error"),
            "{outcome}"
        );
        server.join().expect("server thread");
    }
}
