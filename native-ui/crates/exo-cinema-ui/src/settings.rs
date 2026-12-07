use crate::form_field::{FieldSpec, apply_field_edit, interactive_field};
use crate::settings_privacy::privacy_section;
use crate::settings_shell::{
    Choice, Group, choice_row, controls, group, keyed_row, nav_item, nav_list, pane, search_field,
    sidebar, slider_control, stack, toggle_row, value_text,
};
use crate::settings_state::{
    SettingsEntry, SettingsEvent, drain, page_label, push_event, search_settings, ui,
};
use crate::state::{AppState, OnboardingStep, Route, SettingsTab, SourcePickMode};
use cinema_rpc::SyncItem;
use exo_kit::{
    Btn, FG, IconBtn, SETTINGS_SLIDER_W, fg_secondary, fg_tertiary, icon_chevron_right, icon_close,
    icon_copy, icon_external, icon_info, icon_info_filled, icon_play, icon_server,
    icon_server_filled, icon_sliders, icon_sliders_filled, icon_sparkles, icon_trash,
    progress_bar_fill, slider_drag_fraction, slider_range, slider_track, type_detail, type_label,
    type_mono,
};
use rune::{Color, Cx, El, Phase, col, el, row, text};
use std::time::Duration;

pub fn format_bytes(bytes: i64) -> String {
    let b = bytes.max(0) as f64;
    if b < 1024.0 {
        format!("{b:.0} B")
    } else if b < 1024.0 * 1024.0 {
        format!("{:.1} KB", b / 1024.0)
    } else if b < 1024.0 * 1024.0 * 1024.0 {
        format!("{:.1} MB", b / (1024.0 * 1024.0))
    } else {
        format!("{:.2} GB", b / (1024.0 * 1024.0 * 1024.0))
    }
}

fn send_setting_sync(state: &AppState, id: &str, value: &str) {
    if let Some(ref rpc) = state.rpc {
        let _ = rpc.send_sync_put(SyncItem {
            kind: "setting".into(),
            id: id.into(),
            body: Some(serde_json::json!(value)),
        });
    }
}

fn open_link(state: &AppState, link: &'static str) {
    if let Some(client) = state.rpc.clone() {
        std::thread::spawn(move || {
            let _ = client.app_open_link(link, Duration::from_secs(5));
        });
    }
}

fn nav_icon(tab: SettingsTab, active: bool) -> fn(f32, Color) -> El {
    match (tab, active) {
        (SettingsTab::Playback, _) => icon_play,
        (SettingsTab::Server, false) => icon_server,
        (SettingsTab::Server, true) => icon_server_filled,
        (SettingsTab::About, false) => icon_info,
        (SettingsTab::About, true) => icon_info_filled,
        (_, false) => icon_sliders,
        (_, true) => icon_sliders_filled,
    }
}

fn toggle_motion(state: &mut AppState) {
    state.prefs.reduced_motion = !state.prefs.reduced_motion;
    exo_kit::set_motion_reduced(state.prefs.reduced_motion);
    send_setting_sync(
        state,
        "motion",
        if state.prefs.reduced_motion {
            "on"
        } else {
            "off"
        },
    );
}

