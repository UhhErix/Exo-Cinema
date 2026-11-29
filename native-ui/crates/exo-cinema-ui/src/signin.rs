use crate::shell::{
    StringInputSpec, effective_signin_status, open_allowlisted_link, string_input_el, submit_signin,
};
use crate::state::{AppState, Route};
use exo_kit::{
    BG, Btn, FG, FOCUS_RING_OFFSET, FOCUS_RING_WIDTH, IconBtn, RADIUS_PANEL, RADIUS_SHEET,
    RADIUS_SMALL, SPRING_BASE, SPRING_QUICK, bad, border_elevated, control_border, divider,
    exo_cinema_mark, fg_muted, focus_ring_color, hairline, hover_fill, icon_alert, icon_external,
    icon_eye, icon_eye_off, icon_lock, icon_server, icon_user, pressed_fill, type_body,
    type_control, type_page, type_small,
};
use rune::{Cursor, Cx, El, col, el, row, text};

const SERVER_SLOT: &str = "signin-server";
const USER_SLOT: &str = "signin-username";
const PASS_SLOT: &str = "signin-password";

pub fn view(state: &AppState, _cx: &mut Cx<AppState>) -> El {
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
        |s, _| {
            s.signin.error = None;
        },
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
        |s, _| {
            s.signin.error = None;
        },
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
        |s, _| {
            s.signin.error = None;
        },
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
            icon_eye_off(15.0, fg_muted())
        } else {
            icon_eye(15.0, fg_muted())
        },
    )
    .compact()
    .on_press(|s: &mut AppState| {
        s.signin.show_password = !s.signin.show_password;
    });

    let mut form_card = col()
        .key("signin-card")
        .w(430.0)
        .max_w(430.0)
        .px(28.0)
        .py(28.0)
        .gap(18.0)
        .radius(RADIUS_SHEET)
        .continuous_corners()
        .fill(BG)
        .border(1.0, border_elevated())
        .child(
            col()
                .w_full()
                .gap(8.0)
                .child(exo_cinema_mark(34.0, FG))
                .child(
                    text("Sign in to Jellyfin")
                        .font(type_page())
                        .color(FG)
                        .mt(6.0),
                )
                .child(
                    text("Connect your Jellyfin server to browse movies, shows, and playback progress.")
                        .font(type_body())
                        .color(fg_muted())
                        .w_full()
                        .wrap(),
                ),
        )
        .child(
            col()
                .w_full()
                .gap(14.0)
                .child(labeled_field(
                    "Server address",
                    icon_server(15.0, fg_muted()),
                    server_input,
                    None,
                ))
                .child(labeled_field(
                    "Username",
                    icon_user(15.0, fg_muted()),
                    user_input,
                    None,
                ))
                .child(labeled_field(
                    "Password",
                    icon_lock(15.0, fg_muted()),
                    pass_input,
                    Some(reveal_btn),
                )),
        );

    if let Some(err) = error {
        form_card = form_card.child(
            row()
                .key("signin-error")
                .w_full()
                .px(12.0)
                .py(10.0)
                .gap(8.0)
                .center_y()
                .radius(RADIUS_PANEL * 0.65)
                .fill(bad().alpha(0.10))
                .border(1.0, bad().alpha(0.38))
                .child(icon_alert(15.0, bad()))
                .child(
                    text(err)
                        .font(type_small())
                        .color(bad())
                        .grow(1.0)
                        .min_w(0.0)
                        .wrap(),
                ),
        );
    }

    let submit_row = row()
        .w_full()
        .gap(10.0)
        .center_y()
        .child(
            el().grow(1.0).child(
                Btn::primary(
                    "signin-submit",
                    if connecting {
                        "Connecting..."
                    } else {
                        "Sign in"
                    },
                )
                .busy(connecting)
                .on_press(submit_signin)
                .w_full(),
            ),
        );

    form_card = form_card.child(submit_row).child(divider()).child(
        row()
            .w_full()
            .justify_between()
            .center_y()
            .gap(12.0)
            .child(help_link("signin-help-jellyfin", "What is Jellyfin?", "jellyfin"))
            .child(help_link(
                "signin-help-docs",
                "Setup guide",
                "jellyfin-docs",
            )),
    );

    if !state.history.is_empty() {
        form_card = form_card.child(
            row().w_full().justify_center().child(
                Btn::quiet("signin-back-home", "Return to library")
                    .compact()
                    .on_press(|s: &mut AppState| s.navigate(Route::Home)),
            ),
        );
    }

    col()
        .key("cinema-signin")
        .w_full()
        .h_full()
        .fill(BG)
        .center()
        .px(24.0)
        .pb(24.0)
        .child(form_card)
}

fn labeled_field(label: &'static str, leading_icon: El, input: El, trailing: Option<El>) -> El {
    let mut box_row = row()
        .role("textbox")
        .w_full()
        .h(38.0)
        .pl(12.0)
        .pr(if trailing.is_some() { 6.0 } else { 12.0 })
        .gap(10.0)
        .center_y()
        .cursor(Cursor::Text)
        .radius(RADIUS_SMALL)
        .continuous_corners()
        .fill(BG)
        .border(1.0, control_border())
        .focus_visible_within_ring(FOCUS_RING_WIDTH, FOCUS_RING_OFFSET, focus_ring_color())
        .child(leading_icon)
        .child(input);

    if let Some(t) = trailing {
        box_row = box_row.child(t);
    }

    col()
        .w_full()
        .gap(6.0)
        .child(text(label).font(type_control()).color(FG))
        .child(box_row)
}

fn help_link(key: &'static str, label: &'static str, link_id: &'static str) -> El {
    row()
        .key(key)
        .role("link")
        .label(label)
        .h(28.0)
        .px(8.0)
        .gap(5.0)
        .center_y()
        .radius(RADIUS_SMALL)
        .fill(BG)
        .hover(hover_fill())
        .press(pressed_fill())
        .hover_motion(SPRING_QUICK, SPRING_BASE)
        .hit()
        .focusable(true)
        .focus_ring(FOCUS_RING_WIDTH, FOCUS_RING_OFFSET, focus_ring_color())
        .cursor(Cursor::Pointer)
        .border(1.0, hairline())
        .on_press(move |s: &mut AppState| open_allowlisted_link(s, link_id))
        .child(text(label).font(type_small()).color(fg_muted()))
        .child(icon_external(11.0, fg_muted()))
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
