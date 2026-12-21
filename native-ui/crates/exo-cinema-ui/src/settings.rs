use crate::settings_privacy::privacy_section;
use crate::settings_shell::{
    Choice, Group, choice_row, controls, group, keyed_row, reveal_marker, search_field, sheet,
    sidebar_head, slider_control, stack, toggle_row, value_text,
};
use crate::settings_state::{
    SettingsEntry, SettingsEvent, drain, page_label, push_event, search_settings, ui,
};
use crate::state::{AppState, SettingsTab, SourcePickMode, version_label};
use cinema_rpc::SyncItem;
use exo_kit::{
    Btn, FG, Ground, GroundScope, SETTINGS_SLIDER_W, SPACE_12, SelectableRow, TallRowScope,
    close_group, fg_secondary, fg_tertiary, icon_chevron_right, icon_copy, icon_external,
    icon_sparkles, icon_trash, progress_bar_fill, slider_drag_fraction, slider_range, slider_track,
    type_detail, type_label, type_mono,
};
use rune::{Cx, El, Phase, col, el, text};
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

fn send_setting_sync(state: &mut AppState, key: &str, id: &str, value: &str) -> bool {
    if let Some(ref rpc) = state.rpc
        && rpc
            .send_sync_put(SyncItem {
                kind: "setting".into(),
                id: id.into(),
                body: Some(serde_json::json!(value)),
            })
            .is_err()
    {
        state.answers.stage(
            key,
            exo_kit::Answer::failed(
                "Couldn't save",
                "That change could not be saved to the host.",
            ),
        );
        return false;
    }
    state.answers.clear(key);
    true
}
fn set_volume(s: &mut AppState, pct: f64) {
    if s.rpc
        .as_ref()
        .is_some_and(|rpc| rpc.send_set("volume", format!("{pct:.0}")).is_err())
    {
        s.answers.stage(
            "set-volume-slider",
            exo_kit::Answer::failed("Couldn't save", "The player could not change volume."),
        );
    } else {
        s.player.volume = pct;
        s.answers.clear("set-volume-slider");
    }
}

fn toggle_motion(state: &mut AppState) {
    if send_setting_sync(
        state,
        "general-reduce-motion",
        "motion",
        if state.prefs.reduced_motion {
            "off"
        } else {
            "on"
        },
    ) {
        state.prefs.reduced_motion = !state.prefs.reduced_motion;
        exo_kit::set_motion_reduced(
            state.prefs.reduced_motion || state.system_reduced_motion.get(),
        );
    }
}