fn general_groups(state: &AppState) -> Vec<Group> {
    let src = state.prefs.source_pick_mode();
    let (cache_busy, cache_note) = ui(|u| (u.cache_busy, u.cache_note.clone()));

    let version = vec![
        Choice::new(
            "set-source-best",
            "Best",
            src == SourcePickMode::Best,
            |s: &mut AppState| {
                s.prefs.source_mode = Some(SourcePickMode::Best);
                send_setting_sync(s, "source", "best");
            },
        ),
        Choice::new(
            "set-source-ask",
            "Ask",
            src == SourcePickMode::Ask,
            |s: &mut AppState| {
                s.prefs.source_mode = Some(SourcePickMode::Ask);
                send_setting_sync(s, "source", "ask");
            },
        ),
    ];

    let exo = vec![
        toggle_row(
            "general-reduce-motion",
            "Reduce motion",
            state.prefs.reduced_motion,
            |s: &mut AppState| toggle_motion(s),
        ),
        choice_row("general-version", "Pick a version", version),
        keyed_row(
            "general-setup",
            "Setup",
            Some("Your Jellyfin server and privacy, again"),
            None,
            Btn::quiet("set-replay-onboarding", "Run setup again").on_press(|s: &mut AppState| {
                s.onboarding.visible = true;
                s.onboarding.step = OnboardingStep::Welcome;
                s.navigate(Route::Onboarding);
            }),
        ),
    ];

    let cache_value = format_bytes(state.library.cache_bytes);
    let storage = vec![keyed_row(
        "general-cache",
        "Artwork cache",
        cache_note.as_deref(),
        None,
        controls(vec![
            value_text(cache_value),
            Btn::quiet("set-cache-clear", "Clear")
                .icon(icon_trash(13.0, fg_secondary()))
                .busy(cache_busy)
                .on_press(|s: &mut AppState| {
                    crate::shell::clear_unified_art_cache(s);
                    s.library.cache_bytes = 0;
                    ui(|u| {
                        u.cache_busy = true;
                        u.cache_note = Some("0 B".into());
                    });
                    if let Some(client) = s.rpc.clone() {
                        let waker = s.waker.clone();
                        std::thread::spawn(move || {
                            let bytes = client
                                .jf_cache_clear(Duration::from_secs(8))
                                .map(|r| r.bytes)
                                .unwrap_or(0);
                            push_event(
                                SettingsEvent::CacheBytes(
                                    bytes,
                                    Some("Cache cleared (0 B)".into()),
                                ),
                                waker,
                            );
                        });
                    } else {
                        ui(|u| {
                            u.cache_busy = false;
                            u.cache_note = Some("Cache cleared (0 B)".into());
                        });
                    }
                }),
        ]),
    )];

    vec![group("Exo", exo), group("Storage", storage)]
}

fn decoder_label(state: &AppState) -> String {
    let raw = state.player.stats.hwdec.trim();
    if raw.is_empty() {
        "Automatic".into()
    } else if raw == "no" || raw == "none" {
        "Software".into()
    } else {
        "Hardware".into()
    }
}

fn on_off(on: bool) -> String {
    if on { "On".into() } else { "Off".into() }
}

fn playback_groups(state: &AppState) -> Vec<Group> {
    let picture = vec![
        keyed_row(
            "playback-decoder",
            "Decoder",
            None,
            None,
            value_text(decoder_label(state)),
        ),
        keyed_row(
            "playback-hdr",
            "HDR",
            None,
            None,
            value_text(on_off(state.player.hdr)),
        ),
        keyed_row(
            "playback-rtx-vsr",
            "RTX upscaling",
            None,
            None,
            value_text(on_off(state.player.rtx_vsr)),
        ),
        keyed_row(
            "playback-rtx-hdr",
            "RTX Video HDR",
            None,
            None,
            value_text(on_off(state.player.rtx_hdr)),
        ),
        toggle_row(
            "playback-anime",
            "Sharpen anime",
            state.player.anime,
            |s: &mut AppState| {
                s.player.anime = !s.player.anime;
                if let Some(ref rpc) = s.rpc {
                    let _ = rpc.send_anime(s.player.anime);
                }
            },
        ),
    ];

    let vol = state.player.volume.clamp(0.0, 100.0);
    let vol_frac = (vol / 100.0) as f32;
    let vol_dragging = ui(|u| u.volume_dragging);
    let track = slider_track(
        "set-volume-slider",
        "Volume",
        SETTINGS_SLIDER_W,
        vol_frac,
        vol_dragging,
        false,
    )
    .on_drag(move |s: &mut AppState, d, _| {
        let next = slider_drag_fraction(d, vol_frac);
        ui(|u| u.volume_dragging = d.phase != Phase::Up);
        let pct = (f64::from(next) * 100.0).round().clamp(0.0, 100.0);
        s.player.volume = pct;
        if let Some(ref rpc) = s.rpc {
            let _ = rpc.send_set("volume", format!("{pct:.0}"));
        }
    });
    let vol_slider = slider_range(track, vol, 0.0, 100.0, 5.0, true, |s: &mut AppState, v| {
        let pct = v.round().clamp(0.0, 100.0);
        s.player.volume = pct;
        if let Some(ref rpc) = s.rpc {
            let _ = rpc.send_set("volume", format!("{pct:.0}"));
        }
    });

    let playback = vec![
        toggle_row(
            "playback-next-episode",
            "Play next episode",
            state.prefs.autoplay_next,
            |s: &mut AppState| {
                s.prefs.autoplay_next = !s.prefs.autoplay_next;
                send_setting_sync(
                    s,
                    "autoplay",
                    if s.prefs.autoplay_next { "on" } else { "off" },
                );
            },
        ),
        toggle_row(
            "playback-smooth",
            "Smooth motion",
            state.prefs.smooth_motion,
            |s: &mut AppState| {
                s.prefs.smooth_motion = !s.prefs.smooth_motion;
                s.player.smooth = s.prefs.smooth_motion;
                if let Some(ref rpc) = s.rpc {
                    let _ = rpc.send_smooth(s.prefs.smooth_motion);
                }
                send_setting_sync(
                    s,
                    "smooth",
                    if s.prefs.smooth_motion { "on" } else { "off" },
                );
            },
        ),
        keyed_row(
            "playback-volume",
            "Volume",
            None,
            None,
            slider_control(vol_slider, format!("{vol:.0}%")),
        ),
        toggle_row(
            "playback-muted",
            "Start muted",
            state.player.muted,
            |s: &mut AppState| {
                s.player.muted = !s.player.muted;
                if let Some(ref rpc) = s.rpc {
                    let _ = rpc.send_set("mute", if s.player.muted { "yes" } else { "no" });
                }
            },
        ),
    ];

    vec![group("Picture", picture), group("Playback", playback)]
}

