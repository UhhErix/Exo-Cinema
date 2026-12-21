use crate::state::{AppState, WhatsNewItem, WhatsNewRelease, version_label};
use cinema_rpc::UpdateProgressPayload;
use exo_kit::{
    Btn, FG, Ground, Material, ModalHost, PRIMARY_FG, RADIUS_SMALL, SHEET_PAD, SHEET_W, SPACE_8,
    SPACE_16, SPACE_24, Tone, UPDATE_SHEET_W, bad, chip_on_glass, close_group, controls, divider,
    exo_cinema_app_icon, fg_secondary, fg_tertiary, icon_copy, icon_download, icon_film, icon_home,
    icon_lock, icon_play, icon_search, icon_skip_forward, icon_sliders, icon_sparkles, icon_tv,
    icon_volume, progress_bar_fill, progress_bar_indeterminate, settings_sheet_size, sheet_header,
    status_text, type_body, type_control, type_label, type_section,
};
use rune::{Cx, El, Tx, col, el, row, text};
use std::cell::Cell;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

thread_local! {
    static LOGS_COPIED: Cell<bool> = const { Cell::new(false) };
}

static PENDING_COPY: OnceLock<Mutex<Option<String>>> = OnceLock::new();
static PENDING_INSTALL_ERROR: OnceLock<Mutex<Option<String>>> = OnceLock::new();

pub(crate) fn drain(state: &mut AppState, tx: &mut Tx) -> bool {
    let mut changed = false;
    if let Some(slot) = PENDING_COPY.get()
        && let Ok(mut guard) = slot.lock()
        && let Some(text) = guard.take()
    {
        tx.copy(text);
        LOGS_COPIED.with(|c| c.set(true));
        changed = true;
    }
    if let Some(slot) = PENDING_INSTALL_ERROR.get()
        && let Ok(mut guard) = slot.lock()
        && let Some(err) = guard.take()
    {
        state.updates.progress = Some(UpdateProgressPayload {
            state: "failed".into(),
            percent: None,
            message: Some(err),
        });
        changed = true;
    }
    changed
}

const WHATS_NEW_SHOWN: usize = 6;

fn whats_new_footer_text(total: usize) -> String {
    let shown = total.min(WHATS_NEW_SHOWN);
    if shown == total {
        if total == 1 {
            "1 release".into()
        } else {
            format!("{total} releases")
        }
    } else {
        format!("Showing {shown} of {total} releases")
    }
}

fn latest_chip(version: &str) -> String {
    let label = version_label(version);
    if label.starts_with("Beta ") {
        label
    } else {
        format!("v{label}")
    }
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
    LOGS_COPIED.with(|c| c.set(false));
    state.updates.whats_new_open = false;
    state.updates.sheet_open = true;
    state.updates.progress = Some(UpdateProgressPayload {
        state: "downloading".into(),
        percent: Some(0),
        message: None,
    });
    if let Some(client) = state.rpc.clone() {
        let waker = state.waker.clone();
        crate::rpc_pool::spawn(move || {
            if let Err(err) = client.app_install_update(Duration::from_secs(30)) {
                if let Ok(mut guard) = PENDING_INSTALL_ERROR
                    .get_or_init(|| Mutex::new(None))
                    .lock()
                {
                    *guard = Some(err.to_string());
                }
                if let Some(ref w) = waker {
                    w();
                }
            }
        });
    }
}

fn close_whats_new(state: &mut AppState) {
    state.updates.whats_new_open = false;
    let ver = state.app_info.version.clone();
    state.app_info.whats_new_seen = Some(ver.clone());
    if let Some(client) = state.rpc.clone() {
        crate::rpc_pool::spawn(move || {
            let _ = client.app_set(None, Some(&ver), None, Duration::from_secs(8));
        });
    }
}

fn close_update_sheet(state: &mut AppState) {
    let busy = state
        .updates
        .progress
        .as_ref()
        .is_some_and(|p| p.state == "downloading" || p.state == "installing");
    if !busy {
        state.updates.sheet_open = false;
        LOGS_COPIED.with(|c| c.set(false));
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
                .fill(chip_on_glass())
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
                        .font(type_label())
                        .color(fg_secondary())
                        .wrap(),
                ),
        )
}

