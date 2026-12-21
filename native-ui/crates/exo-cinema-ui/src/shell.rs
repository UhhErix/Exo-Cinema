use crate::image_cache::{ArtRoom, CinemaImageCache};
use crate::state::{AppState, Route, SettingsTab};
use crate::{catalog, detail, home, onboarding, palette, player, settings, signin, updates, watch};
use cinema_rpc::{
    CatalogCard, JellyfinAccount, MediaSegment, MediaVersion, NextEpisode, RowDef, TitleDetail,
    UpdateState, WatchData, WatchEntry, WatchPosition,
};
use exo_kit::{Answer, AnswerControl, DotTone};
use exo_kit::{
    BAR_FOCUS_RING_OFFSET, BG, CAPTION_BUTTON_GAP, CAPTION_BUTTON_HEIGHT, CAPTION_BUTTON_WIDTH,
    CAPTION_CAPSULE_PAD, CAPTION_TRAILING_INSET, FG, FOCUS_RING_OFFSET, FOCUS_RING_WIDTH, Ground,
    GroundScope, HOVER_MARK_W_ICON, IconBtn, MOTION_FAST, MOTION_IN, MOTION_OUT, Material,
    PRESS_SCALE, PRESSED_ALPHA, PRIMARY_FG, RADIUS_PILL, SPACE_12, SPACE_16, TOP_BAR_CAPSULE_H,
    TOP_BAR_CAPSULE_Y, TOP_BAR_H, TOP_BAR_X, TOP_TAB_H, TRANSPARENT, bad, bar_capsule,
    fg_secondary, fg_tertiary, focus_contrast, focus_ring_color, focus_rings_at, help_look,
    hover_mark_anim, hover_mark_in, icon_close, icon_minimize, icon_settings, icon_settings_filled,
    icon_sparkles, icon_win_maximize, icon_win_restore, material, pressed_fill, pressed_ink,
    primary_hover_fill, primary_press_fill, segment_selected, set_motion_reduced, type_control,
    window_glyph_ink,
};
use rune::{
    Color, Cursor, Cx, El, Image, Key, KeyEvent, SpringPair, TextEdit, TextStyle, Transition, Tx,
    col, el, row, text,
};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const TOP_BAR_IDLE_HIDE_S: f64 = 2.5;

mod refresh;
pub(crate) mod rooms;
pub(crate) mod signin_flow;
pub(crate) mod snapshot;

type CatalogsById = HashMap<String, rooms::Row>;

#[derive(Clone, Debug, Default)]
pub(crate) struct LiveStore {
    pub initialized: bool,
    pub from_snapshot: bool,
    pub saved: bool,
    pub hero_id: Option<String>,
    pub generation: u64,
    pub rows: Option<Arc<Vec<RowDef>>>,
    pub catalogs: HashMap<String, CatalogsById>,
    pub watch: Option<Arc<WatchData>>,
    pub detail_id: Option<String>,
    pub detail: Option<Arc<TitleDetail>>,
    pub detail_loading: bool,
    pub versions_id: Option<String>,
    pub versions: Option<Arc<Vec<MediaVersion>>>,
    card_index: HashMap<String, CatalogCard>,
    card_index_gen: u64,
    pub jellyfin: Option<Option<JellyfinAccount>>,
    pub search_query: String,
    search_request_id: u64,
    pub search_results: Option<Arc<Vec<CatalogCard>>>,
    pub search_searching: bool,
    pub search_error: Option<String>,
    pub signin_connecting: bool,
    pub signin_error: Option<String>,
    pub signin_succeeded: bool,
    pub signin_looked: bool,
    pub signin_found: Option<Vec<cinema_rpc::FoundServer>>,
    pub signin_chosen: Option<cinema_rpc::ServerProbe>,
    pub signin_code: Option<String>,
    pub signin_code_ran_out: bool,
    pub signin_attempt: u64,
    pub library_loading: bool,
    pub library_error: Option<String>,
    pub library_pending_rows: usize,
    pub library_load_generation: u64,
    action_serial: u64,
    pending_actions: HashMap<String, u64>,
    failed_actions: HashMap<String, Answer>,
    pub update_check: Option<Result<UpdateState, String>>,
    pub up_next_answer: Option<(String, Option<NextEpisode>, bool)>,
    pub segments_answer: Option<(String, Vec<MediaSegment>)>,
}

impl LiveStore {
    fn begin_search(&mut self, query: &str) -> u64 {
        self.search_request_id = self.search_request_id.wrapping_add(1);
        self.search_query.clear();
        self.search_query.push_str(query);
        self.search_results = None;
        self.search_searching = !query.trim().is_empty();
        self.search_error = None;
        self.search_request_id
    }

    fn accepts_search(&self, request_id: u64, query: &str) -> bool {
        self.search_request_id == request_id && self.search_query.trim() == query.trim()
    }

    fn begin_library_load(&mut self) -> u64 {
        self.library_load_generation = self.library_load_generation.wrapping_add(1);
        self.library_loading = true;
        self.library_error = None;
        self.library_pending_rows = 0;
        self.saved = false;
        if !self.from_snapshot {
            self.rows = None;
            self.catalogs.clear();
        }
        self.library_load_generation
    }

    fn record_library_error(&mut self, generation: u64, error: String) {
        if generation == self.library_load_generation && self.library_error.is_none() {
            self.library_error = Some(error);
        }
    }

    fn fail_library_load(&mut self, generation: u64, error: String) {
        if generation == self.library_load_generation {
            self.record_library_error(generation, error);
            self.library_pending_rows = 0;
            self.library_loading = false;
        }
    }

    fn finish_library_row(&mut self, generation: u64) {
        if generation == self.library_load_generation {
            self.library_pending_rows = self.library_pending_rows.saturating_sub(1);
            if self.library_pending_rows == 0 {
                self.library_loading = false;
            }
        }
    }
}

static LIVE_STORE: OnceLock<Mutex<LiveStore>> = OnceLock::new();

pub(crate) fn live_store() -> &'static Mutex<LiveStore> {
    LIVE_STORE.get_or_init(|| Mutex::new(LiveStore::default()))
}

/// The library has begun loading from the host at least once.
pub(crate) fn library_load_started() -> bool {
    live_store().lock().is_ok_and(|guard| guard.initialized)
}

/// Home shows the library: rows (a saved snapshot's count too), or a load that ended without any.
pub(crate) fn library_on_screen() -> bool {
    live_store()
        .lock()
        .is_ok_and(|g| g.initialized && (g.rows.is_some() || !g.library_loading))
}

thread_local! {
    static TEXT_EDITS: RefCell<HashMap<&'static str, TextEdit>> = RefCell::new(HashMap::new());
    static DISPLAY_SCALE: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
}

fn current_display_scale() -> f32 {
    DISPLAY_SCALE.with(std::cell::Cell::get)
}

static UNIFIED_ART_CACHE: OnceLock<Mutex<CinemaImageCache>> = OnceLock::new();

pub(crate) fn unified_image_cache() -> &'static Mutex<CinemaImageCache> {
    UNIFIED_ART_CACHE.get_or_init(|| Mutex::new(CinemaImageCache::default()))
}

pub(crate) fn install_unified_waker(waker: rune::Waker) {
    if let Ok(mut cache) = unified_image_cache().lock() {
        cache.ensure_waker(waker);
    }
}

pub(crate) fn poll_unified_image_cache() -> bool {
    unified_image_cache()
        .lock()
        .map(|mut cache| cache.poll())
        .unwrap_or(false)
}

pub(crate) fn clear_unified_art_cache(_state: &mut AppState) {
    if let Ok(mut cache) = unified_image_cache().lock() {
        cache.clear();
    }
}

pub(crate) fn evict_art_room(room: ArtRoom) {
    if let Ok(mut cache) = unified_image_cache().lock() {
        cache.evict_room(room);
    }
}

pub(crate) fn live_store_generation() -> u64 {
    live_store().lock().map(|g| g.generation).unwrap_or(0)
}

pub(crate) fn resolve_art(
    state: &AppState,
    url: Option<&str>,
    room: ArtRoom,
    max_dim: f32,
    scale: f32,
) -> Option<Image> {
    let url = url?.trim();
    if url.is_empty() {
        return None;
    }
    let mut cache = unified_image_cache().lock().ok()?;
    let rpc = if state.settings_open {
        None
    } else {
        state.rpc.as_ref()
    };
    cache.resolve_art(url, room, max_dim, scale.max(current_display_scale()), rpc)
}

pub(crate) fn synced_text_edit(slot: &'static str, value: &str, secure: bool) -> TextEdit {
    TEXT_EDITS.with(|cell| {
        let mut map = cell.borrow_mut();
        let edit = map.entry(slot).or_insert_with(|| {
            let mut e = TextEdit::new(value);
            e.set_secure(secure);
            e
        });
        if edit.text != value {
            edit.text = value.to_string();
            edit.sync_invariants();
        }
        edit.set_secure(secure);
        edit.clone()
    })
}

pub(crate) fn apply_string_edit_key(
    slot: &'static str,
    target: &mut String,
    ev: &KeyEvent,
    secure: bool,
) -> bool {
    if matches!(
        ev.key,
        Key::Tab | Key::Enter | Key::Escape | Key::Up | Key::Down | Key::PageUp | Key::PageDown
    ) {
        return false;
    }
    if (ev.is_command('k') || ev.is_command(',')) && !ev.mods.alt && !ev.mods.shift {
        return false;
    }
    TEXT_EDITS.with(|cell| {
        let mut map = cell.borrow_mut();
        let edit = map.entry(slot).or_insert_with(|| {
            let mut e = TextEdit::new(target.as_str());
            e.set_secure(secure);
            e
        });
        if edit.text != *target {
            edit.text = target.clone();
            edit.sync_invariants();
        }
        edit.set_secure(secure);
        let before = edit.text.clone();
        let _ = edit.key(ev, None);
        if edit.text != before {
            *target = edit.text.clone();
            return true;
        }
        matches!(
            ev.key,
            Key::Backspace
                | Key::Delete
                | Key::Left
                | Key::Right
                | Key::Home
                | Key::End
                | Key::Text(_)
                | Key::Command('a')
                | Key::Command('x')
                | Key::Command('z')
        )
    })
}

