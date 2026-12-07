use crate::settings::jellyfin_connect_card;
use crate::state::{AppState, OnboardingStep, Route};
use exo_kit::{
    BG, Btn, ExoScrollBar, FG, Ground, ListRow, Material, RADIUS_PILL, RADIUS_RAISED, Shape,
    Switch, divider, exo_cinema_app_icon, fg_secondary, fg_tertiary, good, icon_back, icon_check,
    icon_server, list_section, material, progress_bar_fill, type_body, type_label, type_title,
};
use rune::{Align, Cx, El, ScrollSpec, col, el, row, text};
use std::time::Duration;

const STEPS: [(OnboardingStep, &str); 4] = [
    (OnboardingStep::Welcome, "Welcome"),
    (OnboardingStep::Server, "Jellyfin"),
    (OnboardingStep::Privacy, "Privacy"),
    (OnboardingStep::Done, "Ready"),
];

pub fn step_index(step: OnboardingStep) -> usize {
    match step {
        OnboardingStep::Welcome => 0,
        OnboardingStep::Server => 1,
        OnboardingStep::Privacy => 2,
        OnboardingStep::Done => 3,
    }
}

pub fn next_step(step: OnboardingStep) -> Option<OnboardingStep> {
    match step {
        OnboardingStep::Welcome => Some(OnboardingStep::Server),
        OnboardingStep::Server => Some(OnboardingStep::Privacy),
        OnboardingStep::Privacy => Some(OnboardingStep::Done),
        OnboardingStep::Done => None,
    }
}

pub fn prev_step(step: OnboardingStep) -> Option<OnboardingStep> {
    match step {
        OnboardingStep::Welcome => None,
        OnboardingStep::Server => Some(OnboardingStep::Welcome),
        OnboardingStep::Privacy => Some(OnboardingStep::Server),
        OnboardingStep::Done => Some(OnboardingStep::Privacy),
    }
}

fn finish_onboarding(state: &mut AppState) {
    state.app_info.onboarded = true;
    state.app_info.whats_new_seen = Some(state.app_info.version.clone());
    state.onboarding.visible = false;
    state.onboarding.step = OnboardingStep::Done;
    if let Some(client) = state.rpc.clone() {
        let ver = state.app_info.version.clone();
        std::thread::spawn(move || {
            let _ = client.app_set(Some(true), Some(&ver), None, Duration::from_secs(8));
        });
    }
    state.navigate(Route::Home);
}

fn privacy_switch(key: &'static str, label: &'static str, on: bool, setting: &'static str) -> El {
    row()
        .key(key)
        .w_full()
        .items_center()
        .gap(12.0)
        .py(6.0)
        .child(text(label).font(type_body()).color(FG).grow(1.0))
        .child(
            Switch::new(key, label, on).on_press(move |s: &mut AppState| {
                let on = match setting {
                    "crash" => {
                        s.app_info.reports_on = !s.app_info.reports_on;
                        s.app_info.reports_on
                    }
                    _ => {
                        s.app_info.logs_on = !s.app_info.logs_on;
                        s.app_info.logs_on
                    }
                };
                if let Some(client) = s.rpc.clone() {
                    std::thread::spawn(move || {
                        if setting == "crash" {
                            let _ = client.app_set(None, None, Some(on), Duration::from_secs(8));
                        } else {
                            let _ = client.app_set_logs(on, Duration::from_secs(8));
                        }
                    });
                }
            }),
        )
}

fn step_indicator(current: OnboardingStep) -> El {
    let idx = step_index(current);
    let frac = idx as f32 / (STEPS.len().saturating_sub(1)) as f32;

    let pills =
        row()
            .w_full()
            .justify_between()
            .gap(8.0)
            .children(STEPS.into_iter().enumerate().map(|(i, (_, label))| {
                let done = i < idx;
                let active = i == idx;
                let dot = el()
                    .size(22.0, 22.0)
                    .radius(RADIUS_PILL)
                    .center()
                    .fill(if done {
                        good()
                    } else if active {
                        FG
                    } else {
                        exo_kit::control_fill()
                    })
                    .child(if done {
                        icon_check(12.0, BG)
                    } else {
                        text(format!("{}", i + 1))
                            .font(type_label())
                            .color(if active { BG } else { fg_secondary() })
                    });
                row()
                    .gap(8.0)
                    .center_y()
                    .child(dot)
                    .child(text(label).font(type_label()).color(if active {
                        FG
                    } else if done {
                        fg_secondary()
                    } else {
                        fg_tertiary()
                    }))
            }));

    col()
        .key("onboarding-progress")
        .w_full()
        .gap(10.0)
        .child(pills)
        .child(progress_bar_fill(frac))
}

fn welcome_step(state: &AppState) -> El {
    col()
        .key("onboarding-step-welcome")
        .w_full()
        .items_center()
        .gap(16.0)
        .child(exo_cinema_app_icon(68.0))
        .child(
            col()
                .w_full()
                .items_center()
                .gap(6.0)
                .child(
                    text("Welcome to Exo Cinema")
                        .font(exo_kit::type_page_title())
                        .color(FG)
                        .align(Align::Center)
                        .wrap(),
                )
                .child(
                    text(format!("Version {}", state.app_info.version))
                        .font(type_body())
                        .color(fg_secondary())
                        .align(Align::Center),
                )
                .child(
                    text("It plays the films and shows on your Jellyfin server.")
                        .font(type_body())
                        .color(fg_secondary())
                        .align(Align::Center)
                        .wrap(),
                ),
        )
}

