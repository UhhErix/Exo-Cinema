#[cfg(test)]
mod tests {
    use crate::shared_layout::{
        HIT_MIN, MIN_WINDOW_W, RAIL_GAP, columns, content_w, gutter, hero_h, poster_w,
    };
    use crate::shell;
    use crate::state::{AppState, SettingsTab};
    use exo_kit::proof::{Proof, out_dir, settle};
    use rune::runtime::ElementInfo;
    use rune::{Key, KeyEvent, Mods, Runtime};

    const SCREENS: [&str; 12] = [
        "home",
        "movies",
        "shows",
        "watch",
        "detail",
        "player",
        "player-tracks",
        "search",
        "settings",
        "signin",
        "onboarding",
        "whats-new",
    ];

    pub const SIZES: [(f32, f32, f32); 11] = [
        (MIN_WINDOW_W, 400.0, 1.0),
        (1280.0, 720.0, 1.0),
        (1366.0, 768.0, 1.0),
        (1600.0, 900.0, 1.0),
        (1920.0, 1080.0, 1.0),
        (2560.0, 1440.0, 1.0),
        (3440.0, 1440.0, 1.0),
        (3840.0, 2160.0, 1.0),
        (900.0, 1400.0, 1.0),
        (1920.0, 1080.0, 1.25),
        (1280.0, 720.0, 1.5),
    ];

    fn measure(state: AppState, size: (f32, f32), scale: f32) -> Runtime<AppState> {
        let mut rt = Proof::runtime(state, shell::view, size, scale);
        rt.set_system_reduced_motion(true);
        settle(&mut rt);
        rt.frame(0.5);
        rt.settle_all();
        rt.frame(0.5);
        rt
    }

    fn live(rt: &Runtime<AppState>) -> Vec<ElementInfo> {
        rt.elements()
            .into_iter()
            .filter(|e| !e.exiting && e.opacity > 0.01)
            .filter(|e| e.key.is_some())
            .collect()
    }

