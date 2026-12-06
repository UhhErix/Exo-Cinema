use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

fn deserialize_null_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    T: Default + Deserialize<'de>,
    D: Deserializer<'de>,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ViewportRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub scale: f64,
    pub playing: bool,
    pub visible: bool,
    pub minimized: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct GlassRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub r: f64,
    pub k: i32,
    pub a: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SyncItem {
    #[serde(rename = "type")]
    pub kind: String,
    pub id: String,
    pub body: Option<Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MediaInfo {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub off: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd")]
pub enum UiMessage {
    #[serde(rename = "ready")]
    Ready { hwnd: u64 },
    #[serde(rename = "viewport")]
    Viewport {
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        scale: f64,
        playing: bool,
        visible: bool,
        minimized: bool,
    },
    #[serde(rename = "heartbeat")]
    Heartbeat {},
    #[serde(rename = "mark")]
    Mark { what: String },
    #[serde(rename = "toggle-pause")]
    TogglePause {},
    #[serde(rename = "seek")]
    Seek {
        to: f64,
        #[serde(skip_serializing_if = "Option::is_none")]
        mode: Option<String>,
    },
    #[serde(rename = "set")]
    Set { name: String, value: String },
    #[serde(rename = "command")]
    Command { args: Vec<String> },
    #[serde(rename = "load")]
    Load { url: String },
    #[serde(rename = "tracks")]
    Tracks {},
    #[serde(rename = "chapters")]
    Chapters {},
    #[serde(rename = "get")]
    Get { name: String },
    #[serde(rename = "fullscreen")]
    Fullscreen { on: bool },
    #[serde(rename = "glass")]
    Glass {
        rects: Vec<GlassRect>,
        shapes: Vec<GlassRect>,
        scale: f64,
        lift: f64,
    },
    #[serde(rename = "peek")]
    Peek {
        t: f64,
        w: i32,
        h: i32,
        #[serde(skip_serializing_if = "Option::is_none")]
        d: Option<f64>,
        #[serde(skip_serializing_if = "Option::is_none")]
        v: Option<i32>,
    },
    #[serde(rename = "peek-ahead")]
    PeekAhead {
        d: f64,
        step: f64,
        w: i32,
        h: i32,
        #[serde(skip_serializing_if = "Option::is_none")]
        v: Option<i32>,
    },
    #[serde(rename = "seek-intent")]
    SeekIntent { t: f64 },
    #[serde(rename = "anime")]
    Anime { on: bool },
    #[serde(rename = "smooth")]
    Smooth { on: bool },
    #[serde(rename = "media")]
    Media {
        #[serde(skip_serializing_if = "Option::is_none")]
        off: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")]
        next: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        subtitle: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        image: Option<String>,
    },
    #[serde(rename = "sync-put")]
    SyncPut {
        #[serde(rename = "syncType")]
        sync_type: String,
        #[serde(rename = "itemType")]
        item_type: String,
        id: String,
        body: Option<Value>,
    },
    #[serde(rename = "sync-seed")]
    SyncSeed { items: Vec<SyncItem> },
    #[serde(rename = "open-url")]
    OpenUrl { url: String },
    #[serde(rename = "jf")]
    Jf {
        id: u32,
        op: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        args: Option<Value>,
    },
    #[serde(rename = "app")]
    App {
        id: u32,
        op: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        args: Option<Value>,
    },
}

impl UiMessage {
    pub fn viewport(rect: ViewportRect) -> Self {
        Self::Viewport {
            x: rect.x,
            y: rect.y,
            w: rect.w,
            h: rect.h,
            scale: rect.scale,
            playing: rect.playing,
            visible: rect.visible,
            minimized: rect.minimized,
        }
    }

    pub fn glass(rects: Vec<GlassRect>, scale: f64, lift: f64) -> Self {
        let shapes = rects.clone();
        Self::Glass {
            rects,
            shapes,
            scale,
            lift,
        }
    }

    pub fn media(info: MediaInfo) -> Self {
        Self::Media {
            off: info.off,
            next: info.next,
            title: info.title,
            subtitle: info.subtitle,
            image: info.image,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowBounds {
    #[serde(default)]
    pub x: i32,
    #[serde(default)]
    pub y: i32,
    #[serde(default, alias = "w")]
    pub width: i32,
    #[serde(default, alias = "h")]
    pub height: i32,
    #[serde(default)]
    pub maximized: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateState {
    #[serde(default)]
    pub latest: Option<String>,
    #[serde(default)]
    pub notes: Option<Value>,
    #[serde(default)]
    pub installable: bool,
    #[serde(default)]
    pub offer: bool,
    #[serde(default)]
    pub retry: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfoReply {
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub onboarded: bool,
    #[serde(default)]
    pub whats_new_seen: Option<String>,
    #[serde(default)]
    pub account_offered: bool,
    #[serde(default)]
    pub server: bool,
    #[serde(default)]
    pub update: Option<UpdateState>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RowDef {
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub room: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchPosition {
    #[serde(default)]
    pub ms: i64,
    #[serde(default)]
    pub runtime: Option<i64>,
    #[serde(default)]
    pub at: Option<i64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogCard {
    #[serde(default)]
    pub id: String,
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub poster: Option<String>,
    #[serde(default)]
    pub background: Option<String>,
    #[serde(default)]
    pub logo: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub year: Option<String>,
    #[serde(default)]
    pub runtime: Option<String>,
    #[serde(default)]
    pub imdb_rating: Option<String>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub genres: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchEntry {
    #[serde(default)]
    pub pid: String,
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub show_id: Option<String>,
    #[serde(default)]
    pub at: i64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub source: String,
    #[serde(rename = "type", default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub poster: Option<String>,
    #[serde(default)]
    pub background: Option<String>,
    #[serde(default)]
    pub logo: Option<String>,
    #[serde(default)]
    pub thumbnail: Option<String>,
    #[serde(default)]
    pub season: Option<i32>,
    #[serde(default)]
    pub episode: Option<i32>,
    #[serde(default)]
    pub air_day: Option<String>,
    #[serde(default)]
    pub air_time: Option<String>,
    #[serde(default)]
    pub position: Option<WatchPosition>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchData {
    #[serde(rename = "continue", default)]
    pub continue_watching: Vec<WatchEntry>,
    #[serde(default)]
    pub next_up: Vec<WatchEntry>,
    #[serde(default)]
    pub airing: Vec<WatchEntry>,
    #[serde(default)]
    pub watchlist: Vec<WatchEntry>,
    #[serde(default)]
    pub history: Vec<WatchEntry>,
    #[serde(default)]
    pub late: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EpisodeItem {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub season: i32,
    #[serde(default)]
    pub episode: i32,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub overview: Option<String>,
    #[serde(default)]
    pub thumbnail: Option<String>,
    #[serde(default)]
    pub released: Option<String>,
    #[serde(default)]
    pub watched_at: Option<i64>,
    #[serde(default)]
    pub position: Option<WatchPosition>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TitleDetail {
    #[serde(default)]
    pub id: String,
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub poster: Option<String>,
    #[serde(default)]
    pub background: Option<String>,
    #[serde(default)]
    pub logo: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub year: Option<String>,
    #[serde(default)]
    pub runtime: Option<String>,
    #[serde(default)]
    pub imdb_rating: Option<String>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub genres: Vec<String>,
    #[serde(default)]
    pub saved: bool,
    #[serde(default)]
    pub watched_at: Option<i64>,
    #[serde(default)]
    pub position: Option<WatchPosition>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub videos: Vec<EpisodeItem>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaVersion {
    #[serde(default)]
    pub id: i32,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub best: bool,
    #[serde(default)]
    pub size: Option<i64>,
    #[serde(default)]
    pub bitrate: Option<i64>,
    #[serde(default)]
    pub height: Option<i32>,
    #[serde(default)]
    pub video_codec: Option<String>,
    #[serde(default)]
    pub range: Option<String>,
    #[serde(default)]
    pub audio_codec: Option<String>,
    #[serde(default)]
    pub channels: Option<i32>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayItemMeta {
    #[serde(default)]
    pub id: String,
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub show_name: Option<String>,
    #[serde(default)]
    pub show_id: Option<String>,
    #[serde(default)]
    pub season: Option<i32>,
    #[serde(default)]
    pub episode: Option<i32>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub genres: Vec<String>,
    #[serde(default)]
    pub country: Option<String>,
    #[serde(default)]
    pub poster: Option<String>,
    #[serde(default)]
    pub background: Option<String>,
    #[serde(default)]
    pub logo: Option<String>,
    #[serde(default)]
    pub thumbnail: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayResult {
    pub item: PlayItemMeta,
    #[serde(default)]
    pub start: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NextEpisode {
    #[serde(default)]
    pub id: String,
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub season: i32,
    #[serde(default)]
    pub episode: i32,
    #[serde(default)]
    pub thumbnail: Option<String>,
    #[serde(default)]
    pub show_name: Option<String>,
    #[serde(default)]
    pub show_id: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JellyfinAccount {
    #[serde(default)]
    pub server: String,
    #[serde(default)]
    pub host: String,
    #[serde(default)]
    pub server_name: String,
    #[serde(default)]
    pub user_name: String,
    #[serde(default)]
    pub encrypted: bool,
    #[serde(default)]
    pub offline: bool,
    #[serde(default)]
    pub expired: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CacheBytes {
    #[serde(default)]
    pub bytes: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtFetchResult {
    #[serde(default)]
    pub path: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchedResult {
    #[serde(default)]
    pub watched: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedResult {
    #[serde(default)]
    pub saved: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExoAccountInfo {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub signed_in: bool,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub account_id: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountOutcome {
    #[serde(default)]
    pub ok: bool,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub offline: bool,
    #[serde(default)]
    pub retry_after: Option<i64>,
    #[serde(default)]
    pub recovery_code: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountSyncStatus {
    #[serde(default)]
    pub state: Option<String>,
    #[serde(default)]
    pub last_sync_at: Option<i64>,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountExportResult {
    #[serde(default)]
    pub ok: bool,
    #[serde(default)]
    pub cancelled: bool,
    #[serde(default)]
    pub message: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogsReply {
    #[serde(default)]
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileState {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub handle: Option<String>,
    #[serde(default)]
    pub bio: Option<String>,
    #[serde(default)]
    pub avatar_path: Option<String>,
    #[serde(default)]
    pub banner_path: Option<String>,
    #[serde(default)]
    pub accent: Option<String>,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileAvatarPath {
    #[serde(default)]
    pub path: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaTrack {
    #[serde(
        rename = "type",
        default,
        deserialize_with = "deserialize_null_default"
    )]
    pub kind: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub id: String,
    #[serde(default)]
    pub lang: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub codec: Option<String>,
    #[serde(default)]
    pub selected: bool,
    #[serde(default)]
    pub external: bool,
    #[serde(default)]
    pub forced: bool,
    #[serde(default)]
    pub channels: Option<String>,
    #[serde(default)]
    pub profile: Option<String>,
    #[serde(default)]
    pub is_default: bool,
    #[serde(default)]
    pub hearing: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MediaChapter {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub time: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TimingMark {
    #[serde(default)]
    pub what: String,
    #[serde(default)]
    pub ms: f64,
}
