use crate::image_cache::ArtRoom;
use crate::settings_state::{search_settings, ui as settings_ui};
use crate::shell::{
    check_for_updates, effective_search_state, open_detail, resolve_art, search_changed,
    trigger_search,
};
use crate::state::{AppState, Route, SettingsTab};
use cinema_rpc::CatalogCard;
use exo_kit::{
    BAR_FOCUS_RING_OFFSET, ExoScrollBar, FG, IconBtn, MOTION_FAST, PALETTE_TOP_GAP, RADIUS_PILL,
    SPACE_8, SPACE_12, TOP_BAR_H, apply_sheet_motion, bad, fg_secondary, fg_tertiary,
    focus_rings_at, glass_host_transition, icon_clock, icon_close, icon_film, icon_home, icon_info,
    icon_play, icon_refresh, icon_server, icon_sliders, icon_tv, icon_user, palette_cover,
    palette_row_with_action, palette_section_label, palette_tile, scrim_fill, type_detail,
    type_palette_query,
};
use rune::{
    Color, Cx, El, Key, KeyEvent, MotionIntent, ScrollFade, ScrollSpec, Tx, col, edit_access, el,
    text, text_input,
};
use std::rc::Rc;

type Glyph = fn(f32, Color) -> El;

const ROOMS: [(&str, Route, Glyph, &str); 4] = [
    (
        "Home",
        Route::Home,
        icon_home,
        "start page continue watching",
    ),
    ("Movies", Route::Movies, icon_film, "films library"),
    ("Shows", Route::Shows, icon_tv, "series episodes library"),
    (
        "Watch",
        Route::Watch,
        icon_clock,
        "watch later watchlist history",
    ),
];

const SETTINGS_PAGES: [(&str, SettingsTab, Glyph, &str); 4] = [
    (
        "General",
        SettingsTab::General,
        icon_sliders,
        "reduce motion version artwork cache storage",
    ),
    (
        "Playback",
        SettingsTab::Playback,
        icon_play,
        "decoder hdr rtx upscaling anime smooth motion volume muted autoplay",
    ),
    (
        "Server",
        SettingsTab::Server,
        icon_server,
        "jellyfin sign in account connection",
    ),
    (
        "About",
        SettingsTab::About,
        icon_info,
        "version updates privacy crash logs licenses help",
    ),
];

#[derive(Clone)]
enum Act {
    Go(Route),
    Settings(SettingsTab),
    Setting(SettingsTab, String),
    CheckUpdates,
    SignIn,
    Title(String),
}

struct Row {
    key: String,
    group: &'static str,
    label: String,
    detail: Option<String>,
    glyph: fn(f32, Color) -> El,
    poster: Option<String>,
    act: Act,
}

fn matches_query(query: &str, words: &[&str]) -> bool {
    let query = query.trim();
    if query.is_empty() {
        return true;
    }
    if query.chars().nth(1).is_none() {
        return false;
    }
    query
        .split_whitespace()
        .all(|part| words.iter().any(|word| starts_a_word(word, part)))
}

fn starts_a_word(words: &str, part: &str) -> bool {
    words.split(|c: char| !c.is_alphanumeric()).any(|word| {
        if word.is_ascii() && part.is_ascii() {
            word.get(..part.len())
                .is_some_and(|w| w.eq_ignore_ascii_case(part))
        } else {
            word.to_lowercase().starts_with(&part.to_lowercase())
        }
    })
}

fn settings_tab_glyph(tab: SettingsTab) -> Glyph {
    match tab {
        SettingsTab::General => icon_sliders,
        SettingsTab::Playback => icon_play,
        SettingsTab::Server => icon_server,
        SettingsTab::About => icon_info,
    }
}

