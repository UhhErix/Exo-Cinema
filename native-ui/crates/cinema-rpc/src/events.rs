use crate::types::{AppInfoReply, MediaChapter, MediaTrack, SyncItem, TimingMark, WindowBounds};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HelloPayload {
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub tuning: Option<Value>,
    #[serde(default)]
    pub picture: Option<String>,
    #[serde(default)]
    pub motion: Option<String>,
    #[serde(default)]
    pub timings: Option<Value>,
    #[serde(default)]
    pub media: Option<String>,
    #[serde(default)]
    pub bounds: Option<WindowBounds>,
    #[serde(default)]
    pub fullscreen: Option<bool>,
    #[serde(default)]
    pub video_hwnd: Option<u64>,
    #[serde(default)]
    pub app: Option<AppInfoReply>,
    #[serde(default)]
    pub app_info: Option<AppInfoReply>,
}

impl HelloPayload {
    pub fn resolved_app_info(&self) -> Option<&AppInfoReply> {
        self.app_info.as_ref().or(self.app.as_ref())
    }

    pub fn tuning_summary(&self) -> Option<String> {
        let val = self.tuning.as_ref()?;
        if let Some(s) = val.as_str() {
            return (!s.is_empty()).then(|| s.to_string());
        }
        let obj = val.as_object()?;
        let gpu = obj.get("gpu").and_then(Value::as_str).unwrap_or_default();
        let vendor = obj
            .get("vendor")
            .and_then(Value::as_str)
            .unwrap_or_default();
        match (gpu.is_empty(), vendor.is_empty()) {
            (false, false) => Some(format!("{gpu} ({vendor})")),
            (false, true) => Some(gpu.to_string()),
            (true, false) => Some(vendor.to_string()),
            (true, true) => None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ReplyPayload {
    pub id: u32,
    pub ok: bool,
    #[serde(default)]
    pub data: Option<Value>,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PeekPayload {
    #[serde(default)]
    pub id: Option<u32>,
    #[serde(default)]
    pub t: Option<f64>,
    #[serde(default)]
    pub time: Option<f64>,
    #[serde(default)]
    pub at: Option<f64>,
    #[serde(default)]
    pub v: Option<i32>,
    #[serde(default)]
    pub none: Option<bool>,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub jpg: Option<String>,
}

impl PeekPayload {
    pub fn requested_time(&self) -> f64 {
        self.time.or(self.t).or(self.at).unwrap_or(0.0)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct UpdateProgressPayload {
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub percent: Option<i32>,
    #[serde(default)]
    pub message: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type")]
pub enum HostMessage {
    #[serde(rename = "hello")]
    Hello(Box<HelloPayload>),
    #[serde(rename = "reply")]
    Reply(ReplyPayload),
    #[serde(rename = "prop")]
    Prop { name: String, value: Option<Value> },
    #[serde(rename = "event")]
    Event { name: String, data: Option<Value> },
    #[serde(rename = "tracks")]
    Tracks { list: Vec<MediaTrack> },
    #[serde(rename = "chapters")]
    Chapters { list: Vec<MediaChapter> },
    #[serde(rename = "value")]
    Value { name: String, value: Option<String> },
    #[serde(rename = "peek")]
    Peek(PeekPayload),
    #[serde(rename = "picture")]
    Picture { text: String },
    #[serde(rename = "motion")]
    Motion { text: String },
    #[serde(rename = "playing")]
    Playing {
        title: Option<String>,
        started: Option<bool>,
    },
    #[serde(rename = "buffer")]
    Buffer { wait: f64, slow: bool, link: f64 },
    #[serde(rename = "timing")]
    Timing { timing: TimingMark },
    #[serde(rename = "video-glass")]
    VideoGlass { ok: bool },
    #[serde(rename = "fullscreen")]
    Fullscreen { on: bool },
    #[serde(rename = "update-progress")]
    UpdateProgress(UpdateProgressPayload),
    #[serde(rename = "synced")]
    Synced { items: Vec<SyncItem> },
    #[serde(rename = "watch-synced")]
    WatchSynced {},
    #[serde(rename = "media-key")]
    MediaKey { key: String },
    #[serde(rename = "game")]
    Game { on: bool },
    #[serde(rename = "streaming")]
    Streaming { on: bool },
    #[serde(rename = "activate")]
    Activate { media: Option<String> },
    #[serde(rename = "disconnected")]
    Disconnected {},
    #[serde(rename = "unknown")]
    Unknown { raw: Value },
}

impl<'de> Deserialize<'de> for HostMessage {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = Value::deserialize(deserializer)?;
        let kind = raw
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let parse_err = serde::de::Error::custom;
        match kind.as_str() {
            "hello" => serde_json::from_value(raw)
                .map(|p| HostMessage::Hello(Box::new(p)))
                .map_err(parse_err),
            "reply" => serde_json::from_value(raw)
                .map(HostMessage::Reply)
                .map_err(parse_err),
            "prop" => Ok(HostMessage::Prop {
                name: raw
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                value: raw.get("value").cloned(),
            }),
            "event" => Ok(HostMessage::Event {
                name: raw
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                data: raw.get("data").cloned(),
            }),
            "tracks" => {
                let list = raw
                    .get("list")
                    .cloned()
                    .map(serde_json::from_value)
                    .transpose()
                    .map_err(parse_err)?
                    .unwrap_or_default();
                Ok(HostMessage::Tracks { list })
            }
            "chapters" => {
                let list = raw
                    .get("list")
                    .cloned()
                    .map(serde_json::from_value)
                    .transpose()
                    .map_err(parse_err)?
                    .unwrap_or_default();
                Ok(HostMessage::Chapters { list })
            }
            "value" => Ok(HostMessage::Value {
                name: raw
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                value: raw.get("value").and_then(Value::as_str).map(str::to_string),
            }),
            "peek" => serde_json::from_value(raw)
                .map(HostMessage::Peek)
                .map_err(parse_err),
            "picture" => Ok(HostMessage::Picture {
                text: raw
                    .get("text")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
            }),
            "motion" => Ok(HostMessage::Motion {
                text: raw
                    .get("text")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
            }),
            "playing" => Ok(HostMessage::Playing {
                title: raw.get("title").and_then(Value::as_str).map(str::to_string),
                started: raw.get("started").and_then(Value::as_bool),
            }),
            "buffer" => Ok(HostMessage::Buffer {
                wait: raw.get("wait").and_then(Value::as_f64).unwrap_or(0.0),
                slow: raw.get("slow").and_then(Value::as_bool).unwrap_or(false),
                link: raw.get("link").and_then(Value::as_f64).unwrap_or(0.0),
            }),
            "timing" => {
                let timing = raw
                    .get("timing")
                    .cloned()
                    .map(serde_json::from_value)
                    .transpose()
                    .map_err(parse_err)?
                    .unwrap_or_default();
                Ok(HostMessage::Timing { timing })
            }
            "video-glass" => Ok(HostMessage::VideoGlass {
                ok: raw.get("ok").and_then(Value::as_bool).unwrap_or(true),
            }),
            "fullscreen" => Ok(HostMessage::Fullscreen {
                on: raw.get("on").and_then(Value::as_bool).unwrap_or(false),
            }),
            "update-progress" | "update" => serde_json::from_value(raw)
                .map(HostMessage::UpdateProgress)
                .map_err(parse_err),
            "synced" => {
                let items = raw
                    .get("items")
                    .cloned()
                    .map(serde_json::from_value)
                    .transpose()
                    .map_err(parse_err)?
                    .unwrap_or_default();
                Ok(HostMessage::Synced { items })
            }
            "watch-synced" => Ok(HostMessage::WatchSynced {}),
            "media-key" => Ok(HostMessage::MediaKey {
                key: raw
                    .get("key")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
            }),
            "game" => Ok(HostMessage::Game {
                on: raw.get("on").and_then(Value::as_bool).unwrap_or(false),
            }),
            "streaming" => Ok(HostMessage::Streaming {
                on: raw.get("on").and_then(Value::as_bool).unwrap_or(false),
            }),
            "disconnected" => Ok(HostMessage::Disconnected {}),
            "activate" => Ok(HostMessage::Activate {
                media: raw.get("media").and_then(Value::as_str).map(str::to_string),
            }),
            _ => Ok(HostMessage::Unknown { raw }),
        }
    }
}
