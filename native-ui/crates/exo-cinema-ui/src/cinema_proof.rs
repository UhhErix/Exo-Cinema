#[cfg(test)]
mod tests {
    use crate::onboarding::{next_step, prev_step, step_index};
    use crate::player::{
        GlassSurfaceKind, OSD_IDLE_SECS, build_glass_rects, format_time, should_auto_hide_osd,
    };
    use crate::player_stats::gpu_adapter_label;
    use crate::settings::format_bytes;
    use crate::settings_account::normalize_recovery_code;
    use crate::shell;
    use crate::state::{
        AppState, OnboardingStep, PlayerState, Route, SettingsTab, load_whats_new_releases,
    };
    use rune::render::KIND_RECT;
    use rune::{Env, Runtime};

    fn render_screen(state: AppState) -> Runtime<AppState> {
        let mut rt = Runtime::new(state, shell::view, (1280.0, 800.0), Env::new(true, 1.0));
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(1.0 / 60.0);
        rt
    }

    fn rect_fills_for_key(rt: &Runtime<AppState>, key: &str) -> Vec<[f32; 4]> {
        let Some((rect, _)) = rt.presented(key) else {
            return Vec::new();
        };
        rt.instances
            .iter()
            .filter(|i| {
                i.params[1] == KIND_RECT
                    && (i.rect[0] - rect[0]).abs() < 1.5
                    && (i.rect[1] - rect[1]).abs() < 1.5
                    && (i.rect[2] - rect[2]).abs() < 1.5
                    && (i.rect[3] - rect[3]).abs() < 1.5
            })
            .map(|i| i.fill)
            .collect()
    }

    #[test]
    fn all_demo_screens_render_without_panicking() {
        for screen in [
            "home",
            "movies",
            "shows",
            "watch",
            "detail",
            "player",
            "player-tracks",
            "player-stats",
            "settings",
            "settings-account",
            "profile",
            "onboarding",
            "signin",
            "search",
            "whats-new",
        ] {
            let rt = render_screen(AppState::demo_fixture(screen));
            assert!(
                rt.presented("cinema-root").is_some(),
                "screen {screen} did not present cinema-root"
            );
        }
    }

    #[test]
    fn player_route_uses_transparent_root_for_video_underlay() {
        let rt = render_screen(AppState::demo_fixture("player"));
        assert!(rt.presented("cinema-player").is_some());
        assert!(rt.presented("player-osd-bar").is_some());
        assert!(rt.presented("player-top-left").is_some());
        assert!(rt.presented("player-top-right").is_some());

        let opaque_full_rects: Vec<_> = rt
            .instances
            .iter()
            .filter(|i| {
                i.params[1] == KIND_RECT
                    && i.rect[2] >= 1270.0
                    && i.rect[3] >= 790.0
                    && i.fill[3] > 0.01
            })
            .collect();
        assert!(
            opaque_full_rects.is_empty(),
            "player stage must remain transparent over libmpv, found full-viewport fill: {opaque_full_rects:?}"
        );
    }

    #[test]
    fn amoled_obsidian_void_invariant_holds_across_sheets() {
        let checks = [
            ("settings", "cinema-settings"),
            ("settings-account", "cinema-settings"),
            ("profile", "cinema-profile"),
            ("onboarding", "cinema-onboarding"),
            ("whats-new", "whats-new-dialog"),
        ];
        for (screen, key) in checks {
            let rt = render_screen(AppState::demo_fixture(screen));
            assert!(rt.presented(key).is_some(), "missing {key} on {screen}");
            let fills = rect_fills_for_key(&rt, key);
            assert!(
                fills
                    .iter()
                    .any(|f| f[0] == 0.0 && f[1] == 0.0 && f[2] == 0.0 && f[3] == 1.0),
                "{screen}/{key} must fill with pure #000000 AMOLED black: {fills:?}"
            );
        }

        let mut upd_state = AppState::demo_fixture("home");
        upd_state.updates.sheet_open = true;
        let rt = render_screen(upd_state);
        let fills = rect_fills_for_key(&rt, "update-offer-dialog");
        assert!(
            fills
                .iter()
                .any(|f| f[0] == 0.0 && f[1] == 0.0 && f[2] == 0.0 && f[3] == 1.0),
            "update-offer-dialog must fill with pure #000000 AMOLED black: {fills:?}"
        );
    }