pub(crate) fn apply_string_paste(
    slot: &'static str,
    target: &mut String,
    pasted: &str,
    secure: bool,
) -> bool {
    let cleaned = pasted.replace(['\r', '\n'], "");
    if cleaned.is_empty() {
        return false;
    }
    TEXT_EDITS.with(|cell| {
        let mut map = cell.borrow_mut();
        let edit = map.entry(slot).or_insert_with(|| {
            let mut e = TextEdit::new(target.as_str());
            e.set_secure(secure);
            e
        });
        if edit.text != *target {
            edit.text = target.clone();
            edit.sync_invariants();
        }
        edit.set_secure(secure);
        edit.insert(&cleaned);
        *target = edit.text.clone();
        true
    })
}

pub(crate) fn clear_text_edit_slot(slot: &'static str) {
    TEXT_EDITS.with(|cell| {
        if let Some(edit) = cell.borrow_mut().get_mut(slot) {
            edit.clear();
        }
    });
}

pub(crate) struct StringInputSpec<'a> {
    pub key: &'a str,
    pub slot: &'static str,
    pub value: &'a str,
    pub placeholder: &'a str,
    pub label: &'a str,
    pub style: TextStyle,
    pub secure: bool,
    pub revealed: bool,
}

pub(crate) fn string_input_el<F, K, S>(
    spec: StringInputSpec<'_>,
    get_mut: F,
    on_change: K,
    on_submit: S,
) -> El
where
    F: Fn(&mut AppState) -> &mut String + Copy + 'static,
    K: Fn(&mut AppState, &str) + Copy + 'static,
    S: Fn(&mut AppState) + Copy + 'static,
{
    let _ = synced_text_edit(spec.slot, spec.value, spec.secure);
    let slot = spec.slot;
    let secure = spec.secure;
    let shown = if spec.value.is_empty() {
        spec.placeholder.to_string()
    } else if spec.secure && !spec.revealed {
        "•".repeat(spec.value.chars().count())
    } else {
        spec.value.to_string()
    };
    let ink = if spec.value.is_empty() {
        fg_tertiary()
    } else {
        FG
    };

    row()
        .key(spec.key.to_string())
        .role("textbox")
        .label(spec.label.to_string())
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .center_y()
        .hit()
        .focusable(true)
        .cursor(Cursor::Text)
        .on_key(move |s: &mut AppState, ev, _| {
            if ev.key == Key::Enter {
                on_submit(s);
                return true;
            }
            let prev = get_mut(s).clone();
            let handled = apply_string_edit_key(slot, get_mut(s), ev, secure);
            let next = get_mut(s).clone();
            if next != prev {
                on_change(s, &next);
            }
            handled
        })
        .on_paste(move |s: &mut AppState, pasted, _| {
            let prev = get_mut(s).clone();
            if apply_string_paste(slot, get_mut(s), pasted, secure) {
                let next = get_mut(s).clone();
                if next != prev {
                    on_change(s, &next);
                }
            }
        })
        .child(text(shown).font(spec.style).color(ink).w_full().truncate())
}

pub(crate) fn effective_rows(state: &AppState) -> Arc<Vec<RowDef>> {
    if state.rpc.is_some()
        && let Ok(guard) = live_store().lock()
        && let Some(ref rows) = guard.rows
    {
        return Arc::clone(rows);
    }
    Arc::new(state.library.rows.clone())
}

pub(crate) fn effective_catalog(state: &AppState, kind: &str, id: &str) -> Arc<Vec<CatalogCard>> {
    if state.rpc.is_some()
        && let Ok(guard) = live_store().lock()
        && let Some(row) = guard
            .catalogs
            .get(kind)
            .and_then(|catalogs| catalogs.get(id))
    {
        return Arc::clone(&row.items);
    }
    Arc::new(state.library.catalogs.get(id).cloned().unwrap_or_default())
}

pub(crate) fn effective_watch(state: &AppState) -> Arc<WatchData> {
    if state.rpc.is_some()
        && let Ok(guard) = live_store().lock()
        && let Some(ref watch) = guard.watch
    {
        return Arc::clone(watch);
    }
    Arc::new(state.library.watch.clone())
}

pub(crate) fn effective_detail(state: &AppState, id: &str) -> (Option<Arc<TitleDetail>>, bool) {
    if state.rpc.is_some()
        && let Ok(guard) = live_store().lock()
        && guard.detail_id.as_deref() == Some(id)
    {
        return (guard.detail.clone(), guard.detail_loading);
    }
    if let Some(ref detail) = state.library.detail
        && (detail.id == id || state.rpc.is_none())
    {
        return (Some(Arc::new(detail.clone())), state.library.detail_loading);
    }
    let fallback = find_catalog_card(state, id).map(|c| {
        Arc::new(TitleDetail {
            id: c.id,
            kind: c.kind,
            name: c.name,
            poster: c.poster,
            background: c.background,
            logo: c.logo,
            description: c.description,
            year: c.year,
            runtime: c.runtime,
            imdb_rating: c.imdb_rating,
            genres: c.genres,
            ..Default::default()
        })
    });
    (fallback, state.library.detail_loading)
}

pub(crate) fn effective_versions(state: &AppState, id: &str) -> Arc<Vec<MediaVersion>> {
    if state.rpc.is_some()
        && let Ok(guard) = live_store().lock()
        && guard.versions_id.as_deref() == Some(id)
        && let Some(ref versions) = guard.versions
    {
        return Arc::clone(versions);
    }
    Arc::new(state.library.versions.clone())
}

pub(crate) fn effective_jellyfin(state: &AppState) -> Option<JellyfinAccount> {
    if state.rpc.is_some()
        && let Ok(guard) = live_store().lock()
        && let Some(ref jf) = guard.jellyfin
    {
        return jf.clone();
    }
    state.jellyfin.clone()
}

pub(crate) fn effective_search_state(
    state: &AppState,
) -> (Arc<Vec<CatalogCard>>, bool, Option<String>) {
    if state.rpc.is_some()
        && let Ok(guard) = live_store().lock()
        && guard.accepts_search(state.search.request_id, &state.search.query.text)
    {
        return (
            guard
                .search_results
                .clone()
                .unwrap_or_else(|| Arc::clone(&state.search.results)),
            guard.search_searching,
            guard.search_error.clone(),
        );
    }
    (
        Arc::clone(&state.search.results),
        state.search.searching,
        state.search.error.clone(),
    )
}

pub(crate) fn effective_signin_status(state: &AppState) -> (bool, Option<String>) {
    if state.rpc.is_some()
        && let Ok(guard) = live_store().lock()
    {
        return (
            guard.signin_connecting || state.signin.connecting,
            guard
                .signin_error
                .clone()
                .or_else(|| state.signin.error.clone()),
        );
    }
    (state.signin.connecting, state.signin.error.clone())
}

pub(crate) fn effective_library_state(state: &AppState) -> (bool, Option<String>) {
    if state.rpc.is_some()
        && let Ok(guard) = live_store().lock()
    {
        if guard.from_snapshot {
            return (false, None);
        }
        return (guard.library_loading, guard.library_error.clone());
    }
    (state.library.loading, state.library.error.clone())
}

// A worker can finish after the user has pressed the same control again.
// Claim the key before the optimistic change, and only let its latest
// reply roll back that change or surface an error.
struct ActionAttempt {
    key: String,
    serial: u64,
}

impl ActionAttempt {
    fn start(key: String) -> Self {
        let mut live = live_store().lock().unwrap_or_else(|e| e.into_inner());
        live.action_serial = live.action_serial.wrapping_add(1);
        let serial = live.action_serial;
        live.pending_actions.insert(key.clone(), serial);
        live.failed_actions.remove(&key);
        Self { key, serial }
    }

    fn finish(self, error: Option<Answer>, rollback: impl FnOnce(&mut LiveStore)) {
        let Ok(mut live) = live_store().lock() else {
            return;
        };
        if live.pending_actions.get(&self.key) != Some(&self.serial) {
            return;
        }
        live.pending_actions.remove(&self.key);
        if let Some(answer) = error {
            rollback(&mut live);
            live.failed_actions.insert(self.key, answer);
        }
    }
}

fn drain_actions_locked(live: &mut LiveStore, state: &mut AppState) -> bool {
    if live.failed_actions.is_empty() {
        return false;
    }
    let mut restore_detail = false;
    let mut restore_watch = false;
    for (key, answer) in live.failed_actions.drain() {
        if let Some(id) = key.strip_prefix("play:")
            && Some(id) == state.player.item_id.as_deref()
        {
            state.player.awaiting_load = false;
        }
        restore_watch |= key.starts_with("save:");
        restore_detail |= key.starts_with("watched:") || key.starts_with("save:");
        state.answers.stage(key, answer);
    }
    if restore_detail && let Some(detail) = live.detail.as_ref() {
        state.library.detail = Some(detail.as_ref().clone());
    }
    if restore_watch && let Some(watch) = live.watch.as_ref() {
        state.library.watch = watch.as_ref().clone();
    }
    true
}

fn ensure_card_index(live: &mut LiveStore) {
    if live.card_index_gen == live.generation
        && (!live.card_index.is_empty() || live.catalogs.is_empty())
    {
        return;
    }
    live.card_index.clear();
    for row in live.catalogs.values().flat_map(HashMap::values) {
        for card in row.items.iter() {
            live.card_index
                .entry(card.id.clone())
                .or_insert_with(|| card.clone());
        }
    }
    live.card_index_gen = live.generation;
}

pub(crate) fn find_catalog_cards(state: &AppState, ids: &[&str]) -> HashMap<String, CatalogCard> {
    let mut found = HashMap::with_capacity(ids.len());
    if ids.is_empty() {
        return found;
    }
    if state.rpc.is_some()
        && let Ok(mut guard) = live_store().lock()
    {
        ensure_card_index(&mut guard);
        for &id in ids {
            if let Some(card) = guard.card_index.get(id) {
                found.insert(id.to_string(), card.clone());
            }
        }
    }
    if found.len() < ids.len() {
        for items in state.library.catalogs.values() {
            for card in items {
                if ids.contains(&card.id.as_str()) && !found.contains_key(&card.id) {
                    found.insert(card.id.clone(), card.clone());
                }
            }
        }
    }
    found
}

