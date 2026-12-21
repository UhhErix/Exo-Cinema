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
        let Value::Object(mut fields) = raw else {
            return Ok(HostMessage::Unknown { raw });
        };
        let type_value = fields.remove("type");
        let kind = match &type_value {
            Some(Value::String(s)) => s.clone(),
            _ => String::new(),
        };
        let parse_err = serde::de::Error::custom;
        match kind.as_str() {
            "hello" => serde_json::from_value(Value::Object(fields))
                .map(|p| HostMessage::Hello(Box::new(p)))
                .map_err(parse_err),
            "reply" => serde_json::from_value(Value::Object(fields))
                .map(HostMessage::Reply)
                .map_err(parse_err),
            "prop" => Ok(HostMessage::Prop {
                name: take_string(&mut fields, "name"),
                value: fields.remove("value"),
            }),
            "event" => Ok(HostMessage::Event {
                name: take_string(&mut fields, "name"),
                data: fields.remove("data"),
            }),
            "tracks" => Ok(HostMessage::Tracks {
                list: take_typed(&mut fields, "list").map_err(parse_err)?,
            }),
            "chapters" => Ok(HostMessage::Chapters {
                list: take_typed(&mut fields, "list").map_err(parse_err)?,
            }),
            "value" => Ok(HostMessage::Value {
                name: take_string(&mut fields, "name"),
                value: take_opt_string(&mut fields, "value"),
            }),
            "peek" => serde_json::from_value(Value::Object(fields))
                .map(HostMessage::Peek)
                .map_err(parse_err),
            "picture" => Ok(HostMessage::Picture {
                text: take_string(&mut fields, "text"),
            }),
            "motion" => Ok(HostMessage::Motion {
                text: take_string(&mut fields, "text"),
            }),
            "playing" => Ok(HostMessage::Playing {
                title: take_opt_string(&mut fields, "title"),
                started: take_opt_bool(&mut fields, "started"),
            }),
            "buffer" => Ok(HostMessage::Buffer {
                wait: take_f64(&mut fields, "wait"),
                slow: take_bool(&mut fields, "slow", false),
                link: take_f64(&mut fields, "link"),
            }),
            "timing" => Ok(HostMessage::Timing {
                timing: take_typed(&mut fields, "timing").map_err(parse_err)?,
            }),
            "video-glass" => Ok(HostMessage::VideoGlass {
                ok: take_bool(&mut fields, "ok", true),
            }),
            "fullscreen" => Ok(HostMessage::Fullscreen {
                on: take_bool(&mut fields, "on", false),
            }),
            "update-progress" | "update" => serde_json::from_value(Value::Object(fields))
                .map(HostMessage::UpdateProgress)
                .map_err(parse_err),
            "synced" => Ok(HostMessage::Synced {
                items: take_typed(&mut fields, "items").map_err(parse_err)?,
            }),
            "media-key" => Ok(HostMessage::MediaKey {
                key: take_string(&mut fields, "key"),
            }),
            "game" => Ok(HostMessage::Game {
                on: take_bool(&mut fields, "on", false),
            }),
            "streaming" => Ok(HostMessage::Streaming {
                on: take_bool(&mut fields, "on", false),
            }),
            "disconnected" => Ok(HostMessage::Disconnected {}),
            "activate" => Ok(HostMessage::Activate {
                media: take_opt_string(&mut fields, "media"),
            }),
            _ => {
                if let Some(value) = type_value {
                    fields.insert("type".into(), value);
                }
                Ok(HostMessage::Unknown {
                    raw: Value::Object(fields),
                })
            }
        }
    }
}

fn take_string(fields: &mut serde_json::Map<String, Value>, key: &str) -> String {
    match fields.remove(key) {
        Some(Value::String(s)) => s,
        _ => String::new(),
    }
}

fn take_opt_string(fields: &mut serde_json::Map<String, Value>, key: &str) -> Option<String> {
    match fields.remove(key) {
        Some(Value::String(s)) => Some(s),
        _ => None,
    }
}

fn take_bool(fields: &mut serde_json::Map<String, Value>, key: &str, default: bool) -> bool {
    match fields.remove(key) {
        Some(Value::Bool(b)) => b,
        _ => default,
    }
}

fn take_opt_bool(fields: &mut serde_json::Map<String, Value>, key: &str) -> Option<bool> {
    match fields.remove(key) {
        Some(Value::Bool(b)) => Some(b),
        _ => None,
    }
}

fn take_f64(fields: &mut serde_json::Map<String, Value>, key: &str) -> f64 {
    match fields.remove(key) {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        _ => 0.0,
    }
}

fn take_typed<T>(
    fields: &mut serde_json::Map<String, Value>,
    key: &str,
) -> Result<T, serde_json::Error>
where
    T: serde::de::DeserializeOwned + Default,
{
    match fields.remove(key) {
        Some(value) => serde_json::from_value(value),
        None => Ok(T::default()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moved_payloads_keep_their_values() {
        let prop: HostMessage =
            serde_json::from_str(r#"{"type":"prop","name":"volume","value":{"level":[1,2,3]}}"#)
                .unwrap();
        assert_eq!(
            prop,
            HostMessage::Prop {
                name: "volume".into(),
                value: Some(serde_json::json!({"level": [1, 2, 3]})),
            }
        );

        let event: HostMessage =
            serde_json::from_str(r#"{"type":"event","name":"tick","data":"payload"}"#).unwrap();
        assert_eq!(
            event,
            HostMessage::Event {
                name: "tick".into(),
                data: Some(Value::String("payload".into())),
            }
        );

        let synced: HostMessage = serde_json::from_str(
            r#"{"type":"synced","items":[{"type":"setting","id":"motion","body":"on"}]}"#,
        )
        .unwrap();
        match synced {
            HostMessage::Synced { items } => {
                assert_eq!(items.len(), 1);
                assert_eq!(items[0].kind, "setting");
                assert_eq!(items[0].id, "motion");
            }
            other => panic!("unexpected {other:?}"),
        }

        let timing: HostMessage =
            serde_json::from_str(r#"{"type":"timing","timing":{"what":"seek","ms":12.5}}"#)
                .unwrap();
        assert_eq!(
            timing,
            HostMessage::Timing {
                timing: TimingMark {
                    what: "seek".into(),
                    ms: 12.5,
                },
            }
        );
    }

    #[test]
    fn unknown_and_non_object_messages_stay_intact() {
        let unknown: HostMessage =
            serde_json::from_str(r#"{"type":"future-message","foo":1}"#).unwrap();
        match unknown {
            HostMessage::Unknown { raw } => {
                assert_eq!(raw["type"], Value::String("future-message".into()));
                assert_eq!(raw["foo"], serde_json::json!(1));
            }
            other => panic!("unexpected {other:?}"),
        }

        let untyped: HostMessage = serde_json::from_str(r#"{"foo":1}"#).unwrap();
        assert_eq!(
            untyped,
            HostMessage::Unknown {
                raw: serde_json::json!({"foo": 1}),
            }
        );

        let numeric: HostMessage = serde_json::from_str(r#"{"type":123,"foo":1}"#).unwrap();
        assert_eq!(
            numeric,
            HostMessage::Unknown {
                raw: serde_json::json!({"type": 123, "foo": 1}),
            }
        );

        let scalar: HostMessage = serde_json::from_str(r#""just a string""#).unwrap();
        assert_eq!(
            scalar,
            HostMessage::Unknown {
                raw: Value::String("just a string".into()),
            }
        );
    }
}
