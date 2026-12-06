use crate::image_cache::ArtRoom;
use crate::shell::{
    apply_string_edit_key, apply_string_paste, art_placeholder_box, clear_text_edit_slot,
    effective_search_state, open_detail, resolve_art, synced_text_edit, trigger_search,
};
use crate::state::AppState;
use cinema_rpc::CatalogCard;
use exo_kit::{
    BG, ExoScrollBar, FG, FOCUS_RING_OFFSET, FOCUS_RING_WIDTH, IconBtn, RADIUS_PANEL, RADIUS_PILL,
    RADIUS_SMALL, SPRING_BASE, SPRING_QUICK, bad, border_elevated, divider, fg_faint, fg_muted,
    focus_ring_color, hover_fill, icon_chevron_right, icon_close, icon_search, icon_star_filled,
    pressed_fill, scrim_fill, selected_fill, spinner, type_body, type_control, type_label,
    type_mono, type_small, warn,
};
use rune::{Cursor, Cx, El, Key, ScrollSpec, TextStyle, col, el, row, text};
use std::sync::Arc;

const SEARCH_SLOT: &str = "search-palette-query";

pub fn view(state: &AppState, cx: &mut Cx<AppState>) -> El {
    let scale = cx.env().scale;
    let (results, searching, error) = effective_search_state(state);
    let query_empty = state.search.query.trim().is_empty();
    let display_results = if query_empty && results.is_empty() {
        Arc::new(
            crate::shell::all_known_cards(state)
                .into_iter()
                .take(6)
                .collect::<Vec<CatalogCard>>(),
        )
    } else {
        Arc::clone(&results)
    };
    let selected = if display_results.is_empty() {
        0
    } else {
        state.search.selected_index.min(display_results.len() - 1)
    };
    let result_ids: Vec<String> = display_results.iter().map(|r| r.id.clone()).collect();
    let result_count = display_results.len();

    let _ = synced_text_edit(SEARCH_SLOT, &state.search.query, false);
    let nav_ids = result_ids.clone();
    let shown_query = if state.search.query.is_empty() {
        "Search movies, shows, genres...".to_string()
    } else {
        state.search.query.clone()
    };
    let query_ink = if state.search.query.is_empty() {
        fg_faint()
    } else {
        FG
    };

    let input = row()
        .key("search-palette-input")
        .role("textbox")
        .label("Search library")
        .h_full()
        .grow(1.0)
        .min_w(0.0)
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
                if !nav_ids.is_empty() {
                    s.search.selected_index = (s.search.selected_index + 1) % nav_ids.len();
                }
                true
            }
            Key::Up => {
                if !nav_ids.is_empty() {
                    s.search.selected_index = if s.search.selected_index == 0 {
                        nav_ids.len() - 1
                    } else {
                        s.search.selected_index - 1
                    };
                }
                true
            }
            Key::Enter => {
                if let Some(id) = nav_ids
                    .get(s.search.selected_index)
                    .or_else(|| nav_ids.first())
                {
                    open_detail(s, id.clone(), None);
                }
                true
            }
            _ => {
                let prev = s.search.query.clone();
                let handled = apply_string_edit_key(SEARCH_SLOT, &mut s.search.query, ev, false);
                if s.search.query != prev {
                    let next = s.search.query.clone();
                    trigger_search(s, next);
                }
                handled
            }
        })
        .on_paste(|s: &mut AppState, pasted, _| {
            let prev = s.search.query.clone();
            if apply_string_paste(SEARCH_SLOT, &mut s.search.query, pasted, false)
                && s.search.query != prev
            {
                let next = s.search.query.clone();
                trigger_search(s, next);
            }
        })
        .child(
            text(shown_query)
                .font(TextStyle::new(15.0, 450.0))
                .color(query_ink)
                .w_full()
                .truncate(),
        );

    let mut search_bar = row()
        .w_full()
        .h(40.0)
        .px(16.0)
        .gap(12.0)
        .center_y()
        .child(icon_search(18.0, fg_muted()))
        .child(input);

    if searching {
        search_bar = search_bar.child(spinner("search-palette-spinner", 15.0, FG));
    } else if !state.search.query.is_empty() {
        search_bar = search_bar.child(
            IconBtn::quiet(
                "search-palette-clear",
                "Clear search",
                icon_close(13.0, fg_muted()),
            )
            .compact()
            .on_press(|s: &mut AppState| {
                clear_text_edit_slot(SEARCH_SLOT);
                trigger_search(s, String::new());
            }),
        );
    }

    let body = if let Some(ref err) = error {
        el().w_full().px(18.0).py(24.0).child(
            text(err.clone())
                .font(type_body())
                .color(bad())
                .w_full()
                .wrap(),
        )
    } else if state.search.query.trim().is_empty() {
        if display_results.is_empty() {
            el().w_full().px(18.0).py(20.0).child(
                text("No recent titles yet.")
                    .font(type_small())
                    .color(fg_muted()),
            )
        } else {
            let rows: Vec<El> = display_results
                .iter()
                .enumerate()
                .map(|(i, item)| result_row(state, item, i, i == selected, scale))
                .collect();
            col()
                .key("search-palette-results")
                .role("listbox")
                .w_full()
                .max_h(320.0)
                .shrink()
                .min_h(0.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(col().w_full().padding(8.0).gap(4.0).children(rows))
                .amoled_scroll_bar()
        }
    } else if results.is_empty() && !searching {
        col().w_full().px(18.0).py(28.0).gap(6.0).center().child(
            text(format!("No results for \"{}\"", state.search.query.trim()))
                .font(type_control())
                .color(FG),
        )
    } else {
        let rows: Vec<El> = display_results
            .iter()
            .enumerate()
            .map(|(i, item)| result_row(state, item, i, i == selected, scale))
            .collect();
        col()
            .key("search-palette-results")
            .role("listbox")
            .w_full()
            .max_h(360.0)
            .shrink()
            .min_h(0.0)
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(col().w_full().padding(8.0).gap(4.0).children(rows))
            .amoled_scroll_bar()
    };

    let footer_count = if state.search.query.trim().is_empty() {
        String::new()
    } else if result_count == 1 {
        "1 result".into()
    } else {
        format!("{result_count} results")
    };

    let footer = row()
        .w_full()
        .h(36.0)
        .px(16.0)
        .justify_between()
        .center_y()
        .child(
            row()
                .gap(14.0)
                .center_y()
                .child(key_hint("↑↓", "Navigate"))
                .child(key_hint("↵", "Open"))
                .child(key_hint("Esc", "Close")),
        )
        .child(text(footer_count).font(type_label()).color(fg_faint()));

    let panel = col()
        .key("search-palette-panel")
        .role("dialog")
        .label("Search library")
        .w(640.0)
        .max_w(640.0)
        .radius(RADIUS_PANEL)
        .continuous_corners()
        .clip_rounded(RADIUS_PANEL)
        .fill(BG)
        .border(1.0, border_elevated())
        .hit()
        .cursor(Cursor::Default)
        .child(search_bar)
        .child(divider())
        .child(body)
        .child(divider())
        .child(footer);

    el().key("cinema-search-palette")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .child(
            el().key("search-palette-scrim")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .fill(scrim_fill())
                .hit()
                .on_press(|s: &mut AppState| {
                    s.search.open = false;
                }),
        )
        .child(
            col()
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .items_center()
                .pt(88.0)
                .px(24.0)
                .child(panel),
        )
}

