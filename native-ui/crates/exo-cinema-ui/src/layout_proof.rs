#[cfg(test)]
mod tests {
    use crate::shared_layout::{HIT_MIN, MIN_WINDOW_W, columns, content_w, hero_h, poster_w};
    use crate::shell;
    use crate::state::{AppState, Route, SettingsTab};
    use exo_kit::proof::{Proof, out_dir, settle};
    use exo_kit::{FG, SETTINGS_SHEET_TOP, room_gutter};
    use rune::runtime::ElementInfo;
    use rune::{Key, KeyEvent, Mods, Runtime, TouchPhase};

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
                // The hero is laid out in view points; the pixels are the window's, at its zoom.
                let k = rt.env().scale;
                let view = rt.viewport();
                let bottom = ((hero[1] + hero[3]) * k).round() as u32;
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
                    (buffer.0 as f32 * 0.78) as u32,
                    ((hero[1] + hero[3] * 0.72) * k) as u32,
                );
                let last = exo_kit::proof::pixel(
                    &pixels,
                    buffer.0,
                    (buffer.0 as f32 * 0.78) as u32,
                    bottom - 1,
                );
                let sum = |c: [u8; 4]| i32::from(c[0]) + i32::from(c[1]) + i32::from(c[2]);
                assert!(
                    sum(upper) > sum(last) + 12,
                    "{screen} at {}x{}@{scale}: the last third of the hero does not fade ({upper:?} then {last:?})",
                    size.0,
                    size.1
                );
                let first_block = if screen == "detail" && hero_h(view.0, view.1) < 340.0 {
                    "detail-overview"
                } else {
                    first_block
                };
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
    fn catalogues_put_the_first_posters_just_below_filters_at_every_size() {
        let mut proof =
            std::env::var_os("EXO_PROOF_DIR").map(|_| (Proof::new(), out_dir("cinema-catalogues")));
        for (w, h, zoom) in [
            (640, 400, 1.0),
            (640, 400, 1.5),
            (880, 500, 1.25),
            (1060, 640, 1.5),
            (1280, 720, 1.25),
            (1920, 1080, 1.0),
        ] {
            let _scope = exo_kit::TextScaleScope::enter(zoom);
            for (screen, kind) in [("movies", "movie"), ("shows", "series")] {
                let mut rt = measure(AppState::demo_fixture(screen), (w as f32, h as f32), 1.0);
                if let Some((proof, dir)) = proof.as_mut() {
                    proof.save(
                        &mut rt,
                        (w, h),
                        &dir.join(format!("{screen}-{w}x{h}-{zoom}.png")),
                    );
                }
                let rect = |key: &str| {
                    rt.presented(key)
                        .unwrap_or_else(|| panic!("missing {key} at {w}"))
                        .0
                };
                let nav = rect("nav-capsule");
                let search = rect("search-capsule");
                let tools = rect("titlebar-tools");
                assert!(
                    search[0] + search[2] + 4.0 <= nav[0] && nav[0] + nav[2] + 4.0 <= tools[0],
                    "{screen} {w} at {zoom} has overlapping controls {search:?} {nav:?} {tools:?}"
                );
                let header = rect(&format!("cat-{kind}-head-block"));
                let genres = rect(&format!("cat-{kind}-genres"));
                let first = rect(&format!("cat-{kind}-grid"));
                assert!(header[1] >= exo_kit::TOP_BAR_H && header[1] + header[3] <= genres[1]);
                let clearance = first[1] - genres[1] - genres[3];
                assert!(
                    (8.0..=25.0).contains(&clearance),
                    "{screen} {w} at {zoom} gap {clearance}"
                );
                assert!(
                    first[1] < 0.55 * h as f32,
                    "{screen} {w} at {zoom} first row {first:?}"
                );
            }
        }
    }

    #[test]
    fn large_text_keeps_hero_actions_and_titles_below_the_bar() {
        let mut proof =
            std::env::var_os("EXO_PROOF_DIR").map(|_| (Proof::new(), out_dir("cinema-hero")));
        for (w, h, zoom) in [
            (640, 400, 1.25),
            (640, 400, 1.5),
            (800, 500, 1.25),
            (960, 540, 1.5),
            (1280, 720, 1.25),
            (1920, 1080, 1.25),
        ] {
            let _scope = exo_kit::TextScaleScope::enter(zoom);
            for screen in ["home", "detail"] {
                let mut rt = measure(AppState::demo_fixture(screen), (w as f32, h as f32), 1.0);
                if let Some((proof, dir)) = proof.as_mut() {
                    proof.save(
                        &mut rt,
                        (w, h),
                        &dir.join(format!("{screen}-{w}x{h}-{zoom}.png")),
                    );
                }
                let rect = |part: &str| {
                    rt.presented(&format!("{screen}-hero-{part}"))
                        .expect(part)
                        .0
                };
                let title = rect("title");
                let actions = rect("actions");
                let top = rt
                    .presented("detail-back")
                    .map_or(exo_kit::TOP_BAR_H, |(r, _)| r[1] + r[3] + 4.0);
                assert!(
                    title[1] >= top - 1.0,
                    "{screen} {w} at {zoom}: {title:?} crosses {top}"
                );
                assert!(
                    title[1] + title[3] <= actions[1] && actions[1] + actions[3] <= h as f32,
                    "{screen} {w} at {zoom}: {title:?} and {actions:?}"
                );
                assert!(actions[0] >= 0.0 && actions[0] + actions[2] <= w as f32);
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
            let view = rt.viewport();
            let hero = rt.presented("home-hero").expect("home hero").0;
            assert!(
                (hero[2] - view.0).abs() < 1.0,
                "the hero spans the window: {hero:?} in {view:?}"
            );
            assert!(
                (hero[3] - hero_h(view.0, view.1)).abs() < 1.5,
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
                    rect[0] >= room_gutter(view.0) - 1.0,
                    "{key} starts inside the gutter: {rect:?}"
                );
                assert!(
                    rect[0] + rect[2] <= view.0 - room_gutter(view.0) + 1.5,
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

    fn assert_tiles_fit_their_track(rt: &Runtime<AppState>, track_key: &str, prefix: &str, w: f32) {
        let track = rt
            .presented(track_key)
            .unwrap_or_else(|| panic!("no rail track {track_key} at {w}"))
            .0;
        for e in rt.elements() {
            let Some(k) = e.key.as_deref() else { continue };
            let Some(suffix) = k.strip_prefix(prefix) else {
                continue;
            };
            if suffix.parse::<usize>().is_err() {
                continue;
            }
            assert!(
                e.rect[1] >= track[1] - 1.0,
                "tile {k} rises above its rail at {w}: {:?} vs track {track:?}",
                e.rect
            );
            assert!(
                e.rect[1] + e.rect[3] <= track[1] + track[3] + 1.0,
                "tile {k} spills past its rail track at {w}: {:?} vs track {track:?}",
                e.rect
            );
        }
    }

    #[test]
    fn shelf_tracks_keep_the_full_art_and_captions_at_each_text_scale() {
        for zoom in [0.75, 1.0, 1.25, 1.5] {
            let _scope = exo_kit::TextScaleScope::enter(zoom);
            for (screen, key) in [
                ("home", "shelf-latest/movies"),
                ("home", "shelf-continue"),
                ("detail", "detail-cast"),
            ] {
                let rt = measure(AppState::demo_fixture(screen), (1280.0, 720.0), 1.0);
                let track = format!("{key}-rail-track");
                let prefix = format!("{key}-");
                assert!(rt.presented(&format!("{key}-0")).is_some());
                assert_tiles_fit_their_track(&rt, &track, &prefix, 1280.0);
            }
        }
    }

    #[test]
    fn shelves_show_more_tiles_as_the_window_grows() {
        let mut last = 0;
        for w in [
            640.0_f32, 900.0, 1280.0, 1600.0, 1920.0, 2560.0, 3440.0, 3840.0,
        ] {
            let h = (w * 0.5625).max(400.0);
            let rt = measure(AppState::demo_fixture("home"), (w, h), 1.0);
            let count = visible_tiles(
                &rt,
                "shelf-latest/movies-rail-track",
                "shelf-latest/movies-",
            );
            assert!(
                count >= last,
                "posters dropped at {w}: {count} after {last}"
            );
            last = count;
            let expected = columns(content_w(w), poster_w(w), crate::shared_layout::GRID_GAP_X);
            let _ = expected;
            assert_tiles_fit_their_track(
                &rt,
                "shelf-latest/movies-rail-track",
                "shelf-latest/movies-",
                w,
            );
            assert_tiles_fit_their_track(&rt, "shelf-continue-rail-track", "shelf-continue-", w);
            let head = rt
                .presented("shelf-latest/movies-head")
                .expect("the poster shelf head")
                .0;
            let first = rt
                .presented("shelf-latest/movies-0")
                .expect("the first poster tile")
                .0;
            assert!(
                (first[0] - head[0]).abs() <= 1.0,
                "the first poster tile starts at {} and its head at {} at {w}, so the rail is not on the head's gutter",
                first[0],
                head[0]
            );
        }
        let at_1920 = visible_tiles(
            &measure(AppState::demo_fixture("home"), (1920.0, 1080.0), 1.0),
            "shelf-latest/movies-rail-track",
            "shelf-latest/movies-",
        );
        assert!(at_1920 >= 6, "only {at_1920} posters at 1920");
        let at_2560 = visible_tiles(
            &measure(AppState::demo_fixture("home"), (2560.0, 1440.0), 1.0),
            "shelf-latest/movies-rail-track",
            "shelf-latest/movies-",
        );
        assert!(at_2560 >= 8, "only {at_2560} posters at 2560");
    }

    #[test]
    fn shelf_pagers_appear_after_the_rail_scrolls() {
        let mut rt = measure(AppState::demo_fixture("home"), (1280.0, 720.0), 1.0);
        rt.update(|_, tx| {
            tx.scroll_to_instant("shelf-latest/movies-rail-track", 400.0, 0.0);
        });
        for _ in 0..30 {
            rt.frame(1.0 / 60.0);
        }
        rt.settle_all();
        rt.frame(1.0);
        assert!(
            rt.presented("shelf-latest/movies-rail-prev").is_some(),
            "no earlier pager after scrolling the rail"
        );
    }

    #[test]
    fn cast_tiles_fit_their_rail() {
        let rt = measure(AppState::demo_fixture("detail"), (1920.0, 1080.0), 1.0);
        assert_tiles_fit_their_track(&rt, "detail-cast-rail-track", "detail-cast-", 1920.0);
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
    fn episode_dates_and_progress_fit_below_the_title_and_controls() {
        let mut proof =
            std::env::var_os("EXO_PROOF_DIR").map(|_| (Proof::new(), out_dir("cinema-episodes")));
        for (width, scale) in [
            (900, 1.0),
            (640, 1.5),
            (840, 1.5),
            (1280, 1.25),
            (1920, 1.0),
        ] {
            let _scope = exo_kit::TextScaleScope::enter(scale);
            let mut rt = measure(
                AppState::demo_fixture("detail"),
                (width as f32, 1080.0),
                1.0,
            );
            rt.update(|_, tx| tx.scroll_to_instant("cinema-detail", 0.0, 396.0));
            settle(&mut rt);
            if let Some((proof, dir)) = proof.as_mut() {
                proof.save(
                    &mut rt,
                    (width, 1080),
                    &dir.join(format!("episodes-{width}.png")),
                );
            }
            let elements = rt.elements();
            for (index, end) in [(3, "May 13, 2025"), (2, "33 min left"), (0, "Watched")] {
                let meta = elements
                    .iter()
                    .find(|e| {
                        e.text.as_deref().is_some_and(|s| {
                            s.starts_with(&format!("S1:E{} ·", index + 1)) && s.ends_with(end)
                        })
                    })
                    .unwrap();
                assert!(
                    meta.help.is_none(),
                    "clipped at {width} {scale}: {:?}",
                    meta.text
                );
                if width <= 840 {
                    assert_eq!(meta.text.as_deref().unwrap().lines().nth(1), Some(end));
                }
                for suffix in ["play", "watched"] {
                    let button = rt
                        .presented(&format!("detail-ep-{index}-{suffix}"))
                        .unwrap()
                        .0;
                    assert!(
                        button[1] + button[3] <= meta.rect[1] + 0.5,
                        "{button:?} above {:?}",
                        meta.rect
                    );
                }
            }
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

    fn visible_ink_pixels(
        proof: &mut Proof,
        rt: &mut Runtime<AppState>,
        rect: [f32; 4],
        size: (u32, u32),
    ) -> usize {
        let pixels = proof.render(rt, size);
        let x0 = (rect[0].max(0.0) as u32).min(size.0.saturating_sub(1));
        let y0 = (rect[1].max(0.0) as u32).min(size.1.saturating_sub(1));
        let x1 = ((rect[0] + rect[2]).ceil().max(0.0) as u32).min(size.0);
        let y1 = ((rect[1] + rect[3]).ceil().max(0.0) as u32).min(size.1);
        let mut lit = 0usize;
        for y in (y0..y1).step_by(2) {
            for x in (x0..x1).step_by(2) {
                let c = exo_kit::proof::pixel(&pixels, size.0, x, y);
                if i32::from(c[0]) + i32::from(c[1]) + i32::from(c[2]) > 24 {
                    lit += 1;
                }
            }
        }
        lit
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
        let lit = visible_ink_pixels(&mut proof, &mut rt, cover, size);
        assert!(
            lit >= 80,
            "the poster placeholder is a hole: only {lit} visible pixels in {cover:?}"
        );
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
        let lit = visible_ink_pixels(&mut proof, &mut rt, art, (3840, 2160));
        assert!(
            lit >= 80,
            "the wide placeholder is a hole: only {lit} visible pixels in {art:?}"
        );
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
            let view_w = rt.viewport().0;
            let edge = view_w - crate::shared_layout::dock_right(view_w);
            let dock = crate::shared_layout::dock_w(view_w);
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
    fn hero_toggles_announce_their_action_and_state_to_assistive_tech() {
        let rt = measure(AppState::demo_fixture("detail"), (1920.0, 1080.0), 1.0);
        let elements = rt.elements();
        let by_key = |key: &str| {
            elements
                .iter()
                .find(|e| e.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("{key}"))
        };
        assert_eq!(
            by_key("detail-watched").label.as_deref(),
            Some("Mark watched")
        );
        assert_eq!(
            by_key("detail-watchlist").label.as_deref(),
            Some("Remove from Up Next")
        );
        assert_eq!(by_key("detail-versions-toggle").expanded, Some(false));

        let tree = rt.accessibility_tree();
        let button = |name: &str| {
            tree.nodes
                .iter()
                .find(|(_, n)| n.label() == Some(name) && format!("{:?}", n.role()) == "Button")
                .map(|(_, n)| n.clone())
                .unwrap_or_else(|| panic!("button {name}"))
        };
        assert_eq!(
            format!("{:?}", button("Mark watched").toggled()),
            "Some(False)"
        );
        assert_eq!(
            format!("{:?}", button("Remove from Up Next").toggled()),
            "Some(True)"
        );

        let mut state = AppState::demo_fixture("detail");
        state.library.versions_sheet_open = true;
        let rt = measure(state, (1920.0, 1080.0), 1.0);
        assert_eq!(
            rt.elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some("detail-versions-toggle"))
                .and_then(|e| e.expanded),
            Some(true)
        );
    }

    #[test]
    fn detail_back_uses_the_kit_action_and_returns_to_the_library() {
        let mut state = AppState::demo_fixture("detail");
        if let Some(ref mut detail) = state.library.detail {
            detail.background = None;
            detail.poster = None;
        }
        assert!(!crate::detail::detail_over_art(
            state.library.detail.as_ref().expect("detail")
        ));
        let mut rt = measure(state, (1280.0, 800.0), 1.0);
        assert!(rt.presented("detail-back-icon").is_some());
        let back = rt.presented("detail-back").expect("kit Back button").0;
        rt.pointer_down(back[0] + back[2] * 0.5, back[1] + back[3] * 0.5);
        rt.pointer_up(back[0] + back[2] * 0.5, back[1] + back[3] * 0.5);
        settle(&mut rt);
        assert!(!matches!(rt.state.route, Route::Detail(_)));
    }

    #[test]
    fn tight_hero_copy_sits_at_the_gutter_below_the_back_pill() {
        for size in [(640.0, 400.0), (910.0, 512.0)] {
            let rt = measure(AppState::demo_fixture("detail"), size, 1.0);
            let elements = rt.elements();
            let hero_index = elements
                .iter()
                .position(|e| e.key.as_deref() == Some("detail-hero"))
                .expect("the hero");
            let hero = elements[hero_index].rect;
            let title_index = elements
                .iter()
                .position(|e| e.key.as_deref() == Some("detail-hero-title"))
                .expect("the hero title");
            let mut copy = title_index;
            let mut hops = 0;
            while elements[copy].parent != Some(hero_index) {
                copy = elements[copy].parent.expect("the title sits in the hero");
                hops += 1;
                assert!(hops <= 40);
            }
            let inside_copy = |mut index: usize| {
                let mut hops = 0;
                while let Some(parent) = elements[index].parent {
                    if parent == copy {
                        return true;
                    }
                    index = parent;
                    hops += 1;
                    if hops > 40 {
                        return false;
                    }
                }
                false
            };
            let mut leftmost = f32::MAX;
            let mut topmost = f32::MAX;
            let mut bottommost = f32::MIN;
            for (index, e) in elements.iter().enumerate() {
                if index == copy || e.exiting || e.opacity <= 0.01 || !inside_copy(index) {
                    continue;
                }
                let r = e.rect;
                if r[2] <= 0.1 || r[3] <= 0.1 {
                    continue;
                }
                leftmost = leftmost.min(r[0]);
                topmost = topmost.min(r[1]);
                bottommost = bottommost.max(r[1] + r[3]);
            }
            let gutter = hero[0] + room_gutter(size.0);
            let clear = hero[1] + exo_kit::TOP_BAR_H + 52.0;
            assert!(
                (leftmost - gutter).abs() <= 1.5,
                "copy starts at {leftmost}, gutter {gutter}"
            );
            assert!(
                topmost >= clear - 1.0,
                "copy rises to {topmost} into Back above {clear}"
            );
            assert!(
                (bottommost - (hero[1] + hero[3] - 16.0)).abs() <= 2.0,
                "copy ends at {bottommost}, not 16px above hero bottom {}",
                hero[1] + hero[3]
            );
            let play = rt.presented("detail-play").expect("detail-play").0;
            let overview = rt.presented("detail-overview").expect("detail-overview").0;
            assert!(
                !overlaps(play, overview) && overview[1] >= play[1] + play[3] + 6.0,
                "at {size:?}: detail-overview {overview:?} overlaps or crowds detail-play {play:?}"
            );
            for btn_key in [
                "detail-watched",
                "detail-watchlist",
                "detail-versions-toggle",
            ] {
                if let Some((btn, _)) = rt.presented(btn_key) {
                    assert!(
                        !overlaps(btn, overview),
                        "at {size:?}: detail-overview {overview:?} overlaps {btn_key} {btn:?}"
                    );
                }
            }
        }

        let mut long_state = AppState::demo_fixture("detail");
        if let Some(ref mut detail) = long_state.library.detail {
            detail.name = "The Long Voyage Home Across the Southern Frontier Chronicles".into();
        }
        let rt = measure(long_state, (640.0, 400.0), 1.0);
        let elements = rt.elements();
        let back = rt.presented("detail-back").expect("detail-back").0;
        let hero_index = elements
            .iter()
            .position(|e| e.key.as_deref() == Some("detail-hero"))
            .expect("long tight detail hero");
        let hero = elements[hero_index].rect;
        let title_index = elements
            .iter()
            .position(|e| e.key.as_deref() == Some("detail-hero-title"))
            .expect("long tight detail hero title");
        let mut copy = title_index;
        while elements[copy].parent != Some(hero_index) {
            copy = elements[copy].parent.expect("title in hero");
        }
        let mut topmost = f32::MAX;
        for (idx, e) in elements.iter().enumerate() {
            if idx == copy || e.exiting || e.opacity <= 0.01 || e.rect[2] <= 0.1 || e.rect[3] <= 0.1
            {
                continue;
            }
            let mut cur = idx;
            let mut in_copy = false;
            while let Some(p) = elements[cur].parent {
                if p == copy {
                    in_copy = true;
                    break;
                }
                cur = p;
            }
            if in_copy {
                topmost = topmost.min(e.rect[1]);
                assert!(
                    !overlaps(back, e.rect),
                    "long tight hero child {:?} overlaps back {back:?}",
                    e.rect
                );
            }
        }
        let clear = hero[1] + exo_kit::TOP_BAR_H + 52.0;
        assert!(
            topmost >= clear - 1.0,
            "long tight hero copy rises to {topmost} above clear {clear} (back {back:?})"
        );
        let play = rt.presented("detail-play").expect("detail-play").0;
        let overview = rt.presented("detail-overview").expect("detail-overview").0;
        assert!(
            !overlaps(play, overview) && overview[1] >= play[1] + play[3] + 6.0,
            "long tight hero overview {overview:?} overlaps play {play:?}"
        );
    }

    #[test]
    fn tight_windows_keep_the_versions_picker_and_the_synopsis() {
        for (size, tight) in [
            ((640.0, 400.0), true),
            ((910.0, 512.0), true),
            ((1920.0, 1080.0), false),
        ] {
            let mut state = AppState::demo_fixture("detail");
            state.library.versions_sheet_open = true;
            let rt = measure(state, size, 1.0);
            assert!(
                rt.presented("detail-versions-toggle").is_some(),
                "versions toggle missing at {size:?}"
            );
            assert!(
                rt.presented("detail-versions-panel").is_some(),
                "open versions panel missing at {size:?}"
            );
            assert_eq!(rt.presented("detail-overview").is_some(), tight);
        }
    }

    #[test]
    fn season_choice_follows_up_next_and_never_leaks_to_another_series() {
        let mut state = AppState::demo_fixture("detail");
        state.library.selected_season = None;
        state.library.selected_season_detail_id = Some("jf:another-show".into());
        if let Some(ref mut detail) = state.library.detail {
            detail.videos = vec![
                cinema_rpc::EpisodeItem {
                    id: "jf:special".into(),
                    season: 0,
                    episode: 1,
                    ..Default::default()
                },
                cinema_rpc::EpisodeItem {
                    id: "jf:up-next".into(),
                    season: 2,
                    episode: 4,
                    ..Default::default()
                },
            ];
        }
        let rt = measure(state, (1280.0, 800.0), 1.0);
        assert!(
            rt.elements()
                .into_iter()
                .any(|e| { e.key.as_deref() == Some("detail-season-2") && e.item_selected }),
            "a fresh series opens on its up-next season, not Specials"
        );

        let mut rt = rt;
        let specials = rt.presented("detail-season-0").expect("Specials chip").0;
        rt.pointer_down(
            specials[0] + specials[2] * 0.5,
            specials[1] + specials[3] * 0.5,
        );
        rt.pointer_up(
            specials[0] + specials[2] * 0.5,
            specials[1] + specials[3] * 0.5,
        );
        settle(&mut rt);
        assert_eq!(rt.state.library.remembered_season("jf:show-1"), Some(0));
        assert!(
            rt.elements()
                .into_iter()
                .any(|e| { e.key.as_deref() == Some("detail-season-0") && e.item_selected })
        );

        if let Some(ref mut detail) = rt.state.library.detail {
            detail.id = "jf:other-show".into();
        }
        rt.state.route = Route::Detail("jf:other-show".into());
        rt.frame(0.5);
        settle(&mut rt);
        assert!(
            rt.elements()
                .into_iter()
                .any(|e| { e.key.as_deref() == Some("detail-season-2") && e.item_selected }),
            "the first show's Specials choice must not leak"
        );
    }

    #[test]
    fn scrub_drag_owns_the_preview_until_it_ends_and_cancel_restores_it() {
        let mut rt = measure(AppState::demo_fixture("player"), (1280.0, 720.0), 1.0);
        let scrub = rt.presented("player-scrub").expect("the scrub track").0;
        let y = scrub[1] + scrub[3] * 0.5;
        rt.pointer_down(scrub[0] + scrub[2] * 0.25, y);
        rt.frame(0.1);
        rt.pointer_move(scrub[0] + scrub[2] * 0.75, y);
        rt.frame(0.2);
        let preview = rt.state.player.position;
        assert!((preview - 6030.0).abs() < 2.0, "preview was {preview}");
        rt.update(|s, _| {
            s.apply_host_message(cinema_rpc::HostMessage::Prop {
                name: "time-pos".into(),
                value: Some(serde_json::json!(42.5)),
            });
        });
        rt.frame(0.3);
        assert_eq!(rt.state.player.position, preview);
        let shown = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("player-time-pos"))
            .and_then(|e| e.text)
            .expect("the playing time label");
        assert_eq!(shown, crate::player::format_time(preview));
        rt.pointer_up(scrub[0] + scrub[2] * 0.75, y);
        rt.frame(0.4);

        let mut rt = measure(AppState::demo_fixture("player"), (1280.0, 720.0), 1.0);
        let original = rt.state.player.position;
        let scrub = rt.presented("player-scrub").expect("the scrub track").0;
        let y = scrub[1] + scrub[3] * 0.5;
        let x = scrub[0] + scrub[2] * 0.25;
        rt.touch(1, TouchPhase::Started, x, y, 0.0);
        rt.frame(0.1);
        rt.touch(1, TouchPhase::Moved, x, y, 0.1);
        rt.frame(0.2);
        assert_ne!(rt.state.player.position, original);
        rt.touch(1, TouchPhase::Cancelled, x, y, 0.2);
        rt.frame(0.3);
        assert_eq!(rt.state.player.position, original);
    }

    #[test]
    fn volume_slider_keyboard_step_unmutes_from_the_stored_volume() {
        let mut state = AppState::demo_fixture("player");
        state.player.stats.audio_out_format = "pcm".into();
        state.player.muted = true;
        state.player.volume = 70.0;
        let mut rt = measure(state, (1280.0, 720.0), 1.0);
        rt.on_key = Some(crate::on_key);
        rt.update(|_, tx| tx.focus("player-volume-slider", true));
        settle(&mut rt);
        assert_eq!(
            rt.elements()
                .into_iter()
                .find(|e| e.focused)
                .and_then(|e| e.key)
                .as_deref(),
            Some("player-volume-slider")
        );
        rt.key(KeyEvent {
            key: Key::Right,
            mods: Mods::default(),
        });
        settle(&mut rt);
        assert_eq!(rt.state.player.volume, 75.0);
        assert!(!rt.state.player.muted);
        assert_eq!(
            rt.state.player.position, 2820.0,
            "the slider, not Seek, handled Right"
        );
    }

    #[test]
    fn player_shortcuts_work_without_anything_focused() {
        let mut state = AppState::demo_fixture("player");
        state.player.position = 600.0;
        state.player.volume = 50.0;
        state.player.stats.audio_out_format = "pcm".into();
        let mut rt = measure(state, (1280.0, 720.0), 1.0);
        rt.on_key = Some(crate::on_key);
        let press = |rt: &mut Runtime<AppState>, key: Key| {
            rt.key(KeyEvent {
                key,
                mods: Mods::default(),
            });
            settle(rt);
        };
        assert!(!rt.state.player.paused);
        press(&mut rt, Key::Text("k".into()));
        assert!(rt.state.player.paused, "K toggles pause");
        press(&mut rt, Key::Text(" ".into()));
        assert!(!rt.state.player.paused, "Space toggles pause");
        press(&mut rt, Key::Right);
        assert_eq!(rt.state.player.position, 605.0);
        press(&mut rt, Key::Left);
        assert_eq!(rt.state.player.position, 600.0);
        press(&mut rt, Key::Text("l".into()));
        assert_eq!(rt.state.player.position, 610.0);
        press(&mut rt, Key::Text("j".into()));
        assert_eq!(rt.state.player.position, 600.0);
        press(&mut rt, Key::Up);
        assert_eq!(rt.state.player.volume, 55.0);
        press(&mut rt, Key::Down);
        assert_eq!(rt.state.player.volume, 50.0);
        press(&mut rt, Key::Text("m".into()));
        assert!(rt.state.player.muted);
        press(&mut rt, Key::Text("i".into()));
        assert!(rt.state.player.stats_open && !rt.state.player.tracks_menu_open);
        press(&mut rt, Key::Text("t".into()));
        assert!(rt.state.player.tracks_menu_open && !rt.state.player.stats_open);
        press(&mut rt, Key::Text("f".into()));
        assert!(rt.state.player.fullscreen);
        press(&mut rt, Key::Backspace);
        assert_ne!(rt.state.route, Route::Player);
    }

    #[test]
    fn player_shortcuts_wait_behind_updates_modals_and_escape_clears_player_state() {
        for (whats_new, sheet) in [(true, false), (false, true)] {
            let mut state = AppState::demo_fixture("player");
            state.updates.whats_new_open = whats_new;
            state.updates.sheet_open = sheet;
            let mut rt = measure(state, (1280.0, 720.0), 1.0);
            rt.on_key = Some(crate::on_key);
            for key in [
                Key::Text("k".into()),
                Key::Text("m".into()),
                Key::Text("f".into()),
                Key::Backspace,
            ] {
                rt.key(KeyEvent {
                    key,
                    mods: Mods::default(),
                });
                settle(&mut rt);
            }
            assert!(!rt.state.player.paused);
            assert!(!rt.state.player.muted);
            assert!(!rt.state.player.fullscreen);
            assert_eq!(rt.state.route, Route::Player);
        }

        let mut state = AppState::demo_fixture("player");
        state.player.tracks_menu_open = true;
        state.player.stats_open = true;
        state.player.up_next_countdown = Some(7.0);
        let mut rt = measure(state, (1280.0, 720.0), 1.0);
        rt.on_key = Some(crate::on_key);
        assert!(rt.state.player.glass_rects.is_empty());
        rt.key(KeyEvent {
            key: Key::Escape,
            mods: Mods::default(),
        });
        settle(&mut rt);
        assert_ne!(rt.state.route, Route::Player);
        assert!(!rt.state.player.tracks_menu_open);
        assert!(!rt.state.player.stats_open);
        assert!(rt.state.player.up_next_countdown.is_none());
        assert!(rt.state.player.up_next.is_none());
        assert!(rt.state.player.glass_rects.is_empty());
    }

    #[test]
    fn space_on_the_focused_mute_button_mutes_instead_of_pausing() {
        let mut state = AppState::demo_fixture("player");
        state.player.stats.audio_out_format = "pcm".into();
        let mut rt = measure(state, (1280.0, 720.0), 1.0);
        rt.on_key = Some(crate::on_key);
        rt.update(|_, tx| tx.focus("player-btn-mute", true));
        settle(&mut rt);
        assert_eq!(
            rt.elements()
                .into_iter()
                .find(|e| e.focused)
                .and_then(|e| e.key)
                .as_deref(),
            Some("player-btn-mute")
        );
        rt.key(KeyEvent {
            key: Key::Text(" ".into()),
            mods: Mods::default(),
        });
        settle(&mut rt);
        assert!(rt.state.player.muted);
        assert!(!rt.state.player.paused);
    }

    #[test]
    fn the_player_bottom_bar_fits_its_pill_at_the_minimum_window() {
        for (size, slider_expected) in [
            ((640.0, 400.0), false),
            ((800.0, 450.0), false),
            ((1280.0, 720.0), true),
        ] {
            let mut state = AppState::demo_fixture("player");
            state.player.position = 7800.0;
            state.player.stats.audio_out_format = "pcm".into();
            let rt = measure(state, size, 1.0);
            let rect_of = |key: &str| {
                rt.elements()
                    .into_iter()
                    .find(|e| e.key.as_deref() == Some(key))
                    .map(|e| e.rect)
                    .unwrap_or_else(|| panic!("{key} is missing at {size:?}"))
            };
            let bar = rect_of("player-osd-bar");
            for key in [
                "player-btn-play",
                "player-time-pos",
                "player-scrub",
                "player-time-dur",
                "player-btn-tracks",
                "player-btn-stats",
                "player-btn-fullscreen",
                "player-btn-mute",
            ] {
                let rect = rect_of(key);
                assert!(
                    rect[0] >= bar[0] - 1.0 && rect[0] + rect[2] <= bar[0] + bar[2] + 1.0,
                    "{key} {rect:?} spills out of {bar:?} at {size:?}"
                );
            }
            assert_eq!(
                rt.elements()
                    .iter()
                    .any(|e| e.key.as_deref() == Some("player-volume-slider")),
                slider_expected,
                "the volume track at {size:?}"
            );
            let scrub = rect_of("player-scrub");
            for key in ["chapter-tick-1", "chapter-tick-2", "player-scrub-thumb"] {
                let rect = rect_of(key);
                assert!(
                    rect[0] >= scrub[0] - 1.0 && rect[0] + rect[2] <= scrub[0] + scrub[2] + 1.0,
                    "{key} {rect:?} falls outside {scrub:?} at {size:?}"
                );
            }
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
        // Large windows zoom the page, so 2560 lays out in 2048 points, 3440x1440 in 2752 and
        // 4K in 3072: fewer, larger cards than the window's own width would fit.
        for (size, per_row) in [
            ((640.0, 400.0), 2),
            ((900.0, 1400.0), 3),
            ((1280.0, 720.0), 4),
            ((1920.0, 1080.0), 5),
            ((2560.0, 1440.0), 6),
            ((3440.0, 1440.0), 8),
            ((3840.0, 2160.0), 8),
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
    fn moving_back_to_a_catalog_tile_reveals_it_below_the_window_controls() {
        let mut proofs =
            std::env::var_os("EXO_PROOF_DIR").map(|_| (Proof::new(), out_dir("catalog-scroll")));
        for (w, h, scale) in [
            (640.0, 400.0, 1.0),
            (1280.0, 720.0, 1.25),
            (1920.0, 1080.0, 1.0),
        ] {
            let mut state = AppState::demo_fixture("movies");
            let cards = state.library.catalogs.get_mut("library/movies").unwrap();
            let originals = cards.len();
            for index in originals..72 {
                let mut card = cards[index % originals].clone();
                card.id = format!("scroll-{index}");
                cards.push(card);
            }
            let mut rt = measure(state, (w, h), scale);
            let target = "cat-card-movie-0";
            let original = rt.presented(target).unwrap().0;
            rt.update(|_, tx| tx.focus("cat-card-movie-1", true));
            settle(&mut rt);
            rt.update(|_, tx| {
                tx.scroll_to_instant("cinema-catalog-Movies", 0.0, original[1] + 54.0);
            });
            settle(&mut rt);
            let scrolled = rt.presented(target).unwrap().0;
            assert!(scrolled[1] < exo_kit::TOP_BAR_H, "{w}: {scrolled:?}");
            let size = ((w * scale) as u32, (h * scale) as u32);
            if let Some((proof, dir)) = proofs.as_mut() {
                proof.save(&mut rt, size, &dir.join(format!("scroll-{w}.png")));
            }
            rt.key(KeyEvent {
                key: Key::Tab,
                mods: Mods {
                    shift: true,
                    ..Default::default()
                },
            });
            settle(&mut rt);
            let tile = rt.presented(target).unwrap().0;
            assert_eq!(rt.presented_focus_key(), Some(target));
            assert!(
                tile[1] >= exo_kit::TOP_BAR_ROOM_INSET - 1.0,
                "{w}: {tile:?}"
            );
            assert!(tile[1] + tile[3] <= h + 1.0, "{w}: {tile:?}");
            if let Some((proof, dir)) = proofs.as_mut() {
                proof.save(&mut rt, size, &dir.join(format!("refocus-{w}.png")));
            }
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
    fn episode_status_is_named_and_toggles_without_starting_playback() {
        let mut rt = measure(AppState::demo_fixture("detail"), (1920.0, 1080.0), 1.0);
        let previous_item = rt.state.player.item_id.clone();
        assert!(!rt.state.player.active);
        let key = "detail-ep-0-watched";
        rt.update(|_, tx| tx.focus(key, true));
        settle(&mut rt);
        for (watched, action) in [(true, "Mark unwatched"), (false, "Mark watched")] {
            let elements = rt.elements();
            let mark = elements
                .iter()
                .find(|e| e.key.as_deref() == Some(key))
                .unwrap();
            assert!(mark.focused);
            assert_eq!(mark.role, "checkbox");
            assert_eq!(mark.label.as_deref(), Some(action));
            assert_eq!(mark.help.as_deref(), Some(action));
            assert_eq!(
                rt.state.library.detail.as_ref().unwrap().videos[0]
                    .watched_at
                    .is_some(),
                watched
            );
            rt.key(KeyEvent {
                key: Key::Text(" ".into()),
                mods: Mods::default(),
            });
            settle(&mut rt);
            assert!(!rt.state.player.active);
            assert_eq!(rt.state.player.item_id, previous_item);
        }
        assert!(
            rt.state.library.detail.as_ref().unwrap().videos[0]
                .watched_at
                .is_some()
        );
    }

    #[test]
    fn the_episode_play_button_starts_playback_from_the_keyboard() {
        exo_kit::set_text_scale(1.0);
        let mut rt = measure(AppState::demo_fixture("detail"), (1920.0, 1080.0), 1.0);
        let button = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("detail-ep-0-play"))
            .expect("the episode play button");
        assert_eq!(button.role, "button");
        assert_eq!(button.label.as_deref(), Some("Play episode"));
        assert_eq!(button.help, button.label);
        let resume = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("detail-ep-2-play"))
            .unwrap();
        assert_eq!(resume.label.as_deref(), Some("Resume episode"));
        assert_eq!(resume.help, resume.label);
        assert!(button.focusable, "the play button can take focus");
        rt.update(|_, tx| tx.focus("detail-ep-0-play", true));
        settle(&mut rt);
        assert!(
            rt.elements()
                .into_iter()
                .any(|e| e.key.as_deref() == Some("detail-ep-0-play") && e.focused),
            "the play button takes focus"
        );
        rt.key(KeyEvent {
            key: Key::Text(" ".into()),
            mods: Mods::default(),
        });
        settle(&mut rt);
        assert_eq!(rt.state.player.item_id.as_deref(), Some("jf:ep-1-1"));
        assert_eq!(rt.state.player.show_id.as_deref(), Some("jf:show-1"));
        assert_eq!(
            rt.state.player.title,
            "Meridian Station · S1:E1 Signal Loss"
        );
    }

    #[test]
    fn top_bar_settings_invokes_the_sheet_without_a_lingering_hint() {
        use rune::rune_a11y::{Action, Role};

        let mut rt = measure(AppState::demo_fixture("home"), (1280.0, 720.0), 1.0);
        let tree = rt.accessibility_tree();
        let (_, button) = tree
            .nodes
            .iter()
            .find(|(_, n)| n.role() == Role::Button && n.label() == Some("Open settings"))
            .expect("Settings button");
        assert!(button.supports_action(Action::Click));
        assert!(button.toggled().is_none());
        assert!(button.is_expanded().is_none());
        assert!(rt.accessibility_action("nav-settings", Action::Click, None));
        rt.frame(2.0 / 60.0);
        rt.settle_all();
        assert!(rt.state.settings_open);
        let active = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("nav-settings") && !e.exiting)
            .expect("active Settings button");
        assert_eq!(active.label.as_deref(), Some("Open settings"));
        assert!(active.expanded.is_none());
        assert!(active.help.is_none());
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
            let sheet = rt.presented("cinema-settings").expect("settings sheet").0;
            assert!(
                sheet[0] >= 7.0 && sheet[0] + sheet[2] <= size.0 - 7.0,
                "settings sheet escapes the width at {size:?}: {sheet:?}"
            );
            assert!(
                sheet[1] >= SETTINGS_SHEET_TOP - 1.0 && sheet[1] + sheet[3] <= size.1 - 7.0,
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
    fn search_capsule_keeps_the_lens_and_adds_the_label_and_shortcut_as_space_allows() {
        exo_kit::set_text_scale(1.0);
        for zoom in [0.9, 1.0, 1.25, 1.5] {
            exo_kit::set_text_scale(zoom);
            for width in [880.0, 1040.0, 1060.0, 1280.0, 1920.0] {
                let size = (width, 720.0);
                let rt = measure(AppState::demo_fixture("home"), size, 1.0);
                let capsule = rt.presented("search-capsule").expect("search capsule").0;
                let icon = rt.presented("search-lens").expect("search icon").0;
                let name = rt.presented("search-name").expect("search name").0;
                let nav = rt.presented("nav-capsule").expect("navigation").0;
                assert!((icon[0] - capsule[0] - exo_kit::SPACE_12).abs() < 1.5);
                assert!((name[0] - icon[0] - icon[2] - exo_kit::SPACE_8).abs() < 1.5);
                assert!(capsule[0] + capsule[2] + exo_kit::SPACE_8 <= nav[0]);
                let shortcut = rt.presented("search-shortcut").map(|p| p.0);
                assert_eq!(shortcut.is_some(), width >= 1060.0);
                if let Some(keys) = shortcut {
                    assert!(name[0] + name[2] <= keys[0]);
                    assert!(
                        (capsule[0] + capsule[2] - keys[0] - keys[2] - exo_kit::SPACE_12).abs()
                            < 1.5
                    );
                }
            }
        }
        exo_kit::set_text_scale(1.0);
        let rt = measure(AppState::demo_fixture("home"), (640.0, 400.0), 1.0);
        let capsule = rt.presented("search-capsule").expect("search capsule").0;
        assert!(
            (capsule[2] - exo_kit::TOP_BAR_CAPSULE_H).abs() < 1.5,
            "narrow search capsule is {} wide, expected icon-only {}",
            capsule[2],
            exo_kit::TOP_BAR_CAPSULE_H
        );
        assert!(
            rt.elements().iter().all(|e| {
                !(e.text.as_deref() == Some("Search")
                    && e.rect[0] >= capsule[0]
                    && e.rect[0] < capsule[0] + capsule[2]
                    && e.rect[1] >= capsule[1]
                    && e.rect[1] < capsule[1] + capsule[3])
            }),
            "narrow capsule still shows the Search word: {capsule:?}"
        );
        let elements = rt.elements();
        let capsule_idx = elements
            .iter()
            .position(|e| e.key.as_deref() == Some("search-capsule"))
            .expect("search capsule element");
        let icon = elements
            .iter()
            .find(|e| {
                e.parent == Some(capsule_idx)
                    && (e.rect[2] - 16.0).abs() < 2.0
                    && (e.rect[3] - 16.0).abs() < 2.0
            })
            .expect("search icon element in the narrow capsule");
        let centre = icon.rect[0] + icon.rect[2] * 0.5;
        let capsule_centre = capsule[0] + capsule[2] * 0.5;
        assert!(
            (centre - capsule_centre).abs() < 1.5,
            "search icon at {:?} centred at {centre} in capsule {capsule:?}",
            icon.rect
        );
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

        let mut home_error = AppState::demo_fixture("home");
        home_error.library.catalogs.clear();
        home_error.library.watch = Default::default();
        home_error.library.error = Some("Host offline".into());
        let rt = measure(home_error, (1920.0, 1080.0), 1.0);
        assert!(rt.presented("home-empty-retry").is_some());

        let mut movie_error = AppState::demo_fixture("movies");
        movie_error.library.catalogs.clear();
        movie_error.library.error = Some("Host offline".into());
        let rt = measure(movie_error, (1920.0, 1080.0), 1.0);
        assert!(rt.presented("cat-retry-movie").is_some());

        let fill_of = |rt: &Runtime<AppState>, key: &str| {
            rt.elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("{key} is not on screen"))
                .fill
        };

        let mut genuine_empty = AppState::demo_fixture("home");
        genuine_empty.library.catalogs.clear();
        genuine_empty.library.watch = Default::default();
        let rt = measure(genuine_empty, (1920.0, 1080.0), 1.0);
        assert!(rt.presented("home-empty-movies").is_some());
        assert_eq!(
            fill_of(&rt, "home-empty-movies"),
            FG,
            "genuine-empty home's main recovery is the white primary"
        );
        assert_ne!(
            fill_of(&rt, "home-empty-shows"),
            FG,
            "Browse shows stays the quiet secondary"
        );

        let mut empty_movies = AppState::demo_fixture("movies");
        empty_movies.library.catalogs.clear();
        let rt = measure(empty_movies, (1920.0, 1080.0), 1.0);
        assert!(rt.presented("cat-back-home-movie").is_some());
        assert_eq!(
            fill_of(&rt, "cat-back-home-movie"),
            FG,
            "empty-library catalogue's Go home is the white primary"
        );
    }

    #[test]
    fn loading_skeletons_sit_where_the_loaded_layout_will() {
        let rect = |rt: &Runtime<AppState>, key: &str| {
            rt.presented(key)
                .unwrap_or_else(|| panic!("{key} is not on screen"))
                .0
        };
        let assert_same_place = |a: [f32; 4], b: [f32; 4], what: &str| {
            for i in 0..4 {
                assert!(
                    (a[i] - b[i]).abs() <= 1.0,
                    "{what} moved when loading finished: skeleton {a:?} loaded {b:?}"
                );
            }
        };

        for size in [(1920.0, 1080.0), (1280.0, 720.0)] {
            let mut loaded = AppState::demo_fixture("home");
            loaded.library.watch = Default::default();
            loaded.library.loading = false;
            loaded.library.error = None;
            let loaded_rt = measure(loaded, size, 1.0);

            let mut loading = AppState::demo_fixture("home");
            loading.library.catalogs.clear();
            loading.library.watch = Default::default();
            loading.library.loading = true;
            let skeleton_rt = measure(loading, size, 1.0);

            assert_same_place(
                rect(&skeleton_rt, "home-skeleton-hero"),
                rect(&loaded_rt, "home-hero"),
                "hero",
            );
            assert_same_place(
                rect(&skeleton_rt, "skeleton-shelf-0-head"),
                rect(&loaded_rt, "shelf-latest/movies-head"),
                "first shelf head",
            );
            assert_same_place(
                rect(&skeleton_rt, "skeleton-0-0"),
                rect(&loaded_rt, "shelf-latest/movies-0"),
                "first shelf tile",
            );
            assert_same_place(
                rect(&skeleton_rt, "skeleton-0-0-cover"),
                rect(&loaded_rt, "shelf-latest/movies-0-cover"),
                "first shelf cover",
            );
            assert_same_place(
                rect(&skeleton_rt, "skeleton-1-0-cover"),
                rect(&loaded_rt, "shelf-latest/shows-0-cover"),
                "second shelf cover",
            );

            let mut loaded_movies = AppState::demo_fixture("movies");
            loaded_movies.library.loading = false;
            loaded_movies.library.error = None;
            if let Some(cards) = loaded_movies.library.catalogs.get_mut("library/movies") {
                for card in cards.iter_mut() {
                    card.genres.clear();
                }
            }
            let loaded_rt = measure(loaded_movies, size, 1.0);

            let mut loading_movies = AppState::demo_fixture("movies");
            loading_movies.library.catalogs.clear();
            loading_movies.library.loading = true;
            let skeleton_rt = measure(loading_movies, size, 1.0);

            assert_same_place(
                rect(&skeleton_rt, "cat-skeleton-0"),
                rect(&loaded_rt, "cat-card-movie-0"),
                "first catalogue tile",
            );
            assert_same_place(
                rect(&skeleton_rt, "cat-skeleton-0-cover"),
                rect(&loaded_rt, "cat-card-movie-0-cover"),
                "first catalogue cover",
            );
            assert_same_place(
                rect(&skeleton_rt, "cat-skeleton-1-cover"),
                rect(&loaded_rt, "cat-card-movie-1-cover"),
                "second catalogue cover",
            );
        }
    }

    #[test]
    #[ignore = "writes the Cinema proof shots to EXO_PROOF_DIR"]
    fn render_every_size() {
        let dir = out_dir("exo-proofs-cinema");
        #[cfg(windows)]
        crate::crash_note::arm(&dir);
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
                #[cfg(windows)]
                crate::crash_note::drawing(&dir, &format!("{screen} {label}"));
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
        #[cfg(windows)]
        crate::crash_note::drawing(&dir, "every size done");
    }
}