pub fn jellyfin_connect_card(state: &AppState, title: &'static str) -> El {
    let (busy, note, local_err) =
        ui(|u| (u.server_busy, u.server_note.clone(), u.server_error.clone()));
    let server_val = if state.signin.server.is_empty() {
        "https://jlly.cc"
    } else {
        state.signin.server.as_str()
    };

    let submit = |s: &mut AppState| {
        let server = if s.signin.server.trim().is_empty() {
            "https://jlly.cc".to_string()
        } else {
            s.signin.server.trim().to_string()
        };
        let user = s.signin.username.trim().to_string();
        let pass = s.signin.password.clone();
        if user.is_empty() {
            s.signin.error = Some("Enter your Jellyfin username.".into());
            return;
        }
        s.signin.connecting = true;
        s.signin.error = None;
        ui(|u| {
            u.server_busy = true;
            u.server_error = None;
        });
        if let Some(client) = s.rpc.clone() {
            let waker = s.waker.clone();
            std::thread::spawn(move || {
                let res = client
                    .jf_connect(&server, &user, &pass, Duration::from_secs(12))
                    .map_err(|e| e.to_string());
                push_event(SettingsEvent::ServerConnected(res), waker);
            });
        } else {
            s.signin.connecting = false;
            s.signin.password.clear();
            s.jellyfin = Some(cinema_rpc::JellyfinAccount {
                server: server.clone(),
                host: server.clone(),
                server_name: "Jellyfin Server".into(),
                user_name: user,
                encrypted: server.starts_with("https://"),
                offline: false,
                expired: false,
            });
            s.app_info.server = true;
            ui(|u| {
                u.server_busy = false;
                u.server_note = Some("Connected to Jellyfin.".into());
            });
        }
    };

    let mut form = col()
        .w_full()
        .gap(14.0)
        .child(interactive_field(
            FieldSpec::plain(
                "jf-server-url",
                "Server",
                server_val,
                "https://media.example.com",
            )
            .submit(move |s, _| submit(s)),
            |s, edit| {
                if s.signin.server.is_empty() {
                    s.signin.server = "https://jlly.cc".into();
                }
                apply_field_edit(&mut s.signin.server, edit);
            },
        ))
        .child(interactive_field(
            FieldSpec::plain(
                "jf-username",
                "Username",
                &state.signin.username,
                "Username",
            )
            .submit(move |s, _| submit(s)),
            |s, edit| apply_field_edit(&mut s.signin.username, edit),
        ))
        .child(interactive_field(
            FieldSpec::password(
                "jf-password",
                "Password",
                &state.signin.password,
                "Password",
                state.signin.show_password,
            )
            .toggle_reveal(|s| {
                s.signin.show_password = !s.signin.show_password;
            })
            .submit(move |s, _| submit(s)),
            |s, edit| apply_field_edit(&mut s.signin.password, edit),
        ));

    if let Some(err) = state.signin.error.as_ref().or(local_err.as_ref()) {
        form = form.child(
            text(err.clone())
                .font(type_label())
                .color(exo_kit::bad())
                .wrap(),
        );
    }
    if let Some(n) = note {
        form = form.child(text(n).font(type_label()).color(exo_kit::good()).wrap());
    }

    form = form.child(
        row()
            .w_full()
            .justify_between()
            .center_y()
            .child(
                Btn::quiet("jf-signup-link", "Create an account")
                    .icon(icon_external(13.0, fg_secondary()))
                    .on_press(|s: &mut AppState| open_link(s, "jellyfin-signup")),
            )
            .child(
                Btn::primary("jf-connect-btn", "Connect")
                    .busy(busy || state.signin.connecting)
                    .on_press(submit),
            ),
    );

    Group::card(title, None, form).into_el()
}

