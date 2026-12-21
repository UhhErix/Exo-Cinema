#![allow(dead_code)]

use crate::video_sync::{ViewportBridge, install_window_hook};
use cinema_rpc::{
    AppInfoReply, CatalogCard, CinemaRpcClient, FoundServer, GlassRect, HostMessage,
    JellyfinAccount, MediaChapter, MediaSegment, MediaTrack, MediaVersion, NextEpisode, RowDef,
    ServerProbe, SyncItem, TitleDetail, UpdateProgressPayload, UpdateState, WatchData,
};
use exo_kit::intro::IntroPhase;
use rune::{ScrollPos, Spring, TextEdit, Tx, Waker};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

pub const WHATS_NEW_JSON: &str = include_str!("../assets/whats-new.json");

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Route {
    Home,
    Movies,
    Shows,
    Watch,
    Detail(String),
    Player,
    SignIn,
    Onboarding,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsTab {
    General,
    Playback,
    Server,
    About,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourcePickMode {
    Best,
    Ask,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WhatsNewItem {
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub detail: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WhatsNewRelease {
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub items: Vec<WhatsNewItem>,
}

pub fn load_whats_new_releases() -> Vec<WhatsNewRelease> {
    serde_json::from_str(WHATS_NEW_JSON).unwrap_or_default()
}

/// Display only: VERSION, the payload manifest and the tag stay bare `0.1.0`; this beta shows as `Beta 0.1.0`.
pub fn version_label(version: &str) -> String {
    if version == "0.1.0" {
        format!("Beta {version}")
    } else {
        version.to_string()
    }
}

#[derive(Clone, Debug, Default)]
pub struct SearchPaletteState {
    pub open: bool,
    pub query: TextEdit,
    pub results: Arc<Vec<CatalogCard>>,
    pub request_id: u64,
    pub searching: bool,
    pub selected_index: usize,
    pub error: Option<String>,
    pub needs_focus: bool,
    pub query_generation: u64,
    pub executed_generation: u64,
    pub search_due_at: f64,
}

#[derive(Clone, Debug, Default)]
pub struct SignInFormState {
    pub server: String,
    pub username: String,
    pub password: String,
    pub connecting: bool,
    pub error: Option<String>,
    pub show_password: bool,
    /// Jellyfin servers that answered on this network.
    pub found: Vec<FoundServer>,
    /// The server checked to be Jellyfin: the form then signs in to it.
    pub chosen: Option<ServerProbe>,
    /// The Quick Connect code to approve on another screen, while one is out.
    pub code: Option<String>,
    pub code_ran_out: bool,
    /// The username and password instead of a code.
    pub use_password: bool,
}

#[derive(Clone, Debug, Default)]
pub struct SyncPreferences {
    pub reduced_motion: bool,
    pub source_mode: Option<SourcePickMode>,
    pub autoplay_next: bool,
    pub smooth_motion: bool,
    pub start_muted: bool,
    pub show_languages: HashMap<String, (Option<String>, Option<String>)>,
}

impl SyncPreferences {
    pub fn source_pick_mode(&self) -> SourcePickMode {
        self.source_mode.unwrap_or(SourcePickMode::Best)
    }
}

#[derive(Clone, Debug, Default)]
pub struct PlayerStats {
    pub video_codec: String,
    pub hwdec: String,
    pub width: i64,
    pub height: i64,
    pub fps: f64,
    pub dropped_frames: i64,
    pub audio_codec: String,
    pub audio_channels: String,
    pub audio_out_format: String,
    pub gamma: String,
    pub primaries: String,
    pub pixel_format: String,
    pub cache_speed_mbps: f64,
    pub picture_text: String,
    pub motion_text: String,
    pub buffer_wait: f64,
    pub buffer_slow: bool,
}

#[derive(Clone, Debug, Default)]
pub struct PeekPreviewState {
    pub visible: bool,
    pub time: f64,
    pub hover_x: f32,
    pub path: Option<String>,
    pub none: bool,
    pub generation: i32,
    pub response_time: f64,
    pub ahead_asked: bool,
}

impl PeekPreviewState {
    pub fn reset_for_item(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.visible = false;
        self.time = 0.0;
        self.hover_x = 0.0;
        self.path = None;
        self.none = false;
        self.response_time = 0.0;
        self.ahead_asked = false;
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SkipPromptState {
    pub label: String,
    pub target_time: f64,
}

#[derive(Clone, Debug)]
pub struct PlayerState {
    pub active: bool,
    pub title: String,
    pub subtitle: String,
    pub item_id: Option<String>,
    pub show_id: Option<String>,
    pub position: f64,
    pub duration: f64,
    pub buffered: f64,
    pub paused: bool,
    pub seeking: bool,
    pub seekable: bool,
    pub buffering: bool,
    pub volume: f64,
    pub muted: bool,
    pub speed: f64,
    pub fullscreen: bool,
    pub tracks: Vec<MediaTrack>,
    pub chapters: Vec<MediaChapter>,
    pub stats: PlayerStats,
    pub anime: bool,
    pub smooth: bool,
    pub hdr: bool,
    pub rtx_vsr: bool,
    pub rtx_hdr: bool,
    pub peek: PeekPreviewState,
    pub segments: Vec<MediaSegment>,
    pub segments_for: Option<String>,
    pub skip_prompt: Option<SkipPromptState>,
    pub up_next: Option<NextEpisode>,
    pub up_next_for: Option<String>,
    pub up_next_dismissed_for: Option<String>,
    pub up_next_countdown: Option<f64>,
    pub up_next_play_on_answer: bool,
    pub awaiting_load: bool,
    pub osd_visible: bool,
    pub tracks_menu_open: bool,
    pub stats_open: bool,
    pub glass_rects: Vec<GlassRect>,
    pub subtitle_lift: f64,
    pub error: Option<String>,
}

impl Default for PlayerState {
    fn default() -> Self {
        Self {
            active: false,
            title: String::new(),
            subtitle: String::new(),
            item_id: None,
            show_id: None,
            position: 0.0,
            duration: 0.0,
            buffered: 0.0,
            paused: false,
            seeking: false,
            seekable: true,
            buffering: false,
            volume: 100.0,
            muted: false,
            speed: 1.0,
            fullscreen: false,
            tracks: Vec::new(),
            chapters: Vec::new(),
            stats: PlayerStats {
                ..Default::default()
            },
            anime: false,
            smooth: false,
            hdr: false,
            rtx_vsr: false,
            rtx_hdr: false,
            peek: PeekPreviewState::default(),
            segments: Vec::new(),
            segments_for: None,
            skip_prompt: None,
            up_next: None,
            up_next_for: None,
            up_next_dismissed_for: None,
            up_next_countdown: None,
            up_next_play_on_answer: false,
            awaiting_load: false,
            osd_visible: true,
            tracks_menu_open: false,
            stats_open: false,
            glass_rects: Vec::new(),
            subtitle_lift: 0.0,
            error: None,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct UpdatesUiState {
    pub state: Option<UpdateState>,
    pub progress: Option<UpdateProgressPayload>,
    pub sheet_open: bool,
    pub whats_new_open: bool,
    pub checking: bool,
    pub releases: Vec<WhatsNewRelease>,
}

#[derive(Clone, Debug, Default)]
pub struct LibraryState {
    pub generation: u64,
    pub rows: Vec<RowDef>,
    pub catalogs: HashMap<String, Vec<CatalogCard>>,
    pub detail: Option<TitleDetail>,
    pub detail_loading: bool,
    pub selected_season: Option<i32>,
    pub selected_season_detail_id: Option<String>,
    pub versions: Vec<MediaVersion>,
    pub versions_sheet_open: bool,
    pub watch: WatchData,
    pub cache_bytes: i64,
    pub loading: bool,
    pub error: Option<String>,
}

impl LibraryState {
    pub fn remember_season(&mut self, detail_id: &str, season: i32) {
        self.selected_season = Some(season);
        self.selected_season_detail_id = Some(detail_id.to_string());
    }

    pub fn remembered_season(&self, detail_id: &str) -> Option<i32> {
        (self.selected_season_detail_id.as_deref() == Some(detail_id))
            .then_some(self.selected_season)
            .flatten()
    }
}

#[derive(Clone, Debug, Default)]
pub struct TopBarAutoHide {
    pub hidden: bool,
    pub active_surface: bool,
    pub last_input_s: f64,
    pub pointer_in_top_edge: bool,
}

pub struct AppState {
    pub(crate) placement: crate::window_placement::Store,
    pub route: Route,
    pub demo_art: bool,
    pub history: Vec<Route>,
    pub settings_tab: SettingsTab,
    pub settings_query: TextEdit,
    pub app_info: AppInfoReply,
    pub jellyfin: Option<JellyfinAccount>,
    pub signin: SignInFormState,
    pub prefs: SyncPreferences,
    pub library: LibraryState,
    pub search: SearchPaletteState,
    pub settings_open: bool,
    pub catalog_sort_open: bool,
    pub top_bar: TopBarAutoHide,
    pub updates: UpdatesUiState,
    pub player: PlayerState,
    pub viewport_bridge: Arc<ViewportBridge>,
    pub owner_hwnd: u64,
    pub window_visible: bool,
    pub window_focused: bool,
    pub window_minimized: bool,
    pub window_width: f32,
    pub window_height: f32,
    pub window_maximized: bool,
    pub game_running: bool,
    pub host_connected: bool,
    pub host_problem: Option<String>,
    pub answers: exo_kit::Answers,
    pub tuning_summary: String,
    pub last_heartbeat_at: f64,
    pub last_progress_at: f64,
    pub last_now: f64,
    pub viewport_needs_sample: bool,
    pub rpc: Option<CinemaRpcClient>,
    pub waker: Option<Waker>,
    pub shelf_scroll: RefCell<HashMap<String, Rc<Cell<ScrollPos>>>>,
    pub intro: IntroPhase,
    /// When the app behind the intro was first ready to show.
    pub intro_ready_since: Option<f64>,
    pub intro_wake: Option<f64>,
    /// A key or click asked to get past the intro.
    pub intro_skip: bool,
    pub first_content: Cell<bool>,
    pub waiting_for_local_library: bool,
    /// The intro breathed while the library loaded, so the light keeps breathing through the push.
    pub intro_held: bool,
    pub system_reduced_motion: Cell<bool>,
    pub view_zoom: Cell<f32>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            route: Route::Home,
            demo_art: false,
            history: Vec::new(),
            settings_tab: SettingsTab::General,
            settings_query: TextEdit::new(""),
            app_info: AppInfoReply {
                version: env!("EXO_VERSION").to_string(),
                onboarded: true,
                whats_new_seen: None,
                reports_on: false,
                logs_on: false,
                server: false,
                update: None,
            },
            jellyfin: None,
            signin: SignInFormState::default(),
            prefs: SyncPreferences {
                reduced_motion: false,
                source_mode: Some(SourcePickMode::Best),
                autoplay_next: true,
                smooth_motion: false,
                start_muted: false,
                show_languages: HashMap::new(),
            },
            library: LibraryState::default(),
            search: SearchPaletteState::default(),
            settings_open: false,
            catalog_sort_open: false,
            top_bar: TopBarAutoHide::default(),
            updates: UpdatesUiState {
                releases: load_whats_new_releases(),
                ..Default::default()
            },
            player: PlayerState::default(),
            viewport_bridge: ViewportBridge::new(),
            owner_hwnd: 0,
            window_visible: true,
            window_focused: true,
            window_minimized: false,
            window_width: 1280.0,
            window_height: 800.0,
            placement: Default::default(),
            window_maximized: false,
            game_running: false,
            host_connected: false,
            host_problem: None,
            answers: Default::default(),
            tuning_summary: String::new(),
            last_heartbeat_at: 0.0,
            last_progress_at: 0.0,
            last_now: 0.0,
            viewport_needs_sample: true,
            rpc: None,
            waker: None,
            shelf_scroll: RefCell::new(HashMap::new()),
            intro: IntroPhase::Done,
            intro_ready_since: None,
            intro_wake: None,
            intro_skip: false,
            first_content: Cell::new(false),
            waiting_for_local_library: false,
            intro_held: false,
            system_reduced_motion: Cell::new(false),
            view_zoom: Cell::new(1.0),
        }
    }
}

impl AppState {
    /// A fresh start that opens on the intro.
    pub fn with_intro() -> Self {
        Self {
            intro: IntroPhase::Waiting(0),
            ..Self::default()
        }
    }
}

pub fn leaving_player_route(from: &Route, to: &Route) -> bool {
    *from == Route::Player && *to != Route::Player
}

pub fn shelf_can_page_pos(pos: ScrollPos) -> (bool, bool) {
    let can_prev = pos.offset[0] > 2.0;
    let can_next = pos.max[0] > 2.0 && pos.offset[0] + 2.0 < pos.max[0];
    (can_prev, can_next)
}

pub fn shelf_page_target(pos: ScrollPos, dir: f32) -> f32 {
    let viewport = pos.viewport[0].max(320.0);
    let step = (viewport * 0.82).max(320.0);
    (pos.offset[0] + dir * step).clamp(0.0, pos.max[0].max(0.0))
}

impl AppState {
    pub fn install_waker(&mut self, waker: Waker) {
        crate::shell::install_unified_waker(waker.clone());
        self.waker = Some(waker);
    }

    pub fn report_jellyfin_progress(&self) {
        let Some(item_id) = self.player.item_id.clone() else {
            return;
        };
        if item_id.is_empty() {
            return;
        }
        let Some(rpc) = self.rpc.clone() else {
            return;
        };
        let position = self.player.position;
        let paused = self.player.paused;
        crate::rpc_pool::spawn(move || {
            let _ = rpc.jf_progress(&item_id, position, paused, Duration::from_secs(5));
        });
    }

    pub fn play_up_next(&mut self) -> bool {
        let Some(next) = self.player.up_next.clone() else {
            return false;
        };
        if next.id.is_empty() {
            return false;
        }
        let name = next
            .name
            .clone()
            .unwrap_or_else(|| format!("Episode {}", next.episode));
        let title = match next.show_name.as_deref() {
            Some(show) if !show.is_empty() && (next.season > 0 || next.episode > 0) => {
                format!("{show} · S{}:E{} {name}", next.season, next.episode)
            }
            Some(show) if !show.is_empty() => format!("{show} · {name}"),
            _ => name,
        };
        let show_id = next.show_id.clone().or_else(|| self.player.show_id.clone());
        crate::shell::play_item(self, next.id, false, None, title, show_id);
        true
    }

    pub fn set_rpc(&mut self, client: CinemaRpcClient) {
        self.waiting_for_local_library = false;
        self.host_connected = true;
        self.host_problem = None;
        self.viewport_needs_sample = true;
        if self.owner_hwnd != 0 {
            let _ = client.send_ready(self.owner_hwnd);
        }
        self.viewport_bridge.set_playing(self.player.active);
        self.viewport_bridge.set_rpc(Some(client.clone()));
        self.rpc = Some(client);
        self.sync_video_viewport();
    }

    pub fn set_owner_hwnd(&mut self, hwnd: u64) {
        if self.owner_hwnd != hwnd {
            self.owner_hwnd = hwnd;
            self.viewport_needs_sample = true;
            self.viewport_bridge.reset();
            install_window_hook(hwnd, Arc::clone(&self.viewport_bridge));
        }
        if let Some(ref rpc) = self.rpc {
            let _ = rpc.send_ready(hwnd);
        }
        self.sync_video_viewport();
    }

    fn move_to(&mut self, target: Route) {
        if leaving_player_route(&self.route, &target) {
            crate::player::finish_session(self);
            crate::shell::evict_art_room(crate::image_cache::ArtRoom::Player);
            if let Some(rpc) = self.rpc.clone() {
                crate::rpc_pool::spawn(move || {
                    let _ = rpc.jf_stop(Duration::from_secs(5));
                });
            }
        } else if matches!(self.route, Route::Detail(_)) && !matches!(target, Route::Detail(_)) {
            crate::shell::evict_art_room(crate::image_cache::ArtRoom::Detail);
        }
        self.route = target;
        self.player.active = self.route == Route::Player;
        self.viewport_needs_sample = true;
        self.sync_video_viewport();
    }

    pub fn navigate(&mut self, target: Route) {
        if self.route != target {
            if self.route != Route::Player {
                self.history.push(self.route.clone());
            } else if self.history.last() == Some(&target) {
                self.history.pop();
            }
            self.settings_open = false;
            self.catalog_sort_open = false;
            self.search.open = false;
            self.top_bar.active_surface = false;
            self.move_to(target);
        }
    }

    pub fn go_back(&mut self) -> bool {
        self.catalog_sort_open = false;
        let target = match self.history.pop() {
            Some(prev) => prev,
            None if self.route != Route::Home => Route::Home,
            None => return false,
        };
        self.move_to(target);
        true
    }

    pub fn shelf_scroll(&self, key: &str) -> Rc<Cell<ScrollPos>> {
        if let Some(cell) = self.shelf_scroll.borrow().get(key) {
            return Rc::clone(cell);
        }
        let cell = Rc::new(Cell::new(ScrollPos::default()));
        self.shelf_scroll
            .borrow_mut()
            .insert(key.to_string(), Rc::clone(&cell));
        cell
    }

    pub fn shelf_can_page(&self, key: &str) -> (bool, bool) {
        shelf_can_page_pos(self.shelf_scroll(key).get())
    }

    pub fn page_shelf(&mut self, key: &str, dir: f32, tx: &mut Tx) {
        let pos = self.shelf_scroll(key).get();
        let target = shelf_page_target(pos, dir);
        let track = format!("{key}-rail-track");
        if exo_kit::motion_reduced() {
            tx.scroll_to_instant(track, target, 0.0);
        } else {
            tx.scroll_to_with(track, target, 0.0, Spring::new(0.18, 0.0));
        }
    }

    pub fn open_settings(&mut self, tab: SettingsTab) {
        self.settings_tab = tab;
        self.settings_open = true;
        self.search.open = false;
        self.catalog_sort_open = false;
    }

    pub fn close_settings(&mut self) {
        crate::settings_state::ui(|u| {
            u.cache_requested = false;
            u.cache_note = None;
        });
        self.settings_open = false;
    }

    pub fn toggle_settings(&mut self) {
        if self.settings_open {
            self.close_settings();
        } else {
            self.settings_open = true;
            self.search.open = false;
            self.catalog_sort_open = false;
        }
    }

    pub fn sync_video_viewport(&mut self) {
        self.viewport_bridge.set_playing(self.player.active);
        if !self.viewport_needs_sample {
            return;
        }
        self.viewport_needs_sample = false;
        let Some(sample) = crate::video_sync::sample_window(self.owner_hwnd) else {
            return;
        };
        self.window_visible = sample.visible;
        self.window_minimized = sample.minimized;
        self.viewport_bridge.publish_sample(sample);
    }

    pub fn sync_video_viewport_forced(&mut self) {
        self.viewport_needs_sample = true;
        self.sync_video_viewport();
    }

    pub fn shutdown(&mut self) {
        self.viewport_bridge.shutdown();
        if let Some(ref rpc) = self.rpc {
            rpc.close();
        }
    }

    pub fn apply_host_message(&mut self, msg: HostMessage) {
        match msg {
            HostMessage::Hello(hello) => {
                self.host_connected = true;
                self.host_problem = None;
                let resolved_info = hello.resolved_app_info().cloned();
                if let Some(tuning) = hello.tuning_summary() {
                    self.tuning_summary = tuning;
                }
                if let Some(picture) = hello.picture {
                    self.apply_picture_text(picture);
                }
                if let Some(motion) = hello.motion {
                    self.player.stats.motion_text = motion;
                }
                if let Some(fs) = hello.fullscreen {
                    self.player.fullscreen = fs;
                }
                if let Some(info) = resolved_info {
                    if let Some(upd) = info.update.clone() {
                        self.updates.state = Some(upd);
                    }
                    let need_onboarding = !info.onboarded;
                    let need_signin = info.onboarded && !info.server;
                    self.app_info = info;
                    if need_onboarding {
                        self.route = Route::Onboarding;
                    } else if need_signin && self.route == Route::Home {
                        self.route = Route::SignIn;
                    }
                }
                self.sync_video_viewport();
            }
            HostMessage::Prop { name, value } => {
                self.apply_mpv_prop(&name, value.as_ref());
            }
            HostMessage::Event { name, data } => {
                self.apply_mpv_event(&name, data.as_ref());
            }
            HostMessage::Tracks { list } => {
                self.player.tracks = list;
            }
            HostMessage::Chapters { list } => {
                self.player.chapters = list;
            }
            HostMessage::Peek(peek) => {
                if peek.v == Some(self.player.peek.generation) {
                    let asked = peek.t.unwrap_or_else(|| peek.requested_time());
                    self.player.peek.time = asked;
                    self.player.peek.response_time = asked;
                    self.player.peek.none = peek.none.unwrap_or(false);
                    self.player.peek.path = if self.player.peek.none {
                        None
                    } else {
                        peek.path
                    };
                }
            }
            HostMessage::Picture { text } => {
                self.apply_picture_text(text);
            }
            HostMessage::Motion { text } => {
                self.player.stats.motion_text = text;
            }
            HostMessage::Playing { title, started: _ } => {
                crate::player::reset_peek_for_item(self);
                self.player.position = 0.0;
                self.player.duration = 0.0;
                self.player.awaiting_load = false;
                if let Some(t) = title {
                    self.player.title = t;
                }
                self.player.active = true;
                self.player.error = None;
                self.navigate(Route::Player);
            }
            HostMessage::Buffer { wait, slow, link } => {
                self.player.stats.buffer_wait = wait;
                self.player.stats.buffer_slow = slow;
                self.player.stats.cache_speed_mbps = link;
            }
            HostMessage::VideoGlass { .. } => {}
            HostMessage::Fullscreen { on } => {
                self.player.fullscreen = on;
            }
            HostMessage::UpdateProgress(progress) => {
                self.updates.progress = Some(progress);
            }
            HostMessage::Synced { items } => {
                for item in items {
                    self.apply_sync_item(&item);
                }
            }
            HostMessage::Game { on } => {
                self.game_running = on;
            }
            HostMessage::MediaKey { key } => {
                if key == "next"
                    && self.route == Route::Player
                    && self.player.active
                    && !self.player.awaiting_load
                {
                    if self.player.up_next.is_some() {
                        self.play_up_next();
                    } else if let Some(id) = self.player.item_id.clone()
                        && self.rpc.is_some()
                        && self.player.up_next_for.as_deref() != Some(id.as_str())
                    {
                        self.player.up_next_for = Some(id.clone());
                        crate::shell::request_up_next(self, id, true);
                    }
                }
            }
            HostMessage::Activate { media } => {
                if let Some(url) = media
                    && let Some(ref rpc) = self.rpc
                {
                    let _ = rpc.send_load(url);
                }
            }
            HostMessage::Disconnected {} => {
                self.host_connected = false;
                self.host_problem =
                    Some("Host disconnected. Playback controls are unavailable.".into());
            }
            HostMessage::Value { name, value } => {
                if name == "speed"
                    && let Some(raw) = value
                    && let Ok(spd) = raw.parse::<f64>()
                    && spd.is_finite()
                    && spd > 0.0
                {
                    self.player.speed = spd;
                }
            }
            HostMessage::Reply(_)
            | HostMessage::Timing { .. }
            | HostMessage::Streaming { .. }
            | HostMessage::Unknown { .. } => {}
        }
    }

    fn apply_picture_text(&mut self, text: String) {
        self.player.rtx_vsr = text.contains("Super Resolution");
        self.player.rtx_hdr = text.contains("RTX Video HDR");
        self.player.anime = text.contains("ArtCNN");
        self.player.stats.picture_text = text;
    }

    fn apply_mpv_prop(&mut self, name: &str, value: Option<&Value>) {
        match name {
            "pause" => {
                if let Some(v) = value.and_then(Value::as_bool) {
                    self.player.paused = v;
                }
            }
            "duration" => {
                if let Some(v) = value.and_then(Value::as_f64) {
                    self.player.duration = v;
                    if !self.player.awaiting_load {
                        crate::player::ask_peek_ahead(self);
                    }
                }
            }
            "time-pos" => {
                if let Some(pos) = value.and_then(Value::as_f64)
                    && !crate::player::scrub_dragging()
                {
                    self.player.position = pos;
                }
            }
            "demuxer-cache-time" => {
                if let Some(v) = value.and_then(Value::as_f64) {
                    self.player.buffered = v;
                }
            }
            "cache-speed" => {
                if let Some(bps) = value.and_then(Value::as_f64) {
                    self.player.stats.cache_speed_mbps = bps * 8.0 / 1_000_000.0;
                }
            }
            "paused-for-cache" => {
                if let Some(v) = value.and_then(Value::as_bool) {
                    self.player.buffering = v;
                }
            }
            "volume" => {
                if let Some(v) = value.and_then(Value::as_f64) {
                    self.player.volume = v;
                }
            }
            "mute" => {
                if let Some(v) = value.and_then(Value::as_bool) {
                    self.player.muted = v;
                }
            }
            "speed" => {
                if let Some(v) = value.and_then(Value::as_f64)
                    && v.is_finite()
                    && v > 0.0
                {
                    self.player.speed = v;
                }
            }
            "frame-drop-count" => {
                if let Some(v) = value.and_then(Value::as_i64) {
                    self.player.stats.dropped_frames = v.max(0);
                }
            }
            "seeking" => {
                if let Some(v) = value.and_then(Value::as_bool) {
                    self.player.seeking = v;
                }
            }
            "seekable" => {
                if let Some(v) = value.and_then(Value::as_bool) {
                    self.player.seekable = v;
                }
            }
            "media-title" => {
                if let Some(t) = value.and_then(Value::as_str)
                    && !t.is_empty()
                {
                    self.player.title = t.to_string();
                }
            }
            "video-codec" => {
                if let Some(v) = value.and_then(Value::as_str) {
                    self.player.stats.video_codec = v.to_string();
                }
            }
            "hwdec-current" => {
                if let Some(v) = value.and_then(Value::as_str) {
                    self.player.stats.hwdec = v.to_string();
                }
            }
            "video-params/w" => {
                if let Some(v) = value.and_then(Value::as_i64) {
                    self.player.stats.width = v;
                }
            }
            "video-params/h" => {
                if let Some(v) = value.and_then(Value::as_i64) {
                    self.player.stats.height = v;
                }
            }
            "container-fps" => {
                if let Some(v) = value.and_then(Value::as_f64) {
                    self.player.stats.fps = v;
                }
            }
            "video-params/gamma" => {
                if let Some(gamma) = value.and_then(Value::as_str) {
                    self.player.hdr = matches!(gamma, "pq" | "hlg");
                    self.player.stats.gamma = gamma.to_string();
                }
            }
            "video-params/primaries" => {
                if let Some(v) = value.and_then(Value::as_str) {
                    self.player.stats.primaries = v.to_string();
                }
            }
            "video-params/pixelformat" => {
                if let Some(v) = value.and_then(Value::as_str) {
                    self.player.stats.pixel_format = v.to_string();
                }
            }
            "audio-codec-name" => {
                if let Some(v) = value.and_then(Value::as_str) {
                    self.player.stats.audio_codec = v.to_string();
                }
            }
            "audio-params/channels" => {
                if let Some(v) = value.and_then(Value::as_str) {
                    self.player.stats.audio_channels = v.to_string();
                }
            }
            "audio-out-params/format" => {
                if let Some(v) = value.and_then(Value::as_str) {
                    self.player.stats.audio_out_format = v.to_string();
                }
            }
            _ => {}
        }
    }

    fn apply_mpv_event(&mut self, name: &str, data: Option<&Value>) {
        match name {
            "file-loaded" => {
                self.player.awaiting_load = false;
                crate::player::reset_peek_for_item(self);
                if let Some(ref rpc) = self.rpc {
                    let _ = rpc.send_tracks();
                    let _ = rpc.send_chapters();
                }
                crate::player::ask_peek_ahead(self);
            }
            "end-file" => {
                if let Some(err) = data.and_then(|d| d.get("error")).and_then(Value::as_str) {
                    self.player.error = Some(err.to_string());
                } else if data.and_then(|d| d.get("reason")).and_then(Value::as_i64) == Some(0)
                    && !self.player.awaiting_load
                    && self.prefs.autoplay_next
                    && self.route == Route::Player
                    && self.player.active
                    && let Some(id) = self.player.item_id.clone()
                    && self.player.up_next_dismissed_for.as_deref() != Some(id.as_str())
                {
                    if self.player.up_next.is_some() {
                        self.play_up_next();
                    } else if self.player.up_next_for.as_deref() == Some(id.as_str()) {
                        self.player.up_next_play_on_answer = true;
                    } else if self.rpc.is_some() {
                        self.player.up_next_for = Some(id.clone());
                        self.player.up_next_play_on_answer = true;
                        crate::shell::request_up_next(self, id, false);
                    }
                }
            }
            _ => {}
        }
    }

    fn apply_sync_item(&mut self, item: &SyncItem) {
        if item.kind != "setting" {
            return;
        }
        let val = item.body.as_ref().and_then(Value::as_str);
        match (item.id.as_str(), val) {
            ("motion", Some("on")) => {
                self.prefs.reduced_motion = true;
                exo_kit::set_motion_reduced(true);
            }
            ("motion", Some("off")) => {
                self.prefs.reduced_motion = false;
                exo_kit::set_motion_reduced(self.system_reduced_motion.get());
            }
            ("source", Some("ask")) => self.prefs.source_mode = Some(SourcePickMode::Ask),
            ("source", Some("best")) => self.prefs.source_mode = Some(SourcePickMode::Best),
            ("autoplay", Some("on")) => self.prefs.autoplay_next = true,
            ("autoplay", Some("off")) => self.prefs.autoplay_next = false,
            ("smooth", Some("on")) => {
                self.prefs.smooth_motion = true;
                self.player.smooth = true;
            }
            ("smooth", Some("off")) => {
                self.prefs.smooth_motion = false;
                self.player.smooth = false;
            }
            ("start-muted", Some("on")) => self.prefs.start_muted = true,
            ("start-muted", Some("off")) => self.prefs.start_muted = false,
            _ => {}
        }
    }

    pub fn demo_fixture(screen: &str) -> Self {
        let mut s = Self {
            demo_art: true,
            host_connected: true,
            app_info: AppInfoReply {
                version: env!("EXO_VERSION").into(),
                onboarded: true,
                whats_new_seen: Some("1.6.0".into()),
                reports_on: false,
                logs_on: false,
                server: true,
                update: Some(UpdateState {
                    latest: None,
                    notes: None,
                    installable: true,
                    offer: true,
                    retry: false,
                }),
            },
            jellyfin: Some(JellyfinAccount {
                server: "https://media.example.invalid".into(),
                host: "media.example.invalid".into(),
                server_name: "Home Cinema".into(),
                user_name: "Alex".into(),
                encrypted: true,
                offline: false,
                expired: false,
                ..Default::default()
            }),
            ..Default::default()
        };

        let movies = crate::demo_data::movies();
        let shows = crate::demo_data::shows();

        s.library.rows = vec![
            RowDef {
                kind: "latest".into(),
                id: "latest/movies".into(),
                title: "New in Movies".into(),
                room: false,
            },
            RowDef {
                kind: "latest".into(),
                id: "latest/shows".into(),
                title: "New in Shows".into(),
                room: false,
            },
            RowDef {
                kind: "movie".into(),
                id: "library/movies".into(),
                title: "Movies".into(),
                room: true,
            },
            RowDef {
                kind: "series".into(),
                id: "library/shows".into(),
                title: "Shows".into(),
                room: true,
            },
        ];
        s.library
            .catalogs
            .insert("latest/movies".into(), movies.clone());
        s.library
            .catalogs
            .insert("library/movies".into(), movies.clone());
        s.library
            .catalogs
            .insert("latest/shows".into(), shows.clone());
        s.library
            .catalogs
            .insert("library/shows".into(), shows.clone());

        s.library.watch = crate::demo_data::watch();

        s.library.detail = Some(crate::demo_data::detail());
        s.library.remember_season("jf:show-1", 1);
        s.library.versions = vec![
            MediaVersion {
                id: 0,
                name: Some("2160p HDR10 HEVC TrueHD Atmos".into()),
                best: true,
                size: Some(28_400_000_000),
                bitrate: Some(42_000_000),
                height: Some(2160),
                video_codec: Some("hevc".into()),
                range: Some("HDR10".into()),
                audio_codec: Some("truehd".into()),
                channels: Some(8),
            },
            MediaVersion {
                id: 1,
                name: Some("1080p SDR H.264 EAC3 5.1".into()),
                best: false,
                size: Some(6_200_000_000),
                bitrate: Some(10_500_000),
                height: Some(1080),
                video_codec: Some("h264".into()),
                range: Some("SDR".into()),
                audio_codec: Some("eac3".into()),
                channels: Some(6),
            },
        ];

        s.player = PlayerState {
            active: false,
            title: "Solaris Drift".into(),
            subtitle: "4K HDR10 · Dolby Atmos".into(),
            item_id: Some("jf:movie-1".into()),
            show_id: None,
            position: 2820.0,
            duration: 8040.0,
            buffered: 3180.0,
            paused: false,
            seeking: false,
            seekable: true,
            buffering: false,
            volume: 85.0,
            muted: false,
            speed: 1.0,
            fullscreen: false,
            tracks: vec![
                MediaTrack {
                    kind: "audio".into(),
                    id: "1".into(),
                    lang: Some("eng".into()),
                    title: Some("English · Dolby TrueHD Atmos".into()),
                    codec: Some("truehd".into()),
                    selected: true,
                    channels: Some("8".into()),
                    is_default: true,
                    ..Default::default()
                },
                MediaTrack {
                    kind: "sub".into(),
                    id: "1".into(),
                    lang: Some("eng".into()),
                    title: Some("English (Full)".into()),
                    codec: Some("subrip".into()),
                    selected: true,
                    is_default: true,
                    ..Default::default()
                },
            ],
            chapters: vec![
                MediaChapter {
                    title: Some("Opening".into()),
                    time: 0.0,
                },
                MediaChapter {
                    title: Some("Arrival at Orbital 7".into()),
                    time: 740.0,
                },
                MediaChapter {
                    title: Some("Credits".into()),
                    time: 7620.0,
                },
            ],
            stats: PlayerStats {
                video_codec: "hevc".into(),
                hwdec: "d3d11va".into(),
                width: 3840,
                height: 2160,
                fps: 23.976,
                dropped_frames: 0,
                audio_codec: "truehd".into(),
                audio_channels: "7.1".into(),
                audio_out_format: "spdif-truehd".into(),
                gamma: "pq".into(),
                primaries: "bt.2020".into(),
                pixel_format: "p010".into(),
                cache_speed_mbps: 185.4,
                picture_text: "High quality · RTX Video HDR".into(),
                motion_text: "Smooth · 23.976 fps on 120 Hz".into(),
                buffer_wait: 4.0,
                buffer_slow: false,
            },
            anime: false,
            smooth: true,
            hdr: true,
            rtx_vsr: false,
            rtx_hdr: true,
            peek: PeekPreviewState::default(),
            segments: vec![MediaSegment {
                kind: "Intro".into(),
                start: 2800.0,
                end: 2920.0,
            }],
            segments_for: Some("jf:movie-1".into()),
            skip_prompt: None,
            up_next: Some(NextEpisode {
                id: "jf:ep-3".into(),
                kind: "series".into(),
                name: Some("Echo Chamber".into()),
                season: 1,
                episode: 3,
                thumbnail: None,
                show_name: Some("Meridian Station".into()),
                show_id: Some("jf:show-1".into()),
            }),
            up_next_for: None,
            up_next_dismissed_for: None,
            up_next_countdown: None,
            up_next_play_on_answer: false,
            awaiting_load: false,
            osd_visible: true,
            tracks_menu_open: false,
            stats_open: false,
            glass_rects: Vec::new(),
            subtitle_lift: 96.0,
            error: None,
        };

        s.player.skip_prompt = crate::player::skip_prompt_at(&s);

        match screen {
            "home" => s.route = Route::Home,
            "movies" => s.route = Route::Movies,
            "shows" => s.route = Route::Shows,
            "watch" => s.route = Route::Watch,
            "detail" => s.route = Route::Detail("jf:show-1".into()),
            "player" => {
                s.route = Route::Player;
                s.player.active = true;
            }
            "settings" => s.settings_open = true,
            "player-tracks" => {
                s.route = Route::Player;
                s.player.active = true;
                s.player.tracks_menu_open = true;
            }
            "player-stats" => {
                s.route = Route::Player;
                s.player.active = true;
                s.player.stats_open = true;
            }
            "onboarding" => {
                s.route = Route::Onboarding;
            }
            "signin" => {
                s.route = Route::SignIn;
                s.jellyfin = None;
                s.app_info.server = false;
            }
            "search" => {
                s.route = Route::Home;
                s.search.open = true;
                s.search.query = TextEdit::new("Solaris");
                s.search.results = Arc::new(movies);
            }
            "whats-new" => {
                s.route = Route::Home;
                s.updates.whats_new_open = true;
            }
            _ => s.route = Route::Home,
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whats_new_json_embeds_and_parses_releases() {
        let releases = load_whats_new_releases();
        assert!(!releases.is_empty());
        assert!(!releases[0].version.is_empty());
        assert!(!releases[0].items.is_empty());
    }

    #[test]
    fn default_version_comes_from_the_version_file() {
        let version_file = include_str!("../../../../VERSION").trim();
        assert_eq!(AppState::default().app_info.version, version_file);
        assert_eq!(
            AppState::demo_fixture("home").app_info.version,
            version_file
        );
    }

    #[test]
    fn beta_0_1_0_shows_as_beta_but_other_versions_stay_bare() {
        assert_eq!(version_label("0.1.0"), "Beta 0.1.0");
        assert_eq!(version_label("1.6.0"), "1.6.0");
        assert_eq!(version_label("9.9.9"), "9.9.9");
        // The reported version itself stays bare, from VERSION.
        let version_file = include_str!("../../../../VERSION").trim();
        assert_eq!(AppState::default().app_info.version, version_file);
    }

    #[test]
    fn demo_fixtures_cover_all_screens() {
        for screen in [
            "home",
            "movies",
            "shows",
            "watch",
            "detail",
            "player",
            "settings",
            "onboarding",
            "signin",
            "search",
            "whats-new",
        ] {
            let state = AppState::demo_fixture(screen);
            assert!(state.host_connected);
            assert!(!state.updates.releases.is_empty());
            if screen == "player" {
                assert!(state.player.active);
                assert_eq!(state.route, Route::Player);
            }
            if screen == "search" {
                assert!(state.search.open);
            }
            if screen == "whats-new" {
                assert!(state.updates.whats_new_open);
            }
        }
    }

    #[test]
    fn host_messages_update_player_and_sync_state() {
        let mut s = AppState::default();
        s.apply_host_message(HostMessage::Prop {
            name: "time-pos".into(),
            value: Some(serde_json::json!(42.5)),
        });
        assert_eq!(s.player.position, 42.5);
        s.apply_host_message(HostMessage::Prop {
            name: "video-params/gamma".into(),
            value: Some(serde_json::json!("pq")),
        });
        assert!(s.player.hdr);
        s.apply_host_message(HostMessage::Picture {
            text: "High quality · ArtCNN · RTX Video HDR".into(),
        });
        assert!(s.player.anime);
        assert!(s.player.rtx_hdr);
    }

    #[test]
    fn unavailable_mpv_props_keep_the_previous_player_state() {
        let mut s = AppState::default();
        for (name, value) in [
            ("pause", serde_json::json!(true)),
            ("duration", serde_json::json!(7200.0)),
            ("demuxer-cache-time", serde_json::json!(7000.0)),
            ("paused-for-cache", serde_json::json!(true)),
            ("mute", serde_json::json!(true)),
            ("seeking", serde_json::json!(true)),
            ("seekable", serde_json::json!(false)),
            ("video-codec", serde_json::json!("hevc")),
            ("hwdec-current", serde_json::json!("d3d11va")),
            ("video-params/w", serde_json::json!(3840)),
            ("video-params/h", serde_json::json!(2160)),
            ("container-fps", serde_json::json!(23.976)),
            ("video-params/gamma", serde_json::json!("pq")),
            ("video-params/primaries", serde_json::json!("bt.2020")),
            ("video-params/pixelformat", serde_json::json!("p010")),
            ("audio-codec-name", serde_json::json!("eac3")),
            ("audio-params/channels", serde_json::json!("5.1")),
            ("audio-out-params/format", serde_json::json!("float")),
        ] {
            s.apply_host_message(HostMessage::Prop {
                name: name.into(),
                value: Some(value),
            });
        }
        assert!(s.player.paused && s.player.hdr && !s.player.seekable);
        assert_eq!(s.player.stats.width, 3840);

        for name in [
            "pause",
            "duration",
            "time-pos",
            "demuxer-cache-time",
            "cache-speed",
            "paused-for-cache",
            "volume",
            "mute",
            "seeking",
            "seekable",
            "media-title",
            "video-codec",
            "hwdec-current",
            "video-params/w",
            "video-params/h",
            "container-fps",
            "video-params/gamma",
            "video-params/primaries",
            "video-params/pixelformat",
            "audio-codec-name",
            "audio-params/channels",
            "audio-out-params/format",
        ] {
            s.apply_host_message(HostMessage::Prop {
                name: name.into(),
                value: None,
            });
        }

        assert!(s.player.paused);
        assert_eq!(s.player.duration, 7200.0);
        assert_eq!(s.player.buffered, 7000.0);
        assert!(s.player.buffering);
        assert!(s.player.muted);
        assert!(s.player.seeking);
        assert!(!s.player.seekable);
        assert_eq!(s.player.volume, 100.0);
        assert_eq!(s.player.stats.video_codec, "hevc");
        assert_eq!(s.player.stats.hwdec, "d3d11va");
        assert_eq!(s.player.stats.width, 3840);
        assert_eq!(s.player.stats.height, 2160);
        assert_eq!(s.player.stats.fps, 23.976);
        assert!(s.player.hdr);
        assert_eq!(s.player.stats.gamma, "pq");
        assert_eq!(s.player.stats.primaries, "bt.2020");
        assert_eq!(s.player.stats.pixel_format, "p010");
        assert_eq!(s.player.stats.audio_codec, "eac3");
        assert_eq!(s.player.stats.audio_channels, "5.1");
        assert_eq!(s.player.stats.audio_out_format, "float");

        s.apply_host_message(HostMessage::Prop {
            name: "pause".into(),
            value: Some(serde_json::json!(false)),
        });
        assert!(!s.player.paused);
        s.apply_host_message(HostMessage::Prop {
            name: "video-params/gamma".into(),
            value: Some(serde_json::json!("bt.709")),
        });
        assert!(!s.player.hdr);
        assert_eq!(s.player.stats.gamma, "bt.709");
    }

    #[test]
    fn shelf_pages_clamp_to_the_rail_ends() {
        let mut pos = ScrollPos::default();
        pos.viewport[0] = 1000.0;
        pos.max[0] = 2000.0;
        assert_eq!(shelf_can_page_pos(pos), (false, true));
        assert_eq!(shelf_page_target(pos, 1.0), 820.0);
        assert_eq!(shelf_page_target(pos, -1.0), 0.0);
        pos.offset[0] = 1900.0;
        assert_eq!(shelf_page_target(pos, 1.0), 2000.0);
        pos.offset[0] = 2000.0;
        assert_eq!(shelf_can_page_pos(pos), (true, false));
    }

    #[test]
    fn synced_start_muted_sets_the_preference_without_touching_the_live_mute() {
        let mut s = AppState::default();
        let synced = |value: &str| HostMessage::Synced {
            items: vec![SyncItem {
                kind: "setting".into(),
                id: "start-muted".into(),
                body: Some(serde_json::json!(value)),
            }],
        };
        s.player.muted = true;
        s.apply_host_message(synced("off"));
        assert!(!s.prefs.start_muted);
        assert!(s.player.muted, "the live mute is untouched");
        s.player.muted = false;
        s.apply_host_message(synced("on"));
        assert!(s.prefs.start_muted);
        assert!(!s.player.muted, "the live mute is untouched");
    }

    #[test]
    fn playing_message_routes_through_navigate_history() {
        let mut s = AppState::default();
        s.apply_host_message(HostMessage::Playing {
            title: Some("Solaris Drift".into()),
            started: Some(true),
        });
        assert_eq!(s.route, Route::Player);
        assert_eq!(s.history, vec![Route::Home]);
        assert!(s.go_back());
        assert_eq!(s.route, Route::Home);
    }

    #[test]
    fn leaving_player_route_only_when_player_yields_to_another_route() {
        assert!(leaving_player_route(&Route::Player, &Route::Home));
        assert!(leaving_player_route(&Route::Player, &Route::Movies));
        assert!(leaving_player_route(
            &Route::Player,
            &Route::Detail("jf:movie-1".into())
        ));
        assert!(!leaving_player_route(&Route::Player, &Route::Player));
        assert!(!leaving_player_route(&Route::Home, &Route::Player));
        assert!(!leaving_player_route(&Route::Home, &Route::Movies));
        assert!(!leaving_player_route(
            &Route::Detail("x".into()),
            &Route::Home
        ));
    }

    fn player_state() -> AppState {
        AppState {
            route: Route::Player,
            player: PlayerState {
                active: true,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    #[test]
    fn navigating_away_from_player_deactivates_it() {
        let mut s = player_state();
        s.player.stats_open = true;
        s.player.up_next_play_on_answer = true;
        s.player.up_next_countdown = Some(3.0);
        s.history.push(Route::Shows);
        s.navigate(Route::Movies);
        assert_eq!(s.route, Route::Movies);
        assert!(!s.player.active);
        assert!(!s.player.stats_open);
        assert!(!s.player.up_next_play_on_answer);
        assert_eq!(s.player.up_next_countdown, None);
        assert!(s.go_back());
        assert_eq!(s.route, Route::Shows);
        assert!(!s.player.active);
    }

    #[test]
    fn go_back_away_from_player_without_history_goes_home_and_deactivates() {
        let mut s = player_state();
        assert!(s.go_back());
        assert_eq!(s.route, Route::Home);
        assert!(!s.player.active);
    }
}
