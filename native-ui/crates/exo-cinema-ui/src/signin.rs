use crate::shell::{
    StringInputSpec, effective_signin_status, open_allowlisted_link, string_input_el, submit_signin,
};
use crate::state::{AppState, Route};
use exo_kit::{
    BG, Btn, ExoScrollBar, FG, IconBtn, back_pill, bad, divider, exo_cinema_mark, fg_secondary,
    icon_alert, icon_external, icon_eye, icon_eye_off, icon_lock, icon_server, icon_user,
    text_field, type_body, type_control, type_label, type_page_title,
};
use rune::{Cursor, Cx, El, col, row, text};

const SERVER_SLOT: &str = "signin-server";
const USER_SLOT: &str = "signin-username";
const PASS_SLOT: &str = "signin-password";
const SUBMIT_LABEL: &str = "Connect";

pub fn jellyfin_form(state: &AppState) -> El {
    let (connecting, error) = effective_signin_status(state);

    let server_input = string_input_el(
        StringInputSpec {
            key: "signin-server-input",
            slot: SERVER_SLOT,
            value: &state.signin.server,
            placeholder: "https://media.example.com",
            label: "Jellyfin server address",
            style: type_body(),
            secure: false,
            revealed: true,
        },
        |s| &mut s.signin.server,
        |s, _| s.signin.error = None,
        submit_signin,
    );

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

    let mut form = col()
        .key("signin-form")
        .w_full()
        .gap(14.0)
        .child(labeled_field(
            "Server address",
            icon_server(15.0, fg_secondary()),
            server_input,
            None,
        ))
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
        ));

    if let Some(err) = error {
        form = form.child(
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
                ),
        );
    }

    let form = form.child(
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
                Btn::primary("signin-submit", SUBMIT_LABEL)
                    .busy(connecting)
                    .on_press(submit_signin),
            ),
    );

    if !matches!(state.route, Route::Onboarding) {
        return form;
    }
    form.child(
        row()
            .key("signin-help-links")
            .w_full()
            .gap(18.0)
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

fn help_link(key: &'static str, label: &'static str, link_id: &'static str) -> El {
    row()
        .key(key)
        .role("link")
        .label(label)
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| open_allowlisted_link(s, link_id))
        .child(text(label).font(type_label()).color(fg_secondary()))
}

pub fn view(state: &AppState, _cx: &mut Cx<AppState>) -> El {
    let mut card = col()
        .key("signin-card")
        .w_full()
        .max_w(468.0_f32.min((state.window_width - 96.0).max(280.0)))
        .gap(24.0)
        .child(
            col()
                .w_full()
                .gap(8.0)
                .child(exo_cinema_mark(34.0, FG))
                .child(
                    text("Sign in to Jellyfin")
                        .font(type_page_title())
                        .color(FG)
                        .mt(10.0),
                ),
        )
        .child(divider())
        .child(jellyfin_form(state));

    if !state.history.is_empty() {
        card = card
            .child(divider())
            .child(row().w_full().justify_center().child(back_pill(
                "signin-back-home",
                "Back",
                |s: &mut AppState| s.navigate(Route::Home),
            )));
    }

    col()
        .key("cinema-signin")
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
                .px((state.window_width * 0.05).clamp(24.0, 96.0))
                .py(32.0)
                .child(card),
        )
        .exo_scroll_bar()
}

fn labeled_field(label: &'static str, leading_icon: El, input: El, trailing: Option<El>) -> El {
    col()
        .w_full()
        .gap(6.0)
        .child(text(label).font(type_control()).color(FG))
        .child(text_field(
            row()
                .w_full()
                .gap(10.0)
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
    use rune::{Env, Runtime};

    #[test]
    fn signin_validates_required_fields_and_connects_in_offline_mode() {
        let mut rt = Runtime::new(
            AppState::demo_fixture("signin"),
            shell::view,
            (1280.0, 800.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(1.0 / 60.0);

        let (sx, sy) = rt.find("signin-submit").expect("signin submit");
        rt.pointer_move(sx, sy);
        rt.pointer_down(sx, sy);
        rt.pointer_up(sx, sy);
        rt.frame(2.0 / 60.0);
        assert!(rt.state.signin.error.is_some());

        rt.update(|s, _| {
            s.signin.server = "https://jellyfin.local".into();
            s.signin.username = "alex".into();
        });
        rt.frame(3.0 / 60.0);
        let (sx, sy) = rt.find("signin-submit").expect("signin submit");
        rt.pointer_move(sx, sy);
        rt.pointer_down(sx, sy);
        rt.pointer_up(sx, sy);
        rt.frame(4.0 / 60.0);

        assert_eq!(rt.state.route, Route::Home);
        assert!(rt.state.jellyfin.is_some());
    }
}
