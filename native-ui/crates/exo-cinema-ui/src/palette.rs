use crate::image_cache::ArtRoom;
use crate::shell::{
    all_known_cards, apply_string_edit_key, apply_string_paste, check_for_updates,
    clear_text_edit_slot, effective_search_state, open_detail, resolve_art, synced_text_edit,
    trigger_search,
};
use crate::state::{AppState, Route, SettingsTab};
use cinema_rpc::CatalogCard;
use exo_kit::{
    ExoScrollBar, FG, IconBtn, MENU_PAD, MOTION_IN, MOTION_OUT, PALETTE_MAX_H, PALETTE_QUERY_H,
    PALETTE_TOP_GAP, PALETTE_W, TOP_BAR_H, fg_secondary, fg_tertiary, icon_clock, icon_close,
    icon_film, icon_home, icon_info, icon_play, icon_refresh, icon_search, icon_server,
    icon_sliders, icon_tv, icon_user, menu_hint, menu_section_label, palette_art, palette_row,
    palette_sheet, palette_tile, scale_enter, scaled, scrim_fill, type_body, type_detail,
};
use rune::{
    Color, Cursor, Cx, El, Key, ScrollFade, ScrollSpec, SpringPair, TextStyle, Transition, Vec2,
    col, el, row, text,
};

const PALETTE_SLOT: &str = "palette-query";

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
        "theme motion",
    ),
    (
        "Playback",
        SettingsTab::Playback,
        icon_play,
        "quality audio subtitles",
    ),
    (
        "Server",
        SettingsTab::Server,
        icon_server,
        "jellyfin sign in account",
    ),
    (
        "About",
        SettingsTab::About,
        icon_info,
        "version updates notices",
    ),
];

