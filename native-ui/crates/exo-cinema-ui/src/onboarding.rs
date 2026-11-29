use crate::settings::jellyfin_connect_card;
use crate::settings_account::{has_unconfirmed_recovery_code, onboarding_account_view};
use crate::state::{AppState, OnboardingStep, Route};
use exo_kit::{
    BG, BadgeTone, Btn, ExoScrollBar, FG, ListRow, PRIMARY_FG, RADIUS_PILL, RADIUS_SHEET,
    amoled_card, card_border, controls, divider, exo_cinema_app_icon, fg_faint, fg_muted, good,
    icon_back, icon_check, icon_film, icon_play, icon_server, icon_sparkles, icon_user, list_card,
    progress_bar_fill, status_badge, type_body, type_control, type_first_run, type_label,
    type_mono, type_section, type_small, type_title,
};
use rune::{Align, Cx, El, ScrollSpec, col, el, row, text};
use std::time::Duration;

const STEPS: [(OnboardingStep, &str); 4] = [
    (OnboardingStep::Welcome, "Welcome"),
    (OnboardingStep::Account, "Exo Account"),
    (OnboardingStep::Server, "Jellyfin"),
    (OnboardingStep::Done, "Ready"),
];

pub fn step_index(step: OnboardingStep) -> usize {
    match step {
        OnboardingStep::Welcome => 0,
        OnboardingStep::Account => 1,
        OnboardingStep::Server => 2,
        OnboardingStep::Done => 3,
    }
}

pub fn next_step(step: OnboardingStep) -> Option<OnboardingStep> {
    match step {
        OnboardingStep::Welcome => Some(OnboardingStep::Account),
        OnboardingStep::Account => Some(OnboardingStep::Server),
        OnboardingStep::Server => Some(OnboardingStep::Done),
        OnboardingStep::Done => None,
    }
}

pub fn prev_step(step: OnboardingStep) -> Option<OnboardingStep> {
    match step {
        OnboardingStep::Welcome => None,
        OnboardingStep::Account => Some(OnboardingStep::Welcome),
        OnboardingStep::Server => Some(OnboardingStep::Account),
        OnboardingStep::Done => Some(OnboardingStep::Server),
    }
}

fn finish_onboarding(state: &mut AppState) {
    state.app_info.onboarded = true;
    state.app_info.account_offered = true;
    state.app_info.whats_new_seen = Some(state.app_info.version.clone());
    state.onboarding.visible = false;
    state.onboarding.step = OnboardingStep::Done;
    if let Some(client) = state.rpc.clone() {
        let ver = state.app_info.version.clone();
        std::thread::spawn(move || {
            let _ = client.app_set(
                Some(true),
                Some(&ver),
                Some(true),
                Duration::from_secs(8),
            );
        });
    }
    state.navigate(Route::Home);
}

fn step_indicator(current: OnboardingStep) -> El {
    let idx = step_index(current);
    let frac = idx as f32 / (STEPS.len().saturating_sub(1)) as f32;

    let pills = row().w_full().justify_between().gap(8.0).children(
        STEPS.into_iter().enumerate().map(|(i, (_, label))| {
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
                    BG
                })
                .border(1.0, if active || done { FG } else { card_border() })
                .child(if done {
                    icon_check(12.0, PRIMARY_FG)
                } else {
                    text(format!("{}", i + 1))
                        .font(type_label())
                        .color(if active { PRIMARY_FG } else { fg_muted() })
                });
            row()
                .gap(8.0)
                .center_y()
                .child(dot)
                .child(
                    text(label)
                        .font(type_small())
                        .color(if active {
                            FG
                        } else if done {
                            fg_muted()
                        } else {
                            fg_faint()
                        }),
                )
        }),
    );

    col()
        .key("onboarding-progress")
        .w_full()
        .gap(10.0)
        .child(pills)
        .child(progress_bar_fill(frac))
}

fn welcome_step(state: &AppState) -> El {
    let highlights = list_card(
        None,
        None,
        vec![
            ListRow::new("Zero-copy 4K HDR playback")
                .detail(Some("Hardware-decoded libmpv with HDR10, RTX VSR, RTX Video HDR, and ArtCNN"))
                .icon(icon_play(16.0, FG))
                .build(),
            ListRow::new("True #000000 AMOLED interface")
                .detail(Some("Native Rust Rune engine on DirectX 12 with adaptive GPU video glass"))
                .icon(icon_sparkles(16.0, FG))
                .build(),
            ListRow::new("Your Jellyfin library, unified")
                .detail(Some("Home, Movies, Shows, Continue Watching, and synced watch history"))
                .icon(icon_film(16.0, FG))
                .build(),
        ],
    );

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
                        .font(type_first_run())
                        .color(FG)
                        .align(Align::Center),
                )
                .child(
                    text(format!(
                        "Version {} · Native Rust Rune Edition",
                        state.app_info.version
                    ))
                    .font(type_body())
                    .color(fg_muted())
                    .align(Align::Center),
                ),
        )
        .child(highlights)
}