fn release_section(release: &WhatsNewRelease, first: bool) -> El {
    let mut section = col().w_full().gap(12.0);
    if !first {
        section = section.child(divider()).child(
            row().w_full().pt(4.0).gap(8.0).center_y().child(
                text(format!("Version {}", version_label(&release.version)))
                    .font(type_label())
                    .color(fg_tertiary()),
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

    let header = sheet_header(
        "What's New",
        Some(
            row()
                .gap(SPACE_8)
                .center_y()
                .child(exo_cinema_app_icon(28.0))
                .child(status_text(latest_chip(latest_version), Tone::Good)),
        ),
        vec![close_group(
            "whats-new-close",
            "Close What's New",
            close_whats_new,
        )],
    );

    let sections: Vec<El> = state
        .updates
        .releases
        .iter()
        .take(WHATS_NEW_SHOWN)
        .enumerate()
        .map(|(idx, rel)| release_section(rel, idx == 0))
        .collect();

    let mut foot_buttons = Vec::new();
    if can_install {
        foot_buttons.push(Btn::quiet("whats-new-later", "Not now").on_press(close_whats_new));
        foot_buttons.push(
            Btn::primary("whats-new-install", "Install update")
                .icon(icon_download(14.0, PRIMARY_FG))
                .on_press(start_install),
        );
    } else {
        foot_buttons.push(Btn::primary("whats-new-continue", "Continue").on_press(close_whats_new));
    }

    let footer = col().w_full().child(divider()).child(
        row()
            .w_full()
            .px(SHEET_PAD)
            .py(SPACE_16)
            .justify_between()
            .center_y()
            .child(
                text(whats_new_footer_text(state.updates.releases.len()))
                    .font(type_label())
                    .color(fg_tertiary()),
            )
            .child(controls(foot_buttons)),
    );

    let (room_w, room_h) = settings_sheet_size(state.window_width, state.window_height);
    let sheet_w = room_w.min(SHEET_W);
    let sheet_h = room_h.min(660.0);
    ModalHost::new("whats-new-dialog", close_whats_new)
        .label("What's New")
        .return_focus(if state.settings_open {
            "about-whats-new-btn"
        } else {
            "nav-settings"
        })
        .width(sheet_w)
        .max_h(sheet_h)
        .material(Material::Dialog)
        .ground(Ground::Void)
        .header(header)
        .footer(footer)
        .body_padding(SHEET_PAD, SPACE_16)
        .body_gap(SPACE_16)
        .children(sections)
        .build()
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
                    text(format!("Downloading · {pct}%"))
                        .font(type_control())
                        .color(fg_secondary()),
                )
                .child(progress_bar_fill(pct as f32 / 100.0))
        }
        "installing" => col()
            .w_full()
            .gap(10.0)
            .child(
                text("Installing…")
                    .font(type_control())
                    .color(fg_secondary()),
            )
            .child(progress_bar_indeterminate()),
        "failed" => {
            let reason = progress
                .and_then(|p| p.message.clone())
                .unwrap_or_else(|| "The update could not be downloaded or verified.".into());
            col()
                .w_full()
                .gap(12.0)
                .child(text(reason).font(type_body()).color(bad()).wrap())
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .center_y()
                        .child(
                            Btn::quiet(
                                "update-copy-logs",
                                if copied { "Copied" } else { "Copy logs" },
                            )
                            .compact()
                            .icon(icon_copy(13.0, FG))
                            .on_press_tx(|s: &mut AppState, tx| {
                                let fallback = format!(
                                    "Exo Cinema {} update failure log\n",
                                    version_label(&s.app_info.version)
                                );
                                if let Some(client) = s.rpc.clone() {
                                    let waker = s.waker.clone();
                                    crate::rpc_pool::spawn(move || {
                                        let text_out = client
                                            .app_logs(Duration::from_secs(4))
                                            .ok()
                                            .map(|r| r.text)
                                            .unwrap_or(fallback);
                                        if let Ok(mut guard) =
                                            PENDING_COPY.get_or_init(|| Mutex::new(None)).lock()
                                        {
                                            *guard = Some(text_out);
                                        }
                                        if let Some(ref w) = waker {
                                            w();
                                        }
                                    });
                                } else {
                                    tx.copy(fallback);
                                    LOGS_COPIED.with(|c| c.set(true));
                                }
                            }),
                        )
                        .child(controls(vec![
                            Btn::quiet("update-not-now", "Not now").on_press(close_update_sheet),
                            Btn::primary("update-retry", "Try again").on_press(start_install),
                        ])),
                )
        }
        _ => {
            let mut offer = col().w_full().gap(14.0);
            if retry {
                offer = offer.child(
                    text(format!(
                        "The last install of Exo Cinema {} did not finish.",
                        version_label(target_ver)
                    ))
                    .font(type_body())
                    .color(bad())
                    .wrap(),
                );
            }
            offer.child(row().w_full().justify_end().child(controls(vec![
                Btn::quiet("update-dismiss", "Not now").on_press(close_update_sheet),
                Btn::primary("update-install-now", "Install update")
                    .icon(icon_download(14.0, PRIMARY_FG))
                    .on_press(start_install),
            ])))
        }
    };

    let busy = p_state == "downloading" || p_state == "installing";
    let header_actions = if busy {
        Vec::new()
    } else {
        vec![close_group(
            "update-sheet-close",
            "Close update dialog",
            close_update_sheet,
        )]
    };
    let header = sheet_header(
        "Update available",
        Some(
            row()
                .gap(SPACE_8)
                .center_y()
                .child(exo_cinema_app_icon(28.0))
                .child(
                    text(format!("Exo Cinema {}", version_label(target_ver)))
                        .font(type_body())
                        .color(fg_secondary()),
                ),
        ),
        header_actions,
    );

    let offer_w = UPDATE_SHEET_W
        .max(480.0)
        .min((state.window_width - SPACE_24 * 2.0).max(280.0));
    ModalHost::new("update-offer-dialog", close_update_sheet)
        .label("Update available")
        .return_focus("nav-updates")
        .width(offer_w)
        .material(Material::Dialog)
        .ground(Ground::Void)
        .click_outside(!busy)
        .header(header)
        .body_padding(SHEET_PAD, SPACE_16)
        .body_gap(SPACE_16)
        .child(divider())
        .child(body)
        .build()
}

pub fn view(state: &AppState, _cx: &mut Cx<AppState>) -> El {
    let dialog = if state.updates.sheet_open {
        update_sheet_dialog(state)
    } else {
        whats_new_dialog(state)
    };
    el().key("cinema-updates-sheet")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .child(dialog)
}

#[cfg(test)]
mod tests {
    use super::whats_new_footer_text;

    #[test]
    fn whats_new_footer_is_truthful_when_more_releases_exist_than_are_shown() {
        assert_eq!(whats_new_footer_text(29), "Showing 6 of 29 releases");
        assert_eq!(whats_new_footer_text(7), "Showing 6 of 7 releases");
    }

    #[test]
    fn whats_new_footer_counts_all_releases_when_none_are_omitted() {
        assert_eq!(whats_new_footer_text(6), "6 releases");
        assert_eq!(whats_new_footer_text(1), "1 release");
        assert_eq!(whats_new_footer_text(0), "0 releases");
    }
}
