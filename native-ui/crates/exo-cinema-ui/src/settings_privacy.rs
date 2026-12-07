use crate::settings_shell::{Group, SetRow, controls, group};
use crate::settings_state::{SettingsEvent, push_event, ui};
use crate::state::AppState;
use exo_kit::{
    Btn, ExoScrollBar, PAGE_SCROLL_FADE_BOTTOM, Switch, divider, fg_secondary, type_detail,
    type_mono,
};
use rune::{El, ScrollFade, ScrollSpec, col, text};
use std::time::Duration;

fn open_link(state: &AppState, link: &'static str) {
    if let Some(client) = state.rpc.clone() {
        std::thread::spawn(move || {
            let _ = client.app_open_link(link, Duration::from_secs(5));
        });
    }
}

fn sent_list() -> El {
    let (loading, error, pending, sent) = ui(|u| {
        (
            u.sent_loading,
            u.sent_error.clone(),
            u.sent_pending.clone(),
            u.sent_sent.clone(),
        )
    });
    let status = |words: &str| {
        text(words.to_string())
            .font(type_detail())
            .color(fg_secondary())
            .w_full()
            .py(12.0)
            .wrap()
    };
    if let Some(err) = error {
        return col().w_full().child(status(&err)).child(divider());
    }
    if loading {
        return col()
            .w_full()
            .child(status("Reading what was sent…"))
            .child(divider());
    }
    if pending.is_empty() && sent.is_empty() {
        return col()
            .w_full()
            .child(status("Nothing has been sent from this PC."))
            .child(divider());
    }
    let heading = |words: &str| {
        text(words.to_string())
            .font(type_detail())
            .color(fg_secondary())
            .w_full()
            .pt(10.0)
            .pb(4.0)
    };
    let mut items = col().w_full().min_w(0.0);
    for (label, lines) in [("Waiting to send", &pending), ("Sent", &sent)] {
        if lines.is_empty() {
            continue;
        }
        let mut block = col().w_full().min_w(0.0).child(heading(label));
        for (idx, line) in lines.iter().enumerate() {
            block = block.child(
                col()
                    .key(format!("privacy-payload-{label}-{idx}"))
                    .w_full()
                    .min_w(0.0)
                    .py(8.0)
                    .child(
                        text(line.clone())
                            .w_full()
                            .font(type_mono())
                            .color(fg_secondary())
                            .wrap_anywhere(),
                    ),
            );
        }
        items = items.child(block).child(divider());
    }
    col()
        .key("privacy-payloads-scroll")
        .w_full()
        .min_w(0.0)
        .max_h(240.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .scroll_fade(
            ScrollFade::strength(0.0).with_end(ScrollFade::strength(PAGE_SCROLL_FADE_BOTTOM)),
        )
        .child(items)
        .exo_scroll_bar()
}

fn load_sent(state: &AppState) {
    ui(|u| {
        u.sent_loading = true;
        u.sent_error = None;
    });
    let Some(client) = state.rpc.clone() else {
        ui(|u| {
            u.sent_loading = false;
            u.sent_pending.clear();
            u.sent_sent.clear();
        });
        return;
    };
    let waker = state.waker.clone();
    std::thread::spawn(move || {
        let res = client
            .app_whats_sent(Duration::from_secs(8))
            .map_err(|e| e.to_string());
        push_event(SettingsEvent::SentLoaded(res), waker);
    });
}

fn delete_data(state: &AppState) {
    ui(|u| {
        u.delete_busy = true;
        u.delete_note = None;
    });
    let Some(client) = state.rpc.clone() else {
        ui(|u| {
            u.delete_busy = false;
            u.confirming_delete = false;
            u.delete_note =
                Some("Exo Cinema isn't connected to its host, so nothing could be removed.".into());
        });
        return;
    };
    let waker = state.waker.clone();
    std::thread::spawn(move || {
        let res = client
            .app_delete_data(Duration::from_secs(10))
            .map_err(|e| e.to_string());
        push_event(SettingsEvent::DataDeleted(res), waker);
    });
}

pub fn privacy_section(state: &AppState) -> Group {
    let (viewing, confirming, busy, note) = ui(|u| {
        (
            u.sent_open,
            u.confirming_delete,
            u.delete_busy,
            u.delete_note.clone(),
        )
    });

    let mut rows = vec![
        SetRow::new("Crash reports")
            .key("about-privacy-crash")
            .detail(Some(
                "An error report with the version and Windows build when Exo Cinema stops or fails",
            ))
            .control(
                Switch::new(
                    "set-privacy-crash",
                    "Crash reports",
                    state.app_info.reports_on,
                )
                .on_press(|s: &mut AppState| {
                    s.app_info.reports_on = !s.app_info.reports_on;
                    let on = s.app_info.reports_on;
                    if let Some(client) = s.rpc.clone() {
                        std::thread::spawn(move || {
                            let _ = client.app_set(None, None, Some(on), Duration::from_secs(8));
                        });
                    }
                }),
            )
            .build(),
        SetRow::new("Diagnostic logs")
            .key("about-privacy-logs")
            .detail(Some(
                "The log lines around an error, sent only inside one, with addresses, titles and names taken out",
            ))
            .control(
                Switch::new(
                    "set-privacy-logs",
                    "Diagnostic logs",
                    state.app_info.logs_on,
                )
                .on_press(|s: &mut AppState| {
                    s.app_info.logs_on = !s.app_info.logs_on;
                    let on = s.app_info.logs_on;
                    if let Some(client) = s.rpc.clone() {
                        std::thread::spawn(move || {
                            let _ = client.app_set_logs(on, Duration::from_secs(8));
                        });
                    }
                }),
            )
            .build(),
        SetRow::new("What's sent")
            .key("about-privacy-sent")
            .detail(Some("Every report this PC has sent, as it was sent"))
            .control(
                Btn::quiet("set-privacy-view", if viewing { "Hide" } else { "View" })
                    .aria_label(if viewing {
                        "Hide what's sent"
                    } else {
                        "View what's sent"
                    })
                    .expanded(viewing)
                    .on_press(|s: &mut AppState| {
                        let open = !ui(|u| u.sent_open);
                        ui(|u| u.sent_open = open);
                        if open {
                            load_sent(s);
                        }
                    }),
            )
            .build(),
    ];

    if viewing {
        rows.push(sent_list());
    }

    let delete_detail = note
        .clone()
        .or_else(|| Some("Removes the reports, their counts and the logs kept on this PC".into()));
    if confirming {
        rows.push(
            SetRow::new("Delete your data?")
                .key("about-privacy-delete-confirm")
                .detail(Some(
                    "The reports waiting or sent, their counts and the log files leave this PC.",
                ))
                .control(controls(vec![
                    Btn::quiet("set-privacy-delete-cancel", "Cancel")
                        .disabled(busy)
                        .on_press(|_s: &mut AppState| {
                            ui(|u| u.confirming_delete = false);
                        }),
                    Btn::destructive("set-privacy-delete-confirm", "Delete data")
                        .busy(busy)
                        .on_press(|s: &mut AppState| delete_data(s)),
                ]))
                .build(),
        );
    } else {
        rows.push(
            SetRow::new("Delete my data")
                .key("about-privacy-delete")
                .detail(delete_detail)
                .control(
                    Btn::destructive("set-privacy-delete", "Delete data…")
                        .disabled(busy)
                        .on_press(|_s: &mut AppState| {
                            ui(|u| {
                                u.confirming_delete = true;
                                u.delete_note = None;
                            });
                        }),
                )
                .build(),
        );
    }

    rows.push(
        SetRow::new("Privacy policy")
            .key("about-privacy-policy")
            .control(
                Btn::quiet("set-about-privacy", "Open")
                    .aria_label("Open privacy policy")
                    .on_press(|s: &mut AppState| open_link(s, "privacy")),
            )
            .build(),
    );

    group("Privacy", rows)
}
