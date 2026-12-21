//! The first run: one screen, the sign-in (`signin::view` on `Route::Onboarding`). Crash reports and
//! logs stay off until turned on in Settings, so nothing else is asked.

use crate::state::{AppState, Route};
use rune::{Cx, El};
use std::time::Duration;

/// The first run is done (signed in, or "Not now"): Home, and it isn't shown again.
pub fn finish(state: &mut AppState) {
    state.app_info.onboarded = true;
    state.app_info.whats_new_seen = Some(state.app_info.version.clone());
    if let Some(client) = state.rpc.clone() {
        let ver = state.app_info.version.clone();
        crate::rpc_pool::spawn(move || {
            let _ = client.app_set(Some(true), Some(&ver), None, Duration::from_secs(8));
        });
    }
    state.navigate(Route::Home);
}

pub fn view(state: &AppState, cx: &mut Cx<AppState>) -> El {
    crate::signin::view(state, cx)
}

#[cfg(test)]
mod tests {
    use crate::shell;
    use crate::state::{AppState, Route};
    use rune::{Env, Runtime};

    fn render(state: AppState) -> Runtime<AppState> {
        let mut rt = Runtime::new(state, shell::view, (1280.0, 900.0), Env::new(true, 1.0));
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

    fn signed_out_first_run() -> AppState {
        let mut state = AppState::demo_fixture("onboarding");
        state.jellyfin = None;
        state.app_info.onboarded = false;
        state
    }

    #[test]
    fn the_first_run_is_one_screen_that_asks_only_for_the_server() {
        let rt = render(signed_out_first_run());
        assert!(rt.presented("cinema-onboarding").is_some());
        assert!(rt.presented("signin-continue").is_some());
        assert!(rt.presented("onboarding-later").is_some());
        for gone in [
            "onboarding-progress",
            "onboarding-skip",
            "set-setup-privacy-crash",
            "signin-submit",
        ] {
            assert!(rt.presented(gone).is_none(), "{gone} is not asked");
        }
    }

    #[test]
    fn not_now_leaves_for_home_and_the_first_run_is_done() {
        let mut rt = render(signed_out_first_run());
        press(&mut rt, "onboarding-later");
        assert_eq!(rt.state.route, Route::Home);
        assert!(rt.state.app_info.onboarded);
    }

    #[test]
    fn signing_in_on_the_first_run_goes_straight_to_home() {
        let mut rt = render(signed_out_first_run());
        rt.update(|s, _| s.signin.server = "https://jellyfin.local".into());
        rt.frame(0.3);
        press(&mut rt, "signin-continue");
        rt.update(|s, _| s.signin.username = "alex".into());
        rt.frame(0.5);
        press(&mut rt, "signin-submit");
        assert_eq!(rt.state.route, Route::Home);
        assert!(rt.state.app_info.onboarded);
        assert!(rt.state.jellyfin.is_some());
    }

    #[test]
    fn already_signed_in_the_first_run_only_says_so() {
        let mut rt = render(AppState::demo_fixture("onboarding"));
        assert!(rt.presented("onboarding-signed-in").is_some());
        assert!(rt.presented("signin-form").is_none());
        press(&mut rt, "onboarding-continue");
        assert_eq!(rt.state.route, Route::Home);
    }
}
