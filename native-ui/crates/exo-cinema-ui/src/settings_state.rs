use crate::state::SettingsTab;
use cinema_rpc::{DeleteDataReply, JellyfinAccount, WhatsSentReply};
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
    pub cache_bytes: Option<i64>,
    pub cache_requested: bool,
    pub cache_note: Option<String>,
    pub update_note: Option<String>,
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

fn apply_server_connected(u: &mut SettingsUi, res: Result<JellyfinAccount, String>) {
    u.server_busy = false;
    match res {
        Ok(acct) => {
            u.server_error = None;
            u.server_note = Some(format!("Connected to {}.", acct.server_name));
        }
        Err(err) => {
            u.server_note = None;
            u.server_error = Some(err);
        }
    }
}

fn apply_server_signed_out(u: &mut SettingsUi) {
    u.server_busy = false;
    u.server_error = None;
    u.server_note = Some("Signed out of Jellyfin.".into());
}

pub(crate) fn pending() -> bool {
    EVENTS.lock().is_ok_and(|events| !events.is_empty())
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
                    u.cache_bytes = Some(bytes);
                    u.cache_note = note;
                }
                SettingsEvent::ServerConnected(res) => apply_server_connected(u, res),
                SettingsEvent::ServerSignedOut => apply_server_signed_out(u),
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
                            u.cache_bytes = Some(0);
                            u.cache_note = None;
                            u.cache_requested = false;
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
        row: "server-address",
        label: "Server",
        tab: SettingsTab::Server,
        keywords: &["server", "address", "url", "host", "jellyfin"],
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
        row: "about-whats-new",
        label: "What's new",
        tab: SettingsTab::About,
        keywords: &["whats new", "release", "notes", "changelog", "version"],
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

static SETTINGS_SEARCH_INDEX: LazyLock<Vec<(&'static SettingsEntry, String, String)>> =
    LazyLock::new(|| {
        SETTINGS_INDEX
            .iter()
            .map(|entry| {
                let label_lower = entry.label.to_lowercase();
                let mut hay = format!("{label_lower} {}", entry.page_label().to_lowercase());
                for kw in entry.keywords {
                    hay.push(' ');
                    hay.push_str(&kw.to_lowercase());
                }
                (entry, label_lower, hay)
            })
            .collect()
    });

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
    let mut hits: Vec<(&'static SettingsEntry, u8)> = SETTINGS_SEARCH_INDEX
        .iter()
        .filter(|(_, _, hay)| tokens.iter().all(|tok| hay.contains(tok)))
        .map(|(entry, label_lower, _)| {
            let rank = if label_lower.starts_with(&joined) {
                0u8
            } else if label_lower.contains(&joined) {
                1u8
            } else {
                2u8
            };
            (*entry, rank)
        })
        .collect();
    hits.sort_by_key(|(_, rank)| *rank);
    hits.into_iter().map(|(entry, _)| entry).collect()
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
    fn a_failed_reconnect_drops_the_checking_note_and_signing_out_drops_a_stale_error() {
        let mut u = SettingsUi {
            server_busy: true,
            server_note: Some("Checking the server…".into()),
            ..Default::default()
        };
        apply_server_connected(&mut u, Err("The server did not answer.".into()));
        assert!(!u.server_busy);
        assert_eq!(u.server_note, None);
        assert_eq!(
            u.server_error.as_deref(),
            Some("The server did not answer.")
        );

        u.server_busy = true;
        u.server_note = Some("Checking the server…".into());
        apply_server_connected(
            &mut u,
            Ok(JellyfinAccount {
                server_name: "Home Cinema".into(),
                ..Default::default()
            }),
        );
        assert_eq!(u.server_error, None);
        assert_eq!(u.server_note.as_deref(), Some("Connected to Home Cinema."));

        u.server_error = Some("The server did not answer.".into());
        apply_server_signed_out(&mut u);
        assert!(!u.server_busy);
        assert_eq!(u.server_error, None);
        assert_eq!(u.server_note.as_deref(), Some("Signed out of Jellyfin."));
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