fn server_groups(state: &AppState) -> Vec<Group> {
    let (busy, note, err) = ui(|u| (u.server_busy, u.server_note.clone(), u.server_error.clone()));
    let Some(ref jf) = state.jellyfin else {
        return Vec::new();
    };
    let status = if jf.expired {
        "Session expired"
    } else if jf.offline {
        "Offline"
    } else if jf.encrypted {
        "Connected"
    } else {
        "Connected, not encrypted"
    };

    let mut rows = vec![
        keyed_row(
            "server-address",
            "Server",
            Some(jf.server.as_str()),
            None,
            text(jf.server_name.clone()).font(type_label()).color(FG),
        ),
        keyed_row(
            "server-account",
            "Signed in as",
            None,
            None,
            text(jf.user_name.clone()).font(type_mono()).color(FG),
        ),
        keyed_row(
            "server-connection",
            "Connection",
            Some(status),
            None,
            controls(vec![
                Btn::quiet("set-jf-reconnect", "Reconnect")
                    .busy(busy)
                    .on_press(|s: &mut AppState| {
                        ui(|u| {
                            u.server_busy = true;
                            u.server_note = Some("Checking the server…".into());
                        });
                        if let Some(client) = s.rpc.clone() {
                            let waker = s.waker.clone();
                            std::thread::spawn(move || {
                                let res = match client.jf_account(Duration::from_secs(10)) {
                                    Ok(Some(acct)) => SettingsEvent::ServerConnected(Ok(acct)),
                                    Ok(None) => SettingsEvent::ServerSignedOut,
                                    Err(e) => SettingsEvent::ServerConnected(Err(e.to_string())),
                                };
                                push_event(res, waker);
                            });
                        } else {
                            ui(|u| {
                                u.server_busy = false;
                                u.server_note = Some("The server is reachable.".into());
                            });
                        }
                    }),
                Btn::destructive("set-jf-signout", "Sign out").on_press(|s: &mut AppState| {
                    s.jellyfin = None;
                    s.app_info.server = false;
                    ui(|u| {
                        u.server_busy = true;
                        u.server_note = None;
                    });
                    if let Some(client) = s.rpc.clone() {
                        let waker = s.waker.clone();
                        std::thread::spawn(move || {
                            let _ = client.jf_sign_out(Duration::from_secs(8));
                            push_event(SettingsEvent::ServerSignedOut, waker);
                        });
                    } else {
                        ui(|u| {
                            u.server_busy = false;
                            u.server_note = Some("Signed out of Jellyfin.".into());
                        });
                    }
                }),
            ]),
        ),
    ];
    if let Some(e) = err {
        rows.push(text(e).font(type_label()).color(exo_kit::bad()).wrap());
    }
    if let Some(n) = note {
        rows.push(text(n).font(type_label()).color(exo_kit::good()).wrap());
    }
    vec![group("Jellyfin", rows)]
}