    #[test]
    fn glass_rect_builder_scales_and_clears_when_hidden_or_solid() {
        let entries = [
            (GlassSurfaceKind::Pill, [14.0, 12.0, 260.0, 38.0], 999.0),
            (GlassSurfaceKind::Pill, [150.0, 720.0, 980.0, 58.0], 999.0),
            (GlassSurfaceKind::Panel, [910.0, 58.0, 356.0, 420.0], 18.0),
        ];

        let (hidden_rects, hidden_lift) =
            build_glass_rects(false, false, 1.5, 800.0, Some(720.0), &entries);
        assert!(hidden_rects.is_empty());
        assert_eq!(hidden_lift, 0.0);

        let (solid_rects, solid_lift) =
            build_glass_rects(true, true, 1.5, 800.0, Some(720.0), &entries);
        assert!(solid_rects.is_empty());
        assert_eq!(solid_lift, 132.0);

        let (rects, lift) = build_glass_rects(true, false, 1.5, 800.0, Some(720.0), &entries);
        assert_eq!(rects.len(), 3);
        assert_eq!(lift, 132.0);

        assert_eq!(rects[0].x, 21.0);
        assert_eq!(rects[0].y, 18.0);
        assert_eq!(rects[0].w, 390.0);
        assert_eq!(rects[0].h, 57.0);
        assert_eq!(rects[0].r, 28.5);
        assert_eq!(rects[0].k, 0);
        assert_eq!(rects[0].a, 1.0);

        assert_eq!(rects[2].k, 1);
        assert_eq!(rects[2].r, 27.0);
    }

    #[test]
    fn osd_auto_hide_respects_pause_menus_and_idle_timeout() {
        let mut p = PlayerState {
            osd_visible: true,
            osd_last_activity: 10.0,
            paused: false,
            ..Default::default()
        };
        assert!(!should_auto_hide_osd(&p, 10.0 + OSD_IDLE_SECS - 0.1, false));
        assert!(should_auto_hide_osd(&p, 10.0 + OSD_IDLE_SECS + 0.1, false));
        assert!(!should_auto_hide_osd(&p, 10.0 + OSD_IDLE_SECS + 1.0, true));

        p.paused = true;
        assert!(!should_auto_hide_osd(&p, 20.0, false));
        p.paused = false;
        p.tracks_menu_open = true;
        assert!(!should_auto_hide_osd(&p, 20.0, false));
        p.tracks_menu_open = false;
        p.stats_open = true;
        assert!(!should_auto_hide_osd(&p, 20.0, false));
    }

    #[test]
    fn idle_poll_hides_osd_without_pointer_and_heartbeat_arms_at_one_hertz() {
        let mut state = AppState {
            route: Route::Player,
            ..Default::default()
        };
        state.player.osd_visible = true;
        state.player.osd_last_activity = 10.0;
        state.player.paused = false;
        assert!(!crate::player::hide_osd_if_idle(&mut state, 12.4));
        assert!(state.player.osd_visible);
        assert!(crate::player::hide_osd_if_idle(&mut state, 12.6));
        assert!(!state.player.osd_visible);
        assert!(!crate::heartbeat_due(10.0, 10.9));
        assert!(crate::heartbeat_due(10.0, 11.0));
        assert!(crate::should_arm_heartbeat(true));
        assert!(!crate::should_arm_heartbeat(false));
    }

