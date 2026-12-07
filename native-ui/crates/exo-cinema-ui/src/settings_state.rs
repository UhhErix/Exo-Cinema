use crate::settings::format_bytes;
use crate::state::SettingsTab;
use cinema_rpc::{DeleteDataReply, JellyfinAccount, UpdateState, WhatsSentReply};
use rune::Waker;
use std::cell::RefCell;
use std::sync::{LazyLock, Mutex};

#[derive(Default)]
pub struct SettingsUi {
    pub volume_dragging: bool,
    pub details_copied: bool,
    pub server_busy: bool,
    pub server_note: Option<String>,
    pub server_error: Option<String>,
    pub cache_busy: bool,
    pub cache_note: Option<String>,
    pub update_note: Option<String>,
    pub update_busy: bool,
    pub sent_open: bool,
    pub sent_loading: bool,
    pub sent_pending: Vec<String>,
    pub sent_sent: Vec<String>,
    pub sent_error: Option<String>,
    pub confirming_delete: bool,
    pub delete_busy: bool,
    pub delete_note: Option<String>,
    pub reveal: Option<String>,
}

thread_local! {
    static UI: RefCell<SettingsUi> = RefCell::new(SettingsUi::default());
}

pub fn ui<R>(f: impl FnOnce(&mut SettingsUi) -> R) -> R {
    UI.with(|cell| f(&mut cell.borrow_mut()))
}

pub enum SettingsEvent {
    CacheBytes(i64, Option<String>),
    ServerConnected(Result<JellyfinAccount, String>),
    ServerSignedOut,
    UpdateChecked(Result<UpdateState, String>),
    UpdateInstallFailed(String),
    SentLoaded(Result<WhatsSentReply, String>),
    DataDeleted(Result<DeleteDataReply, String>),
}

static EVENTS: LazyLock<Mutex<Vec<SettingsEvent>>> = LazyLock::new(|| Mutex::new(Vec::new()));

pub fn push_event(ev: SettingsEvent, waker: Option<Waker>) {
    if let Ok(mut q) = EVENTS.lock() {
        q.push(ev);
    }
    if let Some(w) = waker {
        w();
    }
}

pub fn drain() {
    let items: Vec<SettingsEvent> = match EVENTS.lock() {
        Ok(mut q) => q.drain(..).collect(),
        Err(_) => return,
    };
    if items.is_empty() {
        return;
    }
    ui(|u| {
        for ev in items {
            match ev {
                SettingsEvent::CacheBytes(bytes, note) => {
                    u.cache_busy = false;
                    u.cache_note = note.or_else(|| Some(format_bytes(bytes)));
                }
                SettingsEvent::ServerConnected(res) => {
                    u.server_busy = false;
                    match res {
                        Ok(acct) => {
                            u.server_error = None;
                            u.server_note = Some(format!("Connected to {}.", acct.server_name));
                        }
                        Err(err) => u.server_error = Some(err),
                    }
                }
                SettingsEvent::ServerSignedOut => {
                    u.server_busy = false;
                    u.server_note = Some("Signed out of Jellyfin.".into());
                }
                SettingsEvent::UpdateChecked(res) => {
                    u.update_busy = false;
                    u.update_note = match res {
                        Ok(upd) => match upd.latest {
                            Some(ver) => Some(format!("Version {ver} is available.")),
                            None => Some("Up to date.".into()),
                        },
                        Err(err) => Some(err),
                    };
                }
                SettingsEvent::UpdateInstallFailed(err) => u.update_note = Some(err),
                SettingsEvent::SentLoaded(res) => {
                    u.sent_loading = false;
                    match res {
                        Ok(reply) => {
                            u.sent_error = None;
                            u.sent_pending = reply.pending;
                            u.sent_sent = reply.sent;
                        }
                        Err(err) => u.sent_error = Some(err),
                    }
                }
                SettingsEvent::DataDeleted(res) => {
                    u.delete_busy = false;
                    u.confirming_delete = false;
                    match res {
                        Ok(reply) => {
                            let removed = if reply.removed.is_empty() {
                                "Nothing was left to delete.".to_string()
                            } else {
                                reply.message
                            };
                            u.delete_note = Some(removed);
                            u.sent_pending.clear();
                            u.sent_sent.clear();
                        }
                        Err(err) => u.delete_note = Some(err),
                    }
                }
            }
        }
    });
}

