use crate::shell::signin_flow::{
    change_server, choose_server, host_of, look_for_servers, new_code,
};
use crate::shell::{
    StringInputSpec, effective_signin_status, open_allowlisted_link, string_input_el, submit_signin,
};
use crate::state::{AppState, Route};
use cinema_rpc::{FoundServer, JellyfinAccount, ServerProbe};
use exo_kit::{
    BG, Btn, ExoScrollBar, FG, IconBtn, ListRow, SPACE_8, SPACE_12, SPACE_32, bad, divider,
    exo_cinema_app_icon, exo_cinema_mark, fg_secondary, fg_tertiary, icon_alert, icon_back,
    icon_external, icon_eye, icon_eye_off, icon_lock, icon_server, icon_user, room_gutter, rows_of,
    spinner, text_field, type_body, type_caption, type_control, type_hero_title, type_label,
    type_page_title, type_tabular, type_title,
};
use rune::{Align, Cursor, Cx, El, col, el, row, text};

const SERVER_SLOT: &str = "signin-server";
const USER_SLOT: &str = "signin-username";
const PASS_SLOT: &str = "signin-password";

/// The sign-in, one form in three states: the server (found on this network, or typed), then a
/// Quick Connect code to approve on another screen, or the username and password.
pub fn jellyfin_form(state: &AppState) -> El {
    match &state.signin.chosen {
        None => server_step(state),
        Some(chosen) if chosen.quick && !state.signin.use_password => code_step(state, chosen),
        Some(chosen) => password_step(state, chosen),
    }
}

fn continue_with_typed(s: &mut AppState) {
    let typed = s.signin.server.clone();
    choose_server(s, &typed);
}

fn server_step(state: &AppState) -> El {
    look_for_servers(state);
    let (busy, error) = effective_signin_status(state);
    let server_input = string_input_el(
        StringInputSpec {
            key: "signin-server-input",
            slot: SERVER_SLOT,
            value: &state.signin.server,
            placeholder: "jellyfin.example.com",
            label: "Jellyfin server address",
            style: type_body(),
            secure: false,
            revealed: true,
        },
        |s| &mut s.signin.server,
        |s, _| s.signin.error = None,
        continue_with_typed,
    );
    let mut form = col().key("signin-form").w_full().gap(14.0);
    if !state.signin.found.is_empty() {
        form = form.child(found_servers(&state.signin.found));
    }
    form = form
        .child(labeled_field(
            "Server address",
            icon_server(15.0, fg_secondary()),
            server_input,
            None,
        ))
        .children(error.map(error_line))
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(
                    Btn::quiet("signin-create-account", "Create an account")
                        .icon(icon_external(13.0, fg_secondary()))
                        .on_press(|s: &mut AppState| open_allowlisted_link(s, "jellyfin-signup")),
                )
                .child(
                    Btn::primary("signin-continue", "Continue")
                        .busy(busy)
                        .on_press(continue_with_typed),
                ),
        );
    if state.route != Route::Onboarding {
        return form;
    }
    form.child(
        row()
            .key("signin-help-links")
            .w_full()
            .gap(18.0)
            .justify_center()
            .center_y()
            .child(help_link(
                "signin-help-aiostreams",
                "Set up AIOStreams",
                "aiostreams-setup",
            ))
            .child(help_link(
                "signin-help-metadb",
                "Get PublicMetaDB",
                "publicmetadb",
            )),
    )
}

fn found_servers(found: &[FoundServer]) -> El {
    let last = found.len().saturating_sub(1);
    col()
        .key("signin-found")
        .w_full()
        .gap(SPACE_8)
        .child(
            text("On this network")
                .font(type_label())
                .color(fg_secondary()),
        )
        .child(rows_of(
            found
                .iter()
                .enumerate()
                .map(|(i, server)| {
                    let address = server.address.clone();
                    ListRow::new(server.name.clone())
                        .key(format!("signin-found-{i}"))
                        .detail(Some(host_of(&server.address)))
                        .icon(icon_server(15.0, fg_secondary()))
                        .divider(i < last)
                        .on_press(move |s: &mut AppState| choose_server(s, &address))
                })
                .collect(),
        ))
}