pub(crate) fn find_catalog_card(state: &AppState, id: &str) -> Option<CatalogCard> {
    if state.rpc.is_some()
        && let Ok(mut guard) = live_store().lock()
    {
        ensure_card_index(&mut guard);
        if let Some(found) = guard.card_index.get(id) {
            return Some(found.clone());
        }
    }
    for items in state.library.catalogs.values() {
        if let Some(found) = items.iter().find(|c| c.id == id) {
            return Some(found.clone());
        }
    }
    None
}

fn local_search(state: &AppState, query: &str) -> Vec<CatalogCard> {
    let needle = query.to_lowercase();
    let mut seen = HashSet::new();
    let mut matches: Vec<_> = state
        .library
        .catalogs
        .values()
        .flatten()
        .filter(|c| seen.insert(c.id.as_str()))
        .filter(|c| {
            c.name.to_lowercase().contains(&needle)
                || c.genres.iter().any(|g| g.to_lowercase().contains(&needle))
                || c.year.as_deref().is_some_and(|y| y.contains(&needle))
        })
        .collect();
    matches.sort_unstable_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
    matches.into_iter().take(8).cloned().collect()
}

enum WatchRead {
    Done,
    Late,
    Failed,
}

fn read_watch(
    generation: u64,
    waker: &Option<rune::Waker>,
    read: impl FnOnce() -> Result<WatchData, cinema_rpc::RpcError>,
) -> WatchRead {
    if !live_store()
        .lock()
        .is_ok_and(|g| g.library_load_generation == generation)
    {
        return WatchRead::Done;
    }
    let result = read();
    let status = {
        let Ok(mut g) = live_store().lock() else {
            return WatchRead::Done;
        };
        if g.library_load_generation != generation {
            return WatchRead::Done;
        }
        match result {
            Ok(watch) => {
                let late = watch.late;
                g.watch = Some(Arc::new(watch));
                g.generation = g.generation.wrapping_add(1);
                if late {
                    WatchRead::Late
                } else {
                    WatchRead::Done
                }
            }
            Err(err) => {
                g.record_library_error(generation, err.to_string());
                WatchRead::Failed
            }
        }
    };
    if let Some(w) = waker {
        w();
    }
    if matches!(status, WatchRead::Done) {
        snapshot::save(generation);
    }
    status
}

fn retry_late_watch(
    generation: u64,
    waker: &Option<rune::Waker>,
    mut read: impl FnMut() -> Result<WatchData, cinema_rpc::RpcError>,
    mut wait: impl FnMut(Duration),
) -> bool {
    let mut still_late = false;
    for ms in refresh::BACKOFF {
        wait(Duration::from_millis(ms));
        match read_watch(generation, waker, &mut read) {
            WatchRead::Done => return false,
            WatchRead::Late => still_late = true,
            WatchRead::Failed => still_late = false,
        }
    }
    still_late
}

pub(crate) fn ensure_live_library_loaded(state: &AppState) {
    let Some(ref rpc) = state.rpc else {
        return;
    };
    let generation = {
        let Ok(mut guard) = live_store().lock() else {
            return;
        };
        if guard.initialized {
            return;
        }
        guard.initialized = true;
        guard.begin_library_load()
    };
    let client = rpc.clone();
    let waker = state.waker.clone();
    let sorts = catalog::room_sorts();
    let wake_after_spawn = waker.clone();
    let started = std::time::Instant::now();
    let spawned = crate::rpc_pool::spawn(move || {
        if live_store().lock().is_ok_and(|g| g.from_snapshot) {
            refresh::run(generation, &client, sorts, &waker);
            return;
        }
        match client.jf_account(Duration::from_secs(8)) {
            Ok(acct) => {
                if let Ok(mut g) = live_store().lock()
                    && g.library_load_generation == generation
                {
                    g.jellyfin = Some(acct);
                }
            }
            Err(err) => {
                if let Ok(mut g) = live_store().lock() {
                    g.record_library_error(generation, err.to_string());
                }
            }
        }
        if let Some(ref w) = waker {
            w();
        }
        let watch_client = client.clone();
        let read = move || watch_client.jf_watch(Duration::from_secs(10));
        if let WatchRead::Late = read_watch(generation, &waker, &read) {
            let retry_waker = waker.clone();
            let log = client.clone();
            let started = std::time::Instant::now();
            if !crate::rpc_pool::spawn(move || {
                if retry_late_watch(generation, &retry_waker, read, std::thread::sleep) {
                    log.library_mark("watch-still-late", None, started.elapsed());
                }
            }) {
                client.library_mark("watch-start", None, started.elapsed());
            }
        }
        let rows = match client.jf_rows(Duration::from_secs(30)) {
            Ok(rows) => rows,
            Err(err) => {
                if let Ok(mut g) = live_store().lock() {
                    g.fail_library_load(generation, err.to_string());
                }
                if let Some(ref w) = waker {
                    w();
                }
                return;
            }
        };
        let requests = {
            let Ok(mut g) = live_store().lock() else {
                return;
            };
            if g.library_load_generation != generation {
                return;
            }
            g.start_rows(rows, sorts)
        };
        if let Some(ref w) = waker {
            w();
        }
        if requests.is_empty() {
            snapshot::save(generation);
        }
        for request in requests {
            request.fetch(&client, &waker);
        }
    });
    if !spawned {
        rpc.library_mark("rows-start", None, started.elapsed());
        if let Ok(mut g) = live_store().lock() {
            g.fail_library_load(generation, "Could not start the library load.".into());
        }
        if let Some(ref w) = wake_after_spawn {
            w();
        }
    }
}

pub(crate) fn clear_snapshot(sign_out: bool) {
    if let Ok(mut g) = live_store().lock() {
        if sign_out {
            g.reset_library(None);
        } else {
            g.library_load_generation = g.library_load_generation.wrapping_add(1);
            g.library_loading = false;
        }
    }
    snapshot::forget();
}

pub(crate) fn retry_live_library(state: &mut AppState) {
    if let Ok(mut g) = live_store().lock() {
        g.initialized = false;
        g.library_load_generation = g.library_load_generation.wrapping_add(1);
        g.library_loading = false;
        g.library_error = None;
        g.library_pending_rows = 0;
    }
    state.library.error = None;
    state.library.loading = state.rpc.is_some();
    ensure_live_library_loaded(state);
}

fn claim_detail_load(guard: &mut LiveStore, id: &str) -> bool {
    let same_loaded = guard.detail_id.as_deref() == Some(id) && guard.detail.is_some();
    if !same_loaded {
        guard.detail = None;
        guard.versions = None;
    }
    guard.detail_id = Some(id.to_string());
    guard.detail_loading = !same_loaded;
    guard.versions_id = Some(id.to_string());
    same_loaded
}

fn spawn_detail_fetch(state: &AppState, id: String) {
    let Some(ref rpc) = state.rpc else {
        return;
    };
    let client = rpc.clone();
    let waker = state.waker.clone();
    crate::rpc_pool::spawn(move || {
        let meta_client = client.clone();
        let meta_id = id.clone();
        let meta_waker = waker.clone();
        let sources_id = id.clone();
        std::thread::scope(|scope| {
            let sources_job =
                scope.spawn(|| client.jf_sources(&sources_id, Duration::from_secs(10)));
            match meta_client.jf_meta(&meta_id, Duration::from_secs(12)) {
                Ok(meta) => {
                    if let Ok(mut g) = live_store().lock()
                        && g.detail_id.as_deref() == Some(meta_id.as_str())
                    {
                        g.detail = Some(Arc::new(meta));
                        g.detail_loading = false;
                    }
                }
                Err(err) => {
                    if let Ok(mut g) = live_store().lock()
                        && g.detail_id.as_deref() == Some(meta_id.as_str())
                    {
                        g.detail_loading = false;
                        g.failed_actions.insert(
                            format!("title:{meta_id}"),
                            Answer::failed("Couldn't load title", err.to_string()),
                        );
                    }
                }
            }
            if let Some(ref w) = meta_waker {
                w();
            }
            if let Ok(Ok(sources)) = sources_job.join()
                && let Ok(mut g) = live_store().lock()
                && g.versions_id.as_deref() == Some(sources_id.as_str())
            {
                g.versions = Some(Arc::new(sources));
            }
        });
        if let Some(ref w) = waker {
            w();
        }
    });
}

pub(crate) fn ensure_current_detail_loading(state: &AppState) {
    let Route::Detail(id) = &state.route else {
        return;
    };
    if state.rpc.is_none() {
        return;
    }
    {
        let Ok(mut guard) = live_store().lock() else {
            return;
        };
        if guard.detail_id.as_deref() == Some(id.as_str()) {
            return;
        }
        let _ = claim_detail_load(&mut guard, id);
    }
    spawn_detail_fetch(state, id.clone());
}

pub(crate) fn open_detail(state: &mut AppState, id: String, season: Option<i32>) {
    if id.is_empty() {
        return;
    }
    state.answers.clear(&format!("title:{id}"));
    state.search.open = false;
    state.library.versions_sheet_open = false;
    if let Some(s) = season {
        state.library.remember_season(&id, s);
    } else if state.library.selected_season_detail_id.as_deref() != Some(id.as_str()) {
        state.library.selected_season = None;
        state.library.selected_season_detail_id = None;
    }
    if let Some(card) = find_catalog_card(state, &id) {
        let same_detail = state.library.detail.as_ref().is_some_and(|d| d.id == id);
        if !same_detail {
            state.library.detail = Some(TitleDetail {
                id: card.id.clone(),
                kind: card.kind.clone(),
                name: card.name.clone(),
                poster: card.poster.clone(),
                background: card.background.clone(),
                logo: card.logo.clone(),
                description: card.description.clone(),
                year: card.year.clone(),
                runtime: card.runtime.clone(),
                imdb_rating: card.imdb_rating.clone(),
                genres: card.genres.clone(),
                saved: effective_watch(state)
                    .watchlist
                    .iter()
                    .any(|w| w.id.as_deref() == Some(id.as_str()) || w.pid == id),
                ..Default::default()
            });
        }
    }
    state.navigate(Route::Detail(id.clone()));
    if state.rpc.is_some() {
        let same_loaded = live_store()
            .lock()
            .map(|mut g| claim_detail_load(&mut g, &id))
            .unwrap_or(false);
        state.library.detail_loading = !same_loaded;
        spawn_detail_fetch(state, id.clone());
    }
}

