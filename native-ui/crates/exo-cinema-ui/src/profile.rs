use crate::settings_account::{FieldSpec, apply_field_edit, interactive_field};
use crate::state::AppState;
use cinema_rpc::ProfileState;
use exo_kit::{
    BG, BadgeTone, Btn, Chip, ExoScrollBar, FG, ListRow, RADIUS_PANEL, RADIUS_PILL, RADIUS_SMALL,
    SETTINGS_COLUMN_MAX_W, SPRING_BASE, SPRING_QUICK, amoled_card, bad, card_border, controls,
    divider, fg_faint, fg_muted, good, hairline, hex, icon_back, icon_check, icon_refresh,
    icon_sparkles, icon_user, list_card, page_card, status_badge, type_body, type_control,
    type_label, type_mono, type_page, type_section, type_small, type_title,
};
use rune::{Color, Cursor, Cx, El, ScrollSpec, col, el, row, text};
use std::cell::RefCell;
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

const ACCENT_SWATCHES: [(&str, &str, u32); 8] = [
    ("#f5f5f7", "Frost", 0xf5f5f7),
    ("#60baff", "Sky", 0x60baff),
    ("#3ad992", "Mint", 0x3ad992),
    ("#fbc24e", "Amber", 0xfbc24e),
    ("#ff7575", "Coral", 0xff7575),
    ("#b89eff", "Iris", 0xb89eff),
    ("#ff6a2b", "Ember", 0xff6a2b),
    ("#ff5fd2", "Holo", 0xff5fd2),
];

const BADGE_PRESETS: [&str; 4] = ["Minimal", "Cinephile", "HDR Mastering", "Anime Collector"];

#[derive(Default)]
struct ProfileUiLocal {
    busy: bool,
    note: Option<String>,
    error: Option<String>,
}

enum ProfileAsyncEvent {
    Loaded(Result<ProfileState, String>),
    Saved(Result<ProfileState, String>),
}

static PROFILE_EVENTS: LazyLock<Mutex<Vec<ProfileAsyncEvent>>> =
    LazyLock::new(|| Mutex::new(Vec::new()));

thread_local! {
    static PROFILE_UI: RefCell<ProfileUiLocal> = RefCell::new(ProfileUiLocal::default());
}

fn push_profile_event(ev: ProfileAsyncEvent, waker: Option<rune::Waker>) {
    if let Ok(mut q) = PROFILE_EVENTS.lock() {
        q.push(ev);
    }
    if let Some(w) = waker {
        w();
    }
}

fn drain_profile_events_local() {
    let items: Vec<ProfileAsyncEvent> = match PROFILE_EVENTS.lock() {
        Ok(mut q) => q.drain(..).collect(),
        Err(_) => return,
    };
    if items.is_empty() {
        return;
    }
    PROFILE_UI.with(|cell| {
        let mut ui = cell.borrow_mut();
        for ev in items {
            ui.busy = false;
            match ev {
                ProfileAsyncEvent::Loaded(Ok(_)) => {
                    ui.error = None;
                    ui.note = Some("Profile refreshed.".into());
                }
                ProfileAsyncEvent::Loaded(Err(e)) => {
                    ui.error = Some(e);
                }
                ProfileAsyncEvent::Saved(Ok(_)) => {
                    ui.error = None;
                    ui.note = Some("Profile saved to Exo Account.".into());
                }
                ProfileAsyncEvent::Saved(Err(e)) => {
                    ui.error = Some(e);
                }
            }
        }
    });
}

fn parse_accent_color(accent: Option<&str>) -> Color {
    let Some(raw) = accent else {
        return hex(0x60baff, 1.0);
    };
    for &(code, _, rgb) in &ACCENT_SWATCHES {
        if raw.eq_ignore_ascii_case(code) {
            return hex(rgb, 1.0);
        }
    }
    let clean = raw.trim().trim_start_matches('#');
    if clean.len() == 6
        && let Ok(rgb) = u32::from_str_radix(clean, 16)
    {
        return hex(rgb, 1.0);
    }
    hex(0x60baff, 1.0)
}

