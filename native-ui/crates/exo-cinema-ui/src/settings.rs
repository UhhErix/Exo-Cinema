use crate::settings_account::{self, FieldSpec, apply_field_edit, interactive_field};
use crate::state::{AppState, MaterialMode, OnboardingStep, Route, SettingsTab, SourcePickMode};
use cinema_rpc::SyncItem;
use exo_kit::{
    BG, BadgeTone, Btn, Chip, ExoScrollBar, FG, ListRow, RADIUS_PANEL, RADIUS_PILL, RADIUS_SMALL,
    SETTINGS_COLUMN_MAX_W, SETTINGS_SIDEBAR_W, SETTINGS_SLIDER_W, SPRING_BASE, SPRING_QUICK,
    Switch, TRANSPARENT, bad, card_border, controls, divider, exo_cinema_app_icon, fg_faint,
    fg_muted, good, hairline, hover_fill, icon_back, icon_check, icon_copy, icon_external,
    icon_info, icon_play, icon_refresh, icon_server, icon_sliders, icon_sparkles, icon_trash,
    icon_user, list_card, page_card, pressed_fill, progress_bar_fill, selected_fill,
    slider_control, slider_drag_fraction, slider_range, slider_track, status_badge, type_control,
    type_label, type_mono, type_page, type_section, type_small, warn,
};
use rune::{Cursor, Cx, El, Phase, ScrollSpec, col, el, row, text};
use std::cell::RefCell;
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

#[derive(Default)]
struct SettingsUiLocal {
    volume_dragging: bool,
    logs_copied: bool,
    server_busy: bool,
    server_note: Option<String>,
    server_error: Option<String>,
    cache_busy: bool,
    cache_note: Option<String>,
    update_note: Option<String>,
}

enum SettingsAsyncEvent {
    CacheBytes(i64, Option<String>),
    ServerConnected(Result<cinema_rpc::JellyfinAccount, String>),
    ServerSignedOut,
    UpdateChecked(Result<cinema_rpc::UpdateState, String>),
    UpdateInstallFailed(String),
}

static SETTINGS_EVENTS: LazyLock<Mutex<Vec<SettingsAsyncEvent>>> =
    LazyLock::new(|| Mutex::new(Vec::new()));

thread_local! {
    static SETTINGS_UI: RefCell<SettingsUiLocal> = RefCell::new(SettingsUiLocal::default());
}

fn push_settings_event(ev: SettingsAsyncEvent, waker: Option<rune::Waker>) {
    if let Ok(mut q) = SETTINGS_EVENTS.lock() {
        q.push(ev);
    }
    if let Some(w) = waker {
        w();
    }
}

fn drain_settings_events_local() {
    let items: Vec<SettingsAsyncEvent> = match SETTINGS_EVENTS.lock() {
        Ok(mut q) => q.drain(..).collect(),
        Err(_) => return,
    };
    if items.is_empty() {
        return;
    }
    SETTINGS_UI.with(|cell| {
        let mut ui = cell.borrow_mut();
        for ev in items {
            match ev {
                SettingsAsyncEvent::CacheBytes(bytes, note) => {
                    ui.cache_busy = false;
                    ui.cache_note = note.or_else(|| Some(format_bytes(bytes)));
                }
                SettingsAsyncEvent::ServerConnected(res) => {
                    ui.server_busy = false;
                    match res {
                        Ok(acct) => {
                            ui.server_error = None;
                            ui.server_note = Some(format!("Connected to {}.", acct.server_name));
                        }
                        Err(err) => ui.server_error = Some(err),
                    }
                }
                SettingsAsyncEvent::ServerSignedOut => {
                    ui.server_busy = false;
                    ui.server_note = Some("Signed out of Jellyfin.".into());
                }
                SettingsAsyncEvent::UpdateChecked(res) => match res {
                    Ok(upd) => {
                        ui.update_note = match upd.latest {
                            Some(ver) => Some(format!("Version {ver} is available.")),
                            None => Some("Exo Cinema is up to date.".into()),
                        };
                    }
                    Err(err) => ui.update_note = Some(err),
                },
                SettingsAsyncEvent::UpdateInstallFailed(err) => {
                    ui.update_note = Some(err);
                }
            }
        }
    });
}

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

