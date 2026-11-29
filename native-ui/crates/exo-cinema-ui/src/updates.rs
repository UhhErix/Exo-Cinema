use crate::state::{AppState, WhatsNewItem, WhatsNewRelease};
use cinema_rpc::UpdateProgressPayload;
use exo_kit::{
    BG, BadgeTone, Btn, ExoScrollBar, FG, IconBtn, RADIUS_PANEL, RADIUS_PILL, RADIUS_SHEET,
    RADIUS_SMALL, amoled_card, bad, border_elevated, card_border, controls, divider,
    exo_cinema_app_icon, fg_faint, fg_muted, icon_close, icon_copy, icon_download, icon_film,
    icon_home, icon_lock, icon_play, icon_search, icon_skip_forward, icon_sliders, icon_sparkles,
    icon_tv, icon_volume, progress_bar_fill, progress_bar_indeterminate, scrim_fill, status_badge,
    type_body, type_control, type_label, type_mono, type_section, type_small, type_title,
};
use rune::{Cx, El, ScrollSpec, col, el, row, text};
use std::cell::Cell;
use std::time::Duration;

thread_local! {
    static LOGS_COPIED: Cell<bool> = const { Cell::new(false) };
}

fn news_icon(name: &str) -> El {
    match name {
        "Library" => icon_film(16.0, FG),
        "Sync" => icon_tv(16.0, FG),
        "Play" => icon_play(15.0, FG),
        "Glass" => icon_sparkles(16.0, FG),
        "Tracks" => icon_sliders(16.0, FG),
        "Skip" => icon_skip_forward(15.0, FG),
        "Home" => icon_home(16.0, FG),
        "Search" => icon_search(15.0, FG),
        "Private" => icon_lock(15.0, FG),
        "Sound" => icon_volume(16.0, FG),
        _ => icon_sparkles(16.0, FG),
    }
}

fn start_install(state: &mut AppState) {
    state.updates.whats_new_open = false;
    state.updates.sheet_open = true;
    state.updates.progress = Some(UpdateProgressPayload {
        state: "downloading".into(),
        percent: Some(0),
        message: None,
    });
    if let Some(client) = state.rpc.clone() {
        std::thread::spawn(move || {
            let _ = client.app_install_update(Duration::from_secs(30));
        });
    }
}

fn close_whats_new(state: &mut AppState) {
    state.updates.whats_new_open = false;
    let ver = state.app_info.version.clone();
    state.app_info.whats_new_seen = Some(ver.clone());
    if let Some(client) = state.rpc.clone() {
        std::thread::spawn(move || {
            let _ = client.app_set(None, Some(&ver), None, Duration::from_secs(8));
        });
    }
}

fn release_item_row(item: &WhatsNewItem) -> El {
    row()
        .w_full()
        .gap(14.0)
        .items_start()
        .child(
            el().size(34.0, 34.0)
                .radius(RADIUS_SMALL)
                .center()
                .fill(BG)
                .border(1.0, card_border())
                .child(news_icon(&item.icon)),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(3.0)
                .child(
                    text(item.title.clone())
                        .font(type_section())
                        .color(FG)
                        .wrap(),
                )
                .child(
                    text(item.detail.clone())
                        .font(type_small())
                        .color(fg_muted())
                        .wrap(),
                ),
        )
}

fn release_section(release: &WhatsNewRelease, first: bool) -> El {
    let mut section = col().w_full().gap(12.0);
    if !first {
        section = section.child(divider()).child(
            row()
                .w_full()
                .pt(4.0)
                .gap(8.0)
                .center_y()
                .child(
                    text(format!("Version {}", release.version))
                        .font(type_label())
                        .color(fg_faint()),
                ),
        );
    }
    for item in &release.items {
        section = section.child(release_item_row(item));
    }
    section
}