fn about_groups(state: &AppState) -> Vec<Group> {
    let (update_note, update_busy, details_copied) =
        ui(|u| (u.update_note.clone(), u.update_busy, u.details_copied));
    let version = state.app_info.version.clone();
    let latest = state.updates.state.as_ref().and_then(|u| u.latest.clone());
    let installable = state.updates.state.as_ref().is_some_and(|u| u.installable);
    let failed = state
        .updates
        .progress
        .as_ref()
        .filter(|p| p.state == "failed")
        .and_then(|p| p.message.clone());
    let progress = state.updates.progress.as_ref().and_then(|p| {
        if p.state == "downloading" || p.state == "installing" {
            let pct = p.percent.unwrap_or(0).clamp(0, 100);
            Some(
                col()
                    .key("about-update-progress")
                    .w_full()
                    .pt(10.0)
                    .gap(6.0)
                    .child(
                        text(if p.state == "installing" {
                            "Installing…".to_string()
                        } else {
                            format!("Downloading · {pct}%")
                        })
                        .font(type_detail())
                        .color(fg_secondary()),
                    )
                    .child(progress_bar_fill(pct as f32 / 100.0)),
            )
        } else {
            None
        }
    });

    let detail = if update_busy {
        Some("Checking for updates".to_string())
    } else {
        update_note.or_else(|| latest.as_ref().map(|v| format!("Version {v} is available")))
    };

    let update_control = if latest.is_some() && installable {
        Btn::primary("about-install-update", "Install update").on_press(|s: &mut AppState| {
            s.updates.sheet_open = true;
            s.updates.progress = Some(cinema_rpc::UpdateProgressPayload {
                state: "downloading".into(),
                percent: Some(0),
                message: None,
            });
            if let Some(client) = s.rpc.clone() {
                let waker = s.waker.clone();
                std::thread::spawn(move || {
                    if let Err(err) = client.app_install_update(Duration::from_secs(30)) {
                        push_event(SettingsEvent::UpdateInstallFailed(err.to_string()), waker);
                    }
                });
            }
        })
    } else {
        Btn::quiet(
            "about-check-update",
            if update_busy {
                "Checking…"
            } else {
                "Check for updates"
            },
        )
        .disabled(update_busy)
        .on_press(|s: &mut AppState| {
            ui(|u| {
                u.update_busy = true;
                u.update_note = None;
            });
            if let Some(client) = s.rpc.clone() {
                let waker = s.waker.clone();
                std::thread::spawn(move || {
                    let res = client
                        .app_check_update(Duration::from_secs(12))
                        .map_err(|e| e.to_string());
                    push_event(SettingsEvent::UpdateChecked(res), waker);
                });
            } else {
                ui(|u| {
                    u.update_busy = false;
                    u.update_note = Some("Up to date.".into());
                });
            }
        })
    };

    let details_payload = format!("Exo Cinema {version}");
    let rows = vec![
        crate::settings_shell::SetRow::new(format!("Exo Cinema {version}"))
            .key("about-updates")
            .detail(detail.as_deref())
            .error(failed)
            .below(progress)
            .control(update_control)
            .build(),
        keyed_row(
            "about-details",
            "Version details",
            None,
            None,
            Btn::quiet(
                "set-about-copy-details",
                if details_copied {
                    "Copied"
                } else {
                    "Copy details"
                },
            )
            .icon(icon_copy(13.0, FG))
            .on_press_tx(move |_s: &mut AppState, tx| {
                tx.copy(details_payload.clone());
                ui(|u| u.details_copied = true);
            }),
        ),
        keyed_row(
            "about-whats-new",
            "What's new",
            None,
            None,
            Btn::quiet("about-whats-new-btn", "Show")
                .icon(icon_sparkles(13.0, FG))
                .on_press(|s: &mut AppState| {
                    s.updates.whats_new_open = true;
                    s.updates.sheet_open = false;
                }),
        ),
        keyed_row(
            "about-licences",
            "Licenses and source",
            None,
            None,
            Btn::quiet("about-link-source", "Open")
                .icon(icon_external(12.0, fg_secondary()))
                .on_press(|s: &mut AppState| open_link(s, "source")),
        ),
        keyed_row(
            "about-help",
            "Help",
            None,
            None,
            Btn::quiet("about-link-help", "Open")
                .icon(icon_external(12.0, fg_secondary()))
                .on_press(|s: &mut AppState| open_link(s, "issues")),
        ),
    ];

    vec![group("Exo", rows)]
}