fn current_badge(profile: &ProfileState) -> &str {
    profile
        .extra
        .get("badge")
        .and_then(serde_json::Value::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or("Cinephile")
}

fn trigger_profile_get(state: &mut AppState) {
    PROFILE_UI.with(|c| {
        let mut l = c.borrow_mut();
        l.busy = true;
        l.error = None;
        l.note = Some("Refreshing profile...".into());
    });
    let Some(client) = state.rpc.clone() else {
        PROFILE_UI.with(|c| {
            let mut l = c.borrow_mut();
            l.busy = false;
            l.note = Some("Profile up to date.".into());
        });
        return;
    };
    let waker = state.waker.clone();
    std::thread::spawn(
        move || match client.app_profile_get(Duration::from_secs(10)) {
            Ok(prof) => push_profile_event(ProfileAsyncEvent::Loaded(Ok(prof)), waker),
            Err(err) => push_profile_event(ProfileAsyncEvent::Loaded(Err(err.to_string())), waker),
        },
    );
}

fn trigger_profile_save(state: &mut AppState) {
    let snapshot = state.profile.clone();
    PROFILE_UI.with(|c| {
        let mut l = c.borrow_mut();
        l.busy = true;
        l.error = None;
        l.note = Some("Saving profile...".into());
    });
    let Some(client) = state.rpc.clone() else {
        PROFILE_UI.with(|c| {
            let mut l = c.borrow_mut();
            l.busy = false;
            l.note = Some("Profile saved.".into());
        });
        return;
    };
    let waker = state.waker.clone();
    std::thread::spawn(
        move || match client.app_profile_save(&snapshot, Duration::from_secs(10)) {
            Ok(prof) => push_profile_event(ProfileAsyncEvent::Saved(Ok(prof)), waker),
            Err(err) => push_profile_event(ProfileAsyncEvent::Saved(Err(err.to_string())), waker),
        },
    );
}

fn preview_card(state: &AppState) -> El {
    let display_name = state
        .profile
        .display_name
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("Exo Viewer");
    let handle = state
        .profile
        .handle
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("viewer");
    let bio = state
        .profile
        .bio
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("Watching in 4K HDR on Exo Cinema.");
    let initial = display_name
        .chars()
        .next()
        .map(|c| c.to_ascii_uppercase().to_string())
        .unwrap_or_else(|| "E".into());
    let accent_color = parse_accent_color(state.profile.accent.as_deref());
    let badge_label = current_badge(&state.profile);

    let banner = el()
        .key("profile-banner-preview")
        .w_full()
        .h(108.0)
        .fill(BG)
        .linear_gradient(
            1.1,
            [
                (0.0, accent_color.alpha(0.22)),
                (0.55, accent_color.alpha(0.06)),
                (1.0, BG),
            ],
        )
        .border_sides([0.0, 0.0, 0.0, 1.0], hairline())
        .child(
            row()
                .pin(None, Some(14.0), Some(16.0), None)
                .gap(6.0)
                .child(status_badge(badge_label.to_string(), BadgeTone::Neutral))
                .child(status_badge("Exo Cinema 2.0".into(), BadgeTone::Good)),
        );

    let avatar = el()
        .key("profile-avatar-preview")
        .size(68.0, 68.0)
        .radius(RADIUS_PILL)
        .center()
        .fill(BG)
        .border(2.0, accent_color)
        .child(text(initial).font(type_page()).color(accent_color));

    let body = row()
        .w_full()
        .px(22.0)
        .py(18.0)
        .gap(16.0)
        .center_y()
        .child(avatar)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(4.0)
                .child(
                    row()
                        .gap(10.0)
                        .center_y()
                        .child(
                            text(display_name.to_string())
                                .font(type_title())
                                .color(FG)
                                .truncate(),
                        )
                        .child(
                            text(format!("@{handle}"))
                                .font(type_mono())
                                .color(accent_color),
                        ),
                )
                .child(
                    text(bio.to_string())
                        .font(type_body())
                        .color(fg_muted())
                        .wrap(),
                ),
        );

    amoled_card(RADIUS_PANEL)
        .key("profile-preview-card")
        .w_full()
        .clip_rounded(RADIUS_PANEL)
        .child(banner)
        .child(body)
}