fn rows(state: &AppState, cards: &[CatalogCard]) -> Vec<Row> {
    let query = state.search.query.text.trim().to_ascii_lowercase();
    let mut rows: Vec<Row> = Vec::new();
    if !query.is_empty() {
        for card in cards.iter().take(8) {
            rows.push(Row {
                key: format!("pal-title-{}", card.id),
                group: "Titles",
                label: card.name.clone(),
                detail: crate::shared_shelf::card_meta(card),
                glyph: if card.kind == "series" {
                    icon_tv
                } else {
                    icon_film
                },
                poster: card.poster.clone(),
                act: Act::Title(card.id.clone()),
            });
        }
    }
    for (label, route, glyph, words) in ROOMS {
        if matches_query(&query, &[label, words]) {
            rows.push(Row {
                key: format!("pal-room-{}", route_key(&route)),
                group: "Go to",
                label: label.to_string(),
                detail: None,
                glyph,
                poster: None,
                act: Act::Go(route),
            });
        }
    }
    for (label, tab, glyph, words) in SETTINGS_PAGES {
        if matches_query(&query, &[label, "settings", words]) {
            rows.push(Row {
                key: format!("pal-settings-{}", label.to_ascii_lowercase()),
                group: "Settings",
                label: label.to_string(),
                detail: None,
                glyph,
                poster: None,
                act: Act::Settings(tab),
            });
        }
    }
    if query.chars().count() >= 2 {
        for entry in search_settings(&query).into_iter().take(5) {
            rows.push(Row {
                key: format!("pal-setting-{}", entry.row),
                group: "Settings",
                label: entry.label.to_string(),
                detail: Some(entry.page_label().to_string()),
                glyph: settings_tab_glyph(entry.tab),
                poster: None,
                act: Act::Setting(entry.tab, entry.reveal_key()),
            });
        }
    }
    if matches_query(&query, &["check for updates version software"]) {
        rows.push(Row {
            key: "pal-check-updates".into(),
            group: "Actions",
            label: "Check for updates".into(),
            detail: None,
            glyph: icon_refresh,
            poster: None,
            act: Act::CheckUpdates,
        });
    }
    if matches_query(&query, &["sign in switch server account jellyfin"]) {
        rows.push(Row {
            key: "pal-signin".into(),
            group: "Actions",
            label: "Sign in to another server".into(),
            detail: None,
            glyph: icon_user,
            poster: None,
            act: Act::SignIn,
        });
    }
    rows
}

fn route_key(route: &Route) -> &'static str {
    match route {
        Route::Movies => "movies",
        Route::Shows => "shows",
        Route::Watch => "watch",
        _ => "home",
    }
}

fn search_status_el(searching: bool, error: Option<String>, has_titles: bool) -> Option<El> {
    if searching {
        Some(
            text("Searching…")
                .font(type_detail())
                .color(fg_secondary())
                .key("palette-searching"),
        )
    } else if !has_titles {
        error.filter(|e| !e.is_empty()).map(|e| {
            text(e)
                .font(type_detail())
                .color(bad())
                .w_full()
                .wrap()
                .key("palette-search-error")
        })
    } else {
        None
    }
}

fn focused_palette_index(keys: &[String], focused: Option<&str>) -> Option<usize> {
    let key = focused?;
    keys.iter().position(|k| k == key)
}