pub(crate) fn play_item(
    state: &mut AppState,
    id: String,
    resume: bool,
    source: Option<i32>,
    title_hint: String,
    show_id: Option<String>,
) {
    state.library.versions_sheet_open = false;
    player::reset_peek_for_item(state);
    state.player.position = 0.0;
    state.player.duration = 0.0;
    state.player.speed = 1.0;
    state.player.stats.dropped_frames = 0;
    state.player.awaiting_load = state.rpc.is_some();
    state.player.chapters.clear();
    state.player.segments.clear();
    state.player.segments_for = None;
    state.player.skip_prompt = None;
    state.player.up_next = None;
    state.player.up_next_for = None;
    state.player.up_next_dismissed_for = None;
    state.player.up_next_countdown = None;
    state.player.up_next_play_on_answer = false;
    state.player.title = title_hint;
    state.player.item_id = Some(id.clone());
    state.player.show_id = show_id;
    state.player.error = None;
    state.answers.clear(&format!("play:{id}"));
    if let Some(ref rpc) = state.rpc {
        let attempt = ActionAttempt::start(format!("play:{id}"));
        let client = rpc.clone();
        let waker = state.waker.clone();
        crate::rpc_pool::spawn(move || {
            let result = client.jf_play(&id, resume, source, Duration::from_secs(15));
            let notify = result.is_err();
            attempt.finish(
                result
                    .err()
                    .map(|err| Answer::failed("Couldn't play", err.to_string())),
                |_| {},
            );
            if notify && let Some(ref w) = waker {
                w();
            }
        });
    } else {
        state.navigate(Route::Player);
    }
}

fn change_watched(detail: &mut TitleDetail, id: &str, next: Option<i64>) -> Option<i64> {
    let mut previous = None;
    if detail.id == id {
        previous = std::mem::replace(&mut detail.watched_at, next);
    }
    for ep in &mut detail.videos {
        if ep.id == id {
            previous = std::mem::replace(&mut ep.watched_at, next);
        }
    }
    previous
}

pub(crate) fn toggle_watched(state: &mut AppState, id: String, next_on: bool) {
    let next = next_on.then(current_unix_ms);
    state.answers.clear(&format!("watched:{id}"));
    let attempt = state
        .rpc
        .as_ref()
        .map(|_| ActionAttempt::start(format!("watched:{id}")));
    let mut previous = state
        .library
        .detail
        .as_mut()
        .and_then(|d| change_watched(d, &id, next));
    if let Ok(mut live) = live_store().lock()
        && let Some(detail) = &mut live.detail
    {
        previous = change_watched(Arc::make_mut(detail), &id, next);
    }
    if let (Some(rpc), Some(attempt)) = (&state.rpc, attempt) {
        let client = rpc.clone();
        let waker = state.waker.clone();
        crate::rpc_pool::spawn(move || {
            let error = client
                .jf_watched(&id, next_on, Duration::from_secs(10))
                .err();
            attempt.finish(
                error.map(|e| Answer::failed("Couldn't save", e.to_string())),
                |live| {
                    if let Some(detail) = &mut live.detail {
                        change_watched(Arc::make_mut(detail), &id, previous);
                    }
                },
            );
            if let Some(ref w) = waker {
                w();
            }
        });
    }
}

pub(crate) fn toggle_favorite(
    state: &mut AppState,
    id: String,
    title: String,
    kind: String,
    poster: Option<String>,
    next_on: bool,
) {
    state.answers.clear(&format!("save:{id}"));
    let attempt = state
        .rpc
        .as_ref()
        .map(|_| ActionAttempt::start(format!("save:{id}")));
    let before = (!next_on)
        .then(|| {
            effective_watch(state)
                .watchlist
                .iter()
                .enumerate()
                .find(|(_, item)| item.id.as_deref() == Some(&id) || item.pid == id)
                .map(|(index, item)| (index, item.clone()))
        })
        .flatten();
    if let Some(ref mut detail) = state.library.detail
        && detail.id == id
    {
        detail.saved = next_on;
    }
    if next_on {
        if !state
            .library
            .watch
            .watchlist
            .iter()
            .any(|w| w.id.as_deref() == Some(id.as_str()) || w.pid == id)
        {
            state.library.watch.watchlist.insert(
                0,
                WatchEntry {
                    pid: id.clone(),
                    id: Some(id.clone()),
                    title: title.clone(),
                    source: "jellyfin".into(),
                    kind: Some(kind.clone()),
                    poster: poster.clone(),
                    at: current_unix_ms(),
                    ..Default::default()
                },
            );
        }
    } else {
        state
            .library
            .watch
            .watchlist
            .retain(|w| w.id.as_deref() != Some(id.as_str()) && w.pid != id);
    }
    if let Ok(mut g) = live_store().lock() {
        if let Some(ref mut detail) = g.detail
            && detail.id == id
        {
            Arc::make_mut(detail).saved = next_on;
        }
        if let Some(ref watch_arc) = g.watch {
            let mut watch = (**watch_arc).clone();
            if next_on {
                if !watch
                    .watchlist
                    .iter()
                    .any(|w| w.id.as_deref() == Some(id.as_str()) || w.pid == id)
                {
                    watch.watchlist.insert(
                        0,
                        WatchEntry {
                            pid: id.clone(),
                            id: Some(id.clone()),
                            title,
                            source: "jellyfin".into(),
                            kind: Some(kind),
                            poster,
                            at: current_unix_ms(),
                            ..Default::default()
                        },
                    );
                }
            } else {
                watch
                    .watchlist
                    .retain(|w| w.id.as_deref() != Some(id.as_str()) && w.pid != id);
            }
            g.watch = Some(Arc::new(watch));
            g.generation = g.generation.wrapping_add(1);
        }
    }
    if let (Some(rpc), Some(attempt)) = (&state.rpc, attempt) {
        let client = rpc.clone();
        let waker = state.waker.clone();
        crate::rpc_pool::spawn(move || {
            let error = client
                .jf_favorite(&id, next_on, Duration::from_secs(10))
                .err();
            attempt.finish(
                error.map(|e| Answer::failed("Couldn't save", e.to_string())),
                |live| {
                    if let Some(detail) = &mut live.detail
                        && detail.id == id
                    {
                        Arc::make_mut(detail).saved = !next_on;
                    }
                    if let Some(watch) = &mut live.watch {
                        let list = &mut Arc::make_mut(watch).watchlist;
                        list.retain(|item| item.id.as_deref() != Some(&id) && item.pid != id);
                        if let Some((index, item)) = before {
                            list.insert(index.min(list.len()), item);
                        }
                    }
                    live.generation = live.generation.wrapping_add(1);
                },
            );
            if let Some(ref w) = waker {
                w();
            }
        });
    }
}

pub(crate) fn trigger_search(state: &mut AppState, query: String) {
    state.search.query = TextEdit::new(query);
    search_changed(state);
}

pub(crate) fn search_changed(state: &mut AppState) {
    let query = &state.search.query.text;
    state.search.selected_index = 0;
    state.search.error = None;
    state.search.query_generation = state.search.query_generation.wrapping_add(1);
    state.search.searching = !query.trim().is_empty();
    if !state.search.results.is_empty() {
        state.search.results = Arc::default();
    }
    if state.search.searching {
        state.search.search_due_at = state.last_now + 0.15;
    } else {
        state.search.executed_generation = state.search.query_generation;
        state.search.search_due_at = 0.0;
    }
    if state.rpc.is_some()
        && let Ok(mut g) = live_store().lock()
    {
        state.search.request_id = g.begin_search(query);
    }
}

pub(crate) fn execute_due_search(state: &mut AppState, now: f64) -> bool {
    if state.search.query_generation == 0
        || state.search.query_generation == state.search.executed_generation
        || state.search.search_due_at <= 0.0
        || state.search.search_due_at > now
    {
        return false;
    }
    state.search.executed_generation = state.search.query_generation;
    state.search.search_due_at = 0.0;
    let trimmed = state.search.query.text.trim().to_string();
    if trimmed.is_empty() {
        state.search.results = Arc::default();
        state.search.searching = false;
        return true;
    }
    if let Some(ref rpc) = state.rpc {
        state.search.searching = true;
        let request_id = state.search.request_id;
        let client = rpc.clone();
        let waker = state.waker.clone();
        crate::rpc_pool::spawn(move || {
            let res = client.jf_search(&trimmed, Duration::from_secs(10));
            if let Ok(mut g) = live_store().lock()
                && g.accepts_search(request_id, &trimmed)
            {
                g.search_searching = false;
                match res {
                    Ok(items) => {
                        g.search_results = Some(Arc::new(items.unwrap_or_default()));
                        g.search_error = None;
                    }
                    Err(err) => {
                        g.search_results = None;
                        g.search_error = Some(err.to_string());
                    }
                }
            }
            if let Some(ref w) = waker {
                w();
            }
        });
    } else {
        state.search.results = Arc::new(local_search(state, &trimmed));
        state.search.searching = false;
    }
    true
}

pub(crate) fn open_search_with_query(state: &mut AppState, query: String) {
    state.search.open = true;
    state.search.needs_focus = true;
    trigger_search(state, query);
}

pub(crate) fn open_allowlisted_link(state: &AppState, link: &str) {
    if let Some(ref rpc) = state.rpc {
        let client = rpc.clone();
        let target = link.to_string();
        crate::rpc_pool::spawn(move || {
            let _ = client.app_open_link(&target, Duration::from_secs(8));
        });
    }
}