    #[test]
    fn glass_priority_caps_rects_with_controls_first() {
        let mut state = AppState {
            route: Route::Player,
            ..Default::default()
        };
        state.player.osd_visible = true;
        for index in 0..9 {
            let slot: &'static str = Box::leak(format!("slot-{index}").into_boxed_str());
            crate::player::report_glass_slot(
                &mut state,
                slot,
                GlassSurfaceKind::Pill,
                [10.0 + index as f32 * 10.0, 10.0, 40.0, 30.0],
                12.0,
            );
        }
        crate::player::report_glass_slot(
            &mut state,
            "controls",
            GlassSurfaceKind::Pill,
            [500.0, 700.0, 200.0, 40.0],
            20.0,
        );
        assert_eq!(state.player.glass_rects.len(), 8);
        assert_eq!(state.player.glass_rects[0].x, 500.0);
    }

    #[test]
    fn whats_new_json_has_v2_0_0_release_schema() {
        let releases = load_whats_new_releases();
        assert!(!releases.is_empty());
        let head = &releases[0];
        assert_eq!(head.version, "2.0.0");
        assert!(head.items.len() >= 3);
        let combined: String = head
            .items
            .iter()
            .map(|i| format!("{} {}", i.title, i.detail))
            .collect::<Vec<_>>()
            .join(" ");
        assert!(combined.contains("Rune"));
        assert!(combined.contains("AMOLED") || combined.contains("#000000"));
        assert!(combined.contains("libmpv"));

        for rel in &releases {
            assert!(!rel.version.is_empty());
            assert!(!rel.items.is_empty());
            for item in &rel.items {
                assert!(!item.icon.is_empty());
                assert!(!item.title.is_empty());
                assert!(!item.detail.is_empty());
            }
        }
    }

    #[test]
    fn settings_tabs_onboarding_steps_and_formatters_work() {
        for tab in [
            SettingsTab::General,
            SettingsTab::Playback,
            SettingsTab::Server,
            SettingsTab::Account,
            SettingsTab::About,
        ] {
            let mut s = AppState::demo_fixture("settings");
            s.settings_tab = tab;
            let rt = render_screen(s);
            assert!(rt.presented("cinema-settings").is_some());
        }

        for step in [
            OnboardingStep::Welcome,
            OnboardingStep::Account,
            OnboardingStep::Server,
            OnboardingStep::Done,
        ] {
            let mut s = AppState::demo_fixture("onboarding");
            s.onboarding.step = step;
            let rt = render_screen(s);
            assert!(rt.presented("cinema-onboarding").is_some());
        }

        assert_eq!(step_index(OnboardingStep::Welcome), 0);
        assert_eq!(
            next_step(OnboardingStep::Welcome),
            Some(OnboardingStep::Account)
        );
        assert_eq!(
            prev_step(OnboardingStep::Done),
            Some(OnboardingStep::Server)
        );
        assert_eq!(format_time(0.0), "0:00");
        assert_eq!(format_time(125.0), "2:05");
        assert_eq!(format_time(3661.0), "1:01:01");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2 * 1024 * 1024), "2.0 MB");
        assert_eq!(normalize_recovery_code("exo2-ol10"), "EX020110");
        assert_eq!(
            gpu_adapter_label(r#"{"gpu":"NVIDIA GeForce RTX 4090"}"#),
            "NVIDIA GeForce RTX 4090"
        );

        let mut rt = render_screen(AppState::demo_fixture("player"));
        rt.update(|s, _| {
            s.player.tracks_menu_open = true;
            s.player.up_next_countdown = Some(8.0);
        });
        rt.frame(2.0 / 60.0);
        assert!(rt.presented("player-tracks-panel").is_some());
        assert!(rt.presented("player-up-next").is_some());

        rt.update(|s, _| {
            s.player.tracks_menu_open = false;
            s.player.stats_open = true;
            s.player.buffering = true;
        });
        rt.frame(3.0 / 60.0);
        assert!(rt.presented("player-stats-panel").is_some());
        assert!(rt.presented("player-buffering-pill").is_some());

        let mut ob_rt = render_screen(AppState::demo_fixture("onboarding"));
        ob_rt.update(|s, _| {
            s.onboarding.step = OnboardingStep::Done;
            s.app_info.onboarded = true;
            s.navigate(Route::Home);
        });
        ob_rt.frame(4.0 / 60.0);
        assert_eq!(ob_rt.state.route, Route::Home);
    }
}