fn handle_palette_key(
    s: &mut AppState,
    ev: &KeyEvent,
    tx: &mut Tx,
    acts: &[Act],
    keys: &[String],
) -> bool {
    match ev.key {
        Key::Escape => {
            s.search.open = false;
            true
        }
        Key::Down => {
            if !keys.is_empty() {
                let row_focused = focused_palette_index(keys, tx.focused());
                let cur =
                    row_focused.unwrap_or_else(|| s.search.selected_index.min(keys.len() - 1));
                s.search.selected_index = (cur + 1) % keys.len();
                let key = keys[s.search.selected_index].clone();
                tx.scroll_into_view(key.clone());
                if row_focused.is_some() {
                    tx.focus(key, true);
                }
            }
            true
        }
        Key::Up => {
            if !keys.is_empty() {
                let row_focused = focused_palette_index(keys, tx.focused());
                let cur =
                    row_focused.unwrap_or_else(|| s.search.selected_index.min(keys.len() - 1));
                s.search.selected_index = (cur + keys.len() - 1) % keys.len();
                let key = keys[s.search.selected_index].clone();
                tx.scroll_into_view(key.clone());
                if row_focused.is_some() {
                    tx.focus(key, true);
                }
            }
            true
        }
        Key::Enter => {
            let idx = focused_palette_index(keys, tx.focused()).unwrap_or_else(|| {
                if acts.is_empty() {
                    0
                } else {
                    s.search.selected_index.min(acts.len() - 1)
                }
            });
            if let Some(act) = acts.get(idx) {
                s.search.selected_index = idx;
                let act = act.clone();
                run_action(s, act);
            }
            true
        }
        Key::Text(ref t)
            if t == " "
                && !ev.mods.ctrl
                && !ev.mods.cmd
                && !ev.mods.alt
                && tx.focused() != Some("palette-input") =>
        {
            match focused_palette_index(keys, tx.focused())
                .and_then(|idx| acts.get(idx).map(|act| (idx, act.clone())))
            {
                Some((idx, act)) => {
                    s.search.selected_index = idx;
                    run_action(s, act);
                    true
                }
                None => false,
            }
        }
        Key::Text(_) | Key::Backspace | Key::Delete
            if !ev.mods.ctrl
                && !ev.mods.cmd
                && !ev.mods.alt
                && tx.focused() != Some("palette-input") =>
        {
            let before = s.search.query.text.clone();
            let _ = s.search.query.key(ev, None);
            if s.search.query.text != before {
                search_changed(s);
            }
            tx.focus("palette-input", false);
            true
        }
        _ => false,
    }
}

pub fn view(state: &AppState, cx: &mut Cx<AppState>) -> El {
    let scale = cx.env().scale;
    let (cards, searching, error) = effective_search_state(state);
    let rows = rows(state, if searching { &[] } else { &cards });
    let selected = if rows.is_empty() {
        0
    } else {
        state.search.selected_index.min(rows.len() - 1)
    };
    let acts: Rc<[Act]> = rows.iter().map(|r| r.act.clone()).collect();
    let keys: Rc<[String]> = rows.iter().map(|r| r.key.clone()).collect();
    let input_acts = Rc::clone(&acts);
    let input_keys = Rc::clone(&keys);

    let input = text_input(&state.search.query, type_palette_query())
        .key("palette-input")
        .label("Search")
        .grow(1.0)
        .min_w(0.0)
        .single_line()
        .color(FG)
        .placeholder("Search rooms, settings and titles", fg_tertiary())
        .on_edit(edit_access(|s: &mut AppState| &mut s.search.query))
        .on_input_change(|s: &mut AppState, _| search_changed(s))
        .on_input_key(move |s: &mut AppState, ev, tx| {
            handle_palette_key(s, ev, tx, &input_acts, &input_keys)
        });

    let clear = (!state.search.query.text.is_empty()).then(|| {
        IconBtn::plain(
            "palette-input-clear",
            "Clear search",
            icon_close(16.0, fg_secondary()),
        )
        .compact()
        .on_press_tx(|s: &mut AppState, tx| {
            trigger_search(s, String::new());
            tx.focus("palette-input", false);
        })
    });
    let query_row = exo_kit::palette_query::<AppState>("palette-input", input, clear);
    let (sheet_w, sheet_h) = exo_kit::palette_sheet_size(state.window_width, state.window_height);
    let room = exo_kit::palette_list_room(sheet_h);
    let has_titles = rows.iter().any(|r| r.group == "Titles");

    let body = if rows.is_empty() {
        el().key("command-palette-empty")
            .w_full()
            .h(72.0_f32.min(room))
            .center()
            .child(
                search_status_el(searching, error, false).unwrap_or_else(|| {
                    text("No matches. Try another search.")
                        .font(type_detail())
                        .color(fg_secondary())
                }),
            )
    } else {
        let mut list: Vec<El> = Vec::new();
        let mut last_group: Option<&'static str> = None;
        for (index, row_def) in rows.iter().enumerate() {
            if last_group != Some(row_def.group) {
                list.push(
                    palette_section_label(row_def.group)
                        .key(format!("pal-group-{}", row_def.group)),
                );
                last_group = Some(row_def.group);
            }
            list.push(result_row(state, row_def, index, index == selected, scale));
        }

        let mut column = col().w_full().px(SPACE_8);
        let room = if let Some(status) = search_status_el(searching, error, has_titles) {
            column = column.child(el().w_full().px(SPACE_12).py(6.0).child(status));
            room
        } else {
            exo_kit::palette_results_height(room, rows.iter().map(|r| r.group))
        };
        column = column.children(list);

        col()
            .key("command-palette-list")
            .role("listbox")
            .label("Search results")
            .focus_group()
            .on_key(move |s: &mut AppState, ev, tx| handle_palette_key(s, ev, tx, &acts, &keys))
            .w_full()
            .max_h(room)
            .min_h(0.0)
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .scroll_fade(ScrollFade::strength(8.0).with_end(ScrollFade::strength(10.0)))
            .child(column)
            .exo_scroll_bar()
    };

    let card = apply_sheet_motion(
        exo_kit::palette_sheet_with_hint("command-palette", sheet_w, query_row, body, None)
            .max_h(sheet_h)
            .label("Search")
            .continuous_corners()
            .focus_return("search-capsule")
            .modal_tx(true, |s: &mut AppState, _| {
                s.search.open = false;
            })
            .modal_live(["top-bar"])
            .modal_scrim(scrim_fill()),
    );

    col()
        .key("palette-host")
        .pin(Some(0.0), Some(TOP_BAR_H), Some(0.0), Some(0.0))
        .pt(PALETTE_TOP_GAP)
        .items_center()
        .transition(glass_host_transition())
        .motion_intent(MotionIntent::CUT)
        .child(card)
}