pub(crate) fn submit_signin(state: &mut AppState) {
    let server = state.signin.chosen.as_ref().map_or_else(
        || state.signin.server.trim().to_string(),
        |c| c.server.clone(),
    );
    let username = state.signin.username.trim().to_string();
    let password = state.signin.password.clone();
    if server.is_empty() {
        state.signin.error = Some("Enter your Jellyfin server address.".into());
        return;
    }
    if username.is_empty() {
        state.signin.error = Some("Enter your Jellyfin username.".into());
        return;
    }
    state.signin.error = None;
    if let Some(ref rpc) = state.rpc {
        if let Ok(mut g) = live_store().lock() {
            g.signin_connecting = true;
            g.signin_error = None;
            g.signin_succeeded = false;
        }
        let client = rpc.clone();
        let waker = state.waker.clone();
        crate::rpc_pool::spawn(move || {
            match client.jf_connect(&server, &username, &password, Duration::from_secs(15)) {
                Ok(account) => signin_flow::signed_in(account),
                Err(err) => {
                    if let Ok(mut g) = live_store().lock() {
                        g.signin_connecting = false;
                        g.signin_error = Some(err.to_string());
                    }
                }
            }
            if let Some(ref w) = waker {
                w();
            }
        });
    } else {
        let host = signin_flow::host_of(&server);
        state.jellyfin = Some(JellyfinAccount {
            server: server.clone(),
            host: host.clone(),
            server_name: host,
            user_name: username,
            encrypted: server.starts_with("https://"),
            offline: false,
            expired: false,
            ..Default::default()
        });
        state.app_info.server = true;
        state.signin.connecting = false;
        state.signin.chosen = None;
        state.signin.password.clear();
        clear_text_edit_slot("signin-password");
        match state.route {
            Route::SignIn => state.navigate(Route::Home),
            Route::Onboarding => onboarding::finish(state),
            _ => {}
        }
    }
}

pub(crate) fn drain_live_store(state: &mut AppState) -> bool {
    let Ok(mut g) = live_store().lock() else {
        return false;
    };
    let mut changed = drain_actions_locked(&mut g, state);
    let update_res = g.update_check.take();
    let (signin_changed, signin_connected) = signin_flow::drain_locked(&mut g, state);
    changed |= signin_changed;
    let up_next_taken = g.up_next_answer.take();
    let segments_taken = g.segments_answer.take();
    if state.rpc.is_some() {
        let (loading, error, generation) =
            (g.library_loading, g.library_error.clone(), g.generation);
        let mut account_changed = false;
        if let Some(account) = &g.jellyfin {
            if state.jellyfin != *account {
                state.jellyfin.clone_from(account);
                account_changed = true;
            }
            state.app_info.server = account.is_some();
        }
        if account_changed
            || state.library.loading != loading
            || state.library.error != error
            || state.library.generation != generation
        {
            state.library.generation = generation;
            state.library.loading = loading;
            state.library.error = error;
            changed = true;
        }
    }
    drop(g);
    if let Some(res) = update_res {
        apply_update_check(state, res);
        changed = true;
    }
    if signin_connected {
        signin_flow::finish_connected(state);
    }
    if let Some((for_id, next, then_play)) = up_next_taken {
        apply_up_next(state, for_id, next, then_play);
        changed = true;
    }
    if let Some((for_id, segments)) = segments_taken {
        apply_segments(state, for_id, segments);
        changed = true;
    }
    changed
}

pub(crate) fn current_unix_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub(crate) fn progress_fraction(pos: &WatchPosition) -> f32 {
    let Some(runtime) = pos.runtime else {
        return 0.0;
    };
    if runtime <= 0 || pos.ms <= 0 {
        return 0.0;
    }
    (pos.ms as f32 / runtime as f32).clamp(0.0, 1.0)
}

pub(crate) fn format_remaining_ms(pos: &WatchPosition) -> Option<String> {
    let runtime = pos.runtime?;
    if runtime <= 0 || pos.ms <= 0 {
        return None;
    }
    let rem_min = ((runtime - pos.ms).max(60_000) / 60_000).max(1);
    let h = rem_min / 60;
    let m = rem_min % 60;
    if h > 0 && m > 0 {
        Some(format!("{h} h {m} min left"))
    } else if h > 0 {
        Some(format!("{h} h left"))
    } else {
        Some(format!("{m} min left"))
    }
}

pub(crate) fn format_elapsed_ms(ms: i64) -> String {
    let mins = (ms / 60_000).max(1);
    let h = mins / 60;
    let m = mins % 60;
    if h > 0 && m > 0 {
        format!("{h} h {m} min")
    } else if h > 0 {
        format!("{h} h")
    } else {
        format!("{m} min")
    }
}

pub(crate) fn episode_code(season: i32, episode: i32) -> String {
    format!("S{season}:E{episode}")
}

pub(crate) fn split_episode_title(raw: &str) -> (&str, Option<&str>) {
    if let Some((show, rest)) = raw.split_once(" · ") {
        (show.trim(), Some(rest.trim()))
    } else {
        (raw.trim(), None)
    }
}

pub(crate) fn format_bytes(bytes: i64) -> String {
    if bytes <= 0 {
        return String::new();
    }
    let gb = bytes as f64 / 1_000_000_000.0;
    if gb >= 1.0 {
        format!("{gb:.1} GB")
    } else {
        let mb = bytes as f64 / 1_000_000.0;
        format!("{mb:.0} MB")
    }
}

pub(crate) fn format_bitrate(bps: i64) -> String {
    if bps <= 0 {
        return String::new();
    }
    let mbps = bps as f64 / 1_000_000.0;
    format!("{mbps:.1} Mbps")
}

pub(crate) fn format_channels(ch: i32) -> &'static str {
    match ch {
        8 => "7.1",
        6 => "5.1",
        2 => "2.0",
        1 => "1.0",
        _ => "",
    }
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y, m as u32, d as u32)
}

pub(crate) fn format_day_at(ms: i64, now_ms: i64) -> String {
    if ms <= 1 {
        return "Watched".into();
    }
    let diff_days = ((now_ms - ms) / 86_400_000).max(0);
    match diff_days {
        0 => "Today".into(),
        1 => "Yesterday".into(),
        2..=6 => format!("{diff_days} days ago"),
        7..=29 => format!("{} wk ago", diff_days / 7),
        _ => {
            let days = ms.div_euclid(86_400_000);
            let (year, month, day) = civil_from_days(days);
            let month_names = [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ];
            let name = month_names[(month.saturating_sub(1) as usize).min(11)];
            format!("{name} {day}, {year}")
        }
    }
}

pub(crate) fn modal_scrim_active(state: &AppState) -> bool {
    state.search.open
        || state.settings_open
        || state.updates.sheet_open
        || state.updates.whats_new_open
}

fn top_bar_ground(state: &AppState) -> Ground {
    if modal_scrim_active(state) {
        return Ground::Void;
    }
    match state.route {
        Route::Home | Route::Detail(_) | Route::Player => Ground::Art,
        Route::Movies | Route::Shows | Route::Watch => Ground::Glass,
        Route::SignIn | Route::Onboarding => Ground::Void,
    }
}

fn caption_color(state: &AppState) -> Color {
    if modal_scrim_active(state) {
        fg_secondary().alpha(0.28)
    } else {
        top_bar_ground(state).muted_ink()
    }
}

pub(crate) fn content_frame(state: &AppState) {
    if let Some(client) = &state.rpc
        && !state.intro.holds_input()
        && state.window_visible
        && !state.first_content.replace(true)
    {
        let cached = live_store().lock().is_ok_and(|g| g.from_snapshot);
        let _ = client.send_mark(if cached {
            "library-snapshot"
        } else {
            "library-live"
        });
    }
}

pub fn view(state: &AppState, cx: &mut Cx<AppState>) -> El {
    exo_kit::glass::begin_frame();
    exo_kit::glass::follow_system(cx.system_increased_contrast());
    DISPLAY_SCALE.with(|c| c.set(cx.env().scale.max(1.0)));
    exo_kit::zoom_to_window(cx, &state.view_zoom);
    let sys_reduced = cx.system_reduced_motion();
    state.system_reduced_motion.set(sys_reduced);
    cx.reduced_motion(state.prefs.reduced_motion || sys_reduced);
    set_motion_reduced(cx.is_reduced_motion());
    let reduced = cx.is_reduced_motion();
    cx.foreground(FG);
    cx.focus_ring(FOCUS_RING_WIDTH, FOCUS_RING_OFFSET, focus_ring_color());
    cx.help_look(help_look());
    cx.caption_color(caption_color(state));
    ensure_live_library_loaded(state);
    ensure_current_detail_loading(state);

    let is_player = state.route == Route::Player;
    let root_fill = if is_player { TRANSPARENT } else { BG };
    let show_bar = !top_bar_hidden(state);

    let content = match &state.route {
        Route::Home if state.waiting_for_local_library => el().w_full().h_full(),
        Route::Home => exo_kit::swap_pane(home::view(state, cx), 0.0, reduced),
        Route::Movies => exo_kit::swap_pane(catalog::movies_view(state, cx), 0.0, reduced),
        Route::Shows => exo_kit::swap_pane(catalog::shows_view(state, cx), 0.0, reduced),
        Route::Watch => exo_kit::swap_pane(watch::view(state, cx), 0.0, reduced),
        Route::Detail(id) => exo_kit::swap_pane(detail::view(state, id, cx), 0.0, reduced),
        Route::Player => player::view(state, cx),
        Route::SignIn => exo_kit::swap_pane(signin::view(state, cx), 0.0, reduced),
        Route::Onboarding => exo_kit::swap_pane(onboarding::view(state, cx), 0.0, reduced),
    };

    let mut root = el()
        .key("cinema-root")
        .w_full()
        .h_full()
        .fill(root_fill)
        .on_layout_tx(|s: &mut AppState, rect, tx| {
            let mut changed = false;
            if rect[2] > 0.0 && (s.window_width - rect[2]).abs() > 0.5 {
                s.window_width = rect[2];
                changed = true;
            }
            if rect[3] > 0.0 && (s.window_height - rect[3]).abs() > 0.5 {
                s.window_height = rect[3];
                changed = true;
            }
            if !changed {
                tx.live_only();
            }
        })
        .on_pointer_move_local(|s: &mut AppState, p, tx| {
            note_top_bar_pointer_move(s, p.window_y, tx);
        })
        .on_key(|s: &mut AppState, _, _| {
            wake_top_bar_from_input(s);
            false
        })
        .child(
            col()
                .w_full()
                .h_full()
                .child(el().w_full().grow(1.0).min_h(0.0).child(content)),
        );

    if !is_player {
        root = root.child(exo_kit::glass::frame_capture());
    }

    if show_bar {
        root = root.child(top_bar(state, cx, reduced));
    }

    if state.settings_open {
        root = root.child(settings_sheet(state, cx));
    }
    if state.search.open {
        root = root.child(palette::view(state, cx));
    }
    if state.updates.whats_new_open || state.updates.sheet_open {
        root = root.child(updates::view(state, cx));
    }
    if state.catalog_sort_open {
        root = root.children(catalog::sort_menu_layers(state));
    }
    if !show_bar && !(is_player && state.player.fullscreen) {
        root = root.child(
            el().key("top-bar-drag-strip")
                .pin(Some(0.0), Some(0.0), Some(0.0), None)
                .h(TOP_BAR_H)
                .hit()
                .window_drag()
                .on_hover(|s: &mut AppState| wake_top_bar_from_input(s))
                .on_pointer_move_local(|s: &mut AppState, p, tx| {
                    note_top_bar_pointer_move(s, p.window_y, tx);
                }),
        );
    }
    root.children(exo_kit::glass::switch_marker::<AppState>())
        .children(crate::intro::overlay(state, cx.window_size()))
}

