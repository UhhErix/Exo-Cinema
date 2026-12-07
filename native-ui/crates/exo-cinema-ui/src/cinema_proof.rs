#[cfg(test)]
mod tests {
    use crate::onboarding::{next_step, prev_step, step_index};
    use crate::player::{GlassSurfaceKind, build_glass_rects, format_time};
    use crate::player_stats::gpu_adapter_label;
    use crate::settings::format_bytes;
    use crate::shell;
    use crate::state::{AppState, OnboardingStep, Route, SettingsTab, load_whats_new_releases};
    use exo_kit::{
        BG, FG, SETTINGS_SHEET_H, SETTINGS_SHEET_W, TOP_BAR_CAPSULE_H, TOP_BAR_CAPSULE_Y,
        TOP_BAR_H, TOP_BAR_X, TOP_TAB_H,
    };
    use rune::render::{KIND_LIQUID_GLASS, KIND_RECT};
    use rune::{Env, Key, KeyEvent, Mods, Runtime};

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
        assert!(rt.presented("player-osd-title").is_some());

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
    fn player_chrome_stays_out_of_the_bars_band() {
        let rt = render_screen(AppState::demo_fixture("player"));
        let bar = rect_of(&rt, "top-bar");
        let title = rect_of(&rt, "player-osd-title");
        assert!(
            title[1] >= bar[1] + bar[3],
            "the player's own chrome starts below the bar: {title:?} under {bar:?}"
        );
        for key in ["search-capsule", "nav-capsule", "titlebar-tools"] {
            let capsule = rect_of(&rt, key);
            for own_key in [
                "player-back",
                "player-osd-title",
                "player-osd-bar",
                "player-btn-tracks",
            ] {
                if let Some((own, _)) = rt.presented(own_key) {
                    let overlap = own[0] < capsule[0] + capsule[2]
                        && own[0] + own[2] > capsule[0]
                        && own[1] < capsule[1] + capsule[3]
                        && own[1] + own[3] > capsule[1];
                    assert!(!overlap, "{own_key} {own:?} overlaps {key} {capsule:?}");
                }
            }
        }
        for key in ["player-top-left", "player-top-right"] {
            assert!(
                rt.presented(key).is_none(),
                "{key} duplicates the bar's capsules"
            );
        }
    }

    fn assert_void_sheet(fills: &[[f32; 4]], what: &str) {
        let void = [BG.r, BG.g, BG.b, BG.a];
        assert!(
            fills
                .iter()
                .any(|f| (0..4).all(|i| (f[i] - void[i]).abs() < 1.0e-4)),
            "{what} must fill with the kit's opaque void black {void:?}: {fills:?}"
        );
    }

    fn assert_opaque_sheet(fills: &[[f32; 4]], what: &str) {
        assert!(
            fills.iter().any(|f| f[3] >= 0.95 && f[0] <= 0.02),
            "{what} must be an opaque sheet over the dim: {fills:?}"
        );
    }