fn key_hint(keys: &'static str, label: &'static str) -> El {
    row()
        .gap(5.0)
        .center_y()
        .child(text(keys).font(type_mono()).color(fg_muted()))
        .child(text(label).font(type_label()).color(fg_faint()))
}

fn result_row(
    state: &AppState,
    item: &CatalogCard,
    idx: usize,
    is_selected: bool,
    scale: f32,
) -> El {
    let img = resolve_art(state, item.poster.as_deref(), ArtRoom::Browse, 120.0, scale);
    let thumb = art_placeholder_box(&item.name, &item.kind, 24.0, 36.0, 6.0, img);

    let mut meta = vec![if item.kind == "series" {
        "Series".to_string()
    } else {
        "Movie".to_string()
    }];
    if let Some(ref y) = item.year
        && !y.is_empty()
    {
        meta.push(y.clone());
    }
    if let Some(ref rt) = item.runtime
        && !rt.is_empty()
    {
        meta.push(rt.clone());
    }
    if !item.genres.is_empty() {
        meta.push(
            item.genres
                .iter()
                .take(2)
                .cloned()
                .collect::<Vec<_>>()
                .join(", "),
        );
    }

    let open_id = item.id.clone();

    let mut trailing = row().gap(8.0).center_y();
    if let Some(ref rating) = item.imdb_rating
        && !rating.is_empty()
    {
        trailing = trailing.child(
            row()
                .h(20.0)
                .px(6.0)
                .gap(4.0)
                .center_y()
                .radius(RADIUS_PILL)
                .fill(BG)
                .child(icon_star_filled(10.0, warn()))
                .child(text(rating.clone()).font(type_label()).color(FG)),
        );
    }
    trailing = trailing.child(icon_chevron_right(
        14.0,
        if is_selected { FG } else { fg_faint() },
    ));

    row()
        .key(format!("search-result-{idx}"))
        .role("option")
        .label(item.name.clone())
        .checked(is_selected)
        .w_full()
        .h(40.0)
        .px(10.0)
        .gap(12.0)
        .center_y()
        .radius(RADIUS_SMALL)
        .continuous_corners()
        .fill(if is_selected { selected_fill() } else { BG })
        .hover(hover_fill())
        .press(pressed_fill())
        .hover_motion(SPRING_QUICK, SPRING_BASE)
        .hit()
        .focusable(true)
        .focus_ring(FOCUS_RING_WIDTH, FOCUS_RING_OFFSET, focus_ring_color())
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| {
            open_detail(s, open_id.clone(), None);
        })
        .child(thumb)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(3.0)
                .child(
                    text(item.name.clone())
                        .font(type_control())
                        .color(FG)
                        .w_full()
                        .truncate(),
                )
                .child(
                    text(meta.join(" · "))
                        .font(type_small())
                        .color(fg_muted())
                        .w_full()
                        .truncate(),
                ),
        )
        .child(trailing)
}

#[cfg(test)]
mod tests {
    use crate::shell;
    use crate::state::{AppState, Route};
    use rune::{Env, Key, KeyEvent, Mods, Runtime};

    #[test]
    fn search_palette_keyboard_navigation_and_enter_opens_detail() {
        let mut rt = Runtime::new(
            AppState::demo_fixture("search"),
            shell::view,
            (1280.0, 800.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(1.0 / 60.0);

        let (x, y) = rt.find("search-palette-input").expect("search input");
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
}