fn settings_sheet(state: &AppState, cx: &mut Cx<AppState>) -> El {
    let _ground = GroundScope::enter(Ground::Raised);
    settings::view(state, cx)
}

fn top_bar(state: &AppState, cx: &mut Cx<AppState>, reduced: bool) -> El {
    let insets = cx.chrome_insets();
    let minimal = matches!(state.route, Route::SignIn | Route::Onboarding);
    let fit = crate::shared_layout::top_bar_fit(state.window_width);
    let video = state.route == Route::Player;
    let ground = if video {
        Ground::Void
    } else {
        top_bar_ground(state)
    };
    let capsule = |node: El| {
        if !video {
            return node;
        }
        node.fill(player::player_surface_fill(
            state,
            player::GlassSurfaceKind::Pill,
        ))
        .box_shadow(player::player_surface_edge())
    };

    let search_row = fit
        .search
        .button(state.search.open, ground, TOP_BAR_CAPSULE_H)
        .press_on_down()
        .on_press(|s: &mut AppState| {
            if s.search.open {
                s.search.open = false;
            } else {
                s.search.open = true;
                s.search.needs_focus = true;
                s.search.selected_index = 0;
                trigger_search(s, String::new());
            }
        });
    let search = material(search_row, Material::Bar, ground);

    let nav_px = if fit.compact_tabs { SPACE_12 } else { SPACE_16 };
    let base_tab_font = TextStyle {
        weight: type_control().weight,
        ..exo_kit::type_label()
    };
    let tab_font = if ground != Ground::Void {
        exo_kit::glass_label_style(base_tab_font)
    } else {
        base_tab_font
    };
    let rooms = bar_capsule("nav-capsule", ground)
        .role("tablist")
        .focus_group()
        .children(
            [
                ("nav-home", "Home", Route::Home),
                ("nav-movies", "Movies", Route::Movies),
                ("nav-shows", "Shows", Route::Shows),
                ("nav-watch", "Watch", Route::Watch),
            ]
            .map(|(key, label, route)| {
                let active = state.route == route;
                let base = row().h(TOP_TAB_H).px(nav_px).center_y().child(
                    text(label)
                        .font(tab_font)
                        .color(if active { FG } else { fg_secondary() }),
                );
                exo_kit::bar_tab(key, label, active, base)
                    .on_press(move |s: &mut AppState| s.navigate(route.clone()))
            }),
        );

    let is_settings = state.settings_open;
    let has_update = state
        .updates
        .state
        .as_ref()
        .and_then(|u| u.latest.as_deref())
        .is_some();
    let mut tools = material(
        row()
            .key("titlebar-tools")
            .h(TOP_BAR_CAPSULE_H)
            .pl(CAPTION_CAPSULE_PAD)
            .pr(CAPTION_CAPSULE_PAD)
            .gap(CAPTION_BUTTON_GAP)
            .center_y(),
        Material::Bar,
        ground,
    );
    if !minimal {
        if has_update && fit.show_updates {
            tools = tools.child(
                IconBtn::quiet(
                    "nav-updates",
                    "Update available",
                    icon_sparkles(16.0, fg_secondary()),
                )
                .size_px(CAPTION_BUTTON_HEIGHT)
                .on_press(|s: &mut AppState| {
                    s.updates.sheet_open = true;
                }),
            );
        }
        let profile_name = state
            .jellyfin
            .as_ref()
            .map(|j| j.user_name.as_str())
            .unwrap_or("Exo");
        let initials: String = profile_name
            .split_whitespace()
            .take(2)
            .filter_map(|w| w.chars().next())
            .collect::<String>()
            .to_uppercase();
        let initials = if initials.is_empty() {
            "E".to_string()
        } else {
            initials
        };
        let (enter, exit) = hover_mark_anim();
        let mut settings_btn = focus_rings_at(
            el().key("nav-settings")
                .role("button")
                .label("Open settings")
                .help(if is_settings { "" } else { "Open settings" })
                .focusable(true)
                .hit()
                .cursor(Cursor::Pointer)
                .press_on_down()
                .size(CAPTION_BUTTON_WIDTH, CAPTION_BUTTON_HEIGHT)
                .dot(
                    "nav-settings",
                    CAPTION_BUTTON_HEIGHT,
                    if state.host_problem.is_some() {
                        Some(DotTone::Bad)
                    } else {
                        has_update.then_some(DotTone::Accent)
                    },
                )
                .center()
                .radius(RADIUS_PILL)
                .fill(if is_settings { FG } else { TRANSPARENT })
                .hover(if is_settings {
                    primary_hover_fill()
                } else {
                    TRANSPARENT
                })
                .press(if is_settings {
                    primary_press_fill()
                } else {
                    TRANSPARENT
                })
                .hover_motion(enter, exit)
                .press_motion(enter, exit)
                .motion(MOTION_FAST)
                .on_press(|s: &mut AppState| s.toggle_settings())
                .child(if is_settings {
                    icon_settings_filled(16.0, PRIMARY_FG)
                } else {
                    icon_settings(16.0, fg_secondary())
                }),
            RADIUS_PILL,
            BAR_FOCUS_RING_OFFSET,
        );
        if !is_settings {
            settings_btn = settings_btn
                .hover_group_pointer()
                .press_color(pressed_ink())
                .child(hover_mark_in(HOVER_MARK_W_ICON, 2.0, FG));
        }
        tools = tools.child(settings_btn);
        if fit.show_profile {
            tools = tools.child(
                el().key("nav-profile")
                    .role("button")
                    .label(format!("Settings for {profile_name}"))
                    .focusable(true)
                    .focus_ring(FOCUS_RING_WIDTH, FOCUS_RING_OFFSET, focus_ring_color())
                    .child(focus_contrast(RADIUS_PILL, FOCUS_RING_OFFSET))
                    .hit()
                    .cursor(Cursor::Pointer)
                    .press_on_down()
                    .press_scale(PRESS_SCALE)
                    .size(CAPTION_BUTTON_HEIGHT, CAPTION_BUTTON_HEIGHT)
                    .center()
                    .radius(RADIUS_PILL)
                    .fill(exo_kit::placeholder_fill())
                    .hover(segment_selected())
                    .press(pressed_fill())
                    .hover_motion(MOTION_IN, MOTION_OUT)
                    .motion(MOTION_OUT)
                    .on_press(|s: &mut AppState| s.open_settings(SettingsTab::Server))
                    .child(text(initials).font(TextStyle::new(10.0, 650.0)).color(FG)),
            );
        }
    }

    if insets.trailing > 0.0 {
        tools = tools.child(el().size(
            (insets.trailing - CAPTION_TRAILING_INSET).max(0.0),
            CAPTION_BUTTON_HEIGHT,
        ));
    } else {
        let (enter, exit) = hover_mark_anim();
        let caption_button = |key: &'static str, label: &'static str, glyph: El| {
            focus_rings_at(
                el().key(key)
                    .role("button")
                    .label(label)
                    .focusable(true)
                    .hit()
                    .cursor(Cursor::Pointer)
                    .press_on_down()
                    .size(CAPTION_BUTTON_WIDTH, CAPTION_BUTTON_HEIGHT)
                    .center()
                    .radius(RADIUS_PILL)
                    .fill(TRANSPARENT)
                    .hover(TRANSPARENT)
                    .press(TRANSPARENT)
                    .hover_motion(enter, exit)
                    .press_motion(enter, exit)
                    .motion(MOTION_FAST)
                    .hover_group_pointer()
                    .press_color(pressed_ink())
                    .child(glyph)
                    .child(hover_mark_in(HOVER_MARK_W_ICON, 2.0, FG)),
                RADIUS_PILL,
                BAR_FOCUS_RING_OFFSET,
            )
        };
        tools = tools
            .child(
                caption_button(
                    "win-min",
                    "Minimize window",
                    icon_minimize(16.0, window_glyph_ink()),
                )
                .on_press(|_: &mut AppState, tx: &mut Tx| tx.minimize()),
            )
            .child(
                caption_button(
                    "win-max",
                    if state.window_maximized {
                        "Restore window"
                    } else {
                        "Maximize window"
                    },
                    if state.window_maximized {
                        icon_win_restore(16.0, window_glyph_ink())
                    } else {
                        icon_win_maximize(16.0, window_glyph_ink())
                    },
                )
                .on_press(|s: &mut AppState, tx: &mut Tx| {
                    s.window_maximized = !s.window_maximized;
                    tx.toggle_maximized();
                }),
            )
            .child(focus_rings_at(
                el().key("win-close")
                    .role("button")
                    .label("Close Exo Cinema")
                    .focusable(true)
                    .hit()
                    .cursor(Cursor::Pointer)
                    .press_on_down()
                    .hover_group_pointer()
                    .press_color(bad().alpha(PRESSED_ALPHA))
                    .size(CAPTION_BUTTON_WIDTH, CAPTION_BUTTON_HEIGHT)
                    .center()
                    .radius(RADIUS_PILL)
                    .fill(TRANSPARENT)
                    .hover(TRANSPARENT)
                    .press(TRANSPARENT)
                    .hover_motion(enter, exit)
                    .press_motion(enter, exit)
                    .motion(MOTION_FAST)
                    .on_press(|_: &mut AppState, tx: &mut Tx| tx.close_window())
                    .child(
                        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                            .center()
                            .group_opacity(1.0, 0.0)
                            .child(icon_close(16.0, window_glyph_ink())),
                    )
                    .child(
                        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                            .center()
                            .group_opacity(0.0, 1.0)
                            .child(icon_close(16.0, bad())),
                    )
                    .child(hover_mark_in(HOVER_MARK_W_ICON, 2.0, bad())),
                RADIUS_PILL,
                BAR_FOCUS_RING_OFFSET,
            ));
    }

    el().key("top-bar")
        .pin(Some(0.0), Some(0.0), Some(0.0), None)
        .h(TOP_BAR_H)
        .window_drag()
        .transition(top_bar_transition(reduced))
        .on_hover_change(|s: &mut AppState, inside, tx| {
            note_top_bar_top_edge_hover(s, inside, tx);
        })
        .children((!minimal).then(|| {
            row()
                .pin(Some(TOP_BAR_X), Some(TOP_BAR_CAPSULE_Y), None, None)
                .h(TOP_BAR_CAPSULE_H)
                .center_y()
                .child(capsule(search))
        }))
        .children((!minimal).then(|| {
            row()
                .pin(Some(0.0), Some(TOP_BAR_CAPSULE_Y), Some(0.0), None)
                .h(TOP_BAR_CAPSULE_H)
                .justify_center()
                .center_y()
                .child(capsule(rooms))
        }))
        .child(
            row()
                .pin(None, Some(TOP_BAR_CAPSULE_Y), Some(TOP_BAR_X), None)
                .h(TOP_BAR_CAPSULE_H)
                .center_y()
                .child(capsule(tools)),
        )
}