fn general_groups(state: &AppState) -> Vec<Group> {
    let src = state.prefs.source_pick_mode();
    if let Some(client) = state.rpc.clone()
        && ui(|u| !std::mem::replace(&mut u.cache_requested, true))
    {
        let waker = state.waker.clone();
        ui(|u| u.cache_busy = true);
        crate::rpc_pool::spawn(move || {
            let result = match client.jf_cache_size(Duration::from_secs(8)) {
                Ok(r) => SettingsEvent::CacheBytes(r.bytes, None),
                Err(_) => SettingsEvent::CacheBytes(0, Some("Couldn’t check the cache.".into())),
            };
            push_event(result, waker);
        });
    }
    let (cache_busy, cache_note) = ui(|u| (u.cache_busy, u.cache_note.clone()));

    let version = vec![
        Choice::new(
            "set-source-best",
            "Best",
            src == SourcePickMode::Best,
            |s: &mut AppState| {
                if send_setting_sync(s, "set-source-best", "source", "best") {
                    s.prefs.source_mode = Some(SourcePickMode::Best);
                }
            },
        ),
        Choice::new(
            "set-source-ask",
            "Ask",
            src == SourcePickMode::Ask,
            |s: &mut AppState| {
                if send_setting_sync(s, "set-source-ask", "source", "ask") {
                    s.prefs.source_mode = Some(SourcePickMode::Ask);
                }
            },
        ),
    ];

    let exo = vec![
        toggle_row(
            state,
            "general-reduce-motion",
            "Reduce motion",
            state.prefs.reduced_motion,
            |s: &mut AppState| toggle_motion(s),
        ),
        choice_row(state, "general-version", "Pick a version", version),
    ];

    let cache_value = format_bytes(ui(|u| u.cache_bytes).unwrap_or(state.library.cache_bytes));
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
                        u.cache_note = None;
                    });
                    if let Some(client) = s.rpc.clone() {
                        let waker = s.waker.clone();
                        crate::rpc_pool::spawn(move || {
                            let result = match client.jf_cache_clear(Duration::from_secs(8)) {
                                Ok(r) if r.bytes == 0 => {
                                    SettingsEvent::CacheBytes(0, Some("Cache cleared.".into()))
                                }
                                Ok(r) => SettingsEvent::CacheBytes(
                                    r.bytes,
                                    Some("Some artwork is still in use.".into()),
                                ),
                                Err(_) => SettingsEvent::CacheBytes(
                                    0,
                                    Some("Couldn’t clear the cache.".into()),
                                ),
                            };
                            push_event(result, waker);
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

    vec![
        crate::settings_shell::untitled(exo),
        group("Storage", storage),
    ]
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
            state,
            "playback-anime",
            "Sharpen anime",
            state.player.anime,
            |s: &mut AppState| {
                let next = !s.player.anime;
                if s.rpc
                    .as_ref()
                    .is_some_and(|rpc| rpc.send_anime(next).is_err())
                {
                    s.answers.stage(
                        "playback-anime",
                        exo_kit::Answer::failed(
                            "Couldn't save",
                            "The player could not change this setting.",
                        ),
                    );
                } else {
                    s.player.anime = next;
                    s.answers.clear("playback-anime");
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
        set_volume(s, pct);
    });
    let vol_slider = slider_range(track, vol, 0.0, 100.0, 5.0, true, |s: &mut AppState, v| {
        let pct = v.round().clamp(0.0, 100.0);
        set_volume(s, pct);
    });

    let playback = vec![
        toggle_row(
            state,
            "playback-next-episode",
            "Play next episode",
            state.prefs.autoplay_next,
            |s: &mut AppState| {
                if send_setting_sync(
                    s,
                    "playback-next-episode",
                    "autoplay",
                    if s.prefs.autoplay_next { "off" } else { "on" },
                ) {
                    s.prefs.autoplay_next = !s.prefs.autoplay_next;
                }
            },
        ),
        toggle_row(
            state,
            "playback-smooth",
            "Smooth motion",
            state.prefs.smooth_motion,
            |s: &mut AppState| {
                if send_setting_sync(
                    s,
                    "playback-smooth",
                    "smooth",
                    if s.prefs.smooth_motion { "off" } else { "on" },
                ) {
                    s.prefs.smooth_motion = !s.prefs.smooth_motion;
                    s.player.smooth = s.prefs.smooth_motion;
                    if let Some(ref rpc) = s.rpc {
                        let _ = rpc.send_smooth(s.player.smooth);
                    }
                }
            },
        ),
        keyed_row(
            "playback-volume",
            "Volume",
            None,
            None,
            if let Some(answer) = state.answers.get("set-volume-slider") {
                use exo_kit::AnswerControl;
                slider_control(
                    vol_slider.answer_feedback(answer),
                    answer.words().to_string(),
                )
            } else {
                slider_control(vol_slider, format!("{vol:.0}%"))
            },
        ),
        toggle_row(
            state,
            "playback-muted",
            "Start muted",
            state.prefs.start_muted,
            |s: &mut AppState| {
                if send_setting_sync(
                    s,
                    "playback-muted",
                    "start-muted",
                    if s.prefs.start_muted { "off" } else { "on" },
                ) {
                    s.prefs.start_muted = !s.prefs.start_muted;
                }
            },
        ),
    ];

    vec![group("Picture", picture), group("Playback", playback)]
}

fn server_groups(state: &AppState) -> Vec<Group> {
    let (busy, note, err) = ui(|u| (u.server_busy, u.server_note.clone(), u.server_error.clone()));
    let Some(ref jf) = state.jellyfin else {
        return vec![Group::card(
            "Jellyfin",
            None,
            el().w_full()
                .pt(SPACE_12)
                .child(crate::signin::jellyfin_form(state)),
        )];
    };
    let status = if jf.expired {
        "Session expired"
    } else if jf.offline {
        "The server isn’t answering."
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
            state.host_problem.as_deref(),
            controls(vec![
                Btn::quiet("set-jf-reconnect", "Reconnect")
                    .busy(busy)
                    .on_press(|s: &mut AppState| {
                        ui(|u| {
                            u.server_busy = true;
                            u.server_note = Some("Checking the server…".into());
                            u.server_error = None;
                        });
                        if let Some(client) = s.rpc.clone() {
                            let waker = s.waker.clone();
                            crate::rpc_pool::spawn(move || {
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
                                u.server_error = None;
                            });
                        }
                    }),
                Btn::destructive("set-jf-signout", "Sign out").on_press(|s: &mut AppState| {
                    if s.rpc.is_some() {
                        crate::shell::clear_snapshot(true);
                        crate::shell::clear_unified_art_cache(s);
                    }
                    s.jellyfin = None;
                    s.app_info.server = false;
                    ui(|u| {
                        u.server_busy = true;
                        u.server_note = None;
                        u.server_error = None;
                    });
                    if let Some(client) = s.rpc.clone() {
                        let waker = s.waker.clone();
                        crate::rpc_pool::spawn(move || {
                            let _ = client.jf_sign_out(Duration::from_secs(8));
                            push_event(SettingsEvent::ServerSignedOut, waker);
                        });
                    } else {
                        ui(|u| {
                            u.server_busy = false;
                            u.server_note = Some("Signed out of Jellyfin.".into());
                            u.server_error = None;
                        });
                    }
                }),
            ]),
        ),
    ];
    if let Some(e) = err {
        rows.push(text(e).font(type_label()).color(exo_kit::bad()).wrap());
    } else if let Some(n) = note {
        rows.push(text(n).font(type_label()).color(exo_kit::good()).wrap());
    }
    vec![group("Jellyfin", rows)]
}

fn about_groups(state: &AppState) -> Vec<Group> {
    let (update_note, details_copied) = ui(|u| (u.update_note.clone(), u.details_copied));
    let version = version_label(&state.app_info.version);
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

    let detail = if state.updates.checking {
        Some("Checking for updates".to_string())
    } else {
        update_note.clone().or_else(|| {
            latest
                .as_ref()
                .map(|v| format!("Version {} is available", version_label(v)))
        })
    };

    let update_control = if latest.is_some() && installable {
        Btn::primary(
            "about-install-update",
            if failed.is_some()
                || update_note.is_some()
                || state.updates.state.as_ref().is_some_and(|u| u.retry)
            {
                "Try again"
            } else {
                "Install"
            },
        )
        .busy(progress.is_some() && update_note.is_none())
        .on_press(|s: &mut AppState| {
            ui(|u| u.update_note = None);
            s.updates.progress = Some(cinema_rpc::UpdateProgressPayload {
                state: "downloading".into(),
                percent: Some(0),
                message: None,
            });
            if let Some(client) = s.rpc.clone() {
                let waker = s.waker.clone();
                crate::rpc_pool::spawn(move || {
                    if let Err(err) = client.app_install_update(Duration::from_secs(30)) {
                        push_event(SettingsEvent::UpdateInstallFailed(err.to_string()), waker);
                    }
                });
            }
        })
    } else {
        Btn::quiet(
            "about-check-update",
            if state.updates.checking {
                "Checking…"
            } else {
                "Check for updates"
            },
        )
        .answer(state.answers.get("about-check-update"))
        .busy(state.updates.checking)
        .on_press(|s: &mut AppState| {
            ui(|u| u.update_note = None);
            crate::shell::check_for_updates(s);
        })
    };

    let details_payload = format!("Exo Cinema {version}");
    let rows = vec![
        crate::settings_shell::SetRow::new(format!("Exo Cinema {version}"))
            .key("about-updates")
            .detail(detail.as_deref())
            .error(failed)
            .below(if update_note.is_some() {
                None
            } else {
                progress
            })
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
                .on_press(|s: &mut AppState| crate::shell::open_allowlisted_link(s, "source")),
        ),
        keyed_row(
            "about-help",
            "Help",
            None,
            None,
            Btn::quiet("about-link-help", "Open")
                .icon(icon_external(12.0, fg_secondary()))
                .on_press(|s: &mut AppState| crate::shell::open_allowlisted_link(s, "issues")),
        ),
    ];

    vec![group("Version and help", rows)]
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
    SelectableRow::compact(format!("set-hit-{}", entry.row), entry.label)
        .subtitle(entry.page_label())
        .trailing(icon_chevron_right(16.0, fg_secondary()))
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
    let _ground = GroundScope::enter(Ground::Raised);
    let _rows = TallRowScope::enter();
    drain();

    let query = state.settings_query.text.trim().to_string();
    let tab = state.settings_tab;
    let tabs: [(SettingsTab, &'static str); 4] = [
        (SettingsTab::General, "settings-nav-general"),
        (SettingsTab::Playback, "settings-nav-playback"),
        (SettingsTab::Server, "settings-nav-server"),
        (SettingsTab::About, "settings-nav-about"),
    ];

    let select = |item: SettingsTab| {
        move |s: &mut AppState| {
            s.settings_tab = item;
            s.settings_query.text.clear();
            s.settings_query.sync_invariants();
            ui(|u| u.reveal = None);
        }
    };

    let width = exo_kit::settings_sheet_size(state.window_width, state.window_height).0;
    let bar = exo_kit::SettingsNav::new("settings", width);
    let nav = bar.list(tabs.into_iter().map(|(item, key)| {
        use exo_kit::SettingsIcon;
        let active = query.is_empty() && item == tab;
        let icon = match item {
            SettingsTab::General => SettingsIcon::General,
            SettingsTab::Playback => SettingsIcon::Playback,
            SettingsTab::Server => SettingsIcon::Server,
            SettingsTab::About => SettingsIcon::About,
        };
        let row = bar.item(key, page_label(item), icon, active, select(item));
        if active && !exo_kit::settings_sheet_is_compact(width) {
            row.autofocus()
        } else {
            row
        }
    }));
    let footer = exo_kit::settings_footer(Some(exo_kit::settings_version(
        "settings-version",
        format!("Exo Cinema {}", version_label(&state.app_info.version)),
    )));

    let (title, inner, page_key) = if query.is_empty() {
        let key = match tab {
            SettingsTab::General => "general",
            SettingsTab::Playback => "playback",
            SettingsTab::Server => "server",
            SettingsTab::About => "about",
        };
        (
            page_label(tab).to_string(),
            stack(page_groups(state, tab)),
            key,
        )
    } else {
        ("Search".to_string(), search_results(&query), "search")
    };
    let reveal = ui(|u| u.reveal.clone());
    let body = col()
        .w_full()
        .children(reveal.map(reveal_marker))
        .child(inner);

    let close = close_group("settings-back", "Close settings", |s: &mut AppState| {
        s.close_settings();
    });

    sheet(
        state,
        sidebar_head("Settings"),
        search_field(state),
        nav,
        Some(footer),
        exo_kit::SettingsPage {
            key: page_key.to_string(),
            title,
            action: None,
            body,
        },
        close,
    )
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

    fn press(rt: &mut Runtime<AppState>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
        press_at(rt, x, y);
    }

    fn press_at(rt: &mut Runtime<AppState>, x: f32, y: f32) {
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.2);
    }

    #[test]
    fn settings_navigation_fits_both_columns_and_compact_windows() {
        use exo_kit::proof::{Proof, settle};
        let mut proof = std::env::var_os("EXO_PROOF_DIR")
            .map(|_| (Proof::new(), exo_kit::proof::out_dir("settings")));
        for (w, h) in [
            (640, 480),
            (720, 540),
            (840, 640),
            (1000, 740),
            (1280, 800),
            (1600, 960),
        ] {
            let s = AppState::demo_fixture("settings");
            let mut rt = Proof::runtime(s, crate::shell::view, (w as f32, h as f32), 1.0);
            settle(&mut rt);
            if let Some((p, dir)) = proof.as_mut() {
                p.save(&mut rt, (w, h), &dir.join(format!("general-{w}x{h}.png")));
            }
            let [sx, sy, sw, sh] = rect(&rt, "cinema-settings");
            assert!(sx >= 0.0 && sy >= exo_kit::TOP_BAR_H - 0.5);
            assert!(sx + sw <= w as f32 + 0.5 && sy + sh <= h as f32 + 0.5);
            let compact = rt.presented("settings-sidebar").is_none();
            assert_eq!(compact, exo_kit::settings_sheet_is_compact(sw));
            for key in ["general", "playback", "server", "about"] {
                let base = format!("settings-nav-{key}");
                let [ix, _, iw, _] = rect(&rt, &format!("{base}-icon"));
                let [x, _, rw, rh] = rect(
                    &rt,
                    &format!("{base}{}", if compact { "-compact" } else { "" }),
                );
                assert!(
                    ix >= x - 0.5
                        && ix + iw <= x + rw + 0.5
                        && x >= sx
                        && x + rw <= sx + sw + 0.5
                        && rh >= 28.0,
                    "{base} at {w}x{h}"
                );
            }
            if compact {
                press(&mut rt, "settings-nav-playback-compact");
                assert_eq!(rt.state.settings_tab, SettingsTab::Playback);
            }
        }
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
                rt.presented("settings-nav-general").is_some(),
                "the open page is marked"
            );
            assert!(
                rt.presented("settings-compact-nav").is_none(),
                "a wide sheet keeps the sidebar nav at {size:?}"
            );
        }
    }

    #[test]
    fn a_compact_sheet_hides_the_sidebar_and_shows_the_chip_nav() {
        let rt = render(AppState::demo_fixture("settings"), (640.0, 480.0));
        assert!(
            rt.presented("settings-sidebar").is_none(),
            "the sidebar gives way to the chip nav under 720"
        );
        assert!(rt.presented("settings-compact-nav").is_some());
        assert!(rt.presented("settings-nav-general-compact").is_some());
        assert!(rt.presented("settings-scroll").is_some());
    }

    #[test]
    fn at_the_minimum_window_the_wide_controls_fit_the_column() {
        for scale in [1.0f32, 1.5] {
            exo_kit::set_text_scale(scale);
            for (tab, keys) in [
                (SettingsTab::Playback, ["set-volume-slider"].as_slice()),
                (
                    SettingsTab::Server,
                    ["set-jf-reconnect", "set-jf-signout"].as_slice(),
                ),
            ] {
                let mut state = AppState::demo_fixture("settings");
                state.settings_tab = tab;
                let rt = render(state, (640.0, 400.0));
                assert!(
                    rt.presented("settings-sidebar").is_none(),
                    "the sidebar gives way at 640x400 and {scale} text scale"
                );
                assert!(rt.presented("settings-compact-nav").is_some());
                let column = rect(&rt, "settings-column");
                for key in keys {
                    let control = rect(&rt, key);
                    assert!(
                        control[0] >= column[0] - 0.5
                            && control[0] + control[2] <= column[0] + column[2] + 0.5,
                        "{key} escapes the column at 640x400 and {scale} text scale:                          {control:?} in {column:?}"
                    );
                }
            }
        }
        exo_kit::set_text_scale(1.0);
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
    fn the_about_page_shows_the_beta_label_for_0_1_0() {
        let mut state = AppState::demo_fixture("settings");
        state.app_info.version = "0.1.0".into();
        state.settings_tab = SettingsTab::About;
        let rt = render(state, (1000.0, 740.0));
        let words = rt.a11y_json();
        assert!(
            words.contains("Exo Cinema Beta 0.1.0"),
            "the beta is named as beta, not a plain release"
        );
    }

    #[test]
    fn a_server_error_never_shows_beside_the_checking_note() {
        use crate::settings_state::ui;
        ui(|u| {
            u.server_error = Some("The server did not answer.".into());
            u.server_note = Some("Checking the server…".into());
        });
        let mut state = AppState::demo_fixture("settings");
        state.settings_tab = SettingsTab::Server;
        let rt = render(state, (1000.0, 740.0));
        let words = rt.a11y_json();
        assert!(words.contains("The server did not answer."), "{words}");
        assert!(!words.contains("Checking the server"), "{words}");
        ui(|u| {
            u.server_error = None;
            u.server_note = None;
        });
    }

    #[test]
    fn reconnecting_clears_a_stale_server_error() {
        use crate::settings_state::ui;
        ui(|u| {
            u.server_error = Some("The server did not answer.".into());
            u.server_note = None;
            u.server_busy = false;
        });
        let mut state = AppState::demo_fixture("settings");
        state.settings_tab = SettingsTab::Server;
        let mut rt = render(state, (1000.0, 740.0));
        press(&mut rt, "set-jf-reconnect");
        rt.settle_all();
        rt.frame(1.0 / 60.0);
        let words = rt.a11y_json();
        assert!(words.contains("The server is reachable."), "{words}");
        assert!(!words.contains("The server did not answer."), "{words}");
        ui(|u| {
            u.server_error = None;
            u.server_note = None;
            u.server_busy = false;
        });
    }

    #[test]
    fn start_muted_toggles_the_preference_not_the_live_mute() {
        let mut state = AppState::demo_fixture("settings");
        state.settings_tab = SettingsTab::Playback;
        state.prefs.start_muted = false;
        state.player.muted = true;
        let mut rt = render(state, (1000.0, 1200.0));
        let press_switch = |rt: &mut Runtime<AppState>| {
            let row = rect(rt, "playback-muted");
            press_at(rt, row[0] + row[2] - 34.0, row[1] + row[3] * 0.5);
        };
        press_switch(&mut rt);
        assert!(rt.state.prefs.start_muted, "the preference flips on");
        assert!(rt.state.player.muted, "the live mute is untouched");
        press_switch(&mut rt);
        assert!(!rt.state.prefs.start_muted, "the preference flips back off");
        assert!(rt.state.player.muted, "the live mute is still untouched");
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

    #[test]
    fn opening_settings_focuses_the_active_tab_not_the_search_box() {
        let rt = render(AppState::demo_fixture("settings"), (1280.0, 800.0));
        let nav_focused = rt
            .elements()
            .into_iter()
            .any(|e| e.key.as_deref() == Some("settings-nav-general") && e.focused);
        let search_focused = rt
            .elements()
            .into_iter()
            .any(|e| e.key.as_deref() == Some("settings-search") && e.focused);
        assert!(
            nav_focused,
            "the active settings tab should take initial focus"
        );
        assert!(
            !search_focused,
            "the search box must stay idle on open so its placeholder shows"
        );
    }
}