pub struct SettingsEntry {
    pub row: &'static str,
    pub label: &'static str,
    pub tab: SettingsTab,
    pub keywords: &'static [&'static str],
}

impl SettingsEntry {
    pub fn page_label(&self) -> &'static str {
        page_label(self.tab)
    }

    pub fn reveal_key(&self) -> String {
        format!("{}-label", self.row)
    }
}

pub fn page_label(tab: SettingsTab) -> &'static str {
    match tab {
        SettingsTab::General => "General",
        SettingsTab::Playback => "Playback",
        SettingsTab::Server => "Server",
        SettingsTab::About => "About and privacy",
    }
}

pub const SETTINGS_INDEX: &[SettingsEntry] = &[
    SettingsEntry {
        row: "general-reduce-motion",
        label: "Reduce motion",
        tab: SettingsTab::General,
        keywords: &["animation", "animations", "motion", "spring", "transitions"],
    },
    SettingsEntry {
        row: "general-version",
        label: "Pick a version",
        tab: SettingsTab::General,
        keywords: &["version", "versions", "best", "ask", "stream"],
    },
    SettingsEntry {
        row: "general-setup",
        label: "Setup",
        tab: SettingsTab::General,
        keywords: &["setup", "first run", "wizard", "jellyfin", "sign in"],
    },
    SettingsEntry {
        row: "general-cache",
        label: "Artwork cache",
        tab: SettingsTab::General,
        keywords: &["cache", "storage", "posters", "pictures", "clear", "disk"],
    },
    SettingsEntry {
        row: "playback-decoder",
        label: "Decoder",
        tab: SettingsTab::Playback,
        keywords: &["hardware", "software", "decoding", "video"],
    },
    SettingsEntry {
        row: "playback-hdr",
        label: "HDR",
        tab: SettingsTab::Playback,
        keywords: &["hdr", "picture", "screen", "tone mapping"],
    },
    SettingsEntry {
        row: "playback-rtx-vsr",
        label: "RTX upscaling",
        tab: SettingsTab::Playback,
        keywords: &["rtx", "upscaling", "nvidia", "super resolution"],
    },
    SettingsEntry {
        row: "playback-rtx-hdr",
        label: "RTX Video HDR",
        tab: SettingsTab::Playback,
        keywords: &["rtx", "hdr", "nvidia"],
    },
    SettingsEntry {
        row: "playback-anime",
        label: "Sharpen anime",
        tab: SettingsTab::Playback,
        keywords: &["anime", "artcnn", "upscaling", "sharpen"],
    },
    SettingsEntry {
        row: "playback-smooth",
        label: "Smooth motion",
        tab: SettingsTab::Playback,
        keywords: &["smooth", "motion", "frame", "judder", "24 fps"],
    },
    SettingsEntry {
        row: "playback-next-episode",
        label: "Play next episode",
        tab: SettingsTab::Playback,
        keywords: &["autoplay", "next", "episode", "shows"],
    },
    SettingsEntry {
        row: "playback-volume",
        label: "Volume",
        tab: SettingsTab::Playback,
        keywords: &["volume", "sound", "audio", "loudness"],
    },
    SettingsEntry {
        row: "playback-muted",
        label: "Start muted",
        tab: SettingsTab::Playback,
        keywords: &["mute", "muted", "sound", "audio"],
    },
    SettingsEntry {
        row: "server-connection",
        label: "Connection",
        tab: SettingsTab::Server,
        keywords: &["server", "jellyfin", "reconnect", "sign out", "connect"],
    },
    SettingsEntry {
        row: "server-account",
        label: "Signed in as",
        tab: SettingsTab::Server,
        keywords: &["account", "sign in", "user", "jellyfin"],
    },
    SettingsEntry {
        row: "about-updates",
        label: "Updates",
        tab: SettingsTab::About,
        keywords: &["update", "version", "new", "install"],
    },
    SettingsEntry {
        row: "about-details",
        label: "Version details",
        tab: SettingsTab::About,
        keywords: &["version", "copy", "details"],
    },
    SettingsEntry {
        row: "about-licences",
        label: "Licenses and source",
        tab: SettingsTab::About,
        keywords: &["licenses", "source", "code", "open source"],
    },
    SettingsEntry {
        row: "about-help",
        label: "Help",
        tab: SettingsTab::About,
        keywords: &["help", "problem", "report", "support"],
    },
    SettingsEntry {
        row: "about-privacy-crash",
        label: "Crash reports",
        tab: SettingsTab::About,
        keywords: &["privacy", "crash", "reports", "diagnostics"],
    },
    SettingsEntry {
        row: "about-privacy-logs",
        label: "Diagnostic logs",
        tab: SettingsTab::About,
        keywords: &["privacy", "logs", "diagnostics"],
    },
    SettingsEntry {
        row: "about-privacy-sent",
        label: "What's sent",
        tab: SettingsTab::About,
        keywords: &["privacy", "sent", "reports"],
    },
    SettingsEntry {
        row: "about-privacy-delete",
        label: "Delete my data",
        tab: SettingsTab::About,
        keywords: &["privacy", "delete", "data", "remove"],
    },
    SettingsEntry {
        row: "about-privacy-policy",
        label: "Privacy policy",
        tab: SettingsTab::About,
        keywords: &["privacy", "policy", "statement"],
    },
];