fn search_results(query: &str) -> El {
    let hits = search_settings(query);
    if hits.is_empty() {
        return col()
            .key("settings-search-empty")
            .w_full()
            .py(18.0)
            .gap(4.0)
            .child(
                text(format!("No settings match \u{201c}{query}\u{201d}"))
                    .font(type_label())
                    .color(FG)
                    .w_full()
                    .wrap(),
            )
            .child(
                text("Try another word, or pick a page on the left.")
                    .font(type_detail())
                    .color(fg_tertiary())
                    .w_full()
                    .wrap(),
            );
    }
    let count = hits.len();
    let rows: Vec<El> = hits.into_iter().map(result_row).collect();
    let title = if count == 1 {
        "1 result".to_string()
    } else {
        format!("{count} results")
    };
    group(&title, rows).into_el()
}

fn result_row(entry: &'static SettingsEntry) -> El {
    crate::settings_shell::SetRow::new(entry.label)
        .key(format!("set-hit-{}", entry.row))
        .option(format!("{}, {}", entry.label, entry.page_label()))
        .detail(Some(entry.page_label()))
        .control(
            row()
                .size(16.0, 16.0)
                .center()
                .child(icon_chevron_right(16.0, fg_secondary())),
        )
        .on_press(move |s: &mut AppState| {
            s.settings_tab = entry.tab;
            s.settings_query.text.clear();
            s.settings_query.sync_invariants();
            ui(|u| u.reveal = Some(entry.reveal_key()));
        })
}

fn page_groups(state: &AppState, tab: SettingsTab) -> Vec<Group> {
    match tab {
        SettingsTab::General => general_groups(state),
        SettingsTab::Playback => playback_groups(state),
        SettingsTab::Server => server_groups(state),
        SettingsTab::About => {
            let mut groups = about_groups(state);
            groups.push(privacy_section(state));
            groups
        }
    }
}

pub fn view(state: &AppState, _cx: &mut Cx<AppState>) -> El {
    drain();

    let query = state.settings_query.text.trim().to_string();
    let tab = state.settings_tab;

    let nav = nav_list(
        [
            (SettingsTab::General, "settings-nav-general"),
            (SettingsTab::Playback, "settings-nav-playback"),
            (SettingsTab::Server, "settings-nav-server"),
            (SettingsTab::About, "settings-nav-about"),
        ]
        .into_iter()
        .map(|(item, key)| {
            let active = query.is_empty() && item == tab;
            nav_item(
                "settings",
                key,
                page_label(item),
                nav_icon(item, active),
                active,
                move |s: &mut AppState| {
                    s.settings_tab = item;
                    s.settings_query.text.clear();
                    s.settings_query.sync_invariants();
                    ui(|u| u.reveal = None);
                },
            )
        })
        .collect(),
    );

    let footer = el().key("settings-version").w_full().px(12.0).child(
        text(format!("Exo Cinema {}", state.app_info.version))
            .font(type_detail())
            .color(fg_tertiary())
            .w_full()
            .wrap(),
    );

    let nav_sidebar = sidebar("Settings", search_field(state), nav, Some(footer));

    let (title, body) = if query.is_empty() {
        (page_label(tab).to_string(), stack(page_groups(state, tab)))
    } else {
        ("Search".to_string(), search_results(&query))
    };

    let close = IconBtn::quiet("settings-back", "Close settings", icon_close(16.0, FG)).on_press(
        |s: &mut AppState| {
            s.go_back();
        },
    );

    crate::settings_shell::sheet_body(nav_sidebar, pane(title, close, body))
}

#[cfg(test)]
mod tests {
    use crate::state::{AppState, SettingsTab};
    use rune::{Env, Runtime};

