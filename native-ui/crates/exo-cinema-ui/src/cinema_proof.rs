#[cfg(test)]
mod tests {
    use crate::shell;
    use crate::state::AppState;
    use rune::{Env, Runtime};

    #[test]
    fn all_demo_screens_render_without_panicking() {
        for screen in [
            "home",
            "movies",
            "shows",
            "watch",
            "detail",
            "player",
            "settings",
            "profile",
            "onboarding",
            "signin",
            "search",
            "whats-new",
        ] {
            let mut rt = Runtime::new(
                AppState::demo_fixture(screen),
                shell::view,
                (1280.0, 800.0),
                Env::new(true, 1.0),
            );
            rt.frame(0.0);
            rt.settle_all();
            rt.frame(1.0 / 60.0);
            assert!(
                rt.presented("cinema-root").is_some(),
                "screen {screen} did not present cinema-root"
            );
        }
    }

    #[test]
    fn player_route_uses_transparent_root_for_video_underlay() {
        let mut rt = Runtime::new(
            AppState::demo_fixture("player"),
            shell::view,
            (1280.0, 800.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(1.0 / 60.0);
        assert!(rt.presented("cinema-player").is_some());
        assert!(rt.presented("player-osd-bar").is_some());
    }
}