#[derive(Clone)]
enum Act {
    Go(Route),
    Settings(SettingsTab),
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

fn matches(query: &str, words: &str) -> bool {
    query.is_empty() || words.to_ascii_lowercase().contains(query)
}

fn rows(state: &AppState) -> Vec<Row> {
    let query = state.search.query.trim().to_ascii_lowercase();
    let mut rows: Vec<Row> = Vec::new();
    for (label, route, glyph, words) in ROOMS {
        if matches(&query, &format!("{label} {words} to")) {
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
        if matches(&query, &format!("{label} settings {words}")) {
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
    if matches(&query, "check for updates version software") {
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
    if matches(&query, "sign in switch server account jellyfin") {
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
    if !query.is_empty() {
        let (results, _searching, _error) = effective_search_state(state);
        let cards: Vec<_> = if results.is_empty() {
            all_known_cards(state)
                .into_iter()
                .filter(|c| c.name.to_ascii_lowercase().contains(&query))
                .collect()
        } else {
            results.iter().cloned().collect()
        };
        for card in cards.into_iter().take(8) {
            rows.push(Row {
                key: format!("pal-title-{}", card.id),
                group: "Titles",
                label: card.name.clone(),
                detail: card.year.clone().filter(|y| !y.is_empty()),
                glyph: icon_film,
                poster: card.poster.clone(),
                act: Act::Title(card.id.clone()),
            });
        }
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

pub fn view(state: &AppState, cx: &mut Cx<AppState>) -> El {
    let scale = cx.env().scale;
    let rows = rows(state);
    let selected = if rows.is_empty() {
        0
    } else {
        state.search.selected_index.min(rows.len() - 1)
    };
    let count = rows.len();
    let acts: Vec<Act> = rows.iter().map(|r| r.act.clone()).collect();

    let _ = synced_text_edit(PALETTE_SLOT, &state.search.query, false);
    let shown = if state.search.query.is_empty() {
        "Search rooms, settings and titles".to_string()
    } else {
        state.search.query.clone()
    };
    let ink = if state.search.query.is_empty() {
        fg_tertiary()
    } else {
        FG
    };
    let nav_count = count;
    let input = row()
        .key("palette-input")
        .role("textbox")
        .label("Search")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .center_y()
        .hit()
        .focusable(true)
        .cursor(Cursor::Text)
        .on_key(move |s: &mut AppState, ev, _| match ev.key {
            Key::Escape => {
                s.search.open = false;
                true
            }
            Key::Down => {
                if nav_count > 0 {
                    s.search.selected_index = (s.search.selected_index + 1) % nav_count;
                }
                true
            }
            Key::Up => {
                if nav_count > 0 {
                    s.search.selected_index = if s.search.selected_index == 0 {
                        nav_count - 1
                    } else {
                        s.search.selected_index - 1
                    };
                }
                true
            }
            Key::Enter => {
                if let Some(act) =
                    acts.get(s.search.selected_index.min(nav_count.saturating_sub(1)))
                {
                    run_action(s, act.clone());
                }
                true
            }
            _ => {
                let prev = s.search.query.clone();
                let handled = apply_string_edit_key(PALETTE_SLOT, &mut s.search.query, ev, false);
                if s.search.query != prev {
                    s.search.selected_index = 0;
                    let next = s.search.query.clone();
                    trigger_search(s, next);
                }
                handled
            }
        })
        .on_paste(|s: &mut AppState, pasted, _| {
            let prev = s.search.query.clone();
            if apply_string_paste(PALETTE_SLOT, &mut s.search.query, pasted, false)
                && s.search.query != prev
            {
                s.search.selected_index = 0;
                let next = s.search.query.clone();
                trigger_search(s, next);
            }
        })
        .child(
            text(shown)
                .font(TextStyle {
                    weight: 500.0,
                    ..type_body()
                })
                .color(ink)
                .w_full()
                .truncate(),
        );

    let clear = (!state.search.query.is_empty()).then(|| {
        IconBtn::plain(
            "palette-input-clear",
            "Clear search",
            icon_close(16.0, fg_secondary()),
        )
        .compact()
        .on_press(|s: &mut AppState| {
            clear_text_edit_slot(PALETTE_SLOT);
            s.search.selected_index = 0;
            trigger_search(s, String::new());
        })
    });
    let query_row = row()
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .gap(12.0)
        .center_y()
        .cursor(Cursor::Text)
        .child(icon_search(20.0, fg_secondary()))
        .child(input)
        .children(clear.or_else(|| Some(menu_hint("Ctrl K").key("palette-shortcut"))));

    let (sheet_w, sheet_h) = search_sheet_size(state.window_width, state.window_height);
    let title_rows: Vec<(usize, &Row)> = rows
        .iter()
        .enumerate()
        .filter(|(_, r)| r.group == "Titles")
        .collect();

    let body = if rows.is_empty() {
        el().key("command-palette-empty")
            .w_full()
            .h(72.0)
            .center()
            .child(
                text("No matches. Try another search.")
                    .font(type_detail())
                    .color(fg_secondary()),
            )
    } else {
        let mut list: Vec<El> = Vec::new();
        let mut last_group: Option<&'static str> = None;
        for (index, row_def) in rows.iter().enumerate() {
            if row_def.group == "Titles" {
                continue;
            }
            if last_group != Some(row_def.group) {
                list.push(
                    menu_section_label(row_def.group).key(format!("pal-group-{}", row_def.group)),
                );
                last_group = Some(row_def.group);
            }
            let leading = match row_def.poster {
                Some(ref poster) => match art_thumb(state, poster, scale) {
                    Some(art) => art,
                    None => icon_tile(row_def.glyph),
                },
                None => icon_tile(row_def.glyph),
            };
            let act = row_def.act.clone();
            list.push(
                palette_row(
                    row_def.key.clone(),
                    leading,
                    row_def.label.clone(),
                    row_def.detail.clone(),
                    index == selected,
                )
                .on_press(move |s: &mut AppState| run_action(s, act.clone())),
            );
        }

        let mut column = col().w_full().children(list);
        if !title_rows.is_empty() {
            let (_, each) = crate::shared_layout::fitted_tile(
                (sheet_w - 32.0).max(280.0),
                132.0,
                crate::shared_layout::GRID_GAP_X,
                8,
            );
            let mut tiles: Vec<El> = Vec::new();
            for (_, row_def) in title_rows.iter() {
                let Act::Title(id) = &row_def.act else {
                    continue;
                };
                let card = CatalogCard {
                    id: id.clone(),
                    kind: "movie".into(),
                    name: row_def.label.clone(),
                    poster: row_def.poster.clone(),
                    year: row_def.detail.clone(),
                    ..Default::default()
                };
                tiles.push(crate::shared_shelf::poster_tile(
                    state,
                    &card,
                    row_def.key.clone(),
                    each,
                ));
            }
            column = column
                .child(menu_section_label("Titles").key("pal-group-Titles"))
                .child(crate::shared_layout::wrap_grid("pal-titles", tiles, 18.0));
        }

        let room = (sheet_h - PALETTE_QUERY_H - 16.0).max(160.0);
        col()
            .key("command-palette-list")
            .role("listbox")
            .label("Search results")
            .focus_group()
            .w_full()
            .max_h(room)
            .min_h(0.0)
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .scroll_fade(ScrollFade::strength(12.0).with_end(ScrollFade::strength(28.0)))
            .child(column)
            .exo_scroll_bar()
    };

    let width = sheet_w;
    let transition = Transition::asymmetric(
        scale_enter(0.98, Vec2::new(0.5, 0.5)),
        Transition::scale(0.98),
    )
    .springs(SpringPair::new(MOTION_IN, MOTION_OUT));


    let card = palette_sheet("command-palette", width, query_row, body)
        .max_h(sheet_h)
        .label("Search")
        .continuous_corners()
        .motion(MOTION_IN)
        .transition(transition)
        .focus_return("search-capsule")
        .modal_tx(true, |s: &mut AppState, _| {
            s.search.open = false;
        })
        .modal_live(["top-bar"])
        .modal_scrim(scrim_fill());

    col()
        .key("palette-host")
        .pin(Some(0.0), Some(TOP_BAR_H), Some(0.0), Some(0.0))
        .pt(PALETTE_TOP_GAP)
        .items_center()
        .transition(Transition::none())
        .child(card)
}

pub fn search_sheet_size(w: f32, h: f32) -> (f32, f32) {
    let w = w.max(1.0);
    let h = h.max(1.0);
    let width = (crate::shared_layout::content_w(w) * 0.78)
        .clamp(520.0, 1120.0)
        .min(w - 48.0);
    let height = (h * 0.82)
        .clamp(300.0, 860.0)
        .min(h - TOP_BAR_H - 48.0);
    (width, height)
}

fn icon_tile(glyph: fn(f32, Color) -> El) -> El {
    palette_tile(glyph(14.0, fg_secondary()))
}

fn art_thumb(state: &AppState, poster: &str, scale: f32) -> Option<El> {
    let image = resolve_art(state, Some(poster), ArtRoom::Browse, 96.0, scale)?;
    Some(palette_art(image.pixels()))
}

fn run_action(state: &mut AppState, act: Act) {
    state.search.open = false;
    match act {
        Act::Go(route) => state.navigate(route),
        Act::Settings(tab) => state.open_settings(tab),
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
}