fn top_bar_transition(reduced: bool) -> Transition {
    if reduced {
        exo_kit::reduced_fade_transition()
    } else {
        Transition::offset(0.0, -56.0)
            .combined(Transition::opacity())
            .springs(SpringPair::new(MOTION_IN, MOTION_OUT))
    }
}

pub fn top_bar_over_video(state: &AppState) -> bool {
    state.route == Route::Player && state.player.active && !state.player.paused
}

fn top_bar_pinned(state: &AppState) -> bool {
    !state.window_focused
        || state.search.open
        || state.settings_open
        || state.updates.sheet_open
        || state.updates.whats_new_open
        || state.library.versions_sheet_open
        || state.player.tracks_menu_open
        || state.player.stats_open
        || crate::player::media_dragging()
}

pub fn top_bar_hidden(state: &AppState) -> bool {
    if state.route == Route::Player
        && state.player.active
        && state.player.fullscreen
        && !top_bar_pinned(state)
    {
        return true;
    }
    state.top_bar.hidden && top_bar_over_video(state) && !top_bar_pinned(state)
}

fn set_media_chrome(state: &mut AppState, visible: bool) -> bool {
    let mut changed = false;
    if state.top_bar.hidden == visible {
        state.top_bar.hidden = !visible;
        changed = true;
    }
    if state.player.osd_visible != visible {
        state.player.osd_visible = visible;
        changed = true;
    }
    if changed {
        crate::player::refresh_glass_rects(state);
    }
    changed
}

pub(crate) fn wake_media_chrome(state: &mut AppState, tx: &mut Tx) {
    let now = tx.clock();
    state.top_bar.last_input_s = now;
    set_media_chrome(state, true);
    if top_bar_over_video(state) && !top_bar_pinned(state) && !state.top_bar.pointer_in_top_edge {
        tx.wake_at(now + TOP_BAR_IDLE_HIDE_S);
    } else {
        tx.live_only();
    }
}

pub fn note_top_bar_pointer_move(state: &mut AppState, window_y: f32, tx: &mut Tx) {
    let now = state.last_now;
    state.top_bar.pointer_in_top_edge = window_y <= TOP_BAR_H;
    state.top_bar.last_input_s = now;
    if set_media_chrome(state, true) {
        tx.animated();
    }
    if top_bar_over_video(state) && !top_bar_pinned(state) && !state.top_bar.pointer_in_top_edge {
        tx.wake_at(now + TOP_BAR_IDLE_HIDE_S);
    }
}

fn note_top_bar_top_edge_hover(state: &mut AppState, inside: bool, tx: &mut Tx) {
    let now = state.last_now;
    state.top_bar.pointer_in_top_edge = inside;
    state.top_bar.last_input_s = now;
    if inside && set_media_chrome(state, true) {
        tx.animated();
        return;
    }
    if !inside && top_bar_over_video(state) && !top_bar_pinned(state) && !state.top_bar.hidden {
        tx.wake_at(now + TOP_BAR_IDLE_HIDE_S);
    }
    tx.live_only();
}

pub fn wake_top_bar_from_input(state: &mut AppState) {
    state.top_bar.last_input_s = state.last_now;
    set_media_chrome(state, true);
}

pub(crate) fn tick_top_bar(state: &mut AppState, now: f64, tx: &mut Tx) -> bool {
    if !top_bar_over_video(state) {
        state.top_bar.active_surface = false;
        state.top_bar.pointer_in_top_edge = false;
        return set_media_chrome(state, true);
    }
    let just_opened = !state.top_bar.active_surface;
    state.top_bar.active_surface = true;
    if just_opened {
        state.top_bar.last_input_s = now;
        let changed = set_media_chrome(state, true);
        if !top_bar_pinned(state) {
            tx.wake_at(now + TOP_BAR_IDLE_HIDE_S);
        }
        return changed;
    }
    if top_bar_pinned(state) || state.player.paused || state.top_bar.pointer_in_top_edge {
        state.top_bar.last_input_s = now;
        return set_media_chrome(state, true);
    }
    if state.top_bar.hidden {
        return false;
    }
    let due = state.top_bar.last_input_s + TOP_BAR_IDLE_HIDE_S;
    if now >= due {
        set_media_chrome(state, false)
    } else {
        tx.wake_at(due);
        false
    }
}

pub(crate) fn check_for_updates(state: &mut AppState) {
    if state.updates.checking {
        return;
    }
    let Some(client) = state.rpc.clone() else {
        state.answers.stage(
            "about-check-update",
            Answer::failed(
                "Couldn't check",
                "Sign in to your server to check for updates.",
            ),
        );
        return;
    };
    state.answers.clear("about-check-update");
    state.updates.checking = true;
    let waker = state.waker.clone();
    crate::rpc_pool::spawn(move || {
        let res = client
            .app_check_update(Duration::from_secs(12))
            .map_err(|err| err.to_string());
        if let Ok(mut guard) = live_store().lock() {
            guard.update_check = Some(res);
        }
        if let Some(ref w) = waker {
            w();
        }
    });
}

pub(crate) fn request_up_next(state: &AppState, item_id: String, then_play: bool) {
    let Some(client) = state.rpc.clone() else {
        return;
    };
    let waker = state.waker.clone();
    crate::rpc_pool::spawn(move || {
        let next = client
            .jf_next_episode(&item_id, Duration::from_secs(10))
            .ok()
            .flatten();
        if let Ok(mut guard) = live_store().lock() {
            guard.up_next_answer = Some((item_id, next, then_play));
        }
        if let Some(ref w) = waker {
            w();
        }
    });
}

fn apply_up_next(state: &mut AppState, for_id: String, next: Option<NextEpisode>, then_play: bool) {
    if state.player.item_id.as_deref() != Some(for_id.as_str()) {
        return;
    }
    state.player.up_next = next;
    let play_now = (then_play
        || (state.player.up_next_play_on_answer && state.prefs.autoplay_next))
        && state.route == Route::Player
        && state.player.active
        && !state.player.awaiting_load;
    state.player.up_next_play_on_answer = false;
    if play_now && state.player.up_next.is_some() {
        state.play_up_next();
    }
}

#[cfg(test)]
pub(crate) fn drain_up_next(state: &mut AppState) -> bool {
    let taken = live_store()
        .lock()
        .map(|mut guard| guard.up_next_answer.take())
        .unwrap_or(None);
    let Some((for_id, next, then_play)) = taken else {
        return false;
    };
    apply_up_next(state, for_id, next, then_play);
    true
}

pub(crate) fn request_segments(state: &AppState, item_id: String) {
    let Some(client) = state.rpc.clone() else {
        return;
    };
    let waker = state.waker.clone();
    crate::rpc_pool::spawn(move || {
        let segments = client
            .jf_segments(&item_id, Duration::from_secs(10))
            .unwrap_or_default();
        if let Ok(mut guard) = live_store().lock() {
            guard.segments_answer = Some((item_id, segments));
        }
        if let Some(ref w) = waker {
            w();
        }
    });
}

fn apply_segments(state: &mut AppState, for_id: String, segments: Vec<MediaSegment>) {
    if state.player.item_id.as_deref() == Some(for_id.as_str()) {
        state.player.segments = segments;
        state.player.segments_for = Some(for_id);
    }
}