fn result_row(state: &AppState, row_def: &Row, index: usize, selected: bool, scale: f32) -> El {
    let leading = match row_def.poster {
        Some(ref poster) => match art_thumb(state, poster, scale) {
            Some(art) => art,
            None => icon_tile(row_def.glyph),
        },
        None => icon_tile(row_def.glyph),
    };
    let act = row_def.act.clone();
    let label = match row_def.detail {
        Some(ref detail) if !detail.is_empty() => format!("{}, {}", row_def.label, detail),
        _ => row_def.label.clone(),
    };
    let verb = match act {
        Act::Go(_) | Act::Settings(_) | Act::Setting(_, _) | Act::Title(_) => Some("Open"),
        Act::CheckUpdates | Act::SignIn => None,
    };
    let row = palette_row_with_action(
        row_def.key.clone(),
        leading,
        row_def.label.clone(),
        row_def.detail.clone(),
        verb,
        selected,
    )
    .label(label)
    .focus_selected(selected)
    .focusable(true)
    .press_on_down()
    .motion(MOTION_FAST)
    .on_hover_change(move |s: &mut AppState, hovering, _| {
        if hovering {
            s.search.selected_index = index;
        }
    })
    .on_press(move |s: &mut AppState| {
        s.search.selected_index = index;
        run_action(s, act.clone());
    });
    focus_rings_at(row, RADIUS_PILL, BAR_FOCUS_RING_OFFSET)
}

fn icon_tile(glyph: fn(f32, Color) -> El) -> El {
    palette_tile(glyph(20.0, FG))
}

fn art_thumb(state: &AppState, poster: &str, scale: f32) -> Option<El> {
    let image = resolve_art(state, Some(poster), ArtRoom::Browse, 96.0, scale)?;
    Some(palette_cover(image.pixels()))
}