pub fn view(state: &AppState, _cx: &mut Cx<AppState>) -> El {
    drain_profile_events_local();
    let (busy, note, error) = PROFILE_UI.with(|c| {
        let l = c.borrow();
        (l.busy, l.note.clone(), l.error.clone())
    });

    let active_accent = state.profile.accent.as_deref().unwrap_or("#60baff");
    let active_badge = current_badge(&state.profile);

    let identity_card = page_card(Some("Identity"), None)
        .child(interactive_field(
            FieldSpec::plain(
                "profile-display-name",
                "Display name",
                state.profile.display_name.as_deref().unwrap_or(""),
                "Your display name",
            )
            .submit(|s, _| trigger_profile_save(s)),
            |s, edit| {
                let target = s.profile.display_name.get_or_insert_with(String::new);
                apply_field_edit(target, edit);
            },
        ))
        .child(interactive_field(
            FieldSpec::plain(
                "profile-handle",
                "Handle",
                state.profile.handle.as_deref().unwrap_or(""),
                "username",
            )
            .submit(|s, _| trigger_profile_save(s)),
            |s, edit| {
                let target = s.profile.handle.get_or_insert_with(String::new);
                apply_field_edit(target, edit);
            },
        ))
        .child(interactive_field(
            FieldSpec::plain(
                "profile-bio",
                "Bio",
                state.profile.bio.as_deref().unwrap_or(""),
                "Tell friends what you watch",
            )
            .submit(|s, _| trigger_profile_save(s)),
            |s, edit| {
                let target = s.profile.bio.get_or_insert_with(String::new);
                apply_field_edit(target, edit);
            },
        ));

    let swatches =
        row()
            .gap(10.0)
            .flex_wrap()
            .center_y()
            .children(ACCENT_SWATCHES.into_iter().map(|(code, label, rgb)| {
                let selected = active_accent.eq_ignore_ascii_case(code);
                let swatch_color = hex(rgb, 1.0);
                el().key(format!("profile-swatch-{label}"))
                    .role("radio")
                    .label(label)
                    .checked(selected)
                    .size(30.0, 30.0)
                    .radius(RADIUS_PILL)
                    .center()
                    .fill(swatch_color)
                    .border(
                        if selected { 2.0 } else { 1.0 },
                        if selected { FG } else { card_border() },
                    )
                    .hover_motion(SPRING_QUICK, SPRING_BASE)
                    .hit()
                    .focusable(true)
                    .cursor(Cursor::Pointer)
                    .press_on_down()
                    .press_scale(0.95)
                    .on_press(move |s: &mut AppState| {
                        s.profile.accent = Some(code.to_string());
                    })
                    .children(selected.then(|| icon_check(14.0, BG)))
            }));

    let badge_chips = row()
        .gap(8.0)
        .flex_wrap()
        .children(BADGE_PRESETS.into_iter().map(|preset| {
            let active = active_badge.eq_ignore_ascii_case(preset);
            Chip::new(format!("profile-badge-{preset}"), preset, active)
                .icon(icon_sparkles(12.0, if active { BG } else { fg_muted() }))
                .on_press(move |s: &mut AppState| {
                    s.profile
                        .extra
                        .insert("badge".into(), serde_json::json!(preset));
                })
        }));

    let appearance_card = list_card(
        Some("Accent & Badge"),
        None,
        vec![
            ListRow::new("Profile accent")
                .detail(Some("Highlights your avatar ring, handle, and banner tint"))
                .build_stacked(swatches),
            ListRow::new("Cinema badge")
                .detail(Some("Displayed alongside your name across Exo apps"))
                .build_stacked(badge_chips),
            ListRow::new("Sync status")
                .icon(icon_user(16.0, fg_muted()))
                .detail(Some(if state.exo_account.signed_in {
                    format!(
                        "Synced with {}",
                        state.exo_account.email.as_deref().unwrap_or("Exo Account")
                    )
                } else {
                    "Sign in to an Exo Account in Settings to sync your profile".into()
                }))
                .control(status_badge(
                    if state.exo_account.signed_in {
                        "Synced".into()
                    } else {
                        "Local only".into()
                    },
                    if state.exo_account.signed_in {
                        BadgeTone::Good
                    } else {
                        BadgeTone::Neutral
                    },
                ))
                .build(),
        ],
    );

    let header = row()
        .w_full()
        .justify_between()
        .center_y()
        .gap(12.0)
        .child(
            row()
                .gap(10.0)
                .center_y()
                .child(
                    Btn::quiet("profile-back", "Back")
                        .compact()
                        .icon(icon_back(14.0, FG))
                        .on_press(|s: &mut AppState| {
                            s.go_back();
                        }),
                )
                .child(text("Exo Profile").font(type_page()).color(FG)),
        )
        .child(controls(vec![
            Btn::secondary("profile-refresh", "Refresh")
                .compact()
                .icon(icon_refresh(13.0, FG))
                .busy(busy)
                .on_press(trigger_profile_get),
            Btn::primary("profile-save", "Save changes")
                .compact()
                .busy(busy)
                .on_press(trigger_profile_save),
        ]));

    let mut content = col()
        .w_full()
        .max_w(SETTINGS_COLUMN_MAX_W)
        .px(32.0)
        .py(28.0)
        .gap(20.0)
        .child(header)
        .child(preview_card(state))
        .child(identity_card)
        .child(appearance_card);

    if let Some(err) = error {
        content = content.child(
            amoled_card(RADIUS_SMALL)
                .px(14.0)
                .py(10.0)
                .child(text(err).font(type_small()).color(bad()).wrap()),
        );
    }
    if let Some(n) = note {
        content = content.child(
            amoled_card(RADIUS_SMALL)
                .px(14.0)
                .py(10.0)
                .child(text(n).font(type_small()).color(good()).wrap()),
        );
    }

    el().key("cinema-profile")
        .w_full()
        .h_full()
        .fill(BG)
        .border_sides([1.0, 0.0, 0.0, 0.0], hairline())
        .child(
            col()
                .key("profile-scroll")
                .w_full()
                .h_full()
                .items_center()
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(content)
                .amoled_scroll_bar(),
        )
}

#[allow(dead_code)]
fn _profile_label_ref() -> rune::TextStyle {
    let _ = (divider, type_control, type_label, fg_faint);
    type_section()
}