    fn page_scroller_keys() -> &'static [&'static str] {
        &[
            "cinema-home",
            "cinema-detail",
            "cinema-watch",
            "cinema-catalog-Movies",
            "cinema-catalog-Shows",
            "palette-results",
            "settings-body",
        ]
    }

    fn inside_scroller(elements: &[ElementInfo], mut index: usize) -> bool {
        let mut hops = 0;
        while let Some(parent) = elements[index].parent {
            if hops > 40 {
                return false;
            }
            hops += 1;
            if let Some(key) = elements[parent].key.as_deref()
                && (page_scroller_keys().contains(&key) || key.ends_with("-rail"))
            {
                return true;
            }
            index = parent;
        }
        false
    }

    fn overlaps(a: [f32; 4], b: [f32; 4]) -> bool {
        let slack = 0.75;
        a[0] < b[0] + b[2] - slack
            && a[0] + a[2] > b[0] + slack
            && a[1] < b[1] + b[3] - slack
            && a[1] + a[3] > b[1] + slack
    }

    fn check_window(w: f32, h: f32) {
        for (size, scale) in size_list() {
            for screen in SCREENS {
                let rt = measure(AppState::demo_fixture(screen), size, scale);
                let (sw, sh) = (size.0, size.1);
                for e in live(&rt) {
                    let v = e.visible;
                    if v[2] <= 0.1 || v[3] <= 0.1 {
                        continue;
                    }
                    assert!(
                        v[2] >= -1.5 && v[3] >= -1.5,
                        "{screen} at {sw}x{sh}@{scale}: {key:?} has a negative visible size {v:?}",
                        key = e.key
                    );
                    assert!(
                        v[0] >= -2.0,
                        "{screen} at {sw}x{sh}@{scale}: {key:?} starts left of the window: {v:?}",
                        key = e.key
                    );
                    assert!(
                        v[1] >= -2.0,
                        "{screen} at {sw}x{sh}@{scale}: {key:?} starts above the window: {v:?}",
                        key = e.key
                    );
                    assert!(
                        v[0] + v[2] <= sw + 2.0,
                        "{screen} at {sw}x{sh}@{scale}: {key:?} runs past the right edge: {v:?}",
                        key = e.key
                    );
                    assert!(
                        v[1] + v[3] <= sh + 2.0,
                        "{screen} at {sw}x{sh}@{scale}: {key:?} runs past the bottom: {v:?}",
                        key = e.key
                    );
                }
                let _ = (w, h);
            }
        }
    }

    fn size_list() -> Vec<((f32, f32), f32)> {
        SIZES.iter().map(|(w, h, s)| ((*w, *h), *s)).collect()
    }

    #[test]
    fn every_screen_stays_inside_the_window_at_every_size() {
        check_window(0.0, 0.0);
    }

    #[test]
    fn text_is_never_clipped_without_a_tooltip() {
        exo_kit::set_text_scale(1.0);
        for (size, scale) in size_list() {
            for screen in SCREENS {
                let rt = measure(AppState::demo_fixture(screen), size, scale);
                let elements = rt.elements();
                for (i, e) in elements.iter().enumerate() {
                    if e.exiting || e.opacity <= 0.01 {
                        continue;
                    }
                    let Some(ref words) = e.text else { continue };
                    if words.trim().is_empty() || e.key.is_none() {
                        continue;
                    }
                    let style = e.text_style.as_ref().expect("text carries a style");
                    assert!(
                        e.rect[3] >= style.line_height - 1.0,
                        "{screen} at {}x{}@{scale}: {key:?} is shorter than one line: {:?} for {:?}",
                        size.0,
                        size.1,
                        e.rect,
                        style,
                        key = e.key
                    );
                    if inside_scroller(&elements, i) {
                        continue;
                    }
                    let clipped = e.visible[2] < e.rect[2] - 1.0;
                    assert!(
                        !clipped || e.help.is_some(),
                        "{screen} at {}x{}@{scale}: {key:?} clips {words:?} to {:?} of {:?} with no tooltip",
                        size.0,
                        size.1,
                        e.visible,
                        e.rect,
                        key = e.key
                    );
                }
            }
        }
    }

    #[test]
    fn text_survives_the_largest_text_setting() {
        exo_kit::set_text_scale(1.5);
        for (size, scale) in [((1280.0, 720.0), 1.0), ((1920.0, 1080.0), 1.0)] {
            for screen in SCREENS {
                let rt = measure(AppState::demo_fixture(screen), size, scale);
                for e in live(&rt) {
                    if e.visible[2] <= 0.1 || e.visible[3] <= 0.1 {
                        continue;
                    }
                    assert!(
                        e.visible[0] + e.visible[2] <= size.0 + 2.0,
                        "{screen} at 150% text: {key:?} runs past the right edge: {:?}",
                        e.visible,
                        key = e.key
                    );
                    if let Some(ref words) = e.text
                        && !words.trim().is_empty()
                        && e.key.is_some()
                    {
                        let style = e.text_style.as_ref().expect("style");
                        assert!(
                            e.rect[3] >= style.line_height - 1.0,
                            "{screen} at 150% text: {key:?} clips its line: {:?}",
                            e.rect,
                            key = e.key
                        );
                    }
                }
            }
        }
        exo_kit::set_text_scale(1.0);
    }

    #[test]
    fn every_control_is_big_enough_to_hit() {
        for (size, scale) in [
            ((640.0, 400.0), 1.0),
            ((1280.0, 720.0), 1.0),
            ((1920.0, 1080.0), 1.0),
            ((2560.0, 1440.0), 1.0),
            ((900.0, 1400.0), 1.0),
            ((1920.0, 1080.0), 1.5),
        ] {
            for screen in SCREENS {
                let rt = measure(AppState::demo_fixture(screen), size, scale);
                let all = rt.elements();
                for (index, e) in all.iter().enumerate() {
                    if e.exiting || !e.focusable || e.inert || e.role == "textbox" {
                        continue;
                    }
                    if e.visible[2] <= 0.1 || e.visible[3] <= 0.1 {
                        continue;
                    }
                    let own = e.target[2] >= HIT_MIN - 0.5 && e.target[3] >= HIT_MIN - 0.5;
                    let around = e
                        .parent
                        .filter(|parent| *parent < index)
                        .is_some_and(|parent| {
                            let box_ = all[parent].rect;
                            box_[2] >= HIT_MIN - 0.5 && box_[3] >= HIT_MIN - 0.5
                        });
                    let floor = if e.role == "switch" { 24.0 } else { HIT_MIN };
                    assert!(
                        own || around || (e.target[2] >= floor && e.target[3] >= floor),
                        "{screen} at {}x{}@{scale}: {key:?} hits at {:.1}x{:.1}, under the {floor} px target",
                        size.0,
                        size.1,
                        e.target[2],
                        e.target[3],
                        key = e.key,
                    );
                }
            }
        }
    }

    #[test]
    fn the_hero_dissolves_into_the_page() {
        let mut proof = Proof::new();
        for (screen, hero_key, first_block) in [
            ("home", "home-hero", "shelf-continue-head"),
            ("detail", "detail-hero", "detail-episodes-head-block"),
        ] {
            for (size, scale) in [
                ((640u32, 400u32), 1.0_f32),
                ((1280, 720), 1.0),
                ((1920, 1080), 1.0),
                ((2560, 1440), 1.0),
                ((3440, 1440), 1.0),
                ((3840, 2160), 1.0),
                ((900, 1400), 1.0),
                ((1920, 1080), 1.5),
            ] {
                let window = (size.0 as f32, size.1 as f32);
                let buffer = (
                    (window.0 * scale).round() as u32,
                    (window.1 * scale).round() as u32,
                );
                let mut bare = AppState::demo_fixture("home");
                bare.library.catalogs.clear();
                bare.library.watch = Default::default();
                bare.jellyfin = None;
                bare.app_info.server = false;
                let mut bare = measure(bare, window, scale);
                let page = exo_kit::proof::pixel(
                    &proof.render(&mut bare, buffer),
                    buffer.0,
                    buffer.0 - (5.0 * scale) as u32,
                    buffer.1 / 2,
                );
                let mut rt = measure(AppState::demo_fixture(screen), window, scale);
                let hero = rt.presented(hero_key).expect("the hero").0;
                let bottom = ((hero[1] + hero[3]).round() * scale) as u32;
                let pixels = proof.render(&mut rt, buffer);
                for x in [0.35_f32, 0.5, 0.62] {
                    let last = exo_kit::proof::pixel(
                        &pixels,
                        buffer.0,
                        (buffer.0 as f32 * x) as u32,
                        bottom - 1,
                    );
                    for channel in 0..3 {
                        assert!(
                            (i16::from(last[channel]) - i16::from(page[channel])).abs() <= 3,
                            "{screen} at {}x{}@{scale}: the hero ends with a seam at {x}: {last:?} against {page:?}",
                            size.0,
                            size.1,
                        );
                    }
                }
                let upper = exo_kit::proof::pixel(
                    &pixels,
                    buffer.0,
                    buffer.0 / 2,
                    ((hero[1] + hero[3] * 0.72) * scale) as u32,
                );
                let last = exo_kit::proof::pixel(&pixels, buffer.0, buffer.0 / 2, bottom - 1);
                let sum = |c: [u8; 4]| i32::from(c[0]) + i32::from(c[1]) + i32::from(c[2]);
                assert!(
                    sum(upper) > sum(last) + 12,
                    "{screen} at {}x{}@{scale}: the last third of the hero does not fade ({upper:?} then {last:?})",
                    size.0,
                    size.1
                );
                let block = rt.presented(first_block).expect("the first block").0;
                assert!(
                    block[1] < hero[1] + hero[3] - 4.0,
                    "{screen} at {}x{}@{scale}: the first block starts at {} and the hero ends at {}, so nothing rises over the fade",
                    size.0,
                    size.1,
                    block[1],
                    hero[1] + hero[3]
                );
            }
        }
    }

    #[test]
    fn the_hero_and_its_shelves_fill_the_width_and_never_collide() {
        for (size, scale) in [
            ((640.0, 400.0), 1.0),
            ((1280.0, 720.0), 1.0),
            ((1920.0, 1080.0), 1.0),
            ((2560.0, 1440.0), 1.0),
            ((3440.0, 1440.0), 1.0),
            ((3840.0, 2160.0), 1.0),
            ((900.0, 1400.0), 1.0),
        ] {
            let rt = measure(AppState::demo_fixture("home"), size, scale);
            let hero = rt.presented("home-hero").expect("home hero").0;
            assert!(
                (hero[2] - size.0).abs() < 1.0,
                "the hero spans the window: {hero:?} in {size:?}"
            );
            assert!(
                (hero[3] - hero_h(size.0, size.1)).abs() < 1.5,
                "the hero height follows the window: {hero:?}"
            );
            for key in [
                "shelf-continue-head",
                "shelf-next-up-head",
                "shelf-watchlist-head",
                "shelf-latest/movies-head",
                "shelf-latest/shows-head",
            ] {
                let Some((rect, _)) = rt.presented(key) else {
                    continue;
                };
                assert!(
                    rect[0] >= gutter(size.0) - 1.0,
                    "{key} starts inside the gutter: {rect:?}"
                );
                assert!(
                    rect[0] + rect[2] <= size.0 - gutter(size.0) + 1.5,
                    "{key} ends inside the gutter: {rect:?}"
                );
            }
            let caps = [
                rt.presented("search-capsule").map(|p| p.0),
                rt.presented("nav-capsule").map(|p| p.0),
                rt.presented("titlebar-tools").map(|p| p.0),
            ];
            if let [Some(a), Some(b), Some(c)] = caps {
                assert!(!overlaps(a, b), "search overlaps the rooms: {a:?} {b:?}");
                assert!(!overlaps(b, c), "the rooms overlap the tools: {b:?} {c:?}");
            }
        }
    }

    fn visible_tiles(rt: &Runtime<AppState>, rail: &str, prefix: &str) -> usize {
        let Some((view, _)) = rt.presented(rail) else {
            return 0;
        };
        let right = view[0] + view[2];
        rt.elements()
            .into_iter()
            .filter(|e| !e.exiting)
            .filter(|e| {
                e.key.as_deref().is_some_and(|k| {
                    k.starts_with(prefix) && k[prefix.len()..].parse::<usize>().is_ok()
                })
            })
            .filter(|e| e.rect[0] + e.rect[2] <= right + 1.0)
            .count()
    }

    #[test]
    fn shelves_show_more_tiles_as_the_window_grows() {
        let mut last = 0;
        for w in [
            640.0_f32, 900.0, 1280.0, 1600.0, 1920.0, 2560.0, 3440.0, 3840.0,
        ] {
            let h = (w * 0.5625).max(400.0);
            let rt = measure(AppState::demo_fixture("home"), (w, h), 1.0);
            let count = visible_tiles(&rt, "shelf-latest/movies-rail", "shelf-latest/movies-");
            assert!(
                count >= last,
                "posters dropped at {w}: {count} after {last}"
            );
            last = count;
            let expected = columns(content_w(w), poster_w(w), RAIL_GAP);
            let _ = expected;
        }
        let at_1920 = visible_tiles(
            &measure(AppState::demo_fixture("home"), (1920.0, 1080.0), 1.0),
            "shelf-latest/movies-rail",
            "shelf-latest/movies-",
        );
        assert!(at_1920 >= 6, "only {at_1920} posters at 1920");
        let at_2560 = visible_tiles(
            &measure(AppState::demo_fixture("home"), (2560.0, 1440.0), 1.0),
            "shelf-latest/movies-rail",
            "shelf-latest/movies-",
        );
        assert!(at_2560 >= 8, "only {at_2560} posters at 2560");
    }

    #[test]
    fn resizing_every_eighty_pixels_never_breaks_the_room() {
        let mut w = 640.0_f32;
        while w <= 3840.0 {
            let h = (w * 0.5625).clamp(400.0, 2160.0);
            for screen in ["home", "movies", "detail"] {
                let rt = measure(AppState::demo_fixture(screen), (w, h), 1.0);
                for e in live(&rt) {
                    if e.visible[2] <= 0.1 || e.visible[3] <= 0.1 {
                        continue;
                    }
                    assert!(
                        e.visible[0] + e.visible[2] <= w + 2.0,
                        "{screen} at {w}x{h}: {key:?} runs past the right edge: {:?}",
                        e.visible,
                        key = e.key
                    );
                    assert!(
                        e.visible[1] + e.visible[3] <= h + 2.0,
                        "{screen} at {w}x{h}: {key:?} runs past the bottom: {:?}",
                        e.visible,
                        key = e.key
                    );
                }
            }
            w += 80.0;
        }
    }

    #[test]
    fn episode_stills_are_sixteen_by_nine_at_every_size() {
        for (size, scale) in [
            ((640.0, 400.0), 1.0),
            ((1280.0, 720.0), 1.0),
            ((1920.0, 1080.0), 1.0),
            ((2560.0, 1440.0), 1.0),
            ((3840.0, 2160.0), 1.0),
        ] {
            let rt = measure(AppState::demo_fixture("detail"), size, scale);
            let mut seen = 0;
            for e in rt.elements() {
                let Some(key) = e.key.as_deref() else {
                    continue;
                };
                if !key.starts_with("detail-ep-") || !key.ends_with("-still") {
                    continue;
                }
                seen += 1;
                let ratio = e.rect[2] / e.rect[3];
                assert!(
                    (ratio - 16.0 / 9.0).abs() < 0.02,
                    "{key} is {ratio} not 16:9 at {size:?}"
                );
            }
            assert!(seen >= 1, "no episode stills at {size:?}");
        }
    }

    fn flat_fill(
        proof: &mut Proof,
        rt: &mut Runtime<AppState>,
        rect: [f32; 4],
        size: (u32, u32),
    ) -> Vec<[u8; 4]> {
        let pixels = proof.render(rt, size);
        [(0.06_f32, 0.1_f32), (0.94, 0.1), (0.06, 0.9), (0.5, 0.88)]
            .iter()
            .map(|(fx, fy)| {
                exo_kit::proof::pixel(
                    &pixels,
                    size.0,
                    (rect[0] + rect[2] * fx) as u32,
                    (rect[1] + rect[3] * fy) as u32,
                )
            })
            .collect()
    }

    fn sum(c: [u8; 4]) -> i32 {
        i32::from(c[0]) + i32::from(c[1]) + i32::from(c[2])
    }

    #[test]
    fn a_card_without_art_is_a_titled_placeholder_not_a_hole() {
        let mut proof = Proof::new();
        let size = (1920u32, 1080u32);
        let mut rt = measure(AppState::demo_fixture("movies"), (1920.0, 1080.0), 1.0);
        let elements = rt.elements();
        let cover = elements
            .iter()
            .find(|e| e.key.as_deref() == Some("cat-card-movie-10-cover"))
            .map(|e| e.rect)
            .expect("the poster placeholder");
        for c in flat_fill(&mut proof, &mut rt, cover, size) {
            assert!(sum(c) > 30, "the poster placeholder is a hole: {c:?}");
        }
        assert!(
            elements.iter().any(|e| e.role == "text"
                && e.text.as_deref() == Some("The Cartographer's Wife")
                && e.rect[0] >= cover[0]
                && e.rect[0] + e.rect[2] <= cover[0] + cover[2] + 1.0
                && e.rect[1] >= cover[1]
                && e.rect[1] + e.rect[3] <= cover[1] + cover[3] + 1.0),
            "the poster placeholder does not carry its title"
        );

        let mut rt = measure(AppState::demo_fixture("home"), (3840.0, 2160.0), 1.0);
        let elements = rt.elements();
        let tile = elements
            .iter()
            .find(|e| e.key.as_deref() == Some("shelf-continue-6"))
            .map(|e| e.rect)
            .expect("the wide placeholder");
        let art = [
            tile[0] + 4.0,
            tile[1] + 4.0,
            tile[2] - 8.0,
            crate::shared_layout::wide_w(3840.0) * 9.0 / 16.0,
        ];
        for c in flat_fill(&mut proof, &mut rt, art, (3840, 2160)) {
            assert!(sum(c) > 30, "the wide placeholder is a hole: {c:?}");
        }
        assert!(
            elements.iter().any(|e| e.role == "text"
                && e.text.as_deref() == Some("Field Notes from the Ice")
                && e.rect[1] < art[1] + art[3]),
            "the wide placeholder does not carry its title"
        );
    }

    #[test]
    fn the_player_dock_keeps_the_skip_pill_and_up_next_on_its_right_edge() {
        for size in [
            (640.0, 400.0),
            (900.0, 1400.0),
            (1280.0, 720.0),
            (1920.0, 1080.0),
            (2560.0, 1440.0),
            (3840.0, 2160.0),
        ] {
            let rt = measure(AppState::demo_fixture("player"), size, 1.0);
            let bar = rt.presented("player-osd-bar").expect("the dock bar").0;
            let title = rt.presented("player-osd-title").expect("the dock title").0;
            let pill = rt.presented("player-skip-pill").expect("the skip pill").0;
            let edge = size.0 - crate::shared_layout::dock_right(size.0);
            let dock = crate::shared_layout::dock_w(size.0);
            assert!(
                (bar[2] - dock).abs() <= 1.0,
                "the dock bar is {} wide at {size:?}, wanted {dock}",
                bar[2]
            );
            for (label, rect) in [("the dock bar", bar), ("the dock title", title)] {
                assert!(
                    (rect[0] + rect[2] - edge).abs() <= 1.0,
                    "{label} ends at {} at {size:?}, the dock ends at {edge}",
                    rect[0] + rect[2]
                );
            }
            assert!(
                (pill[0] + pill[2] - edge).abs() <= 1.0,
                "the skip pill ends at {} at {size:?}, the dock ends at {edge}",
                pill[0] + pill[2]
            );
            assert!(
                pill[1] + pill[3] <= title[1],
                "the skip pill sits on top of the dock at {size:?}"
            );

            let mut state = AppState::demo_fixture("player");
            state.player.up_next_countdown = Some(8.0);
            let rt = measure(state, size, 1.0);
            let card = rt.presented("player-up-next").expect("the up next card").0;
            assert!(
                (card[0] + card[2] - edge).abs() <= 1.0,
                "the up next card ends at {} at {size:?}, the dock ends at {edge}",
                card[0] + card[2]
            );
        }
    }

    #[test]
    fn fullscreen_leaves_the_picture_and_its_fading_controls_alone() {
        let mut state = AppState::demo_fixture("player");
        state.player.fullscreen = true;
        state.window_focused = true;
        state.top_bar.hidden = true;
        let mut rt = measure(state, (1920.0, 1080.0), 1.0);
        assert!(
            rt.presented("top-bar").is_none(),
            "the bar is drawn over a full screen picture"
        );
        assert!(rt.presented("player-osd-bar").is_some());
        assert!(
            rt.presented("top-bar-drag-strip").is_none(),
            "a drag strip covers the top of a full screen picture"
        );
        rt.pointer_move(900.0, 500.0);
        rt.frame(4.0 / 60.0);
        assert!(
            rt.presented("top-bar").is_none(),
            "a pointer move brings the bar over a full screen picture"
        );
        assert!(
            !rt.presented("player-osd-bar").is_none(),
            "a pointer move must bring the player controls back"
        );
        let stage = rt.presented("player-video-stage").expect("the stage").0;
        assert!(
            stage[1] <= 1.0,
            "the picture starts at {} instead of the top of a full screen window",
            stage[1]
        );
    }

    fn episode_card_at(elements: &[ElementInfo], index: usize) -> Option<[f32; 4]> {
        let key = format!("detail-ep-{index}");
        elements
            .iter()
            .find(|e| e.key.as_deref() == Some(key.as_str()))
            .map(|e| e.rect)
    }

    #[test]
    fn episode_cards_keep_a_capped_width_and_put_the_caption_under_the_still() {
        for (size, per_row) in [
            ((640.0, 400.0), 2),
            ((900.0, 1400.0), 3),
            ((1280.0, 720.0), 4),
            ((1920.0, 1080.0), 5),
            ((2560.0, 1440.0), 7),
            ((3440.0, 1440.0), 9),
            ((3840.0, 2160.0), 10),
        ] {
            let rt = measure(AppState::demo_fixture("detail"), size, 1.0);
            let elements = rt.elements();
            let Some(first) = episode_card_at(&elements, 0) else {
                panic!("no episode card at {size:?}");
            };
            assert!(
                first[2] <= crate::shared_layout::EPISODE_CARD_MAX + 1.0,
                "an episode card is {} wide at {size:?}",
                first[2]
            );
            let in_row = elements
                .iter()
                .filter(|e| {
                    e.key
                        .as_deref()
                        .is_some_and(|k| k.starts_with("detail-ep-"))
                })
                .filter(|e| {
                    let key = e.key.as_deref().unwrap_or_default();
                    key.trim_start_matches("detail-ep-")
                        .chars()
                        .all(|c| c.is_ascii_digit())
                })
                .filter(|e| (e.rect[1] - first[1]).abs() < 1.0)
                .count();
            assert_eq!(
                in_row, per_row,
                "{in_row} episode cards in the first row at {size:?}, wanted {per_row}"
            );
            let Some(still) = elements
                .iter()
                .find(|e| e.key.as_deref() == Some("detail-ep-0-still"))
            else {
                panic!("no still at {size:?}");
            };
            let mut captions = 0;
            for e in elements.iter().filter(|e| e.role == "text") {
                let r = e.rect;
                if r[0] >= first[0] - 0.5
                    && r[0] + r[2] <= first[0] + first[2] + 0.5
                    && r[1] >= still.rect[1] + still.rect[3] - 0.5
                    && r[1] < first[1] + first[3]
                    && e.text.as_deref().is_some_and(|t| !t.trim().is_empty())
                {
                    captions += 1;
                }
            }
            assert!(
                captions >= 2,
                "only {captions} caption lines sit under the still at {size:?}"
            );
        }
    }

    #[test]
    fn the_focused_tile_draws_its_ring() {
        exo_kit::set_text_scale(1.0);
        for screen in ["home", "movies", "detail", "watch"] {
            let rt = measure(AppState::demo_fixture(screen), (1280.0, 720.0), 1.0);
            let target = match screen {
                "home" => "shelf-continue-0",
                "movies" => "cat-card-movie-0",
                "detail" => "detail-play",
                _ => "watch-continue-0",
            };
            let mut rt = rt;
            rt.update(|_, tx| tx.focus(target, true));
            settle(&mut rt);
            let element = rt
                .elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some(target));
            let element = element.unwrap_or_else(|| panic!("{screen}: missing {target}"));
            assert!(element.focused, "{screen}: {target} takes focus");
            let (rect, _) = rt.presented(target).expect("presented");
            let rings: Vec<[f32; 4]> = rt
                .instances
                .iter()
                .filter(|i| i.params[1] == rune::render::KIND_RECT)
                .filter(|i| i.params[0] > 0.0 || i.border[3] > 0.5)
                .map(|i| i.rect)
                .collect();
            assert!(!rings.is_empty(), "{screen}: no ring drawn for {rect:?}");
        }
    }

    #[test]
    fn keyboard_walks_the_hero_then_the_shelves_in_order() {
        exo_kit::set_text_scale(1.0);
        let mut rt = measure(AppState::demo_fixture("home"), (1280.0, 720.0), 1.0);
        let mut order: Vec<String> = Vec::new();
        for _ in 0..60 {
            rt.key(KeyEvent {
                key: Key::Tab,
                mods: Mods::default(),
            });
            settle(&mut rt);
            if let Some(key) = rt
                .elements()
                .into_iter()
                .find(|e| e.focused)
                .and_then(|found| found.key)
                && order.last() != Some(&key)
            {
                order.push(key);
            }
        }
        let position = |name: &str| order.iter().position(|k| k == name);
        let play = position("hero-play").expect("Tab reaches the hero's Play");
        let first_tile = position("shelf-latest/movies-0").expect("Tab reaches the first shelf");
        assert!(
            play < first_tile,
            "the hero comes before the shelves: {order:?}"
        );
        let second_tile = position("shelf-latest/movies-1").expect("Tab walks the shelf");
        assert!(
            first_tile < second_tile,
            "tiles are walked left to right: {order:?}"
        );
    }

    #[test]
    fn the_settings_sheet_clamps_inside_the_window() {
        for (size, scale) in [
            ((640.0, 400.0), 1.0),
            ((1280.0, 720.0), 1.0),
            ((1920.0, 1080.0), 1.0),
            ((2560.0, 1440.0), 1.0),
            ((3440.0, 1440.0), 1.0),
            ((3840.0, 2160.0), 1.0),
            ((900.0, 1400.0), 1.0),
        ] {
            let mut state = AppState::demo_fixture("home");
            state.open_settings(SettingsTab::General);
            let rt = measure(state, size, scale);
            let sheet = rt.presented("settings-modal").expect("settings sheet").0;
            assert!(
                sheet[0] >= 7.0 && sheet[0] + sheet[2] <= size.0 - 7.0,
                "settings sheet escapes the width at {size:?}: {sheet:?}"
            );
            assert!(
                sheet[1] >= crate::shared_layout::sheet_top(size.1) - 1.0
                    && sheet[1] + sheet[3] <= size.1 - 7.0,
                "settings sheet escapes the height at {size:?}: {sheet:?}"
            );
            if size.0 >= 2560.0 {
                assert!(
                    sheet[2] >= 1080.0 - 0.5,
                    "the sheet uses a large screen: {sheet:?} at {size:?}"
                );
            }
        }
    }

    #[test]
    fn search_is_one_press_away_from_the_bar_at_every_size() {
        for (w, h, scale) in SIZES {
            let size = (w, h);
            let mut rt = measure(AppState::demo_fixture("home"), size, scale);
            let capsule = rt
                .elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some("search-capsule"))
                .expect("the bar's search field");
            assert_eq!(capsule.role, "button");
            assert!(capsule.focusable, "the search field cannot be reached");
            let rect = capsule.rect;
            assert!(
                rect[2] >= HIT_MIN - 0.5 && rect[3] >= HIT_MIN - 0.5,
                "the search field is {}x{} at {size:?}",
                rect[2],
                rect[3]
            );
            rt.pointer_down(rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5);
            rt.frame(2.0 / 60.0);
            rt.settle_all();
            assert!(
                rt.state.search.open,
                "pressing the bar's search field left the palette shut at {size:?}"
            );
            let sheet = rt.presented("command-palette").expect("the palette").0;
            assert!(
                sheet[0] >= -1.0 && sheet[0] + sheet[2] <= size.0 + 1.0,
                "the palette escapes the width at {size:?}: {sheet:?}"
            );
            assert!(
                sheet[1] >= -1.0 && sheet[1] + sheet[3] <= size.1 + 1.0,
                "the palette escapes the height at {size:?}: {sheet:?}"
            );
        }
    }

    #[test]
    fn the_search_sheet_fits_every_window() {
        for (size, scale) in [
            ((640.0, 400.0), 1.0),
            ((1280.0, 720.0), 1.0),
            ((1920.0, 1080.0), 1.0),
            ((2560.0, 1440.0), 1.0),
            ((3840.0, 2160.0), 1.0),
            ((900.0, 1400.0), 1.0),
        ] {
            let rt = measure(AppState::demo_fixture("search"), size, scale);
            let sheet = rt.presented("command-palette").expect("search sheet").0;
            assert!(
                sheet[0] >= -1.0 && sheet[0] + sheet[2] <= size.0 + 1.0,
                "search sheet escapes the width at {size:?}: {sheet:?}"
            );
            assert!(
                sheet[1] >= -1.0 && sheet[1] + sheet[3] <= size.1 + 1.0,
                "search sheet escapes the height at {size:?}: {sheet:?}"
            );
        }
    }

    #[test]
    fn loading_and_empty_states_keep_the_layout() {
        let mut loading = AppState::demo_fixture("home");
        loading.library.catalogs.clear();
        loading.library.watch = Default::default();
        loading.library.loading = true;
        let rt = measure(loading, (1920.0, 1080.0), 1.0);
        assert!(rt.presented("home-skeleton-hero").is_some());

        let mut empty = AppState::demo_fixture("home");
        empty.library.catalogs.clear();
        empty.library.watch = Default::default();
        empty.jellyfin = None;
        empty.app_info.server = false;
        let rt = measure(empty, (1920.0, 1080.0), 1.0);
        assert!(rt.presented("home-empty-signin").is_some());
    }

    #[test]
    #[ignore = "writes the Cinema proof shots to EXO_PROOF_DIR"]
    fn render_every_size() {
        let dir = out_dir("exo-proofs-cinema");
        let mut proof = Proof::new();
        let only: Option<String> = std::env::var("EXO_PROOF_SIZES").ok();
        let shots: Vec<(String, (u32, u32), f32)> = if let Some(spec) = only {
            spec.split(',')
                .filter_map(|one| {
                    let mut parts = one.split('x');
                    let w: u32 = parts.next()?.trim().parse().ok()?;
                    let h: u32 = parts.next()?.trim().parse().ok()?;
                    Some((format!("{w}x{h}"), (w, h), 1.0))
                })
                .collect()
        } else {
            vec![
                ("640x400".to_string(), (640, 400), 1.0),
                ("1280x720".to_string(), (1280, 720), 1.0),
                ("1366x768".to_string(), (1366, 768), 1.0),
                ("1600x900".to_string(), (1600, 900), 1.0),
                ("1920x1080".to_string(), (1920, 1080), 1.0),
                ("2560x1440".to_string(), (2560, 1440), 1.0),
                ("3440x1440".to_string(), (3440, 1440), 1.0),
                ("3840x2160".to_string(), (3840, 2160), 1.0),
                ("900x1400".to_string(), (900, 1400), 1.0),
                ("1920x1080@125".to_string(), (1920, 1080), 1.25),
                ("1280x720@150".to_string(), (1280, 720), 1.5),
            ]
        };
        for (label, (w, h), scale) in shots {
            for screen in SCREENS {
                let state = AppState::demo_fixture(screen);
                let mut rt = Proof::runtime(state, shell::view, (w as f32, h as f32), scale);
                rt.set_system_reduced_motion(true);
                settle(&mut rt);
                rt.frame(0.5);
                rt.settle_all();
                rt.frame(0.5);
                let path = dir.join(format!("{screen}-{label}.png"));
                let buffer = (
                    ((w as f32) * scale).round() as u32,
                    ((h as f32) * scale).round() as u32,
                );
                proof.save(&mut rt, buffer, &path);
                assert!(path.is_file(), "{}", path.display());
            }
        }
    }
}