    fn render(state: AppState, size: (f32, f32)) -> Runtime<AppState> {
        let mut rt = Runtime::new(state, crate::shell::view, size, Env::new(true, 1.0));
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(1.0 / 60.0);
        rt.settle_all();
        rt.frame(2.0 / 60.0);
        rt
    }

    fn rect(rt: &Runtime<AppState>, key: &str) -> [f32; 4] {
        rt.presented(key)
            .unwrap_or_else(|| panic!("{key} is not on screen"))
            .0
    }

    #[test]
    fn settings_is_a_sidebar_beside_one_scrolling_column() {
        for size in [(1000.0, 740.0), (1920.0, 1080.0)] {
            let rt = render(AppState::demo_fixture("settings"), size);
            let side = rect(&rt, "settings-sidebar");
            assert!(
                (side[2] - exo_kit::SETTINGS_SIDEBAR_W).abs() <= 0.5,
                "sidebar {side:?}"
            );
            let scroll = rect(&rt, "settings-scroll");
            assert!(
                scroll[0] >= side[0] + side[2] - 0.5,
                "the column sits right of the sidebar: {scroll:?} vs {side:?}"
            );
            assert!(
                scroll[1] + scroll[3] <= size.1 + 0.5,
                "the column stays inside the window: {scroll:?} at {size:?}"
            );
            let column = rect(&rt, "settings-column");
            assert!(
                column[2] <= exo_kit::SETTINGS_COLUMN_MAX_W + 0.5,
                "{column:?}"
            );
            let title = rect(&rt, "settings-page-title");
            assert!(
                scroll[1] >= title[1] + title[3] - 0.5,
                "the page title sits above the column: {title:?} {scroll:?}"
            );
            assert!(
                rt.presented("settings-nav-pill").is_some(),
                "the open page is marked"
            );
        }
    }

    #[test]
    fn each_page_presents_its_own_rows() {
        let checks = [
            (
                SettingsTab::General,
                ["general-reduce-motion", "general-version"],
            ),
            (
                SettingsTab::Playback,
                ["playback-decoder", "playback-volume"],
            ),
            (SettingsTab::Server, ["server-address", "server-connection"]),
        ];
        for (tab, keys) in checks {
            let mut state = AppState::demo_fixture("settings");
            state.settings_tab = tab;
            let rt = render(state, (1000.0, 740.0));
            assert!(rt.presented("cinema-settings").is_some(), "{tab:?}");
            for key in keys {
                assert!(rt.presented(key).is_some(), "{tab:?} has no {key}");
            }
        }

        let mut state = AppState::demo_fixture("settings");
        state.settings_tab = SettingsTab::About;
        let rt = render(state, (1000.0, 740.0));
        for key in [
            "about-updates",
            "about-details",
            "about-privacy-crash",
            "about-privacy-logs",
            "about-privacy-sent",
            "about-privacy-delete",
            "about-privacy-policy",
        ] {
            assert!(
                rt.presented(key).is_some(),
                "About and privacy has no {key}"
            );
        }
    }

    #[test]
    fn the_update_row_shows_the_version_the_host_reports() {
        let mut state = AppState::demo_fixture("settings");
        state.app_info.version = "9.9.9".into();
        state.settings_tab = SettingsTab::About;
        let rt = render(state, (1000.0, 740.0));
        assert!(rt.presented("about-updates").is_some());
        let words = rt.a11y_json();
        assert!(
            words.contains("Exo Cinema 9.9.9"),
            "the update row names the version the host reports"
        );
        assert!(
            !words.contains("Exo Cinema 2.0.0"),
            "the update row does not hard-code a version"
        );
    }

    #[test]
    fn a_search_lists_settings_from_every_page() {
        let mut state = AppState::demo_fixture("settings");
        state.settings_query.text = "privacy".into();
        state.settings_query.sync_invariants();
        let rt = render(state, (1000.0, 740.0));
        assert!(rt.presented("set-hit-about-privacy-crash").is_some());
        assert!(rt.presented("set-hit-about-privacy-delete").is_some());
        assert!(
            rt.presented("settings-search-empty").is_none(),
            "a known word finds rows"
        );
    }
}