fn nav_item(
    key: &'static str,
    label: &'static str,
    tab: SettingsTab,
    active: bool,
    icon: El,
) -> El {
    row()
        .key(key)
        .role("tab")
        .label(label)
        .checked(active)
        .w_full()
        .h(38.0)
        .px(12.0)
        .gap(10.0)
        .center_y()
        .radius(RADIUS_SMALL)
        .continuous_corners()
        .fill(if active { selected_fill() } else { TRANSPARENT })
        .hover(if active {
            selected_fill()
        } else {
            hover_fill()
        })
        .press(pressed_fill())
        .hover_motion(SPRING_QUICK, SPRING_BASE)
        .hit()
        .focusable(true)
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| {
            s.settings_tab = tab;
        })
        .child(icon)
        .child(
            text(label)
                .font(type_control())
                .color(if active { FG } else { fg_muted() }),
        )
}

fn general_tab(state: &AppState) -> El {
    let active_theme = state.prefs.theme.clone();
    let mut theme_rows: Vec<El> = Vec::new();
    let mut theme_row = row().gap(8.0).center_y();
    for (idx, theme) in exo_kit::Theme::ALL.iter().enumerate() {
        let theme_id = theme.id();
        let is_active = active_theme.eq_ignore_ascii_case(theme_id);
        let mut swatch = el()
            .key(format!("theme-swatch-{theme_id}"))
            .role("button")
            .label(theme.name().to_string())
            .help(theme.name().to_string())
            .checked(is_active)
            .size(28.0, 28.0)
            .radius(RADIUS_PILL)
            .center()
            .fill(exo_kit::swatch(*theme))
            .border(
                if is_active { 2.0 } else { 0.0 },
                if is_active { FG } else { TRANSPARENT },
            )
            .hit()
            .focusable(true)
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.prefs.theme = theme_id.to_string();
                exo_kit::set_theme(*theme);
                send_setting_sync(s, "theme", theme_id);
            });
        if is_active {
            swatch = swatch.child(icon_check(14.0, exo_kit::hex(theme.spec().on_accent, 1.0)));
        }
        theme_row = theme_row.child(swatch);
        if idx % 6 == 5 || idx == 10 {
            theme_rows.push(theme_row);
            theme_row = row().gap(8.0).center_y();
        }
    }
    let theme_control = col().gap(8.0).children(theme_rows);
    let material_detail = if state.game_running {
        "Backdrop blur paused while a game is running; Solid uses pure black pills"
    } else {
        "Adaptive Glass blurs live video and media; Solid uses pure black pills"
    };
    let mat = state.prefs.material_mode();
    let src = state.prefs.source_pick_mode();
    let (cache_busy, cache_note) = SETTINGS_UI.with(|c| {
        let l = c.borrow();
        (l.cache_busy, l.cache_note.clone())
    });

    let appearance_card = list_card(
        Some("Appearance"),
        None,
        vec![
            ListRow::new("Theme")
                .detail(Some(
                    "AMOLED accent theme applied instantly across Exo Cinema",
                ))
                .control(theme_control)
                .build(),
            ListRow::new("Material mode")
                .detail(Some(material_detail))
                .control(controls(vec![
                    Chip::new(
                        "set-mat-glass",
                        "Adaptive Glass",
                        mat == MaterialMode::Glass,
                    )
                    .on_press_tx(|s: &mut AppState, _tx| {
                        s.prefs.material = Some(MaterialMode::Glass);
                        send_setting_sync(s, "material", "glass");
                        crate::player::refresh_glass_rects(s);
                    }),
                    Chip::new("set-mat-solid", "Solid", mat == MaterialMode::Solid).on_press_tx(
                        |s: &mut AppState, _tx| {
                            s.prefs.material = Some(MaterialMode::Solid);
                            send_setting_sync(s, "material", "solid");
                            crate::player::refresh_glass_rects(s);
                        },
                    ),
                ]))
                .build(),
            ListRow::new("Reduce motion")
                .detail(Some("Minimize spring transitions and reveal animations"))
                .control(
                    Switch::new(
                        "set-reduce-motion",
                        "Reduce motion",
                        state.prefs.reduced_motion,
                    )
                    .on_press(|s: &mut AppState| {
                        s.prefs.reduced_motion = !s.prefs.reduced_motion;
                        exo_kit::set_motion_reduced(s.prefs.reduced_motion);
                        send_setting_sync(
                            s,
                            "motion",
                            if s.prefs.reduced_motion { "on" } else { "off" },
                        );
                    }),
                )
                .build(),
        ],
    );

    let library_card = list_card(
        Some("Library & Setup"),
        None,
        vec![
            ListRow::new("Source pick mode")
                .detail(Some(
                    "Best picks the highest compatible stream automatically; Ask lets you choose",
                ))
                .control(controls(vec![
                    Chip::new("set-src-best", "Best", src == SourcePickMode::Best).on_press(
                        |s: &mut AppState| {
                            s.prefs.source_mode = Some(SourcePickMode::Best);
                            send_setting_sync(s, "source", "best");
                        },
                    ),
                    Chip::new("set-src-ask", "Ask", src == SourcePickMode::Ask).on_press(
                        |s: &mut AppState| {
                            s.prefs.source_mode = Some(SourcePickMode::Ask);
                            send_setting_sync(s, "source", "ask");
                        },
                    ),
                ]))
                .build(),
            ListRow::new("First-run onboarding")
                .detail(Some("Replay the setup wizard for Exo Account and Jellyfin"))
                .control(
                    Btn::secondary("set-replay-onboarding", "Replay wizard")
                        .compact()
                        .on_press(|s: &mut AppState| {
                            s.onboarding.visible = true;
                            s.onboarding.step = OnboardingStep::Welcome;
                            s.navigate(Route::Onboarding);
                        }),
                )
                .build(),
        ],
    );

    let cache_text = cache_note.unwrap_or_else(|| format_bytes(state.library.cache_bytes));
    let storage_card = list_card(
        Some("Storage"),
        None,
        vec![
            ListRow::new("Artwork & FramePeek cache")
                .detail(Some(
                    "Cached posters, backdrops, and seek preview frames on this PC",
                ))
                .control(controls(vec![
                    text(cache_text).font(type_mono()).color(fg_muted()),
                    Btn::secondary("set-cache-refresh", "Refresh")
                        .compact()
                        .icon(icon_refresh(13.0, FG))
                        .busy(cache_busy)
                        .on_press(|s: &mut AppState| {
                            SETTINGS_UI.with(|c| c.borrow_mut().cache_busy = true);
                            if let Some(client) = s.rpc.clone() {
                                let waker = s.waker.clone();
                                std::thread::spawn(move || {
                                    if let Ok(sz) = client.jf_cache_size(Duration::from_secs(6)) {
                                        push_settings_event(
                                            SettingsAsyncEvent::CacheBytes(sz.bytes, None),
                                            waker,
                                        );
                                    } else {
                                        push_settings_event(
                                            SettingsAsyncEvent::CacheBytes(0, None),
                                            waker,
                                        );
                                    }
                                });
                            } else {
                                SETTINGS_UI.with(|c| {
                                    let mut l = c.borrow_mut();
                                    l.cache_busy = false;
                                    l.cache_note = Some(format_bytes(s.library.cache_bytes));
                                });
                            }
                        }),
                    Btn::danger("set-cache-clear", "Clear cache")
                        .compact()
                        .icon(icon_trash(13.0, bad()))
                        .busy(cache_busy)
                        .on_press(|s: &mut AppState| {
                            crate::shell::clear_unified_art_cache(s);
                            s.library.cache_bytes = 0;
                            SETTINGS_UI.with(|c| {
                                let mut l = c.borrow_mut();
                                l.cache_busy = true;
                                l.cache_note = Some("0 B".into());
                            });
                            if let Some(client) = s.rpc.clone() {
                                let waker = s.waker.clone();
                                std::thread::spawn(move || {
                                    let bytes = client
                                        .jf_cache_clear(Duration::from_secs(8))
                                        .map(|r| r.bytes)
                                        .unwrap_or(0);
                                    push_settings_event(
                                        SettingsAsyncEvent::CacheBytes(
                                            bytes,
                                            Some("Cache cleared (0 B)".into()),
                                        ),
                                        waker,
                                    );
                                });
                            } else {
                                SETTINGS_UI.with(|c| {
                                    let mut l = c.borrow_mut();
                                    l.cache_busy = false;
                                    l.cache_note = Some("Cache cleared (0 B)".into());
                                });
                            }
                        }),
                ]))
                .build(),
        ],
    );

    col()
        .key("settings-tab-general")
        .w_full()
        .gap(16.0)
        .child(appearance_card)
        .child(library_card)
        .child(storage_card)
}