/// The server the form signs in to, and the way back to choose another.
fn chosen_line(chosen: &ServerProbe) -> El {
    rows_of(vec![
        ListRow::new(chosen.name.clone())
            .key("signin-chosen")
            .detail(Some(host_of(&chosen.server)))
            .icon(icon_server(15.0, fg_secondary()))
            .divider(false)
            .control(Btn::quiet("signin-change-server", "Change").on_press(change_server))
            .build(),
    ])
}

/// Jellyfin's codes are six digits: read as two groups of three.
pub(crate) fn spaced(code: &str) -> String {
    if code.len() == 6 && code.is_ascii() {
        format!("{} {}", &code[..3], &code[3..])
    } else {
        code.to_string()
    }
}

fn code_step(state: &AppState, chosen: &ServerProbe) -> El {
    let (busy, error) = effective_signin_status(state);
    let middle = match state.signin.code.as_deref() {
        Some(code) if !state.signin.code_ran_out => col()
            .w_full()
            .items_center()
            .gap(SPACE_12)
            .child(
                text(spaced(code))
                    .key("signin-quick-code")
                    .font(type_tabular(type_hero_title()))
                    .color(FG)
                    .label(format!("Code {code}")),
            )
            .child(
                row()
                    .gap(SPACE_8)
                    .center_y()
                    .child(spinner("signin-quick-wait", 12.0, fg_tertiary()))
                    .child(
                        text("Waiting for it to be entered")
                            .font(type_caption())
                            .color(fg_tertiary()),
                    ),
            ),
        Some(_) => col()
            .w_full()
            .items_center()
            .gap(SPACE_12)
            .child(
                text("This code ran out.")
                    .key("signin-quick-ran-out")
                    .font(type_body())
                    .color(fg_secondary()),
            )
            .child(
                Btn::primary("signin-new-code", "New code")
                    .busy(busy)
                    .on_press(new_code),
            ),
        None => col().w_full().items_center().py(SPACE_12).child(spinner(
            "signin-quick-start",
            16.0,
            fg_secondary(),
        )),
    };
    col()
        .key("signin-form")
        .w_full()
        .gap(18.0)
        .child(chosen_line(chosen))
        .child(
            col()
                .w_full()
                .items_center()
                .gap(6.0)
                .child(
                    text("Enter this code in Jellyfin")
                        .font(type_title())
                        .color(FG)
                        .align(Align::Center),
                )
                .child(
                    text("In Jellyfin on another screen: your profile, then Quick Connect.")
                        .font(type_body())
                        .color(fg_secondary())
                        .align(Align::Center)
                        .wrap(),
                ),
        )
        .child(middle)
        .children(error.map(error_line))
        .child(row().w_full().justify_center().child(
            Btn::quiet("signin-use-password", "Use a password instead").on_press(
                |s: &mut AppState| {
                    s.signin.use_password = true;
                    s.signin.error = None;
                },
            ),
        ))
}

fn password_step(state: &AppState, chosen: &ServerProbe) -> El {
    let (busy, error) = effective_signin_status(state);
    let user_input = string_input_el(
        StringInputSpec {
            key: "signin-username-input",
            slot: USER_SLOT,
            value: &state.signin.username,
            placeholder: "Username",
            label: "Jellyfin username",
            style: type_body(),
            secure: false,
            revealed: true,
        },
        |s| &mut s.signin.username,
        |s, _| s.signin.error = None,
        submit_signin,
    );
    let pass_input = string_input_el(
        StringInputSpec {
            key: "signin-password-input",
            slot: PASS_SLOT,
            value: &state.signin.password,
            placeholder: "Password (optional)",
            label: "Jellyfin password",
            style: type_body(),
            secure: true,
            revealed: state.signin.show_password,
        },
        |s| &mut s.signin.password,
        |s, _| s.signin.error = None,
        submit_signin,
    );
    let reveal_btn = IconBtn::quiet(
        "signin-password-reveal",
        if state.signin.show_password {
            "Hide password"
        } else {
            "Show password"
        },
        if state.signin.show_password {
            icon_eye_off(15.0, fg_secondary())
        } else {
            icon_eye(15.0, fg_secondary())
        },
    )
    .compact()
    .on_press(|s: &mut AppState| {
        s.signin.show_password = !s.signin.show_password;
    });
    let use_code = (chosen.quick && state.rpc.is_some())
        .then(|| Btn::quiet("signin-use-code", "Use a code instead").on_press(new_code));
    col()
        .key("signin-form")
        .w_full()
        .gap(14.0)
        .child(chosen_line(chosen))
        .child(labeled_field(
            "Username",
            icon_user(15.0, fg_secondary()),
            user_input,
            None,
        ))
        .child(labeled_field(
            "Password",
            icon_lock(15.0, fg_secondary()),
            pass_input,
            Some(reveal_btn),
        ))
        .children(error.map(error_line))
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(use_code.unwrap_or_else(el))
                .child(
                    Btn::primary("signin-submit", "Connect")
                        .busy(busy)
                        .on_press(submit_signin),
                ),
        )
}