fn account_step(state: &AppState) -> El {
    col()
        .key("onboarding-step-account")
        .w_full()
        .gap(14.0)
        .child(
            col()
                .gap(4.0)
                .child(text("Exo Account").font(type_title()).color(FG))
                .child(
                    text("Sign in once to sync your settings, watch progress, and Exo profile across your PCs.")
                        .font(type_body())
                        .color(fg_muted())
                        .wrap(),
                ),
        )
        .child(onboarding_account_view(state))
}

fn server_step(state: &AppState) -> El {
    let body = if let Some(ref jf) = state.jellyfin {
        list_card(
            Some("Jellyfin Connected"),
            Some(status_badge("Ready".into(), BadgeTone::Good)),
            vec![
                ListRow::new(jf.server_name.clone())
                    .detail(Some(jf.server.clone()))
                    .icon(icon_server(16.0, FG))
                    .control(text(jf.user_name.clone()).font(type_mono()).color(FG))
                    .build(),
            ],
        )
    } else {
        jellyfin_connect_card(state, "Connect your Jellyfin server")
    };

    col()
        .key("onboarding-step-server")
        .w_full()
        .gap(14.0)
        .child(
            col()
                .gap(4.0)
                .child(text("Jellyfin Server").font(type_title()).color(FG))
                .child(
                    text("Exo Cinema streams directly from your Jellyfin server with full hardware playback.")
                        .font(type_body())
                        .color(fg_muted())
                        .wrap(),
                ),
        )
        .child(body)
}

fn done_step(state: &AppState) -> El {
    let account_val = if state.exo_account.signed_in {
        state
            .exo_account
            .email
            .clone()
            .unwrap_or_else(|| "Signed in".into())
    } else {
        "Skipped (you can sign in anytime in Settings)".into()
    };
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
                .border(1.0, good().alpha(0.45))
                .child(icon_check(26.0, good())),
        )
        .child(
            col()
                .items_center()
                .gap(4.0)
                .child(text("You're ready to watch").font(type_title()).color(FG))
                .child(
                    text("Everything is configured for native 4K HDR playback.")
                        .font(type_body())
                        .color(fg_muted()),
                ),
        )
        .child(list_card(
            Some("Setup Summary"),
            None,
            vec![
                ListRow::new("Exo Account")
                    .icon(icon_user(15.0, fg_muted()))
                    .control(text(account_val).font(type_small()).color(FG))
                    .build(),
                ListRow::new("Jellyfin Server")
                    .icon(icon_server(15.0, fg_muted()))
                    .control(text(server_val).font(type_small()).color(FG))
                    .build(),
            ],
        ))
}

pub fn view(state: &AppState, _cx: &mut Cx<AppState>) -> El {
    let step = state.onboarding.step;
    let body = match step {
        OnboardingStep::Welcome => welcome_step(state),
        OnboardingStep::Account => account_step(state),
        OnboardingStep::Server => server_step(state),
        OnboardingStep::Done => done_step(state),
    };

    let blocked_by_code = step == OnboardingStep::Account
        && (has_unconfirmed_recovery_code() || state.onboarding.recovery_code.is_some());

    let primary_label = match step {
        OnboardingStep::Welcome => "Get started",
        OnboardingStep::Account | OnboardingStep::Server => "Continue",
        OnboardingStep::Done => "Start watching",
    };

    let can_skip = matches!(step, OnboardingStep::Account | OnboardingStep::Server)
        && !blocked_by_code;

    let mut right_actions = Vec::new();
    if can_skip {
        right_actions.push(
            Btn::quiet("onboarding-skip", "Skip")
                .on_press(move |s: &mut AppState| {
                    if let Some(next) = next_step(step) {
                        s.onboarding.step = next;
                    }
                }),
        );
    }
    right_actions.push(
        Btn::primary("onboarding-continue", primary_label)
            .disabled(blocked_by_code)
            .on_press(move |s: &mut AppState| {
                if let Some(next) = next_step(step) {
                    s.onboarding.step = next;
                } else {
                    finish_onboarding(s);
                }
            }),
    );

    let footer = row()
        .w_full()
        .justify_between()
        .center_y()
        .child(
            el().children(prev_step(step).map(|prev| {
                Btn::secondary("onboarding-back", "Back")
                    .icon(icon_back(13.0, FG))
                    .on_press(move |s: &mut AppState| {
                        s.onboarding.step = prev;
                    })
            })),
        )
        .child(controls(right_actions));

    let card = amoled_card(RADIUS_SHEET)
        .key("onboarding-card")
        .w_full()
        .max_w(600.0)
        .padding(28.0)
        .gap(22.0)
        .child(step_indicator(step))
        .child(divider())
        .child(body)
        .child(divider())
        .child(footer);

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
                .amoled_scroll_bar(),
        )
}

#[allow(dead_code)]
fn _onboarding_style_ref() -> rune::TextStyle {
    let _ = type_control;
    type_section()
}