fn whats_new_dialog(state: &AppState) -> El {
    let latest_version = state
        .updates
        .releases
        .first()
        .map(|r| r.version.as_str())
        .unwrap_or(&state.app_info.version);
    let can_install = state
        .updates
        .state
        .as_ref()
        .is_some_and(|u| u.latest.is_some() && u.installable);

    let header = row()
        .w_full()
        .px(24.0)
        .py(20.0)
        .gap(14.0)
        .center_y()
        .justify_between()
        .child(
            row()
                .gap(12.0)
                .center_y()
                .child(exo_cinema_app_icon(38.0))
                .child(
                    col()
                        .gap(2.0)
                        .child(
                            row()
                                .gap(8.0)
                                .center_y()
                                .child(text("What's New").font(type_title()).color(FG))
                                .child(status_badge(
                                    format!("v{latest_version}"),
                                    BadgeTone::Good,
                                )),
                        )
                        .child(
                            text("Exo Cinema Changelog")
                                .font(type_small())
                                .color(fg_muted()),
                        ),
                ),
        )
        .child(
            IconBtn::quiet(
                "whats-new-close",
                "Close What's New",
                icon_close(14.0, fg_muted()),
            )
            .compact()
            .on_press(close_whats_new),
        );

    let mut list = col().w_full().px(24.0).py(20.0).gap(16.0);
    for (idx, rel) in state.updates.releases.iter().take(6).enumerate() {
        list = list.child(release_section(rel, idx == 0));
    }

    let mut foot_buttons = Vec::new();
    if can_install {
        foot_buttons.push(
            Btn::secondary("whats-new-later", "Close").on_press(close_whats_new),
        );
        foot_buttons.push(
            Btn::primary("whats-new-install", "Install & Restart")
                .icon(icon_download(14.0, BG))
                .on_press(start_install),
        );
    } else {
        foot_buttons.push(
            Btn::primary("whats-new-continue", "Continue").on_press(close_whats_new),
        );
    }

    let footer = row()
        .w_full()
        .px(24.0)
        .py(16.0)
        .justify_between()
        .center_y()
        .child(
            text(format!("{} releases", state.updates.releases.len()))
                .font(type_mono())
                .color(fg_faint()),
        )
        .child(controls(foot_buttons));

    col()
        .key("whats-new-dialog")
        .role("dialog")
        .label("What's New in Exo Cinema")
        .w(580.0)
        .max_h(660.0)
        .radius(RADIUS_SHEET)
        .continuous_corners()
        .clip_rounded(RADIUS_SHEET)
        .fill(BG)
        .border(1.0, border_elevated())
        .hit()
        .child(header)
        .child(divider())
        .child(
            col()
                .key("whats-new-scroll")
                .w_full()
                .shrink()
                .min_h(0.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(list)
                .amoled_scroll_bar(),
        )
        .child(divider())
        .child(footer)
}

fn update_sheet_dialog(state: &AppState) -> El {
    let target_ver = state
        .updates
        .state
        .as_ref()
        .and_then(|u| u.latest.as_deref())
        .unwrap_or(&state.app_info.version);
    let retry = state.updates.state.as_ref().is_some_and(|u| u.retry);
    let progress = state.updates.progress.as_ref();
    let p_state = progress.map(|p| p.state.as_str()).unwrap_or("offer");
    let copied = LOGS_COPIED.with(Cell::get);

    let body = match p_state {
        "downloading" => {
            let pct = progress.and_then(|p| p.percent).unwrap_or(0).clamp(0, 100);
            col()
                .w_full()
                .gap(10.0)
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .child(text("Downloading update").font(type_control()).color(FG))
                        .child(text(format!("{pct}%")).font(type_mono()).color(fg_muted())),
                )
                .child(progress_bar_fill(pct as f32 / 100.0))
        }
        "installing" => col()
            .w_full()
            .gap(10.0)
            .child(
                text("Installing and restarting Exo Cinema...")
                    .font(type_control())
                    .color(FG),
            )
            .child(progress_bar_indeterminate()),
        "failed" => {
            let reason = progress
                .and_then(|p| p.message.clone())
                .unwrap_or_else(|| "The update could not be downloaded or verified.".into());
            col()
                .w_full()
                .gap(12.0)
                .child(
                    amoled_card(RADIUS_SMALL)
                        .padding(12.0)
                        .child(text(reason).font(type_small()).color(bad()).wrap()),
                )
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .center_y()
                        .child(
                            Btn::secondary(
                                "update-copy-logs",
                                if copied { "Copied" } else { "Copy logs" },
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
                                        format!("Exo Cinema {} update failure log\n", s.app_info.version)
                                    });
                                tx.copy(text_out);
                                LOGS_COPIED.with(|c| c.set(true));
                            }),
                        )
                        .child(controls(vec![
                            Btn::secondary("update-not-now", "Not now").on_press(
                                |s: &mut AppState| {
                                    s.updates.sheet_open = false;
                                },
                            ),
                            Btn::primary("update-retry", "Try again").on_press(start_install),
                        ])),
                )
        }
        _ => {
            let mut offer = col().w_full().gap(14.0);
            if retry {
                offer = offer.child(
                    text(format!(
                        "Exo Cinema {target_ver} did not finish installing last time."
                    ))
                    .font(type_small())
                    .color(bad())
                    .wrap(),
                );
            } else {
                offer = offer.child(
                    text(format!(
                        "Exo Cinema {target_ver} is ready to download and install. Playback is never interrupted."
                    ))
                    .font(type_body())
                    .color(fg_muted())
                    .wrap(),
                );
            }
            offer.child(
                row().w_full().justify_end().child(controls(vec![
                    Btn::secondary("update-dismiss", "Not now").on_press(|s: &mut AppState| {
                        s.updates.sheet_open = false;
                    }),
                    Btn::primary("update-install-now", "Install & Restart")
                        .icon(icon_download(14.0, BG))
                        .on_press(start_install),
                ])),
            )
        }
    };

    col()
        .key("update-offer-dialog")
        .role("dialog")
        .label("Software Update")
        .w(480.0)
        .padding(24.0)
        .gap(16.0)
        .radius(RADIUS_PANEL)
        .continuous_corners()
        .fill(BG)
        .border(1.0, border_elevated())
        .hit()
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(
                    row()
                        .gap(12.0)
                        .center_y()
                        .child(exo_cinema_app_icon(36.0))
                        .child(
                            col()
                                .gap(2.0)
                                .child(
                                    text(format!("Exo Cinema {target_ver}"))
                                        .font(type_title())
                                        .color(FG),
                                )
                                .child(
                                    text("Software Update")
                                        .font(type_small())
                                        .color(fg_muted()),
                                ),
                        ),
                )
                .child(
                    IconBtn::quiet(
                        "update-sheet-close",
                        "Close update dialog",
                        icon_close(14.0, fg_muted()),
                    )
                    .compact()
                    .on_press(|s: &mut AppState| {
                        s.updates.sheet_open = false;
                    }),
                ),
        )
        .child(divider())
        .child(body)
}

pub fn view(state: &AppState, _cx: &mut Cx<AppState>) -> El {
    let dialog = if state.updates.sheet_open {
        update_sheet_dialog(state)
    } else {
        whats_new_dialog(state)
    };

    el().key("cinema-updates-sheet")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(scrim_fill())
        .center()
        .hit()
        .on_background_press(|s: &mut AppState| {
            let busy = s
                .updates
                .progress
                .as_ref()
                .is_some_and(|p| p.state == "downloading" || p.state == "installing");
            if !busy {
                if s.updates.whats_new_open {
                    close_whats_new(s);
                }
                s.updates.sheet_open = false;
            }
        })
        .child(dialog)
}

#[allow(dead_code)]
fn _updates_radius_ref() -> f32 {
    RADIUS_PILL
}