fn error_line(err: String) -> El {
    row()
        .key("signin-error")
        .w_full()
        .gap(8.0)
        .items_start()
        .child(icon_alert(15.0, bad()))
        .child(
            text(err)
                .font(type_body())
                .color(bad())
                .grow(1.0)
                .min_w(0.0)
                .wrap(),
        )
}

fn help_link(key: &'static str, label: &'static str, link_id: &'static str) -> El {
    let (enter, exit) = exo_kit::hover_mark_anim();
    exo_kit::focus_rings(
        row()
            .key(key)
            .role("link")
            .label(label)
            .h(32.0)
            .px(8.0)
            .center_y()
            .radius(exo_kit::RADIUS_SMALL)
            .hover(exo_kit::hover_fill())
            .press(exo_kit::pressed_fill())
            .hover_motion(enter, exit)
            .hit()
            .focusable(true)
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| open_allowlisted_link(s, link_id))
            .child(text(label).font(type_label()).color(fg_secondary())),
        exo_kit::RADIUS_SMALL,
    )
}

fn signed_in_summary(account: &JellyfinAccount) -> El {
    rows_of(vec![
        ListRow::new(account.server_name.clone())
            .key("onboarding-signed-in")
            .detail(Some(format!("Signed in as {}", account.user_name)))
            .icon(icon_server(15.0, fg_secondary()))
            .divider(false)
            .build(),
    ])
}

/// The first run (Route::Onboarding) and the sign-in after it: one screen. The first run carries
/// the app's name, the one thing it can't work without, and a way past it.
pub fn view(state: &AppState, _cx: &mut Cx<AppState>) -> El {
    let first_run = state.route == Route::Onboarding;
    let head = if first_run {
        col()
            .w_full()
            .items_center()
            .gap(10.0)
            .child(exo_cinema_app_icon(64.0))
            .child(text("Exo Cinema").font(type_page_title()).color(FG).mt(6.0))
            .child(
                text("Plays the films and shows on your Jellyfin server.")
                    .font(type_body())
                    .color(fg_secondary())
                    .align(Align::Center)
                    .wrap(),
            )
    } else {
        col()
            .w_full()
            .gap(8.0)
            .child(exo_cinema_mark(34.0, FG))
            .child(
                text("Sign in to Jellyfin")
                    .font(type_page_title())
                    .color(FG)
                    .mt(10.0),
            )
    };
    let body = match &state.jellyfin {
        Some(account) if first_run => signed_in_summary(account),
        _ => jellyfin_form(state),
    };
    let mut card = col()
        .key("signin-card")
        .w_full()
        .max_w(468.0_f32.min((state.window_width - 96.0).max(280.0)))
        .gap(24.0)
        .child(head)
        .child(divider())
        .child(body);

    if first_run {
        let leave = if state.jellyfin.is_some() {
            Btn::primary("onboarding-continue", "Start watching")
                .on_press(crate::onboarding::finish)
        } else {
            Btn::quiet("onboarding-later", "Not now").on_press(|s: &mut AppState| {
                crate::shell::signin_flow::stop(s);
                crate::onboarding::finish(s);
            })
        };
        card = card.child(divider()).child(
            row()
                .key("onboarding-footer")
                .w_full()
                .gap(SPACE_12)
                .justify_between()
                .center_y()
                .child(
                    text("Crash reports stay off unless you turn them on in Settings.")
                        .font(type_caption())
                        .color(fg_tertiary())
                        .grow(1.0)
                        .min_w(0.0)
                        .wrap(),
                )
                .child(leave),
        );
    } else if !state.history.is_empty() {
        card = card.child(divider()).child(
            row().w_full().justify_center().child(
                Btn::quiet("signin-back-home", "Back")
                    .icon(icon_back(14.0, FG))
                    .on_press(|s: &mut AppState| s.navigate(Route::Home)),
            ),
        );
    }

    col()
        .key(if first_run {
            "cinema-onboarding"
        } else {
            "cinema-signin"
        })
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(BG)
        .scroll(rune::ScrollSpec {
            stick_bottom: false,
        })
        .child(
            col()
                .w_full()
                .min_h((state.window_height - 64.0).max(0.0))
                .justify_center()
                .items_center()
                .px(room_gutter(state.window_width))
                .py(SPACE_32)
                .child(card),
        )
        .exo_scroll_bar()
}
fn labeled_field(label: &'static str, leading_icon: El, input: El, trailing: Option<El>) -> El {
    col()
        .w_full()
        .gap(SPACE_8)
        .child(text(label).font(type_control()).color(FG))
        .child(text_field(
            row()
                .w_full()
                .gap(SPACE_12)
                .center_y()
                .child(leading_icon)
                .child(input)
                .children(trailing),
        ))
}