fn server_step(state: &AppState) -> El {
    let body = if let Some(ref jf) = state.jellyfin {
        list_section(
            None,
            None,
            vec![
                ListRow::new("Server")
                    .key("onboarding-server-name")
                    .detail(Some(jf.server.as_str()))
                    .control(text(jf.server_name.clone()).font(type_label()).color(FG))
                    .build(),
                ListRow::new("Signed in as")
                    .key("onboarding-server-user")
                    .control(text(jf.user_name.clone()).font(type_body()).color(FG))
                    .build(),
            ],
        )
    } else {
        jellyfin_connect_card(state, "Jellyfin")
    };

    col()
        .key("onboarding-step-server")
        .w_full()
        .gap(14.0)
        .child(
            col()
                .gap(4.0)
                .child(text("Jellyfin").font(type_title()).color(FG))
                .child(
                    text("Connect to the server that holds your library.")
                        .font(type_body())
                        .color(fg_secondary())
                        .wrap(),
                ),
        )
        .child(body)
}

fn privacy_step(state: &AppState) -> El {
    col()
        .key("onboarding-step-privacy")
        .w_full()
        .gap(12.0)
        .child(
            col()
                .gap(4.0)
                .child(text("Privacy").font(type_title()).color(FG))
                .child(
                    text("Exo Cinema sends nothing unless you turn it on. Both switches are also in Settings, About and privacy.")
                        .font(type_body())
                        .color(fg_secondary())
                        .wrap(),
                ),
        )
        .child(
            col()
                .w_full()
                .gap(2.0)
                .child(privacy_switch(
                    "set-setup-privacy-crash",
                    "Crash reports",
                    state.app_info.reports_on,
                    "crash",
                ))
                .child(privacy_switch(
                    "set-setup-privacy-logs",
                    "Diagnostic logs",
                    state.app_info.logs_on,
                    "logs",
                )),
        )
}

fn done_step(state: &AppState) -> El {
    let server_val = match state.jellyfin {
        Some(ref jf) => format!("{} ({})", jf.server_name, jf.user_name),
        None => "Not connected yet".into(),
    };

    col()
        .key("onboarding-step-done")
        .w_full()
        .items_center()
        .gap(16.0)
        .child(
            el().size(56.0, 56.0)
                .radius(RADIUS_PILL)
                .center()
                .fill(good().alpha(0.16))
                .child(icon_check(26.0, good())),
        )
        .child(
            col()
                .items_center()
                .gap(4.0)
                .child(text("You're ready to watch").font(type_title()).color(FG))
                .child(
                    text("Home fills from your server when you start.")
                        .font(type_body())
                        .color(fg_secondary())
                        .wrap(),
                ),
        )
        .child(list_section(
            None,
            None,
            vec![
                ListRow::new("Server")
                    .key("onboarding-summary-server")
                    .icon(icon_server(15.0, fg_secondary()))
                    .control(text(server_val).font(type_label()).color(FG))
                    .build(),
            ],
        ))
}

pub fn view(state: &AppState, _cx: &mut Cx<AppState>) -> El {
    let step = state.onboarding.step;
    let body = match step {
        OnboardingStep::Welcome => welcome_step(state),
        OnboardingStep::Server => server_step(state),
        OnboardingStep::Privacy => privacy_step(state),
        OnboardingStep::Done => done_step(state),
    };

    let primary_label = match step {
        OnboardingStep::Welcome => "Get started",
        OnboardingStep::Server => "Continue",
        OnboardingStep::Privacy => "Continue",
        OnboardingStep::Done => "Start watching",
    };

    let mut right_actions = Vec::new();
    if step == OnboardingStep::Server {
        right_actions.push(Btn::quiet("onboarding-skip", "Skip").on_press(
            move |s: &mut AppState| {
                if let Some(next) = next_step(step) {
                    s.onboarding.step = next;
                }
            },
        ));
    }
    right_actions.push(Btn::primary("onboarding-continue", primary_label).on_press(
        move |s: &mut AppState| {
            if let Some(next) = next_step(step) {
                s.onboarding.step = next;
            } else {
                finish_onboarding(s);
            }
        },
    ));

    let footer = row()
        .w_full()
        .justify_between()
        .center_y()
        .child(el().children(prev_step(step).map(|prev| {
            Btn::quiet("onboarding-back", "Back")
                .icon(icon_back(13.0, FG))
                .on_press(move |s: &mut AppState| {
                    s.onboarding.step = prev;
                })
        })))
        .child(exo_kit::controls(right_actions));

    let card = material(
        col()
            .key("onboarding-card")
            .w_full()
            .max_w(600.0_f32.min((state.window_width - 48.0).max(280.0)))
            .padding(if state.window_width < 760.0 {
                18.0
            } else {
                28.0
            })
            .gap(22.0)
            .child(step_indicator(step))
            .child(divider())
            .child(body)
            .child(divider())
            .child(footer),
        Material::Raised.shaped(Shape::Radius(RADIUS_RAISED)),
        Ground::Void,
    );

    el().key("cinema-onboarding")
        .w_full()
        .h_full()
        .fill(BG)
        .child(
            col()
                .key("onboarding-scroll")
                .w_full()
                .h_full()
                .center()
                .padding(24.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(card)
                .exo_scroll_bar(),
        )
}
