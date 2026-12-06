use crate::image_cache::{ArtRoom, CinemaImageCache};
use crate::state::{AppState, Route};
use crate::{
    catalog, detail, home, onboarding, player, profile, search_palette, settings, signin, updates,
    watch,
};
use cinema_rpc::{
    CatalogCard, JellyfinAccount, MediaVersion, RowDef, TitleDetail, WatchData, WatchEntry,
    WatchPosition,
};
use exo_kit::{
    BG, Btn, FG, FOCUS_RING_OFFSET, FOCUS_RING_WIDTH, IconBtn, PRIMARY_FG, RADIUS_CARD,
    RADIUS_PANEL, RADIUS_PILL, SPRING_BASE, SPRING_QUICK, TITLEBAR_HEIGHT, TRANSPARENT, accent,
    avatar_palette_fill, bad, border_elevated, control_border, fg_faint, fg_muted, fg_secondary,
    focus_ring_color, good, hex, hover_fill, icon_alert, icon_back, icon_bookmark,
    icon_bookmark_filled, icon_check, icon_close, icon_film, icon_home, icon_play, icon_search,
    icon_settings, icon_sparkles, icon_tv, nav_tab, pressed_fill, progress_bar_fill, type_control,
    type_label, type_small, warn,
};
use rune::{
    Color, Cursor, Cx, El, Image, Key, KeyEvent, SurfaceFit, TextEdit, TextStyle, col, el, row,
    text,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, Default)]
pub(crate) struct ToastNotice {
    pub message: String,
    pub is_error: bool,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct LiveStore {
    pub initialized: bool,
    pub generation: u64,
    pub rows: Option<Arc<Vec<RowDef>>>,
    pub catalogs: HashMap<String, Arc<Vec<CatalogCard>>>,
    pub watch: Option<Arc<WatchData>>,
    pub detail_id: Option<String>,
    pub detail: Option<TitleDetail>,
    pub detail_loading: bool,
    pub versions_id: Option<String>,
    pub versions: Option<Vec<MediaVersion>>,
    pub jellyfin: Option<Option<JellyfinAccount>>,
    pub search_query: String,
    pub search_results: Option<Arc<Vec<CatalogCard>>>,
    pub search_searching: bool,
    pub search_error: Option<String>,
    pub signin_connecting: bool,
    pub signin_error: Option<String>,
    pub signin_succeeded: bool,
    pub update_banner_dismissed: bool,
    pub toast: Option<ToastNotice>,
}

static LIVE_STORE: OnceLock<Mutex<LiveStore>> = OnceLock::new();

pub(crate) fn live_store() -> &'static Mutex<LiveStore> {
    LIVE_STORE.get_or_init(|| Mutex::new(LiveStore::default()))
}