#[cfg(test)]
mod tests {
    use crate::shell;
    use crate::state::{AppState, Route};
    use cinema_rpc::{FoundServer, ServerProbe};
    use rune::{Env, Runtime};

    fn render(state: AppState) -> Runtime<AppState> {
        let mut rt = Runtime::new(state, shell::view, (1280.0, 860.0), Env::new(true, 1.0));
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(1.0 / 60.0);
        rt
    }

    fn press(rt: &mut Runtime<AppState>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.2);
        rt.settle_all();
        rt.frame(0.25);
    }

    #[test]
    fn the_address_is_chosen_first_then_the_account_and_change_goes_back() {
        let mut rt = render(AppState::demo_fixture("signin"));
        assert!(
            rt.presented("signin-submit").is_none(),
            "no password before a server"
        );
        press(&mut rt, "signin-continue");
        assert!(rt.state.signin.error.is_some(), "an empty address is said");

        rt.update(|s, _| s.signin.server = "https://jellyfin.local".into());
        rt.frame(0.3);
        press(&mut rt, "signin-continue");
        assert!(rt.presented("signin-chosen").is_some());
        assert!(rt.presented("signin-submit").is_some());

        press(&mut rt, "signin-change-server");
        assert!(rt.state.signin.chosen.is_none());
        assert!(rt.presented("signin-continue").is_some());

        press(&mut rt, "signin-continue");
        rt.update(|s, _| s.signin.username = "alex".into());
        rt.frame(0.5);
        press(&mut rt, "signin-submit");
        assert_eq!(rt.state.route, Route::Home);
        assert!(rt.state.jellyfin.is_some());
    }

    #[test]
    fn a_server_found_on_this_network_is_one_press_away() {
        let mut state = AppState::demo_fixture("signin");
        state.signin.found = vec![FoundServer {
            name: "Living room".into(),
            address: "http://192.168.1.20:8096".into(),
        }];
        let mut rt = render(state);
        assert!(rt.presented("signin-found").is_some());
        press(&mut rt, "signin-found-0");
        let chosen = rt.state.signin.chosen.clone().expect("chosen");
        assert_eq!(chosen.server, "http://192.168.1.20:8096");
        assert!(rt.presented("signin-submit").is_some());
    }

    #[test]
    fn a_server_with_quick_connect_shows_its_code_and_a_way_to_the_password() {
        let mut state = AppState::demo_fixture("signin");
        state.signin.chosen = Some(ServerProbe {
            server: "https://media.example.com".into(),
            name: "Media".into(),
            quick: true,
        });
        state.signin.code = Some("482913".into());
        let mut rt = render(state);
        assert!(rt.presented("signin-quick-code").is_some());
        assert!(
            rt.presented("signin-submit").is_none(),
            "the code, not a password"
        );
        assert!(rt.a11y_json().contains("482 913"));

        rt.update(|s, _| s.signin.code_ran_out = true);
        rt.frame(0.5);
        assert!(rt.presented("signin-quick-code").is_none());
        assert!(rt.presented("signin-new-code").is_some());

        press(&mut rt, "signin-use-password");
        assert!(rt.presented("signin-submit").is_some());
        assert!(
            rt.presented("signin-use-code").is_none(),
            "no code without the host"
        );
    }

    #[test]
    fn codes_read_as_two_groups() {
        assert_eq!(super::spaced("482913"), "482 913");
        assert_eq!(super::spaced("48291"), "48291");
    }
}