fn run_action(state: &mut AppState, act: Act) {
    state.search.open = false;
    match act {
        Act::Go(route) => state.navigate(route),
        Act::Settings(tab) => state.open_settings(tab),
        Act::Setting(tab, reveal_key) => {
            state.open_settings(tab);
            settings_ui(|u| u.reveal = Some(reveal_key));
        }
        Act::CheckUpdates => check_for_updates(state),
        Act::SignIn => state.navigate(Route::SignIn),
        Act::Title(id) => open_detail(state, id, None),
    }
}

#[cfg(test)]
mod tests {
    use crate::shell;
    use crate::state::{AppState, Route};
    use rune::{Env, Key, KeyEvent, Mods, Runtime};

    fn settled(state: AppState) -> Runtime<AppState> {
        let mut rt = Runtime::new(state, shell::view, (1280.0, 800.0), Env::new(true, 1.0));
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(1.0 / 60.0);
        rt
    }

    #[test]
    fn palette_native_input_edits_in_place_and_pastes_over_a_selection() {
        let mut rt = settled(AppState::demo_fixture("search"));
        rt.update(|_, tx| tx.focus("palette-input", false));
        rt.frame(0.02);
        rt.key(KeyEvent {
            key: Key::Home,
            mods: Mods::default(),
        });
        rt.key(KeyEvent {
            key: Key::Text("A ".into()),
            mods: Mods::default(),
        });
        rt.frame(0.02);
        assert_eq!(rt.state.search.query.text, "A Solaris");
        assert!(rt.state.search.searching);
        assert!(rt.state.search.results.is_empty());
        let generation = rt.state.search.query_generation;
        rt.key(KeyEvent {
            key: Key::Command('a'),
            mods: Mods {
                ctrl: true,
                ..Mods::default()
            },
        });
        rt.paste("Café".to_string());
        rt.frame(0.02);
        assert_eq!(rt.state.search.query.text, "Café");
        assert!(rt.state.search.query_generation > generation);
        rt.click("palette-input-clear");
        rt.frame(0.02);
        assert!(rt.state.search.query.text.is_empty());
        assert!(!rt.state.search.searching);
        assert_eq!(rt.state.search.search_due_at, 0.0);
        assert!(
            rt.elements()
                .iter()
                .any(|e| e.focused && e.key.as_deref() == Some("palette-input"))
        );
    }

    #[test]
    fn palette_fits_the_viewport_with_and_without_artwork() {
        use exo_kit::proof::{Proof, settle};
        let mut proof = std::env::var_os("EXO_PROOF_DIR")
            .map(|_| (Proof::new(), exo_kit::proof::out_dir("palette")));
        for (w, h) in [(640, 400), (960, 720), (1280, 800), (1920, 1080)] {
            for fixture in ["search", "home"] {
                let mut s = AppState::demo_fixture(fixture);
                s.search.open = true;
                let mut rt = Proof::runtime(s, shell::view, (w as f32, h as f32), 1.0);
                settle(&mut rt);
                let [x, y, width, height] = rt.presented("command-palette").unwrap().0;
                assert!(x >= 0.0 && x + width <= w as f32 + 0.5);
                assert!(
                    y >= exo_kit::TOP_BAR_H && y + height <= h as f32 - 15.5,
                    "{w}x{h} {y} {height}"
                );
                let [_, fy, _, fh] = rt.presented("palette-foot").unwrap().0;
                assert!(fy + fh <= y + height + 0.5);
                if let Some((p, dir)) = proof.as_mut() {
                    p.save(&mut rt, (w, h), &dir.join(format!("{fixture}-{w}x{h}.png")));
                }
            }
        }
    }

    #[test]
    fn palette_lists_rooms_settings_and_actions() {
        let mut state = AppState::demo_fixture("home");
        state.search.open = true;
        let rt = settled(state);
        for key in [
            "pal-room-home",
            "pal-room-movies",
            "pal-room-shows",
            "pal-room-watch",
            "pal-settings-general",
            "pal-settings-about",
            "pal-check-updates",
            "pal-signin",
        ] {
            assert!(rt.presented(key).is_some(), "missing {key}");
        }
    }