    #[test]
    fn void_fill_is_opaque_across_sheets() {
        let rt = render_screen(AppState::demo_fixture("onboarding"));
        assert!(rt.presented("cinema-onboarding").is_some());
        let fills = rect_fills_for_key(&rt, "cinema-onboarding");
        assert_void_sheet(&fills, "onboarding/cinema-onboarding");

        let mut state = AppState::demo_fixture("home");
        state.open_settings(SettingsTab::General);
        let rt = render_screen(state);
        assert!(rt.presented("cinema-settings").is_some());
        let fills = rect_fills_for_key(&rt, "cinema-settings");
        let void = [BG.r, BG.g, BG.b, BG.a];
        assert!(
            !fills
                .iter()
                .any(|f| (0..4).all(|i| (f[i] - void[i]).abs() < 1.0e-4)),
            "settings fills the sheet body and paints no page background of its own: {fills:?}"
        );
        assert_opaque_sheet(&fills, "settings sheet");

        let rt = render_screen(AppState::demo_fixture("whats-new"));
        let fills = rect_fills_for_key(&rt, "whats-new-dialog");
        assert_opaque_sheet(&fills, "whats-new-dialog");

        let mut upd_state = AppState::demo_fixture("home");
        upd_state.updates.sheet_open = true;
        let rt = render_screen(upd_state);
        let fills = rect_fills_for_key(&rt, "update-offer-dialog");
        assert_opaque_sheet(&fills, "update-offer-dialog");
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
    fn heartbeat_arms_at_one_hertz() {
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
        assert!(!combined.is_empty());
        for stale in ["amoled", "obsidian", "webview2", "native rust rune"] {
            assert!(
                !combined.to_lowercase().contains(stale),
                "What's New no longer claims {stale}: {combined}"
            );
        }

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
            SettingsTab::About,
        ] {
            let mut s = AppState::demo_fixture("settings");
            s.settings_tab = tab;
            let rt = render_screen(s);
            assert!(rt.presented("cinema-settings").is_some());
        }

        for step in [
            OnboardingStep::Welcome,
            OnboardingStep::Server,
            OnboardingStep::Privacy,
            OnboardingStep::Done,
        ] {
            let mut s = AppState::demo_fixture("onboarding");
            s.onboarding.step = step;
            let rt = render_screen(s);
            assert!(rt.presented("cinema-onboarding").is_some());
        }

        assert_eq!(step_index(OnboardingStep::Welcome), 0);
        assert_eq!(step_index(OnboardingStep::Done), 3);
        assert_eq!(
            next_step(OnboardingStep::Welcome),
            Some(OnboardingStep::Server)
        );
        assert_eq!(
            next_step(OnboardingStep::Server),
            Some(OnboardingStep::Privacy)
        );
        assert_eq!(
            prev_step(OnboardingStep::Done),
            Some(OnboardingStep::Privacy)
        );
        assert_eq!(format_time(0.0), "0:00");
        assert_eq!(format_time(125.0), "2:05");
        assert_eq!(format_time(3661.0), "1:01:01");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2 * 1024 * 1024), "2.0 MB");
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

    fn rect_of(rt: &Runtime<AppState>, key: &str) -> [f32; 4] {
        rt.presented(key)
            .unwrap_or_else(|| panic!("missing {key}"))
            .0
    }

    #[test]
    fn top_bar_is_three_capsules_in_one_band() {
        for screen in ["home", "movies", "shows", "watch"] {
            let rt = render_screen(AppState::demo_fixture(screen));
            assert!(rt.presented("cinema-titlebar").is_none());
            assert!(rt.presented("top-bar").is_some(), "{screen} has no bar");
            for key in ["search-capsule", "nav-capsule", "titlebar-tools"] {
                let capsule = rect_of(&rt, key);
                assert!(
                    (capsule[3] - TOP_BAR_CAPSULE_H).abs() < 0.5,
                    "{screen} {key} h={}",
                    capsule[3]
                );
                assert!(
                    (capsule[1] - TOP_BAR_CAPSULE_Y).abs() < 0.5,
                    "{screen} {key} y={}",
                    capsule[1]
                );
            }
            let search = rect_of(&rt, "search-capsule");
            let nav = rect_of(&rt, "nav-capsule");
            let tools = rect_of(&rt, "titlebar-tools");
            assert!((search[0] - TOP_BAR_X).abs() < 0.5, "{screen} search x");
            assert!(
                nav[0] > search[0] + search[2] && nav[0] + nav[2] < tools[0],
                "{screen}: capsules overlap or wrap"
            );
            assert!(
                (tools[0] + tools[2] - (1280.0 - TOP_BAR_X)).abs() < 1.0,
                "{screen} tools x={}",
                tools[0]
            );
            let strips: Vec<[f32; 4]> = rt
                .instances
                .iter()
                .filter(|i| {
                    i.params[1] == KIND_RECT
                        && i.rect[1] <= 1.0
                        && i.rect[3] <= TOP_BAR_H + 1.0
                        && i.rect[2] >= 1270.0
                        && i.fill[3] > 0.01
                })
                .map(|i| i.rect)
                .collect();
            assert!(
                strips.is_empty(),
                "{screen}: the bar is capsules, not a strip: {strips:?}"
            );
        }
    }

    #[test]
    fn room_tabs_are_words_with_the_white_pill_on_the_current_room() {
        let rt = render_screen(AppState::demo_fixture("movies"));
        let nav = rect_of(&rt, "nav-capsule");
        let mut active_width = 0.0;
        for (key, label) in [
            ("nav-home", "Home"),
            ("nav-movies", "Movies"),
            ("nav-shows", "Shows"),
            ("nav-watch", "Watch"),
        ] {
            let tab = rect_of(&rt, key);
            assert!((tab[3] - TOP_TAB_H).abs() < 0.5, "{key} h={}", tab[3]);
            assert!(
                tab[0] >= nav[0] - 0.5 && tab[0] + tab[2] <= nav[0] + nav[2] + 0.5,
                "{key} leaves the capsule: {tab:?} in {nav:?}"
            );
            assert!(!label.is_empty());
            if key == "nav-movies" {
                active_width = tab[2];
            }
        }
        let icons: Vec<[f32; 4]> = rt
            .instances
            .iter()
            .filter(|i| {
                (i.rect[2] - 16.0).abs() < 0.5
                    && (i.rect[3] - 16.0).abs() < 0.5
                    && i.rect[0] >= nav[0] - 1.0
                    && i.rect[0] + i.rect[2] <= nav[0] + nav[2] + 1.0
                    && i.rect[1] >= nav[1] - 1.0
                    && i.rect[1] + i.rect[3] <= nav[1] + nav[3] + 1.0
            })
            .map(|i| i.rect)
            .collect();
        assert!(
            icons.is_empty(),
            "room tabs are words only, found glyphs {icons:?}"
        );
        let active = rect_of(&rt, "nav-movies");
        assert!((active[2] - active_width).abs() < 0.5);
        let white = [FG.r, FG.g, FG.b, FG.a];
        let pill = rt.instances.iter().any(|i| {
            i.params[1] == KIND_RECT
                && (0..4).all(|c| (i.fill[c] - white[c]).abs() < 1.0e-3)
                && (i.rect[0] - active[0]).abs() < 1.0
                && (i.rect[1] - active[1]).abs() < 1.0
                && (i.rect[2] - active[2]).abs() < 1.5
                && (i.rect[3] - active[3]).abs() < 1.0
        });
        assert!(pill, "the current room wears the white pill");
    }

    #[test]
    fn the_void_page_holds_zero_blur_under_the_bar() {
        for screen in ["movies", "shows", "watch"] {
            let rt = render_screen(AppState::demo_fixture(screen));
            let blurs = rt
                .instances
                .iter()
                .filter(|i| i.params[1] == KIND_LIQUID_GLASS && i.rect[1] < TOP_BAR_H)
                .count();
            assert_eq!(blurs, 0, "{screen}: the bar blurs over the void page");
        }
    }

    #[test]
    fn the_art_first_pages_let_the_bar_glass_their_art() {
        for screen in ["home", "detail"] {
            let rt = render_screen(AppState::demo_fixture(screen));
            let blurs = rt
                .instances
                .iter()
                .filter(|i| i.params[1] == KIND_LIQUID_GLASS && i.rect[1] < TOP_BAR_H)
                .count();
            assert!(
                blurs > 0,
                "{screen}: the bar reads only itself over the art"
            );
        }
    }

    #[test]
    fn settings_is_a_sheet_over_the_room_not_a_route() {
        let mut state = AppState::demo_fixture("home");
        state.open_settings(SettingsTab::General);
        let rt = render_screen(state);
        assert!(
            rt.presented("cinema-home").is_some(),
            "the room stays behind"
        );
        assert!(rt.presented("cinema-settings").is_some());
        let sheet = rect_of(&rt, "settings-modal");
        let (want_w, want_h) = crate::shared_layout::sheet_size(
            1280.0,
            800.0,
            SETTINGS_SHEET_W.max(1080.0),
            SETTINGS_SHEET_H.max(720.0),
        );
        assert!((sheet[2] - want_w).abs() < 1.0, "sheet w={}", sheet[2]);
        assert_eq!(sheet[3], want_h);
        assert!(sheet[1] >= TOP_BAR_H, "sheet y={}", sheet[1]);
        assert!(sheet[1] + sheet[3] <= 800.0, "sheet runs off the window");
        assert!(sheet[2] > SETTINGS_SHEET_W, "the sheet uses a 1280 window");

        let mut rt = rt;
        rt.key(KeyEvent {
            key: Key::Escape,
            mods: Mods::default(),
        });
        rt.frame(2.0 / 60.0);
        assert!(!rt.state.settings_open, "Escape closes the sheet");
    }

    #[test]
    fn bar_hides_after_two_and_a_half_seconds_over_video_and_returns_on_pointer_move() {
        let mut state = AppState::demo_fixture("player");
        state.window_focused = true;
        state.last_now = 10.0;
        state.top_bar.last_input_s = 10.0;
        state.top_bar.active_surface = true;
        let mut rt = render_screen(state);
        assert!(rt.presented("top-bar").is_some());

        rt.update(|s, tx| {
            s.last_now = 12.4;
            assert!(!crate::shell::tick_top_bar(s, 12.4, tx));
        });
        rt.frame(2.0 / 60.0);
        assert!(rt.presented("top-bar").is_some(), "still up at 2.4 s");

        rt.update(|s, tx| {
            s.last_now = 12.6;
            assert!(crate::shell::tick_top_bar(s, 12.6, tx));
        });
        rt.settle_all();
        rt.frame(3.0 / 60.0);
        assert!(rt.state.top_bar.hidden);
        assert!(
            rt.presented("top-bar").is_none(),
            "the bar hides over video"
        );
        assert!(
            !rt.state.player.osd_visible,
            "the player's controls hide with the bar, on the one 2.5 s rule"
        );
        assert!(
            rt.presented("player-osd-bar").is_none(),
            "the player draws no controls while the bar is away"
        );
        assert!(rt.presented("top-bar-drag-strip").is_some());

        rt.pointer_move(400.0, 300.0);
        rt.frame(4.0 / 60.0);
        assert!(!rt.state.top_bar.hidden, "a pointer move brings it back");
        assert!(rt.presented("top-bar").is_some());
        assert!(
            rt.state.player.osd_visible,
            "the controls come back with the bar"
        );
        assert!(rt.presented("player-osd-bar").is_some());
    }

    #[test]
    fn bar_stays_up_while_a_sheet_is_open_over_video() {
        let mut state = AppState::demo_fixture("player");
        state.top_bar.last_input_s = 10.0;
        let mut rt = render_screen(state);
        rt.update(|s, tx| {
            s.settings_open = true;
            s.last_now = 40.0;
            assert!(!crate::shell::tick_top_bar(s, 40.0, tx));
        });
        rt.frame(2.0 / 60.0);
        assert!(!rt.state.top_bar.hidden);
        assert!(
            rt.state.player.osd_visible,
            "a sheet keeps the controls up too"
        );
        assert!(rt.presented("top-bar").is_some());
    }

    #[test]
    #[ignore = "writes the Cinema proof shots at 1920x1080 to EXO_PROOF_DIR"]
    fn render_proof_shots() {
        use exo_kit::proof::{Proof, out_dir, settle};

        let dir = out_dir("exo-proofs-cinema");
        let mut shots: Vec<(String, AppState)> = vec![
            ("home".into(), AppState::demo_fixture("home")),
            ("catalog-movies".into(), AppState::demo_fixture("movies")),
            ("detail".into(), AppState::demo_fixture("detail")),
            ("player-with-osd".into(), AppState::demo_fixture("player")),
            ("palette".into(), AppState::demo_fixture("search")),
            ("signin".into(), AppState::demo_fixture("signin")),
        ];
        for (tab, name) in [
            (SettingsTab::General, "settings-general"),
            (SettingsTab::Playback, "settings-playback"),
            (SettingsTab::Server, "settings-server"),
            (SettingsTab::About, "settings-about"),
        ] {
            let mut state = AppState::demo_fixture("settings");
            state.settings_tab = tab;
            shots.push((name.into(), state));
        }
        let mut signed_out = AppState::demo_fixture("settings");
        signed_out.settings_tab = SettingsTab::Server;
        signed_out.jellyfin = None;
        shots.push(("settings-server-signed-out".into(), signed_out));
        let mut first_run_signed_out = AppState::demo_fixture("onboarding");
        first_run_signed_out.onboarding.step = OnboardingStep::Server;
        first_run_signed_out.jellyfin = None;
        shots.push(("first-run-jellyfin-signed-out".into(), first_run_signed_out));
        for (step, name) in [
            (OnboardingStep::Welcome, "first-run-welcome"),
            (OnboardingStep::Server, "first-run-jellyfin"),
            (OnboardingStep::Privacy, "first-run-privacy"),
            (OnboardingStep::Done, "first-run-ready"),
        ] {
            let mut state = AppState::demo_fixture("onboarding");
            state.onboarding.step = step;
            shots.push((name.into(), state));
        }
        let mut proof = Proof::new();
        for (name, state) in shots {
            let mut rt = Proof::runtime(state, shell::view, (1920.0, 1080.0), 1.0);
            rt.set_system_reduced_motion(true);
            settle(&mut rt);
            rt.frame(0.5);
            rt.settle_all();
            let path = dir.join(format!("{name}.png"));
            proof.save(&mut rt, (1920, 1080), &path);
            assert!(path.is_file(), "{}", path.display());
            println!("{}", path.display());
        }
        crate::notice::push(
            "Exo Cinema 2.0.0 is ready",
            crate::notice::NoticeTone::Neutral,
        );
        let mut rt = Proof::runtime(
            AppState::demo_fixture("home"),
            shell::view,
            (1920.0, 1080.0),
            1.0,
        );
        rt.set_system_reduced_motion(true);
        settle(&mut rt);
        rt.frame(0.5);
        rt.settle_all();
        let path = dir.join("notice.png");
        proof.save(&mut rt, (1920, 1080), &path);
        assert!(path.is_file(), "{}", path.display());
        println!("{}", path.display());
    }
}