pub fn search_settings(query: &str) -> Vec<&'static SettingsEntry> {
    let tokens: Vec<String> = query
        .split_whitespace()
        .map(str::to_lowercase)
        .filter(|t| !t.is_empty())
        .collect();
    if tokens.is_empty() {
        return Vec::new();
    }
    let joined = tokens.join(" ");
    let mut hits: Vec<&'static SettingsEntry> = SETTINGS_INDEX
        .iter()
        .filter(|entry| {
            let mut hay = format!("{} {}", entry.label, entry.page_label()).to_lowercase();
            for kw in entry.keywords {
                hay.push(' ');
                hay.push_str(&kw.to_lowercase());
            }
            tokens.iter().all(|tok| hay.contains(tok))
        })
        .collect();
    hits.sort_by_key(|entry| {
        let lower = entry.label.to_lowercase();
        if lower.starts_with(&joined) {
            0u8
        } else if lower.contains(&joined) {
            1u8
        } else {
            2u8
        }
    });
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_finds_a_setting_by_its_words_and_page() {
        assert_eq!(
            search_settings("motion")
                .iter()
                .map(|e| e.label)
                .collect::<Vec<_>>(),
            vec!["Reduce motion", "Smooth motion"]
        );
        assert_eq!(
            search_settings("privacy crash").first().map(|e| e.label),
            Some("Crash reports")
        );
        assert_eq!(
            search_settings("playback volume").first().map(|e| e.label),
            Some("Volume")
        );
    }

    #[test]
    fn search_ignores_case_blanks_and_nonsense() {
        assert!(search_settings("   ").is_empty());
        assert!(search_settings("nonsense words").is_empty());
        assert_eq!(search_settings("HDR").first().map(|e| e.label), Some("HDR"));
    }

    #[test]
    fn every_indexed_row_sits_on_its_own_page() {
        for entry in SETTINGS_INDEX {
            assert!(entry.row.starts_with(match entry.tab {
                SettingsTab::General => "general-",
                SettingsTab::Playback => "playback-",
                SettingsTab::Server => "server-",
                SettingsTab::About => "about-",
            }));
            assert_eq!(entry.reveal_key(), format!("{}-label", entry.row));
            assert!(!entry.page_label().is_empty());
        }
    }
}