thread_local! {
    static TEXT_EDITS: RefCell<HashMap<&'static str, TextEdit>> = RefCell::new(HashMap::new());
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

pub(crate) fn clear_unified_art_cache(state: &mut AppState) {
    if let Ok(mut cache) = unified_image_cache().lock() {
        cache.clear();
    }
    state.image_cache.clear();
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
    if let Some(ref waker) = state.waker {
        cache.ensure_waker(waker.clone());
    }
    cache.poll();
    cache.resolve_art(url, room, max_dim, scale, state.rpc.as_ref())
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
    if ev.mods.ctrl && matches!(&ev.key, Key::Text(t) if t.eq_ignore_ascii_case("k")) {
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
        fg_faint()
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

pub(crate) fn effective_catalog(state: &AppState, id: &str) -> Arc<Vec<CatalogCard>> {
    if state.rpc.is_some()
        && let Ok(guard) = live_store().lock()
        && let Some(items) = guard.catalogs.get(id)
    {
        return Arc::clone(items);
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

pub(crate) fn effective_detail(state: &AppState, id: &str) -> (Option<TitleDetail>, bool) {
    if state.rpc.is_some()
        && let Ok(guard) = live_store().lock()
        && guard.detail_id.as_deref() == Some(id)
    {
        return (guard.detail.clone(), guard.detail_loading);
    }
    if let Some(ref detail) = state.library.detail
        && (detail.id == id || state.rpc.is_none())
    {
        return (Some(detail.clone()), state.library.detail_loading);
    }
    let fallback = find_catalog_card(state, id).map(|c| TitleDetail {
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
    });
    (fallback, state.library.detail_loading)
}

pub(crate) fn effective_versions(state: &AppState, id: &str) -> Vec<MediaVersion> {
    if state.rpc.is_some()
        && let Ok(guard) = live_store().lock()
        && guard.versions_id.as_deref() == Some(id)
        && let Some(ref versions) = guard.versions
    {
        return versions.clone();
    }
    state.library.versions.clone()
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
        && guard.search_query == state.search.query
    {
        return (
            guard
                .search_results
                .clone()
                .unwrap_or_else(|| Arc::new(state.search.results.clone())),
            guard.search_searching,
            guard.search_error.clone(),
        );
    }
    (
        Arc::new(state.search.results.clone()),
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

pub(crate) fn push_toast(message: impl Into<String>, is_error: bool) {
    if let Ok(mut guard) = live_store().lock() {
        guard.toast = Some(ToastNotice {
            message: message.into(),
            is_error,
        });
    }
}

pub(crate) fn clear_toast() {
    if let Ok(mut guard) = live_store().lock() {
        guard.toast = None;
    }
}

pub(crate) fn find_catalog_card(state: &AppState, id: &str) -> Option<CatalogCard> {
    if state.rpc.is_some()
        && let Ok(guard) = live_store().lock()
    {
        for items in guard.catalogs.values() {
            if let Some(found) = items.iter().find(|c| c.id == id) {
                return Some(found.clone());
            }
        }
    }
    for items in state.library.catalogs.values() {
        if let Some(found) = items.iter().find(|c| c.id == id) {
            return Some(found.clone());
        }
    }
    None
}

pub(crate) fn all_known_cards(state: &AppState) -> Vec<CatalogCard> {
    let mut seen = HashMap::<String, CatalogCard>::new();
    for items in state.library.catalogs.values() {
        for item in items {
            seen.entry(item.id.clone()).or_insert_with(|| item.clone());
        }
    }
    if state.rpc.is_some()
        && let Ok(guard) = live_store().lock()
    {
        for items in guard.catalogs.values() {
            for item in items.iter() {
                seen.entry(item.id.clone()).or_insert_with(|| item.clone());
            }
        }
    }
    seen.into_values().collect()
}

pub(crate) fn ensure_live_library_loaded(state: &AppState) {
    let Some(ref rpc) = state.rpc else {
        return;
    };
    let should_start = {
        let Ok(mut guard) = live_store().lock() else {
            return;
        };
        if guard.initialized {
            false
        } else {
            guard.initialized = true;
            true
        }
    };
    if !should_start {
        return;
    }
    let client = rpc.clone();
    let waker = state.waker.clone();
    std::thread::Builder::new()
        .name("cinema-bootstrap".into())
        .spawn(move || {
            if let Ok(acct) = client.jf_account(Duration::from_secs(8)) {
                if let Ok(mut g) = live_store().lock() {
                    g.jellyfin = Some(acct);
                }
                if let Some(ref w) = waker {
                    w();
                }
            }
            if let Ok(watch) = client.jf_watch(Duration::from_secs(10)) {
                if let Ok(mut g) = live_store().lock() {
                    g.watch = Some(Arc::new(watch));
                    g.generation = g.generation.wrapping_add(1);
                }
                if let Some(ref w) = waker {
                    w();
                }
            }
            if let Ok(rows) = client.jf_rows(Duration::from_secs(10)) {
                if let Ok(mut g) = live_store().lock() {
                    g.rows = Some(Arc::new(rows.clone()));
                    g.generation = g.generation.wrapping_add(1);
                }
                if let Some(ref w) = waker {
                    w();
                }
                for r in rows {
                    let row_client = client.clone();
                    let row_waker = waker.clone();
                    std::thread::Builder::new()
                        .name("cinema-row-fetch".into())
                        .spawn(move || {
                            if let Ok(items) =
                                row_client.jf_catalog(&r.kind, &r.id, 0, Duration::from_secs(12))
                            {
                                if let Ok(mut g) = live_store().lock() {
                                    g.catalogs.insert(r.id.clone(), Arc::new(items));
                                    g.generation = g.generation.wrapping_add(1);
                                }
                                if let Some(ref w) = row_waker {
                                    w();
                                }
                            }
                        })
                        .ok();
                }
            }
        })
        .ok();
}

pub(crate) fn open_detail(state: &mut AppState, id: String, season: Option<i32>) {
    if id.is_empty() {
        return;
    }
    state.search.open = false;
    state.library.versions_sheet_open = false;
    if let Some(s) = season {
        state.library.selected_season = s;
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
                saved: state
                    .library
                    .watch
                    .watchlist
                    .iter()
                    .any(|w| w.id.as_deref() == Some(id.as_str()) || w.pid == id),
                ..Default::default()
            });
        }
    }
    state.navigate(Route::Detail(id.clone()));
    if let Some(ref rpc) = state.rpc {
        state.library.detail_loading = true;
        if let Ok(mut g) = live_store().lock() {
            g.detail_id = Some(id.clone());
            g.detail_loading = true;
            g.versions_id = Some(id.clone());
            g.versions = None;
        }
        let client = rpc.clone();
        let waker = state.waker.clone();
        let meta_id = id.clone();
        std::thread::Builder::new()
            .name("cinema-meta-fetch".into())
            .spawn(move || {
                match client.jf_meta(&meta_id, Duration::from_secs(12)) {
                    Ok(meta) => {
                        if let Ok(mut g) = live_store().lock()
                            && g.detail_id.as_deref() == Some(meta_id.as_str())
                        {
                            g.detail = Some(meta);
                            g.detail_loading = false;
                        }
                    }
                    Err(err) => {
                        if let Ok(mut g) = live_store().lock()
                            && g.detail_id.as_deref() == Some(meta_id.as_str())
                        {
                            g.detail_loading = false;
                            g.toast = Some(ToastNotice {
                                message: format!("Could not load title: {err}"),
                                is_error: true,
                            });
                        }
                    }
                }
                if let Ok(sources) = client.jf_sources(&meta_id, Duration::from_secs(10))
                    && let Ok(mut g) = live_store().lock()
                    && g.versions_id.as_deref() == Some(meta_id.as_str())
                {
                    g.versions = Some(sources);
                }
                if let Some(ref w) = waker {
                    w();
                }
            })
            .ok();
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
    state.player.title = title_hint;
    state.player.item_id = Some(id.clone());
    state.player.show_id = show_id;
    state.player.error = None;
    if let Some(ref rpc) = state.rpc {
        let client = rpc.clone();
        let waker = state.waker.clone();
        std::thread::Builder::new()
            .name("cinema-play".into())
            .spawn(move || {
                if let Err(err) = client.jf_play(&id, resume, source, Duration::from_secs(15)) {
                    push_toast(format!("Playback failed: {err}"), true);
                    if let Some(ref w) = waker {
                        w();
                    }
                }
            })
            .ok();
    } else {
        state.navigate(Route::Player);
    }
}

pub(crate) fn toggle_watched(state: &mut AppState, id: String, next_on: bool) {
    let now_ms = current_unix_ms();
    if let Some(ref mut detail) = state.library.detail {
        if detail.id == id {
            detail.watched_at = if next_on { Some(now_ms) } else { None };
        }
        for ep in &mut detail.videos {
            if ep.id == id {
                ep.watched_at = if next_on { Some(now_ms) } else { None };
            }
        }
    }
    if let Ok(mut g) = live_store().lock()
        && let Some(ref mut detail) = g.detail
    {
        if detail.id == id {
            detail.watched_at = if next_on { Some(now_ms) } else { None };
        }
        for ep in &mut detail.videos {
            if ep.id == id {
                ep.watched_at = if next_on { Some(now_ms) } else { None };
            }
        }
    }
    if let Some(ref rpc) = state.rpc {
        let client = rpc.clone();
        let waker = state.waker.clone();
        std::thread::Builder::new()
            .name("cinema-watched".into())
            .spawn(move || {
                if let Err(err) = client.jf_watched(&id, next_on, Duration::from_secs(10)) {
                    push_toast(format!("Could not update watched state: {err}"), true);
                }
                if let Some(ref w) = waker {
                    w();
                }
            })
            .ok();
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
            detail.saved = next_on;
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
    if let Some(ref rpc) = state.rpc {
        let client = rpc.clone();
        let waker = state.waker.clone();
        std::thread::Builder::new()
            .name("cinema-favorite".into())
            .spawn(move || {
                if let Err(err) = client.jf_favorite(&id, next_on, Duration::from_secs(10)) {
                    push_toast(format!("Could not update watchlist: {err}"), true);
                }
                if let Some(ref w) = waker {
                    w();
                }
            })
            .ok();
    }
}

pub(crate) fn trigger_search(state: &mut AppState, query: String) {
    state.search.query = query.clone();
    state.search.selected_index = 0;
    state.search.error = None;
    state.search.query_generation = state.search.query_generation.wrapping_add(1);
    if query.trim().is_empty() {
        state.search.executed_generation = state.search.query_generation;
        state.search.search_due_at = 0.0;
        state.search.results.clear();
        state.search.searching = false;
        if let Ok(mut g) = live_store().lock() {
            g.search_query = query;
            g.search_results = Some(Arc::new(Vec::new()));
            g.search_searching = false;
            g.search_error = None;
        }
        return;
    }
    state.search.searching = true;
    state.search.search_due_at = state.last_now + 0.15;
    if let Ok(mut g) = live_store().lock() {
        g.search_query = query;
        g.search_searching = true;
        g.search_error = None;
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
    let query = state.search.query.clone();
    let trimmed = query.trim().to_string();
    if trimmed.is_empty() {
        state.search.results.clear();
        state.search.searching = false;
        return true;
    }
    if let Some(ref rpc) = state.rpc {
        state.search.searching = true;
        let client = rpc.clone();
        let waker = state.waker.clone();
        std::thread::Builder::new()
            .name("cinema-search".into())
            .spawn(move || {
                let res = client.jf_search(&trimmed, Duration::from_secs(10));
                if let Ok(mut g) = live_store().lock()
                    && g.search_query.trim() == trimmed
                {
                    g.search_searching = false;
                    match res {
                        Ok(items) => {
                            g.search_results = Some(Arc::new(items.unwrap_or_default()));
                            g.search_error = None;
                        }
                        Err(err) => {
                            g.search_error = Some(err.to_string());
                        }
                    }
                }
                if let Some(ref w) = waker {
                    w();
                }
            })
            .ok();
    } else {
        let needle = trimmed.to_ascii_lowercase();
        let mut matches: Vec<CatalogCard> = all_known_cards(state)
            .into_iter()
            .filter(|c| {
                c.name.to_ascii_lowercase().contains(&needle)
                    || c.genres
                        .iter()
                        .any(|g| g.to_ascii_lowercase().contains(&needle))
                    || c.year.as_deref().is_some_and(|y| y.contains(&needle))
            })
            .collect();
        matches.sort_by(|a, b| a.name.cmp(&b.name));
        state.search.results = matches;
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
        std::thread::Builder::new()
            .name("cinema-open-link".into())
            .spawn(move || {
                let _ = client.app_open_link(&target, Duration::from_secs(8));
            })
            .ok();
    }
}

pub(crate) fn submit_signin(state: &mut AppState) {
    let server = state.signin.server.trim().to_string();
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
    state.signin.connecting = true;
    if let Some(ref rpc) = state.rpc {
        if let Ok(mut g) = live_store().lock() {
            g.signin_connecting = true;
            g.signin_error = None;
            g.signin_succeeded = false;
        }
        let client = rpc.clone();
        let waker = state.waker.clone();
        std::thread::Builder::new()
            .name("cinema-jf-connect".into())
            .spawn(move || {
                match client.jf_connect(&server, &username, &password, Duration::from_secs(15)) {
                    Ok(account) => {
                        if let Ok(mut g) = live_store().lock() {
                            g.signin_connecting = false;
                            g.signin_error = None;
                            g.signin_succeeded = true;
                            g.jellyfin = Some(Some(account));
                            g.initialized = false;
                        }
                    }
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
            })
            .ok();
    } else {
        let host = server
            .trim_start_matches("https://")
            .trim_start_matches("http://")
            .split('/')
            .next()
            .unwrap_or(&server)
            .to_string();
        state.jellyfin = Some(JellyfinAccount {
            server: server.clone(),
            host: host.clone(),
            server_name: host,
            user_name: username,
            encrypted: server.starts_with("https://"),
            offline: false,
            expired: false,
        });
        state.app_info.server = true;
        state.signin.connecting = false;
        state.signin.password.clear();
        clear_text_edit_slot("signin-password");
        state.navigate(Route::Home);
    }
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

pub(crate) fn format_day(ms: i64) -> String {
    if ms <= 1 {
        return "Watched".into();
    }
    let now = current_unix_ms();
    let diff_days = ((now - ms) / 86_400_000).max(0);
    match diff_days {
        0 => "Today".into(),
        1 => "Yesterday".into(),
        2..=6 => format!("{diff_days} days ago"),
        7..=29 => format!("{} wk ago", diff_days / 7),
        _ => {
            let secs = ms / 1000;
            let days = secs / 86_400;
            let year = 1970 + (days / 365);
            let day_of_year = days % 365;
            let month_names = [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ];
            let month = ((day_of_year / 30).min(11)) as usize;
            let day = (day_of_year % 30) + 1;
            format!("{} {day}, {year}", month_names[month])
        }
    }
}

pub(crate) fn title_accent_tint(seed: &str) -> Color {
    let mut h = 2166136261u32;
    for b in seed.bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(16777619);
    }
    let palette = [0x111a28, 0x161426, 0x0e1d1c, 0x1d1614, 0x111924, 0x191522];
    hex(palette[(h as usize) % palette.len()], 1.0)
}

pub(crate) fn art_placeholder_box(
    title: &str,
    kind: &str,
    w: f32,
    h: f32,
    radius: f32,
    img: Option<Image>,
) -> El {
    let mut frame = el()
        .w(w)
        .h(h)
        .radius(radius)
        .continuous_corners()
        .clip_rounded(radius)
        .fill(BG);

    if let Some(image) = img {
        frame = frame.child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .pixels_fit(image.pixels(), SurfaceFit::Fill),
        );
    } else if w < 72.0 {
        let tint = title_accent_tint(title);
        let glyph = if kind == "series" {
            icon_tv(15.0, fg_muted())
        } else {
            icon_film(15.0, fg_muted())
        };
        frame = frame
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .linear_gradient(160.0, [(0.0, tint), (0.75, BG), (1.0, BG)]),
            )
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .center()
                    .child(glyph),
            );
    } else {
        let tint = title_accent_tint(title);
        let monogram: String = title
            .split_whitespace()
            .take(2)
            .filter_map(|word| word.chars().next())
            .collect::<String>()
            .to_uppercase();
        let glyph = if kind == "series" {
            icon_tv(22.0, FG.alpha(0.20))
        } else {
            icon_film(22.0, FG.alpha(0.20))
        };
        frame = frame
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .linear_gradient(155.0, [(0.0, tint), (0.68, BG), (1.0, BG)]),
            )
            .child(
                col()
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .center()
                    .gap(6.0)
                    .child(glyph)
                    .child(
                        text(monogram)
                            .font(TextStyle::new(20.0, 620.0))
                            .color(FG.alpha(0.26)),
                    ),
            );
    }
    frame
}

pub(crate) fn poster_card(
    state: &AppState,
    card: &CatalogCard,
    key: String,
    width: f32,
    scale: f32,
) -> El {
    let height = (width * 1.5).round();
    let img = resolve_art(
        state,
        card.poster.as_deref(),
        ArtRoom::Browse,
        height * 1.25,
        scale,
    );
    let art = art_placeholder_box(&card.name, &card.kind, width, height, RADIUS_CARD, img);
    let _rating = &card.imdb_rating;
    let _runtime = &card.runtime;
    let tooltip = match card.year.as_deref() {
        Some(y) if !y.is_empty() => format!("{} ({})", card.name, y),
        _ => card.name.clone(),
    };
    let open_id = card.id.clone();
    col()
        .key(key)
        .role("button")
        .label(card.name.clone())
        .help(tooltip)
        .w(width)
        .radius(RADIUS_CARD + 3.0)
        .continuous_corners()
        .hover(hover_fill())
        .press(pressed_fill())
        .hover_motion(SPRING_QUICK, SPRING_BASE)
        .hit()
        .focusable(true)
        .focus_ring(FOCUS_RING_WIDTH, FOCUS_RING_OFFSET, focus_ring_color())
        .cursor(Cursor::Pointer)
        .press_on_down()
        .press_scale(0.985)
        .motion(SPRING_QUICK)
        .on_press(move |s: &mut AppState| open_detail(s, open_id.clone(), None))
        .child(art)
}

pub(crate) fn wide_watch_card(
    state: &AppState,
    entry: &WatchEntry,
    key: String,
    width: f32,
    scale: f32,
    is_airing: bool,
) -> El {
    let height = (width * 9.0 / 16.0).round();
    let art_url = entry
        .thumbnail
        .as_deref()
        .or(entry.background.as_deref())
        .or(entry.poster.as_deref());
    let img = resolve_art(state, art_url, ArtRoom::Browse, width * 1.25, scale);
    let (show_name, ep_tail) = split_episode_title(&entry.title);
    let kind = entry.kind.as_deref().unwrap_or("movie");
    let mut art = art_placeholder_box(show_name, kind, width, height, RADIUS_CARD, img);

    if let Some(ref pos) = entry.position {
        let frac = progress_fraction(pos);
        if frac > 0.0 {
            art = art.child(
                col()
                    .pin(Some(10.0), None, Some(10.0), Some(10.0))
                    .gap(6.0)
                    .child(progress_bar_fill(frac)),
            );
        }
    }

    if is_airing {
        let mut air_parts = Vec::new();
        if let Some(ref d) = entry.air_day
            && !d.is_empty()
        {
            air_parts.push(d.clone());
        }
        if let Some(ref t) = entry.air_time
            && !t.is_empty()
        {
            air_parts.push(t.clone());
        }
        if !air_parts.is_empty() {
            art = art.child(
                row()
                    .pin(None, Some(10.0), Some(10.0), None)
                    .h(22.0)
                    .px(8.0)
                    .center_y()
                    .radius(RADIUS_PILL)
                    .fill(BG.alpha(0.86))
                    .child(
                        text(air_parts.join(" · "))
                            .font(type_label())
                            .color(accent()),
                    ),
            );
        }
    } else if entry.position.is_some() {
        art = art.child(
            el().pin(None, Some(10.0), Some(10.0), None)
                .size(28.0, 28.0)
                .radius(RADIUS_PILL)
                .center()
                .fill(BG.alpha(0.84))
                .child(icon_play(12.0, FG)),
        );
    }

    let subtitle = if is_airing {
        let mut parts = Vec::new();
        if let (Some(s), Some(e)) = (entry.season, entry.episode) {
            parts.push(episode_code(s, e));
        }
        if let Some(ref day) = entry.air_day {
            let mut when = day.clone();
            if let Some(ref time) = entry.air_time {
                when.push(' ');
                when.push_str(time);
            }
            parts.push(when);
        }
        parts.join(" · ")
    } else if let (Some(s), Some(e)) = (entry.season, entry.episode) {
        let mut parts = vec![episode_code(s, e)];
        if let Some(tail) = ep_tail {
            let cleaned = tail.trim_start_matches(&episode_code(s, e)).trim();
            if !cleaned.is_empty() {
                parts.push(cleaned.to_string());
            }
        }
        if let Some(ref pos) = entry.position
            && let Some(left) = format_remaining_ms(pos)
        {
            parts.push(left);
        }
        parts.join(" · ")
    } else if let Some(ref pos) = entry.position
        && let Some(left) = format_remaining_ms(pos)
    {
        left
    } else if kind == "series" {
        "Up next".to_string()
    } else {
        "Continue".to_string()
    };

    let target_detail_id = entry
        .show_id
        .clone()
        .or_else(|| entry.id.clone())
        .unwrap_or_else(|| entry.pid.clone());
    let season_opt = entry.season;
    let is_continue = !is_airing && entry.position.is_some() && entry.id.is_some();
    let play_id = entry.id.clone().unwrap_or_default();
    let play_title = entry.title.clone();
    let play_show_id = entry.show_id.clone();

    col()
        .key(key)
        .role("button")
        .label(show_name.to_string())
        .w(width)
        .gap(8.0)
        .padding(4.0)
        .radius(RADIUS_CARD + 3.0)
        .continuous_corners()
        .fill(BG)
        .hover(hover_fill())
        .press(pressed_fill())
        .hover_motion(SPRING_QUICK, SPRING_BASE)
        .hit()
        .focusable(true)
        .focus_ring(FOCUS_RING_WIDTH, FOCUS_RING_OFFSET, focus_ring_color())
        .cursor(Cursor::Pointer)
        .press_on_down()
        .press_scale(0.985)
        .motion(SPRING_QUICK)
        .on_press(move |s: &mut AppState| {
            if is_continue {
                play_item(
                    s,
                    play_id.clone(),
                    true,
                    None,
                    play_title.clone(),
                    play_show_id.clone(),
                );
            } else {
                open_detail(s, target_detail_id.clone(), season_opt);
            }
        })
        .child(art)
        .child(
            col()
                .w_full()
                .px(2.0)
                .gap(2.0)
                .child(
                    text(show_name.to_string())
                        .font(type_control())
                        .color(FG)
                        .w_full()
                        .truncate(),
                )
                .child(
                    text(subtitle)
                        .font(type_small())
                        .color(fg_muted())
                        .w_full()
                        .truncate(),
                ),
        )
}

pub fn view(state: &AppState, cx: &mut Cx<AppState>) -> El {
    cx.foreground(FG);
    cx.focus_ring(FOCUS_RING_WIDTH, FOCUS_RING_OFFSET, focus_ring_color());
    ensure_live_library_loaded(state);

    let is_player = state.route == Route::Player;
    let root_fill = if is_player { TRANSPARENT } else { BG };

    let content = match &state.route {
        Route::Home => home::view(state, cx),
        Route::Movies => catalog::movies_view(state, cx),
        Route::Shows => catalog::shows_view(state, cx),
        Route::Watch => watch::view(state, cx),
        Route::Detail(id) => detail::view(state, id, cx),
        Route::Player => player::view(state, cx),
        Route::Settings => settings::view(state, cx),
        Route::Profile => profile::view(state, cx),
        Route::SignIn => signin::view(state, cx),
        Route::Onboarding => onboarding::view(state, cx),
    };

    let mut root = el()
        .key("cinema-root")
        .w_full()
        .h_full()
        .fill(root_fill)
        .child(
            col()
                .w_full()
                .h_full()
                .children((!is_player).then(|| top_bar(state, cx)))
                .child(el().w_full().grow(1.0).min_h(0.0).child(content)),
        );

    if !is_player && let Some(banner) = update_banner(state) {
        root = root.child(banner);
    }

    if !is_player && let Some(notice) = host_notice_bar(state) {
        root = root.child(notice);
    }

    if !is_player && let Some(toast_el) = toast_overlay() {
        root = root.child(toast_el);
    }

    if state.search.open {
        root = root.child(search_palette::view(state, cx));
    }
    if state.updates.whats_new_open || state.updates.sheet_open {
        root = root.child(updates::view(state, cx));
    }
    root
}

fn top_bar(state: &AppState, cx: &mut Cx<AppState>) -> El {
    let insets = cx.chrome_insets();
    let leading_pad = (insets.leading + 12.0).max(16.0);
    let trailing_pad = if insets.trailing > 0.0 {
        insets.trailing + 10.0
    } else {
        16.0
    };

    let minimal = matches!(state.route, Route::SignIn | Route::Onboarding);

    let left = if minimal {
        row().center_y()
    } else {
        let mut left_row = row().gap(8.0).center_y();
        if matches!(state.route, Route::Settings | Route::Profile) {
            left_row = left_row.child(
                IconBtn::secondary("nav-back", "Back", icon_back(15.0, FG))
                    .size_px(36.0)
                    .on_press(|s: &mut AppState| {
                        s.go_back();
                    }),
            );
        }
        let search_btn = IconBtn::quiet(
            "nav-search",
            "Search library",
            icon_search(17.0, fg_muted()),
        )
        .size_px(36.0)
        .on_press(|s: &mut AppState| {
            s.search.open = !s.search.open;
            s.search.needs_focus = s.search.open;
        });
        left_row.child(search_btn)
    };

    let center = if minimal {
        el().grow(1.0)
    } else {
        let is_home = state.route == Route::Home;
        let is_movies = state.route == Route::Movies;
        let is_shows = state.route == Route::Shows;
        let is_watch = state.route == Route::Watch;

        let rooms = row()
            .key("nav-rooms")
            .h(36.0)
            .px(3.0)
            .gap(2.0)
            .center_y()
            .radius(RADIUS_PILL)
            .role("tablist")
            .focus_group()
            .child(
                nav_tab(
                    "nav-home",
                    "Home",
                    is_home,
                    icon_home(15.0, if is_home { PRIMARY_FG } else { fg_muted() }),
                )
                .on_press(|s: &mut AppState| s.navigate(Route::Home)),
            )
            .child(
                nav_tab(
                    "nav-movies",
                    "Movies",
                    is_movies,
                    icon_film(15.0, if is_movies { PRIMARY_FG } else { fg_muted() }),
                )
                .on_press(|s: &mut AppState| s.navigate(Route::Movies)),
            )
            .child(
                nav_tab(
                    "nav-shows",
                    "Shows",
                    is_shows,
                    icon_tv(15.0, if is_shows { PRIMARY_FG } else { fg_muted() }),
                )
                .on_press(|s: &mut AppState| s.navigate(Route::Shows)),
            )
            .child(
                nav_tab(
                    "nav-watch",
                    "Watch",
                    is_watch,
                    if is_watch {
                        icon_bookmark_filled(15.0, PRIMARY_FG)
                    } else {
                        icon_bookmark(15.0, fg_muted())
                    },
                )
                .on_press(|s: &mut AppState| s.navigate(Route::Watch)),
            );

        row().grow(1.0).justify_center().center_y().child(rooms)
    };

    let profile_name = state
        .profile
        .display_name
        .as_deref()
        .or_else(|| state.jellyfin.as_ref().map(|j| j.user_name.as_str()))
        .unwrap_or("A");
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

    let is_profile = state.route == Route::Profile;
    let is_settings = state.route == Route::Settings;
    let has_update = state
        .updates
        .state
        .as_ref()
        .and_then(|u| u.latest.as_deref())
        .is_some();

    let mut tools = row()
        .key("nav-tools")
        .h(36.0)
        .px(3.0)
        .gap(2.0)
        .center_y()
        .radius(RADIUS_PILL);
    if !minimal {
        if has_update {
            tools = tools.child(
                IconBtn::quiet("nav-updates", "What's New", icon_sparkles(15.0, accent()))
                    .size_px(30.0)
                    .on_press(|s: &mut AppState| {
                        s.updates.sheet_open = true;
                    }),
            );
        }
        tools = tools
            .child(
                IconBtn::quiet(
                    "nav-settings",
                    "Settings",
                    icon_settings(15.0, if is_settings { FG } else { fg_muted() }),
                )
                .size_px(30.0)
                .checked(is_settings)
                .on_press(|s: &mut AppState| s.navigate(Route::Settings)),
            )
            .child(
                el().key("nav-profile")
                    .role("button")
                    .label("Profile")
                    .size(28.0, 28.0)
                    .radius(RADIUS_PILL)
                    .center()
                    .fill(avatar_palette_fill(profile_name))
                    .border(
                        if is_profile { 1.5 } else { 1.0 },
                        if is_profile { FG } else { control_border() },
                    )
                    .hit()
                    .focusable(true)
                    .focus_ring(FOCUS_RING_WIDTH, FOCUS_RING_OFFSET, focus_ring_color())
                    .cursor(Cursor::Pointer)
                    .press_on_down()
                    .press_scale(0.95)
                    .motion(SPRING_QUICK)
                    .on_press(|s: &mut AppState| s.navigate(Route::Profile))
                    .child(text(initials).font(TextStyle::new(11.0, 650.0)).color(FG)),
            );
    }

    row()
        .key("cinema-titlebar")
        .w_full()
        .h(TITLEBAR_HEIGHT)
        .pl(leading_pad)
        .pr(trailing_pad)
        .gap(12.0)
        .center_y()
        .fill(BG)
        .window_drag()
        .child(left)
        .child(center)
        .children((!minimal).then_some(tools))
}

fn host_notice_bar(state: &AppState) -> Option<El> {
    let message = state.host_notice.as_ref()?;
    Some(
        row()
            .key("host-notice")
            .pin(Some(24.0), None, None, Some(20.0))
            .h(36.0)
            .px(14.0)
            .gap(8.0)
            .center_y()
            .radius(RADIUS_PILL)
            .fill(BG)
            .child(icon_alert(14.0, warn()))
            .child(
                text(message.clone())
                    .font(type_control())
                    .color(fg_secondary()),
            ),
    )
}

fn update_banner(state: &AppState) -> Option<El> {
    let latest = state
        .updates
        .state
        .as_ref()
        .and_then(|u| u.latest.as_deref())?;
    let dismissed = live_store()
        .lock()
        .map(|g| g.update_banner_dismissed)
        .unwrap_or(false);
    if dismissed || state.updates.sheet_open || state.updates.whats_new_open {
        return None;
    }
    Some(
        row()
            .key("cinema-update-banner")
            .pin(None, Some(TITLEBAR_HEIGHT + 10.0), Some(20.0), None)
            .h(40.0)
            .pl(14.0)
            .pr(8.0)
            .gap(10.0)
            .center_y()
            .radius(RADIUS_PILL)
            .fill(BG)
            .border(1.0, border_elevated())
            .child(icon_sparkles(15.0, accent()))
            .child(
                text(format!("Exo Cinema {latest} is ready"))
                    .font(type_control())
                    .color(FG),
            )
            .child(
                Btn::primary("update-banner-open", "View")
                    .compact()
                    .on_press(|s: &mut AppState| {
                        s.updates.sheet_open = true;
                    }),
            )
            .child(
                IconBtn::quiet(
                    "update-banner-dismiss",
                    "Dismiss update notice",
                    icon_close(12.0, fg_muted()),
                )
                .compact()
                .on_press(|_: &mut AppState| {
                    if let Ok(mut g) = live_store().lock() {
                        g.update_banner_dismissed = true;
                    }
                }),
            ),
    )
}

fn toast_overlay() -> Option<El> {
    let notice = live_store().lock().ok()?.toast.clone()?;
    let tone_icon = if notice.is_error {
        icon_alert(15.0, bad())
    } else {
        icon_check(15.0, good())
    };
    let rim = if notice.is_error {
        bad().alpha(0.45)
    } else {
        border_elevated()
    };
    Some(
        row()
            .key("cinema-toast")
            .pin(Some(24.0), None, Some(24.0), Some(20.0))
            .justify_center()
            .child(
                row()
                    .max_w(520.0)
                    .min_h(40.0)
                    .pl(14.0)
                    .pr(8.0)
                    .py(6.0)
                    .gap(10.0)
                    .center_y()
                    .radius(RADIUS_PANEL)
                    .fill(BG)
                    .border(1.0, rim)
                    .child(tone_icon)
                    .child(
                        text(notice.message)
                            .font(type_control())
                            .color(if notice.is_error {
                                bad()
                            } else {
                                fg_secondary()
                            })
                            .grow(1.0)
                            .min_w(0.0)
                            .wrap(),
                    )
                    .child(
                        IconBtn::quiet(
                            "cinema-toast-close",
                            "Dismiss",
                            icon_close(12.0, fg_muted()),
                        )
                        .compact()
                        .on_press(|_: &mut AppState| clear_toast()),
                    ),
            ),
    )
}

pub(crate) fn adaptive_hero_button(
    key: impl Into<String>,
    label: impl Into<String>,
    icon: El,
    active: bool,
) -> El {
    let mut b = Btn::secondary(key, label)
        .icon(icon)
        .glass(true)
        .checked(active)
        .build();
    if active {
        b = b.border(1.0, accent().alpha(0.55));
    }
    b
}

pub(crate) fn hero_badge_pill(label: impl Into<String>, tint: Color) -> El {
    row()
        .h(24.0)
        .px(10.0)
        .center_y()
        .radius(RADIUS_PILL)
        .fill(BG.alpha(0.62))
        .child(text(label.into()).font(type_label()).color(tint))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unified_clear_empties_active_cache() {
        let mut state = AppState::default();
        {
            let mut cache = unified_image_cache().lock().unwrap();
            cache.clear();
            let img = cache.load_rgba("unified-clear-probe", 4, 4, vec![255; 64], ArtRoom::Browse);
            let _ = img.wait();
        }
        let _ =
            state
                .image_cache
                .load_rgba("state-clear-probe", 4, 4, vec![128; 64], ArtRoom::Browse);
        clear_unified_art_cache(&mut state);
        assert!(
            unified_image_cache()
                .lock()
                .unwrap()
                .image_id("unified-clear-probe")
                .is_none()
        );
        assert!(state.image_cache.is_empty());
    }
}
