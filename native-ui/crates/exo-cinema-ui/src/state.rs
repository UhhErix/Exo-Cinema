#![allow(dead_code)]

use crate::image_cache::CinemaImageCache;
use crate::video_sync::{ViewportBridge, install_window_hook};
use cinema_rpc::{
    AccountSyncStatus, AppInfoReply, CatalogCard, CinemaRpcClient, EpisodeItem, ExoAccountInfo,
    GlassRect, HostMessage, JellyfinAccount, MediaChapter, MediaTrack, MediaVersion, NextEpisode,
    ProfileState, RowDef, SyncItem, TitleDetail, UpdateProgressPayload, UpdateState, WatchData,
    WatchEntry, WatchPosition,
};
use rune::Waker;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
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
    Settings,
    Profile,
    SignIn,
    Onboarding,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsTab {
    General,
    Playback,
    Server,
    Account,
    About,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaterialMode {
    Glass,
    Solid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourcePickMode {
    Best,
    Ask,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnboardingStep {
    Welcome,
    Account,
    Server,
    Done,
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

#[derive(Clone, Debug, Default)]
pub struct SearchPaletteState {
    pub open: bool,
    pub query: String,
    pub results: Vec<CatalogCard>,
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
}

#[derive(Clone, Debug)]
pub struct OnboardingState {
    pub visible: bool,
    pub step: OnboardingStep,
    pub recovery_code: Option<String>,
}

impl Default for OnboardingState {
    fn default() -> Self {
        Self {
            visible: false,
            step: OnboardingStep::Welcome,
            recovery_code: None,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct SyncPreferences {
    pub theme: String,
    pub material: Option<MaterialMode>,
    pub reduced_motion: bool,
    pub source_mode: Option<SourcePickMode>,
    pub autoplay_next: bool,
    pub smooth_motion: bool,
    pub show_languages: HashMap<String, (Option<String>, Option<String>)>,
}

impl SyncPreferences {
    pub fn material_mode(&self) -> MaterialMode {
        self.material.unwrap_or(MaterialMode::Glass)
    }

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
    pub video_glass_ok: bool,
}

#[derive(Clone, Debug, Default)]
pub struct PeekPreviewState {
    pub visible: bool,
    pub time: f64,
    pub hover_x: f32,
    pub path: Option<String>,
    pub none: bool,
    pub generation: i32,
}

#[derive(Clone, Debug, Default)]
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
    pub skip_prompt: Option<SkipPromptState>,
    pub up_next: Option<NextEpisode>,
    pub up_next_countdown: Option<f64>,
    pub osd_visible: bool,
    pub osd_last_activity: f64,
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
                video_glass_ok: true,
                ..Default::default()
            },
            anime: false,
            smooth: false,
            hdr: false,
            rtx_vsr: false,
            rtx_hdr: false,
            peek: PeekPreviewState::default(),
            skip_prompt: None,
            up_next: None,
            up_next_countdown: None,
            osd_visible: true,
            osd_last_activity: 0.0,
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
    pub rows: Vec<RowDef>,
    pub catalogs: HashMap<String, Vec<CatalogCard>>,
    pub detail: Option<TitleDetail>,
    pub detail_loading: bool,
    pub selected_season: i32,
    pub versions: Vec<MediaVersion>,
    pub versions_sheet_open: bool,
    pub watch: WatchData,
    pub cache_bytes: i64,
    pub loading: bool,
    pub error: Option<String>,
}

pub struct AppState {
    pub route: Route,
    pub history: Vec<Route>,
    pub settings_tab: SettingsTab,
    pub app_info: AppInfoReply,
    pub jellyfin: Option<JellyfinAccount>,
    pub signin: SignInFormState,
    pub exo_account: ExoAccountInfo,
    pub account_sync: AccountSyncStatus,
    pub profile: ProfileState,
    pub prefs: SyncPreferences,
    pub library: LibraryState,
    pub search: SearchPaletteState,
    pub onboarding: OnboardingState,
    pub updates: UpdatesUiState,
    pub player: PlayerState,
    pub image_cache: CinemaImageCache,
    pub viewport_bridge: Arc<ViewportBridge>,
    pub owner_hwnd: u64,
    pub video_hwnd: u64,
    pub window_visible: bool,
    pub window_focused: bool,
    pub window_minimized: bool,
    pub game_running: bool,
    pub host_connected: bool,
    pub host_notice: Option<String>,
    pub tuning_summary: String,
    pub last_heartbeat_at: f64,
    pub last_progress_at: f64,
    pub last_now: f64,
    pub viewport_needs_sample: bool,
    pub rpc: Option<CinemaRpcClient>,
    pub waker: Option<Waker>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            route: Route::Home,
            history: Vec::new(),
            settings_tab: SettingsTab::General,
            app_info: AppInfoReply {
                version: env!("CARGO_PKG_VERSION").to_string(),
                onboarded: true,
                whats_new_seen: None,
                account_offered: false,
                server: false,
                update: None,
            },
            jellyfin: None,
            signin: SignInFormState::default(),
            exo_account: ExoAccountInfo::default(),
            account_sync: AccountSyncStatus::default(),
            profile: ProfileState::default(),
            prefs: SyncPreferences {
                theme: "black".to_string(),
                material: Some(MaterialMode::Glass),
                reduced_motion: false,
                source_mode: Some(SourcePickMode::Best),
                autoplay_next: true,
                smooth_motion: false,
                show_languages: HashMap::new(),
            },
            library: LibraryState::default(),
            search: SearchPaletteState::default(),
            onboarding: OnboardingState::default(),
            updates: UpdatesUiState {
                releases: load_whats_new_releases(),
                ..Default::default()
            },
            player: PlayerState::default(),
            image_cache: CinemaImageCache::default(),
            viewport_bridge: ViewportBridge::new(),
            owner_hwnd: 0,
            video_hwnd: 0,
            window_visible: true,
            window_focused: true,
            window_minimized: false,
            game_running: false,
            host_connected: false,
            host_notice: None,
            tuning_summary: String::new(),
            last_heartbeat_at: 0.0,
            last_progress_at: 0.0,
            last_now: 0.0,
            viewport_needs_sample: true,
            rpc: None,
            waker: None,
        }
    }
}

impl AppState {
    pub fn install_waker(&mut self, waker: Waker) {
        self.image_cache.install_waker(waker.clone());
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
        std::thread::Builder::new()
            .name("cinema-jf-progress".into())
            .spawn(move || {
                let _ = rpc.jf_progress(&item_id, position, paused, Duration::from_secs(5));
            })
            .ok();
    }

    pub fn set_rpc(&mut self, client: CinemaRpcClient) {
        self.host_connected = true;
        self.host_notice = None;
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

    pub fn navigate(&mut self, target: Route) {
        if self.route != target {
            self.history.push(self.route.clone());
            self.route = target;
            self.player.active = self.route == Route::Player;
            self.viewport_needs_sample = true;
            self.sync_video_viewport();
        }
    }

    pub fn go_back(&mut self) -> bool {
        if let Some(prev) = self.history.pop() {
            self.route = prev;
            self.player.active = self.route == Route::Player;
            self.viewport_needs_sample = true;
            self.sync_video_viewport();
            true
        } else if self.route != Route::Home {
            self.route = Route::Home;
            self.player.active = false;
            self.sync_video_viewport();
            true
        } else {
            false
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
                self.host_notice = None;
                let resolved_info = hello.resolved_app_info().cloned();
                if let Some(hwnd) = hello.video_hwnd {
                    self.video_hwnd = hwnd;
                }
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
                        self.onboarding.visible = true;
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
                self.player.peek.time = peek.requested_time();
                self.player.peek.none = peek.none.unwrap_or(false);
                if let Some(path) = peek.path {
                    self.player.peek.path = Some(path);
                }
            }
            HostMessage::Picture { text } => {
                self.apply_picture_text(text);
            }
            HostMessage::Motion { text } => {
                self.player.stats.motion_text = text;
            }
            HostMessage::Playing { title, started: _ } => {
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
            HostMessage::VideoGlass { ok } => {
                self.player.stats.video_glass_ok = ok;
            }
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
                    && let Some(ref next) = self.player.up_next
                    && let Some(ref rpc) = self.rpc
                {
                    let id = next.id.clone();
                    let client = rpc.clone();
                    std::thread::spawn(move || {
                        let _ =
                            client.jf_play(&id, false, None, std::time::Duration::from_secs(10));
                    });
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
                self.host_notice =
                    Some("Host disconnected. Playback controls are unavailable.".into());
            }
            HostMessage::Reply(_)
            | HostMessage::Value { .. }
            | HostMessage::Timing { .. }
            | HostMessage::WatchSynced {}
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
            "pause" => self.player.paused = value.and_then(Value::as_bool).unwrap_or(false),
            "duration" => self.player.duration = value.and_then(Value::as_f64).unwrap_or(0.0),
            "time-pos" => {
                if let Some(pos) = value.and_then(Value::as_f64) {
                    self.player.position = pos;
                }
            }
            "demuxer-cache-time" => {
                self.player.buffered = value.and_then(Value::as_f64).unwrap_or(0.0);
            }
            "cache-speed" => {
                if let Some(bps) = value.and_then(Value::as_f64) {
                    self.player.stats.cache_speed_mbps = bps * 8.0 / 1_000_000.0;
                }
            }
            "paused-for-cache" => {
                self.player.buffering = value.and_then(Value::as_bool).unwrap_or(false);
            }
            "volume" => {
                if let Some(v) = value.and_then(Value::as_f64) {
                    self.player.volume = v;
                }
            }
            "mute" => self.player.muted = value.and_then(Value::as_bool).unwrap_or(false),
            "seeking" => self.player.seeking = value.and_then(Value::as_bool).unwrap_or(false),
            "seekable" => self.player.seekable = value.and_then(Value::as_bool).unwrap_or(true),
            "media-title" => {
                if let Some(t) = value.and_then(Value::as_str)
                    && !t.is_empty()
                {
                    self.player.title = t.to_string();
                }
            }
            "video-codec" => {
                self.player.stats.video_codec = value
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
            }
            "hwdec-current" => {
                self.player.stats.hwdec = value
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
            }
            "video-params/w" => {
                self.player.stats.width = value.and_then(Value::as_i64).unwrap_or(0);
            }
            "video-params/h" => {
                self.player.stats.height = value.and_then(Value::as_i64).unwrap_or(0);
            }
            "container-fps" => {
                self.player.stats.fps = value.and_then(Value::as_f64).unwrap_or(0.0);
            }
            "video-params/gamma" => {
                let gamma = value.and_then(Value::as_str).unwrap_or_default();
                self.player.hdr = matches!(gamma, "pq" | "hlg");
                self.player.stats.gamma = gamma.to_string();
            }
            "video-params/primaries" => {
                self.player.stats.primaries = value
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
            }
            "video-params/pixelformat" => {
                self.player.stats.pixel_format = value
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
            }
            "audio-codec-name" => {
                self.player.stats.audio_codec = value
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
            }
            "audio-params/channels" => {
                self.player.stats.audio_channels = value
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
            }
            "audio-out-params/format" => {
                self.player.stats.audio_out_format = value
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
            }
            _ => {}
        }
    }

    fn apply_mpv_event(&mut self, name: &str, data: Option<&Value>) {
        match name {
            "file-loaded" => {
                if let Some(ref rpc) = self.rpc {
                    let _ = rpc.send_tracks();
                    let _ = rpc.send_chapters();
                }
            }
            "end-file" => {
                if let Some(err) = data.and_then(|d| d.get("error")).and_then(Value::as_str) {
                    self.player.error = Some(err.to_string());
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
            ("material", Some("solid")) => self.prefs.material = Some(MaterialMode::Solid),
            ("material", Some("glass")) => self.prefs.material = Some(MaterialMode::Glass),
            ("theme", Some(val)) => {
                self.prefs.theme = val.to_string();
                exo_kit::set_theme_id(val);
            }
            ("motion", Some("on")) => {
                self.prefs.reduced_motion = true;
                exo_kit::set_motion_reduced(true);
            }
            ("motion", Some("off")) => {
                self.prefs.reduced_motion = false;
                exo_kit::set_motion_reduced(false);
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
            _ => {}
        }
    }

    pub fn demo_fixture(screen: &str) -> Self {
        let mut s = Self {
            host_connected: true,
            app_info: AppInfoReply {
                version: "2.0.0".into(),
                onboarded: true,
                whats_new_seen: Some("1.6.0".into()),
                account_offered: true,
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
            }),
            exo_account: ExoAccountInfo {
                enabled: true,
                signed_in: true,
                email: Some("alex@example.invalid".into()),
                account_id: Some("acct-demo-01".into()),
            },
            profile: ProfileState {
                enabled: true,
                display_name: Some("Alex".into()),
                handle: Some("alex".into()),
                bio: Some("4K HDR enthusiast".into()),
                ..Default::default()
            },
            ..Default::default()
        };

        let movies = vec![
            CatalogCard {
                id: "jf:movie-1".into(),
                kind: "movie".into(),
                name: "Solaris Drift".into(),
                description: Some(
                    "An orbital archivist intercepts a transmission from an uncharted deep-space observatory."
                        .into(),
                ),
                year: Some("2025".into()),
                runtime: Some("2 h 14 min".into()),
                imdb_rating: Some("8.4".into()),
                genres: vec!["Sci-Fi".into(), "Drama".into()],
                ..Default::default()
            },
            CatalogCard {
                id: "jf:movie-2".into(),
                kind: "movie".into(),
                name: "Nocturne Express".into(),
                description: Some(
                    "A sleeper train crosses a winter mountain pass carrying a sealed diplomatic case."
                        .into(),
                ),
                year: Some("2024".into()),
                runtime: Some("1 h 52 min".into()),
                imdb_rating: Some("7.9".into()),
                genres: vec!["Thriller".into(), "Mystery".into()],
                ..Default::default()
            },
            CatalogCard {
                id: "jf:movie-3".into(),
                kind: "movie".into(),
                name: "Glass Horizon".into(),
                description: Some(
                    "Architects racing to save a coastal city uncover an older blueprint beneath the bay."
                        .into(),
                ),
                year: Some("2026".into()),
                runtime: Some("2 h 03 min".into()),
                imdb_rating: Some("8.1".into()),
                genres: vec!["Drama".into()],
                ..Default::default()
            },
        ];

        let shows = vec![
            CatalogCard {
                id: "jf:show-1".into(),
                kind: "series".into(),
                name: "Meridian Station".into(),
                description: Some(
                    "Crew members aboard a polar relay station decode anomalous atmospheric echoes."
                        .into(),
                ),
                year: Some("2025".into()),
                runtime: Some("52 min".into()),
                imdb_rating: Some("8.7".into()),
                genres: vec!["Sci-Fi".into(), "Mystery".into()],
                ..Default::default()
            },
            CatalogCard {
                id: "jf:show-2".into(),
                kind: "series".into(),
                name: "Kyoto Rain".into(),
                description: Some(
                    "A young restorer inherits a century-old film archive hidden in a quiet neighborhood."
                        .into(),
                ),
                year: Some("2026".into()),
                runtime: Some("24 min".into()),
                imdb_rating: Some("8.9".into()),
                genres: vec!["Anime".into(), "Slice of Life".into()],
                ..Default::default()
            },
        ];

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

        s.library.watch = WatchData {
            continue_watching: vec![WatchEntry {
                pid: "jf:movie-1".into(),
                id: Some("jf:movie-1".into()),
                title: "Solaris Drift".into(),
                source: "jellyfin".into(),
                kind: Some("movie".into()),
                position: Some(WatchPosition {
                    ms: 2_820_000,
                    runtime: Some(8_040_000),
                    at: Some(1_764_400_000_000),
                }),
                ..Default::default()
            }],
            next_up: vec![WatchEntry {
                pid: "jf:ep-2".into(),
                id: Some("jf:ep-2".into()),
                show_id: Some("jf:show-1".into()),
                title: "Meridian Station · S1:E2 Whiteout".into(),
                source: "jellyfin".into(),
                kind: Some("series".into()),
                season: Some(1),
                episode: Some(2),
                ..Default::default()
            }],
            airing: vec![WatchEntry {
                pid: "jf:ep-3".into(),
                id: Some("jf:ep-3".into()),
                show_id: Some("jf:show-1".into()),
                title: "Meridian Station".into(),
                source: "jellyfin".into(),
                kind: Some("series".into()),
                season: Some(1),
                episode: Some(3),
                air_day: Some("Tomorrow".into()),
                air_time: Some("21:00".into()),
                ..Default::default()
            }],
            watchlist: vec![WatchEntry {
                pid: "jf:movie-2".into(),
                id: Some("jf:movie-2".into()),
                title: "Nocturne Express".into(),
                source: "jellyfin".into(),
                kind: Some("movie".into()),
                ..Default::default()
            }],
            history: vec![WatchEntry {
                pid: "jf:movie-3".into(),
                id: Some("jf:movie-3".into()),
                title: "Glass Horizon".into(),
                source: "jellyfin".into(),
                kind: Some("movie".into()),
                at: 1_764_300_000_000,
                ..Default::default()
            }],
            late: false,
        };

        s.library.detail = Some(TitleDetail {
            id: "jf:show-1".into(),
            kind: "series".into(),
            name: "Meridian Station".into(),
            description: Some(
                "Crew members aboard a polar relay station decode anomalous atmospheric echoes across the Arctic winter."
                    .into(),
            ),
            year: Some("2025".into()),
            runtime: Some("52 min".into()),
            imdb_rating: Some("8.7".into()),
            genres: vec!["Sci-Fi".into(), "Mystery".into()],
            saved: true,
            videos: vec![
                EpisodeItem {
                    id: "jf:ep-1".into(),
                    season: 1,
                    episode: 1,
                    name: Some("Signal Loss".into()),
                    overview: Some("The winter crew picks up an impossible telemetry burst.".into()),
                    watched_at: Some(1_764_300_000_000),
                    ..Default::default()
                },
                EpisodeItem {
                    id: "jf:ep-2".into(),
                    season: 1,
                    episode: 2,
                    name: Some("Whiteout".into()),
                    overview: Some("A geomagnetic storm cuts off external links for 48 hours.".into()),
                    position: Some(WatchPosition {
                        ms: 1_140_000,
                        runtime: Some(3_120_000),
                        at: Some(1_764_400_000_000),
                    }),
                    ..Default::default()
                },
            ],
            ..Default::default()
        });
        s.library.selected_season = 1;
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
                video_glass_ok: true,
            },
            anime: false,
            smooth: true,
            hdr: true,
            rtx_vsr: false,
            rtx_hdr: true,
            peek: PeekPreviewState::default(),
            skip_prompt: Some(SkipPromptState {
                label: "Skip intro".into(),
                target_time: 120.0,
            }),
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
            up_next_countdown: None,
            osd_visible: true,
            osd_last_activity: 0.0,
            tracks_menu_open: false,
            stats_open: false,
            glass_rects: Vec::new(),
            subtitle_lift: 96.0,
            error: None,
        };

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
            "settings" => s.route = Route::Settings,
            "settings-account" => {
                s.route = Route::Settings;
                s.settings_tab = SettingsTab::Account;
            }
            "profile" => s.route = Route::Profile,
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
                s.onboarding.visible = true;
                s.onboarding.step = OnboardingStep::Welcome;
            }
            "signin" => {
                s.route = Route::SignIn;
                s.jellyfin = None;
                s.app_info.server = false;
            }
            "search" => {
                s.route = Route::Home;
                s.search.open = true;
                s.search.query = "Solaris".into();
                s.search.results = movies;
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
    fn demo_fixtures_cover_all_screens() {
        for screen in [
            "home",
            "movies",
            "shows",
            "watch",
            "detail",
            "player",
            "settings",
            "profile",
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
        s.apply_host_message(HostMessage::Synced {
            items: vec![SyncItem {
                kind: "setting".into(),
                id: "material".into(),
                body: Some(serde_json::json!("solid")),
            }],
        });
        assert_eq!(s.prefs.material_mode(), MaterialMode::Solid);
        s.apply_host_message(HostMessage::Synced {
            items: vec![SyncItem {
                kind: "setting".into(),
                id: "theme".into(),
                body: Some(serde_json::json!("ember")),
            }],
        });
        assert_eq!(s.prefs.theme, "ember");
        assert_eq!(exo_kit::theme().id(), "ember");
        exo_kit::set_theme_id("black");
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
}