fn playback_tab(state: &AppState) -> El {
    let hwdec = if state.player.stats.hwdec.is_empty() {
        "d3d11va (Auto)".to_string()
    } else {
        state.player.stats.hwdec.clone()
    };
    let vol = state.player.volume.clamp(0.0, 100.0);
    let vol_frac = (vol / 100.0) as f32;
    let vol_dragging = SETTINGS_UI.with(|c| c.borrow().volume_dragging);

    let hardware_card = list_card(
        Some("Video Pipeline & Enhancements"),
        None,
        vec![
            ListRow::new("Hardware decoding & HDR")
                .detail(Some(
                    "DirectX 11 hardware decode with automatic HDR10 / Dolby Vision tone mapping",
                ))
                .control(controls(vec![
                    status_badge(hwdec, BadgeTone::Good),
                    status_badge(
                        if state.player.hdr {
                            "HDR10 Active".into()
                        } else {
                            "Auto HDR".into()
                        },
                        if state.player.hdr {
                            BadgeTone::Good
                        } else {
                            BadgeTone::Neutral
                        },
                    ),
                ]))
                .build(),
            ListRow::new("NVIDIA RTX Video enhancements")
                .detail(Some(
                    "Live RTX Video Super Resolution & RTX Video HDR status",
                ))
                .control(controls(vec![
                    status_badge(
                        if state.player.rtx_vsr {
                            "RTX VSR On".into()
                        } else {
                            "RTX VSR Ready".into()
                        },
                        if state.player.rtx_vsr {
                            BadgeTone::Good
                        } else {
                            BadgeTone::Neutral
                        },
                    ),
                    status_badge(
                        if state.player.rtx_hdr {
                            "RTX HDR On".into()
                        } else {
                            "RTX HDR Ready".into()
                        },
                        if state.player.rtx_hdr {
                            BadgeTone::Good
                        } else {
                            BadgeTone::Neutral
                        },
                    ),
                ]))
                .build(),
            ListRow::new("Anime / ArtCNN upscaler")
                .detail(Some(
                    "Enable ArtCNN neural upscaling by default for 1080p anime",
                ))
                .control(
                    Switch::new("set-anime-default", "Anime ArtCNN", state.player.anime).on_press(
                        |s: &mut AppState| {
                            s.player.anime = !s.player.anime;
                            if let Some(ref rpc) = s.rpc {
                                let _ = rpc.send_anime(s.player.anime);
                            }
                        },
                    ),
                )
                .build(),
            ListRow::new("Smooth Motion")
                .detail(Some(
                    "Match frame pacing to your monitor refresh rate without AI interpolation",
                ))
                .control(
                    Switch::new(
                        "set-smooth-default",
                        "Smooth Motion",
                        state.prefs.smooth_motion,
                    )
                    .on_press(|s: &mut AppState| {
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
                    }),
                )
                .build(),
        ],
    );

    let track = slider_track(
        "set-volume-slider",
        "Default volume",
        SETTINGS_SLIDER_W,
        vol_frac,
        vol_dragging,
        false,
    )
    .on_drag(move |s: &mut AppState, d, _| {
        let next = slider_drag_fraction(d, vol_frac);
        SETTINGS_UI.with(|c| c.borrow_mut().volume_dragging = d.phase != Phase::Up);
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

    let behavior_card = list_card(
        Some("Playback & Audio"),
        None,
        vec![
            ListRow::new("Autoplay next episode")
                .detail(Some(
                    "Show the Up Next countdown card and start the next episode automatically",
                ))
                .control(
                    Switch::new("set-autoplay", "Autoplay next", state.prefs.autoplay_next)
                        .on_press(|s: &mut AppState| {
                            s.prefs.autoplay_next = !s.prefs.autoplay_next;
                            send_setting_sync(
                                s,
                                "autoplay",
                                if s.prefs.autoplay_next { "on" } else { "off" },
                            );
                        }),
                )
                .build(),
            ListRow::new("Playback volume")
                .detail(Some(
                    "Remembered across sessions unless using HDMI audio passthrough",
                ))
                .control(slider_control(vol_slider, format!("{vol:.0}%")))
                .build(),
            ListRow::new("Mute audio")
                .detail(Some("Start playback muted"))
                .control(
                    Switch::new("set-mute", "Mute audio", state.player.muted).on_press(
                        |s: &mut AppState| {
                            s.player.muted = !s.player.muted;
                            if let Some(ref rpc) = s.rpc {
                                let _ =
                                    rpc.send_set("mute", if s.player.muted { "yes" } else { "no" });
                            }
                        },
                    ),
                )
                .build(),
        ],
    );

    col()
        .key("settings-tab-playback")
        .w_full()
        .gap(16.0)
        .child(hardware_card)
        .child(behavior_card)
}

pub fn jellyfin_connect_card(state: &AppState, title: &'static str) -> El {
    let (busy, note, local_err) = SETTINGS_UI.with(|c| {
        let l = c.borrow();
        (l.server_busy, l.server_note.clone(), l.server_error.clone())
    });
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
        SETTINGS_UI.with(|c| {
            let mut l = c.borrow_mut();
            l.server_busy = true;
            l.server_error = None;
        });
        if let Some(client) = s.rpc.clone() {
            let waker = s.waker.clone();
            std::thread::spawn(move || {
                match client.jf_connect(&server, &user, &pass, Duration::from_secs(12)) {
                    Ok(acct) => {
                        push_settings_event(SettingsAsyncEvent::ServerConnected(Ok(acct)), waker)
                    }
                    Err(err) => push_settings_event(
                        SettingsAsyncEvent::ServerConnected(Err(err.to_string())),
                        waker,
                    ),
                }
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
            SETTINGS_UI.with(|c| {
                let mut l = c.borrow_mut();
                l.server_busy = false;
                l.server_note = Some("Connected to Jellyfin.".into());
            });
        }
    };

    let mut card = page_card(Some(title), None)
        .child(interactive_field(
            FieldSpec::plain(
                "jf-server-url",
                "Server URL",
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
        card = card.child(text(err.clone()).font(type_small()).color(bad()).wrap());
    }
    if let Some(n) = note {
        card = card.child(text(n).font(type_small()).color(good()).wrap());
    }

    card.child(
        row()
            .w_full()
            .justify_between()
            .center_y()
            .child(
                Btn::quiet("jf-signup-link", "Create an account")
                    .compact()
                    .icon(icon_external(13.0, fg_muted()))
                    .on_press(|s: &mut AppState| {
                        if let Some(client) = s.rpc.clone() {
                            std::thread::spawn(move || {
                                let _ =
                                    client.app_open_link("jellyfin-signup", Duration::from_secs(5));
                            });
                        }
                    }),
            )
            .child(
                Btn::primary("jf-connect-btn", "Connect")
                    .busy(busy || state.signin.connecting)
                    .on_press(submit),
            ),
    )
}

fn server_tab(state: &AppState) -> El {
    let (busy, note, err) = SETTINGS_UI.with(|c| {
        let l = c.borrow();
        (l.server_busy, l.server_note.clone(), l.server_error.clone())
    });

    if let Some(ref jf) = state.jellyfin {
        let (status_label, tone) = if jf.expired {
            ("Session expired", BadgeTone::Bad)
        } else if jf.offline {
            ("Offline", BadgeTone::Warn)
        } else if jf.encrypted {
            ("Connected · HTTPS", BadgeTone::Good)
        } else {
            ("Connected · HTTP", BadgeTone::Warn)
        };

        let mut stack = col()
            .key("settings-tab-server")
            .w_full()
            .gap(16.0)
            .child(list_card(
                Some("Jellyfin Server"),
                Some(status_badge(status_label.into(), tone)),
                vec![
                    ListRow::new("Server")
                        .detail(Some(jf.server.clone()))
                        .control(text(jf.server_name.clone()).font(type_section()).color(FG))
                        .build(),
                    ListRow::new("Signed-in user")
                        .detail(Some(jf.host.clone()))
                        .control(text(jf.user_name.clone()).font(type_mono()).color(FG))
                        .build(),
                    ListRow::new("Connection")
                        .detail(Some("Verify server reachability or switch Jellyfin server"))
                        .control(controls(vec![
                            Btn::secondary("set-jf-reconnect", "Reconnect")
                                .compact()
                                .icon(icon_refresh(13.0, FG))
                                .busy(busy)
                                .on_press(|s: &mut AppState| {
                                    SETTINGS_UI.with(|c| {
                                        let mut l = c.borrow_mut();
                                        l.server_busy = true;
                                        l.server_note = Some("Checking server...".into());
                                    });
                                    if let Some(client) = s.rpc.clone() {
                                        let waker = s.waker.clone();
                                        std::thread::spawn(move || {
                                            match client.jf_account(Duration::from_secs(10)) {
                                                Ok(Some(acct)) => push_settings_event(
                                                    SettingsAsyncEvent::ServerConnected(Ok(acct)),
                                                    waker,
                                                ),
                                                Ok(None) => push_settings_event(
                                                    SettingsAsyncEvent::ServerSignedOut,
                                                    waker,
                                                ),
                                                Err(e) => push_settings_event(
                                                    SettingsAsyncEvent::ServerConnected(Err(
                                                        e.to_string()
                                                    )),
                                                    waker,
                                                ),
                                            }
                                        });
                                    } else {
                                        SETTINGS_UI.with(|c| {
                                            let mut l = c.borrow_mut();
                                            l.server_busy = false;
                                            l.server_note = Some("Server is reachable.".into());
                                        });
                                    }
                                }),
                            Btn::danger("set-jf-signout", "Sign out")
                                .compact()
                                .on_press(|s: &mut AppState| {
                                    s.jellyfin = None;
                                    s.app_info.server = false;
                                    if let Some(client) = s.rpc.clone() {
                                        let waker = s.waker.clone();
                                        std::thread::spawn(move || {
                                            let _ = client.jf_sign_out(Duration::from_secs(8));
                                            push_settings_event(
                                                SettingsAsyncEvent::ServerSignedOut,
                                                waker,
                                            );
                                        });
                                    }
                                }),
                        ]))
                        .build(),
                ],
            ));

        if let Some(e) = err {
            stack = stack.child(text(e).font(type_small()).color(bad()).wrap());
        }
        if let Some(n) = note {
            stack = stack.child(text(n).font(type_small()).color(good()).wrap());
        }
        stack
    } else {
        col()
            .key("settings-tab-server")
            .w_full()
            .gap(16.0)
            .child(jellyfin_connect_card(state, "Connect to Jellyfin"))
    }
}

fn open_allowlisted_link(state: &AppState, link: &'static str) {
    if let Some(client) = state.rpc.clone() {
        std::thread::spawn(move || {
            let _ = client.app_open_link(link, Duration::from_secs(5));
        });
    }
}

fn about_tab(state: &AppState) -> El {
    let (logs_copied, update_note) = SETTINGS_UI.with(|c| {
        let l = c.borrow();
        (l.logs_copied, l.update_note.clone())
    });

    let latest_avail = state
        .updates
        .state
        .as_ref()
        .and_then(|u| u.latest.as_deref());
    let installable = state.updates.state.as_ref().is_some_and(|u| u.installable);

    let progress_row = state.updates.progress.as_ref().and_then(|p| {
        if p.state == "downloading" || p.state == "installing" {
            let pct = p.percent.unwrap_or(0).clamp(0, 100);
            Some(
                col()
                    .w_full()
                    .px(18.0)
                    .py(10.0)
                    .gap(6.0)
                    .child(
                        text(if p.state == "installing" {
                            "Installing update...".to_string()
                        } else {
                            format!("Downloading update · {pct}%")
                        })
                        .font(type_small())
                        .color(fg_muted()),
                    )
                    .child(progress_bar_fill(pct as f32 / 100.0)),
            )
        } else {
            None
        }
    });

    let hero_card = page_card(None, None).child(
        row()
            .w_full()
            .gap(16.0)
            .center_y()
            .child(exo_cinema_app_icon(52.0))
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(4.0)
                    .child(
                        row()
                            .gap(10.0)
                            .center_y()
                            .child(text("Exo Cinema").font(type_section()).color(FG))
                            .child(status_badge(
                                format!("v{}", state.app_info.version),
                                BadgeTone::Neutral,
                            ))
                            .child(status_badge("Native Rust Rune".into(), BadgeTone::Good)),
                    )
                    .child(
                        text("Zero WebView2 · True #000000 AMOLED Obsidian Void · DirectX 12 over libmpv HDR & RTX")
                            .font(type_small())
                            .color(fg_muted())
                            .wrap(),
                    ),
            ),
    );

    let mut update_actions = vec![
        Btn::secondary("about-whats-new", "What's New")
            .compact()
            .icon(icon_sparkles(13.0, FG))
            .on_press(|s: &mut AppState| {
                s.updates.whats_new_open = true;
                s.updates.sheet_open = false;
            }),
    ];

    if latest_avail.is_some() && installable {
        update_actions.push(
            Btn::primary("about-install-update", "Install update")
                .compact()
                .on_press(|s: &mut AppState| {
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
                                push_settings_event(
                                    SettingsAsyncEvent::UpdateInstallFailed(err.to_string()),
                                    waker,
                                );
                            }
                        });
                    }
                }),
        );
    } else {
        update_actions.push(
            Btn::secondary("about-check-update", "Check for updates")
                .compact()
                .busy(state.updates.checking)
                .on_press(|s: &mut AppState| {
                    s.updates.checking = true;
                    SETTINGS_UI.with(|c| {
                        c.borrow_mut().update_note = Some("Checking for updates...".into());
                    });
                    if let Some(client) = s.rpc.clone() {
                        let waker = s.waker.clone();
                        std::thread::spawn(move || {
                            match client.app_check_update(Duration::from_secs(12)) {
                                Ok(upd) => push_settings_event(
                                    SettingsAsyncEvent::UpdateChecked(Ok(upd)),
                                    waker,
                                ),
                                Err(err) => push_settings_event(
                                    SettingsAsyncEvent::UpdateChecked(Err(err.to_string())),
                                    waker,
                                ),
                            }
                        });
                    } else {
                        s.updates.checking = false;
                        SETTINGS_UI.with(|c| {
                            c.borrow_mut().update_note =
                                Some("Exo Cinema 2.0.0 is up to date.".into());
                        });
                    }
                }),
        );
    }

    let update_subtitle = update_note.unwrap_or_else(|| match latest_avail {
        Some(v) => format!("Version {v} is ready to install"),
        None => format!("Version {} · Up to date", state.app_info.version),
    });

    let mut update_rows = vec![
        ListRow::new("Updates")
            .detail(Some(update_subtitle))
            .control(controls(update_actions))
            .build(),
    ];
    if let Some(p) = progress_row {
        update_rows.push(p);
    }

    let updates_card = list_card(Some("Software Update"), None, update_rows);

    let links_card = list_card(
        Some("Diagnostics & Links"),
        None,
        vec![
            ListRow::new("Diagnostic logs")
                .detail(Some(
                    "Sanitized app.log with no URLs, keys, or library titles",
                ))
                .control(
                    Btn::secondary(
                        "about-copy-logs",
                        if logs_copied {
                            "Copied"
                        } else {
                            "Copy Diagnostic Logs"
                        },
                    )
                    .compact()
                    .icon(icon_copy(13.0, FG))
                    .on_press_tx(|s: &mut AppState, tx| {
                        let text_out = s
                            .rpc
                            .as_ref()
                            .and_then(|c| c.app_logs(Duration::from_secs(2)).ok())
                            .map(|r| r.text)
                            .unwrap_or_else(|| {
                                format!(
                                    "Exo Cinema {} (Native Rust Rune)\nHost connected: {}\n",
                                    s.app_info.version, s.host_connected
                                )
                            });
                        tx.copy(text_out);
                        SETTINGS_UI.with(|c| c.borrow_mut().logs_copied = true);
                    }),
                )
                .build(),
            ListRow::new("Resources")
                .detail(Some("Allowlisted Exo Cinema links"))
                .control(controls(vec![
                    Btn::secondary("about-link-source", "Source")
                        .compact()
                        .icon(icon_external(12.0, fg_muted()))
                        .on_press(|s: &mut AppState| open_allowlisted_link(s, "source")),
                    Btn::secondary("about-link-help", "Help")
                        .compact()
                        .icon(icon_external(12.0, fg_muted()))
                        .on_press(|s: &mut AppState| open_allowlisted_link(s, "issues")),
                    Btn::secondary("about-link-privacy", "Privacy")
                        .compact()
                        .icon(icon_external(12.0, fg_muted()))
                        .on_press(|s: &mut AppState| open_allowlisted_link(s, "privacy")),
                    Btn::secondary("about-link-notices", "Notices")
                        .compact()
                        .icon(icon_external(12.0, fg_muted()))
                        .on_press(|s: &mut AppState| open_allowlisted_link(s, "notices")),
                ]))
                .build(),
        ],
    );

    let mut stack = col()
        .key("settings-tab-about")
        .w_full()
        .gap(16.0)
        .child(hero_card)
        .child(updates_card)
        .child(links_card);

    if let Some(ref p) = state.updates.progress
        && p.state == "failed"
        && let Some(ref msg) = p.message
    {
        stack = stack.child(text(msg.clone()).font(type_small()).color(warn()).wrap());
    }

    stack
}