fn apply_update_check(state: &mut AppState, res: Result<UpdateState, String>) {
    state.updates.checking = false;
    match res {
        Ok(update) => {
            if update.latest.is_none() {
                state
                    .answers
                    .stage("about-check-update", Answer::done("Up to date"));
            }
            state.updates.state = Some(update);
        }
        Err(err) => state
            .answers
            .stage("about-check-update", Answer::failed("Couldn't check", err)),
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trigger_search_clears_stale_results_for_the_new_query() {
        let mut state = AppState::default();
        state.search.results = Arc::new(vec![CatalogCard {
            id: "stale".into(),
            name: "Stale".into(),
            ..Default::default()
        }]);
        trigger_search(&mut state, "new query".into());
        assert!(state.search.results.is_empty());
        assert!(state.search.searching);
        let mut g = LiveStore::default();
        let first = g.begin_search("old");
        g.search_results = Some(Arc::new(vec![CatalogCard::default()]));
        g.search_error = Some("old error".into());
        let second = g.begin_search("new query");
        assert_eq!(g.search_query, "new query");
        assert!(g.search_results.is_none());
        assert!(g.search_searching);
        assert!(g.search_error.is_none());
        assert!(!g.accepts_search(first, "old"));
        assert!(g.accepts_search(second, "new query"));
        let third = g.begin_search("old");
        assert!(!g.accepts_search(first, "old"));
        assert!(g.accepts_search(third, "old"));
        g.reset_library(None);
        assert!(!g.accepts_search(third, "old"));
        assert!(!g.search_searching);
    }

    #[test]
    fn local_search_shares_the_visible_titles_and_discards_duplicates() {
        let mut state = AppState::default();
        let cards: Vec<_> = (0..100)
            .rev()
            .map(|i| CatalogCard {
                id: format!("{i:03}"),
                name: format!("Café {i:03}"),
                ..Default::default()
            })
            .collect();
        state.library.catalogs.insert("a".into(), cards.clone());
        state.library.catalogs.insert("b".into(), cards);
        trigger_search(&mut state, "CAFÉ".into());
        assert!(!execute_due_search(&mut state, 0.10));
        assert!(execute_due_search(&mut state, 0.20));
        let (cards, searching, error) = effective_search_state(&state);
        assert!(!searching && error.is_none());
        assert!(Arc::ptr_eq(&cards, &state.search.results));
        assert_eq!(cards.len(), 8);
        assert_eq!(cards[0].id, "000");
        assert_eq!(cards[7].id, "007");
        trigger_search(&mut state, String::new());
        assert!(state.search.results.is_empty());
        assert_eq!(cards.len(), 8);
    }

    #[test]
    fn unified_clear_empties_active_cache() {
        let mut state = AppState::default();
        {
            let mut cache = unified_image_cache().lock().unwrap();
            cache.clear();
            let img = cache.load_rgba("unified-clear-probe", 4, 4, vec![255; 64], ArtRoom::Browse);
            let _ = img.wait();
        }
        clear_unified_art_cache(&mut state);
        assert!(
            unified_image_cache()
                .lock()
                .unwrap()
                .image_id("unified-clear-probe")
                .is_none()
        );
    }

    #[test]
    fn opening_another_title_drops_the_previous_titles_season() {
        let mut state = AppState::default();
        open_detail(&mut state, "jf:a".into(), Some(3));
        open_detail(&mut state, "jf:a".into(), None);
        assert_eq!(state.library.remembered_season("jf:a"), Some(3));
        open_detail(&mut state, "jf:b".into(), None);
        assert_eq!(state.library.selected_season, None);
        assert_eq!(state.library.remembered_season("jf:b"), None);
        open_detail(&mut state, "jf:b".into(), Some(2));
        assert_eq!(state.library.remembered_season("jf:b"), Some(2));
    }

    #[test]
    fn claiming_a_new_detail_clears_the_previous_title_but_reopening_keeps_it() {
        let mut guard = LiveStore {
            detail_id: Some("jf:a".into()),
            detail: Some(Arc::new(TitleDetail {
                id: "jf:a".into(),
                ..Default::default()
            })),
            versions_id: Some("jf:a".into()),
            versions: Some(Arc::new(vec![])),
            ..Default::default()
        };
        claim_detail_load(&mut guard, "jf:b");
        assert!(guard.detail.is_none());
        assert!(guard.detail_loading);
        assert_eq!(guard.detail_id.as_deref(), Some("jf:b"));
        assert!(guard.versions.is_none());

        guard.detail = Some(Arc::new(TitleDetail {
            id: "jf:b".into(),
            ..Default::default()
        }));
        claim_detail_load(&mut guard, "jf:b");
        assert_eq!(guard.detail.as_ref().map(|d| d.id.as_str()), Some("jf:b"));
    }

    #[test]
    fn modal_scrim_dims_the_caption_and_the_ground_keeps_it_readable() {
        let mut state = AppState::default();
        assert_eq!(top_bar_ground(&state), Ground::Art);
        assert_eq!(caption_color(&state), Ground::Art.muted_ink());
        state.route = Route::Movies;
        assert_eq!(top_bar_ground(&state), Ground::Glass);
        assert_eq!(caption_color(&state), Ground::Glass.muted_ink());
        state.route = Route::SignIn;
        assert_eq!(top_bar_ground(&state), Ground::Void);
        assert_eq!(caption_color(&state), Ground::Void.muted_ink());

        let dimmed = fg_secondary().alpha(0.28);
        state.search.open = true;
        assert!(modal_scrim_active(&state));
        assert_eq!(caption_color(&state), dimmed);
        state.search.open = false;
        state.settings_open = true;
        assert!(modal_scrim_active(&state));
        assert_eq!(caption_color(&state), dimmed);
        state.settings_open = false;
        state.updates.sheet_open = true;
        assert!(modal_scrim_active(&state));
        assert_eq!(caption_color(&state), dimmed);
        state.updates.sheet_open = false;
        state.updates.whats_new_open = true;
        assert!(modal_scrim_active(&state));
        assert_eq!(caption_color(&state), dimmed);
    }

    #[test]
    fn reduced_motion_fades_the_top_bar_in_place_instead_of_sliding_it() {
        let faded = top_bar_transition(true);
        assert_eq!(faded.insertion.offset.x, 0.0);
        assert_eq!(faded.insertion.offset.y, 0.0);
        assert_eq!(faded.removal.offset.x, 0.0);
        assert_eq!(faded.removal.offset.y, 0.0);
        assert_eq!(faded.insertion.opacity, 0.0);

        let sliding = top_bar_transition(false);
        assert_eq!(sliding.insertion.offset.y, -56.0);
        assert_eq!(sliding.removal.offset.y, -56.0);
        assert_eq!(sliding.insertion.opacity, 0.0);
    }

    #[test]
    #[ignore = "tests/watch-retry.tear.cjs runs each case with its own live store"]
    fn watch_retry_trace() {
        let [initial, complete_at, replace_at]: [u64; 3] =
            serde_json::from_str(&std::env::var("EXO_WATCH_TRACE").unwrap()).unwrap();
        let generation = {
            let mut g = live_store().lock().unwrap();
            g.library_load_generation = initial;
            g.begin_library_load()
        };
        let mut reads = 0;
        let mut delays = Vec::new();
        let exhausted = retry_late_watch(
            generation,
            &None,
            || {
                reads += 1;
                if replace_at == reads * 2 {
                    live_store().lock().unwrap().begin_library_load();
                }
                Ok(WatchData {
                    late: reads < complete_at,
                    continue_watching: vec![WatchEntry {
                        at: reads as i64,
                        ..Default::default()
                    }],
                    ..Default::default()
                })
            },
            |delay| {
                delays.push(delay.as_millis());
                if replace_at == delays.len() as u64 * 2 - 1 {
                    live_store().lock().unwrap().begin_library_load();
                }
            },
        );
        let g = live_store().lock().unwrap();
        let last = g.watch.as_ref().map_or(0, |w| w.continue_watching[0].at);
        let trace = serde_json::json!({
            "reads": reads, "updates": g.generation, "last": last, "exhausted": exhausted, "delays": delays,
        });
        println!("watch trace: {trace}");
    }

    #[test]
    #[ignore = "driven by native-ui/tests/snapshot.tear.cjs"]
    fn snapshot_generation_trace() {
        let (initial, replacements, late_first): (u64, u64, bool) =
            serde_json::from_str(&std::env::var("EXO_SNAPSHOT_TRACE").unwrap()).unwrap();
        let sorts = [catalog::CatalogSort::Recent; 2];
        let page = |title: &str| {
            vec![snapshot::Page {
                row: RowDef {
                    id: "latest/A".into(),
                    kind: "latest".into(),
                    title: title.into(),
                    room: false,
                },
                items: vec![CatalogCard {
                    id: "jf:1".into(),
                    name: title.into(),
                    ..Default::default()
                }],
                next_skip: None,
            }]
        };
        let title = |g: &LiveStore| g.catalogs["latest"]["latest/A"].items[0].name.clone();
        let mut g = LiveStore {
            library_load_generation: initial,
            ..Default::default()
        };
        g.install_pages(page("Saved"), WatchData::default(), sorts);
        g.from_snapshot = true;
        let old = g.begin_library_load();
        let initial = title(&g);
        for _ in 0..replacements {
            g.begin_library_load();
        }
        let current = g.library_load_generation;
        if !late_first {
            g.publish(current, page("Fresh"), WatchData::default(), sorts);
        }
        g.publish(old, page("Stale"), WatchData::default(), sorts);
        let stale = title(&g);
        if late_first {
            g.publish(current, page("Fresh"), WatchData::default(), sorts);
        }
        let fresh = title(&g);
        let requests = |g: &mut LiveStore| {
            g.begin_library_load();
            g.start_rows(page("Room").into_iter().map(|p| p.row).collect(), sorts)
                .pop()
                .unwrap()
        };
        let previous = requests(&mut g);
        let newest = requests(&mut g);
        let answer = |s| {
            Ok(cinema_rpc::CatalogPage {
                items: page(s).pop().unwrap().items,
                next_skip: None,
            })
        };
        g.finish_page(&previous, answer("Stale"));
        g.finish_page(&newest, answer("Newest"));
        let trace =
            serde_json::json!({"initial": initial,"stale":stale,"fresh":fresh,"newest":title(&g)});
        println!("snapshot trace: {trace}");
    }
    #[test]
    fn library_load_stays_loading_until_rows_settle_and_ignores_stale_loads() {
        let mut store = LiveStore::default();
        let generation = store.begin_library_load();
        assert!(store.library_loading);
        assert!(store.library_error.is_none());

        store.record_library_error(generation, "host offline".into());
        store.record_library_error(generation, "later failure".into());
        store.library_pending_rows = 2;
        store.finish_library_row(generation);
        assert!(store.library_loading);
        store.finish_library_row(generation);
        assert!(!store.library_loading);
        assert_eq!(store.library_error.as_deref(), Some("host offline"));

        let next = store.begin_library_load();
        assert!(store.library_loading);
        assert!(store.library_error.is_none());
        store.record_library_error(generation, "stale failure".into());
        store.finish_library_row(generation);
        assert!(store.library_loading);
        assert!(store.library_error.is_none());

        store.fail_library_load(next, "rows failed".into());
        assert!(!store.library_loading);
        assert_eq!(store.library_error.as_deref(), Some("rows failed"));
    }
}