    #[test]
    fn palette_queries_need_two_letters_and_start_a_word() {
        assert!(super::matches_query("", &["About"]));
        assert!(super::matches_query("  ", &["About"]));
        assert!(!super::matches_query("b", &["About"]));
        assert!(!super::matches_query("bt", &["About"]));
        assert!(!super::matches_query("bour", &["About"]));
        assert!(!super::matches_query("out", &["version updates"]));
        assert!(super::matches_query("ab pri", &["About and privacy"]));
        assert!(super::matches_query("pri ab", &["About and privacy"]));
        assert!(super::matches_query(
            "SETTINGS GEN",
            &["General", "settings", "theme motion"]
        ));
        assert!(!super::matches_query("gen zzz", &["General", "settings"]));
    }

    #[test]
    fn palette_room_settings_and_action_queries_match_in_any_order() {
        let keys_for = |query: &str| {
            let mut state = AppState::demo_fixture("home");
            state.search.query = rune::TextEdit::new(query);
            super::rows(&state, &[])
                .into_iter()
                .map(|r| r.key)
                .collect::<Vec<_>>()
        };
        assert!(
            keys_for("settings general")
                .iter()
                .any(|k| k == "pal-settings-general")
        );
        assert!(
            keys_for("updates check")
                .iter()
                .any(|k| k == "pal-check-updates")
        );
        assert!(keys_for("server sign").iter().any(|k| k == "pal-signin"));
        let one_letter = keys_for("b");
        assert!(one_letter.iter().all(|k| !k.starts_with("pal-room-")
            && !k.starts_with("pal-settings-")
            && k != "pal-check-updates"
            && k != "pal-signin"));
    }

    #[test]
    fn palette_keyboard_navigation_and_enter_opens_detail() {
        let mut rt = settled(AppState::demo_fixture("search"));

        let (x, y) = rt.find("palette-input").expect("palette input");
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(2.0 / 60.0);

        rt.key(KeyEvent {
            key: Key::Down,
            mods: Mods::default(),
        });
        rt.frame(3.0 / 60.0);
        assert_eq!(rt.state.search.selected_index, 1);

        rt.key(KeyEvent {
            key: Key::Enter,
            mods: Mods::default(),
        });
        rt.frame(4.0 / 60.0);
        assert!(!rt.state.search.open);
        assert_eq!(rt.state.route, Route::Detail("jf:movie-2".into()));
    }

    #[test]
    fn palette_shows_searching_instead_of_stale_titles() {
        let mut state = AppState::demo_fixture("search");
        state.search.searching = true;
        let rt = settled(state);
        assert!(rt.presented("palette-searching").is_some());
        assert!(rt.presented("pal-title-jf:movie-1").is_none());
    }

    #[test]
    fn palette_shows_search_error_instead_of_no_matches() {
        let mut state = AppState::demo_fixture("search");
        state.search.results = Default::default();
        state.search.error = Some("Search unavailable: host unreachable".into());
        let rt = settled(state);
        assert!(rt.presented("palette-search-error").is_some());
        assert!(rt.presented("pal-title-jf:movie-1").is_none());
    }

    #[test]
    fn palette_enter_on_a_room_goes_there() {
        let mut state = AppState::demo_fixture("home");
        state.search.open = true;
        let mut rt = settled(state);
        let (x, y) = rt.find("pal-room-watch").expect("watch command");
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(2.0 / 60.0);
        assert!(!rt.state.search.open);
        assert_eq!(rt.state.route, Route::Watch);
    }