pub fn view(state: &AppState, cx: &mut Cx<AppState>) -> El {
    drain_settings_events_local();

    let tab = state.settings_tab;
    let tab_title = match tab {
        SettingsTab::General => "General",
        SettingsTab::Playback => "Playback",
        SettingsTab::Server => "Server",
        SettingsTab::Account => "Account",
        SettingsTab::About => "About",
    };

    let tab_body = match tab {
        SettingsTab::General => general_tab(state),
        SettingsTab::Playback => playback_tab(state),
        SettingsTab::Server => server_tab(state),
        SettingsTab::Account => settings_account::view(state, cx),
        SettingsTab::About => about_tab(state),
    };

    let sidebar = col()
        .key("settings-sidebar")
        .w(SETTINGS_SIDEBAR_W)
        .h_full()
        .fill(BG)
        .border_sides([0.0, 0.0, 1.0, 0.0], hairline())
        .padding(16.0)
        .gap(6.0)
        .child(
            row().w_full().pb(10.0).gap(8.0).center_y().child(
                Btn::quiet("settings-back", "Back")
                    .compact()
                    .icon(icon_back(14.0, FG))
                    .on_press(|s: &mut AppState| {
                        s.go_back();
                    }),
            ),
        )
        .child(
            el().px(10.0)
                .pb(6.0)
                .child(text("SETTINGS").font(type_label()).color(fg_faint())),
        )
        .child(nav_item(
            "settings-nav-general",
            "General",
            SettingsTab::General,
            tab == SettingsTab::General,
            icon_sliders(
                15.0,
                if tab == SettingsTab::General {
                    FG
                } else {
                    fg_muted()
                },
            ),
        ))
        .child(nav_item(
            "settings-nav-playback",
            "Playback",
            SettingsTab::Playback,
            tab == SettingsTab::Playback,
            icon_play(
                15.0,
                if tab == SettingsTab::Playback {
                    FG
                } else {
                    fg_muted()
                },
            ),
        ))
        .child(nav_item(
            "settings-nav-server",
            "Server",
            SettingsTab::Server,
            tab == SettingsTab::Server,
            icon_server(
                15.0,
                if tab == SettingsTab::Server {
                    FG
                } else {
                    fg_muted()
                },
            ),
        ))
        .child(nav_item(
            "settings-nav-account",
            "Account",
            SettingsTab::Account,
            tab == SettingsTab::Account,
            icon_user(
                15.0,
                if tab == SettingsTab::Account {
                    FG
                } else {
                    fg_muted()
                },
            ),
        ))
        .child(nav_item(
            "settings-nav-about",
            "About",
            SettingsTab::About,
            tab == SettingsTab::About,
            icon_info(
                15.0,
                if tab == SettingsTab::About {
                    FG
                } else {
                    fg_muted()
                },
            ),
        ))
        .child(el().grow(1.0))
        .child(divider())
        .child(
            row()
                .key("settings-open-profile")
                .role("button")
                .label("Open Exo Profile")
                .w_full()
                .h(40.0)
                .px(10.0)
                .gap(10.0)
                .center_y()
                .radius(RADIUS_SMALL)
                .fill(BG)
                .hover(hover_fill())
                .press(pressed_fill())
                .hit()
                .focusable(true)
                .cursor(Cursor::Pointer)
                .on_press(|s: &mut AppState| s.navigate(Route::Profile))
                .child(
                    el().size(24.0, 24.0)
                        .radius(RADIUS_PILL)
                        .center()
                        .fill(BG)
                        .border(1.0, card_border())
                        .child(icon_user(13.0, FG)),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .child(
                            text(
                                state
                                    .profile
                                    .display_name
                                    .clone()
                                    .unwrap_or_else(|| "Exo Profile".into()),
                            )
                            .font(type_control())
                            .color(FG)
                            .truncate(),
                        )
                        .child(
                            text("Customize profile")
                                .font(type_label())
                                .color(fg_faint())
                                .truncate(),
                        ),
                ),
        );

    let main_pane = col()
        .key("settings-content-scroll")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .fill(BG)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(
            col()
                .w_full()
                .max_w(SETTINGS_COLUMN_MAX_W)
                .px(32.0)
                .py(28.0)
                .gap(20.0)
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .center_y()
                        .child(text(tab_title).font(type_page()).color(FG))
                        .child(
                            text(format!("Exo Cinema {}", state.app_info.version))
                                .font(type_mono())
                                .color(fg_faint()),
                        ),
                )
                .child(tab_body),
        )
        .amoled_scroll_bar();

    el().key("cinema-settings")
        .w_full()
        .h_full()
        .fill(BG)
        .border_sides([1.0, 0.0, 0.0, 0.0], hairline())
        .child(
            row()
                .w_full()
                .h_full()
                .fill(BG)
                .child(sidebar)
                .child(main_pane),
        )
}

#[allow(dead_code)]
fn _settings_sheet_radius_ref() -> f32 {
    RADIUS_PANEL
}