    #[test]
    fn palette_titles_are_rows_with_title_and_detail_labels() {
        let rt = settled(AppState::demo_fixture("search"));
        let head = rt.presented("pal-group-Titles").expect("Titles head").0;
        let first = rt
            .presented("pal-title-jf:movie-1")
            .expect("first result")
            .0;
        assert!(
            (first[0] - head[0]).abs() <= 1.0,
            "results and section headings share the same inset"
        );
        let tree = rt.accessibility_tree();
        assert!(
            tree.nodes
                .iter()
                .any(|(_, n)| n.label().is_some_and(|l| l.contains("Solaris Drift, 2025"))),
            "title rows must label the title and its detail together"
        );
    }

    #[test]
    fn palette_hover_selects_the_row_enter_opens() {
        let mut rt = settled(AppState::demo_fixture("search"));
        let (x, y) = rt.find("palette-input").expect("palette input");
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(2.0 / 60.0);

        let (x, y) = rt.find("pal-title-jf:movie-3").expect("third title row");
        rt.pointer_move(x, y);
        rt.frame(3.0 / 60.0);
        assert_eq!(rt.state.search.selected_index, 2);

        rt.key(KeyEvent {
            key: Key::Enter,
            mods: Mods::default(),
        });
        rt.frame(4.0 / 60.0);
        assert!(!rt.state.search.open);
        assert_eq!(rt.state.route, Route::Detail("jf:movie-3".into()));
    }

    #[test]
    fn palette_arrows_follow_the_focused_row_and_typing_returns_to_the_input() {
        let mut rt = settled(AppState::demo_fixture("search"));
        rt.update(|_, tx| tx.focus("pal-title-jf:movie-2", true));
        rt.settle_all();
        rt.frame(2.0 / 60.0);

        rt.key(KeyEvent {
            key: Key::Down,
            mods: Mods::default(),
        });
        rt.settle_all();
        rt.frame(3.0 / 60.0);
        assert_eq!(rt.state.search.selected_index, 2);
        assert!(
            rt.elements()
                .iter()
                .any(|e| e.key.as_deref() == Some("pal-title-jf:movie-3") && e.focused),
            "Down must move focus to the next row"
        );

        rt.key(KeyEvent {
            key: Key::Text("x".into()),
            mods: Mods::default(),
        });
        rt.settle_all();
        rt.frame(4.0 / 60.0);
        assert_eq!(rt.state.search.query.text, "Solarisx");
        assert_eq!(rt.state.search.selected_index, 0);
        assert!(
            rt.elements()
                .iter()
                .any(|e| e.key.as_deref() == Some("palette-input") && e.focused),
            "typing with a row focused must return focus to the input"
        );
    }

    #[test]
    fn palette_enter_prefers_the_focused_row_over_the_selection() {
        let mut rt = settled(AppState::demo_fixture("search"));
        rt.update(|_, tx| tx.focus("pal-title-jf:movie-2", true));
        rt.settle_all();
        rt.frame(2.0 / 60.0);
        assert_eq!(rt.state.search.selected_index, 0);

        rt.key(KeyEvent {
            key: Key::Enter,
            mods: Mods::default(),
        });
        rt.frame(3.0 / 60.0);
        assert!(!rt.state.search.open);
        assert_eq!(rt.state.route, Route::Detail("jf:movie-2".into()));
    }

    #[test]
    fn palette_backspace_with_a_row_focused_edits_the_query_and_refocuses_the_input() {
        let mut rt = settled(AppState::demo_fixture("search"));
        rt.update(|_, tx| tx.focus("pal-title-jf:movie-2", true));
        rt.settle_all();
        rt.frame(2.0 / 60.0);

        rt.key(KeyEvent {
            key: Key::Backspace,
            mods: Mods::default(),
        });
        rt.settle_all();
        rt.frame(3.0 / 60.0);
        assert_eq!(rt.state.search.query.text, "Solari");
        assert!(
            rt.elements()
                .iter()
                .any(|e| e.key.as_deref() == Some("palette-input") && e.focused),
            "Backspace with a row focused must return focus to the input"
        );
    }
}
