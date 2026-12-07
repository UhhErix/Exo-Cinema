use crate::shared_layout::{SECTION_GAP, gutter, page_head, page_shell};
use crate::shared_shelf::{poster_tile, wide_shelf};
use crate::shell::{
    effective_watch, episode_code, find_catalog_card, format_day, open_detail, open_search_with_query,
    split_episode_title, toggle_favorite,
};
use crate::state::{AppState, Route};
use crate::image_cache::ArtRoom;
use crate::shared_art::art_layer;
use cinema_rpc::{CatalogCard, WatchEntry};
use exo_kit::{
    BG, Btn, Chip, EmptyTone, FG, RADIUS_SMALL, Tone, chip_row, divider, empty_state, fg_secondary,
    fg_tertiary, icon_clock, icon_close, icon_search, status_text, type_control, type_label,
    type_mono,
};
use rune::{Cursor, Cx, El, col, el, row, text};
use std::cell::RefCell;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WatchTab {
    All,
    Watchlist,
    History,
}

thread_local! {
    static WATCH_TAB: RefCell<WatchTab> = const { RefCell::new(WatchTab::All) };
}

pub fn view(state: &AppState, _cx: &mut Cx<AppState>) -> El {
    let w = state.window_width;
    let h = state.window_height;
    let watch = effective_watch(state);
    let tab = WATCH_TAB.with(|c| *c.borrow());

    let tabs = chip_row([
        Chip::new("watch-tab-all", "All", tab == WatchTab::All).on_press(|_: &mut AppState| {
            WATCH_TAB.with(|c| *c.borrow_mut() = WatchTab::All);
        }),
        Chip::new(
            "watch-tab-watchlist",
            "Up Next",
            tab == WatchTab::Watchlist,
        )
        .count(watch.watchlist.len().to_string())
        .on_press(|_: &mut AppState| {
            WATCH_TAB.with(|c| *c.borrow_mut() = WatchTab::Watchlist);
        }),
        Chip::new("watch-tab-history", "History", tab == WatchTab::History)
            .count(watch.history.len().to_string())
            .on_press(|_: &mut AppState| {
                WATCH_TAB.with(|c| *c.borrow_mut() = WatchTab::History);
            }),
    ]);

    let total = watch.continue_watching.len() + watch.watchlist.len() + watch.history.len();
    let mut blocks: Vec<El> = vec![
        page_head("watch", "Library", Some(total), None),
        el().w_full().child(tabs),
    ];

    if tab == WatchTab::All && !watch.continue_watching.is_empty() {
        blocks.push(wide_shelf(
            state,
            "watch-continue",
            "Continue watching",
            &watch.continue_watching,
            w,
            false,
            None,
        ));
    }

    if matches!(tab, WatchTab::All | WatchTab::Watchlist) {
        blocks.push(watchlist_section(state, &watch.watchlist, w));
    }

    if matches!(tab, WatchTab::All | WatchTab::History) {
        blocks.push(history_section(state, &watch.history, w));
    }

    let _ = gutter(w);
    page_shell("cinema-watch", blocks, w, h)
}

fn is_legacy_entry(entry: &WatchEntry) -> bool {
    entry.id.as_deref().is_none_or(str::is_empty)
        && entry.show_id.as_deref().is_none_or(str::is_empty)
}

fn watchlist_section(state: &AppState, items: &[WatchEntry], w: f32) -> El {
    let mut section = col()
        .key("watch-watchlist-section")
        .w_full()
        .gap(14.0)
        .child(crate::shared_layout::section_head(
            "watch-watchlist",
            "Saved",
            Some(
                text(items.len().to_string())
                    .font(type_label())
                    .color(fg_tertiary()),
            ),
            None,
        ));

    if items.is_empty() {
        return section.child(
            col().w_full().py(24.0).center().child(empty_state(
                "Nothing saved yet",
                Some("Add a film or show to Up Next and it waits here."),
                None,
                EmptyTone::Neutral,
                vec![
                    Btn::quiet("watch-empty-browse", "Go home")
                        .on_press(|s: &mut AppState| s.navigate(Route::Home)),
                ],
            )),
        );
    }

    let (_, each) = crate::shared_layout::fitted_tile(
        crate::shared_layout::content_w(w),
        crate::shared_layout::poster_w(w),
        crate::shared_layout::GRID_GAP_X,
        24,
    );
    let mut cards: Vec<El> = Vec::with_capacity(items.len());
    for (i, entry) in items.iter().enumerate() {
        if is_legacy_entry(entry) {
            cards.push(legacy_saved_card(entry, i, each));
        } else {
            let id = entry
                .show_id
                .clone()
                .or_else(|| entry.id.clone())
                .unwrap_or_else(|| entry.pid.clone());
            let card = find_catalog_card(state, &id).unwrap_or_else(|| CatalogCard {
                id: id.clone(),
                kind: entry.kind.clone().unwrap_or_else(|| "movie".into()),
                name: entry.title.clone(),
                poster: entry.poster.clone(),
                background: entry.background.clone(),
                ..Default::default()
            });
            let remove_id = id.clone();
            let remove_title = card.name.clone();
            let remove_kind = card.kind.clone();
            let remove_poster = card.poster.clone();
            cards.push(
                el()
                    .w(each)
                    .child(poster_tile(state, &card, format!("watch-saved-{i}"), each))
                    .child(
                        el().pin(None, Some(8.0), Some(8.0), None).child(
                            el()
                                .key(format!("watch-remove-{i}"))
                                .role("button")
                                .label("Remove from Up Next".to_string())
                                .size(28.0, 28.0)
                                .center()
                                .radius(999.0)
                                .fill(exo_kit::media_chip_fill())
                                .hit()
                                .focusable(true)
                                .focus_ring(2.0, 2.0, exo_kit::focus_ring_color())
                                .cursor(Cursor::Pointer)
                                .on_press(move |s: &mut AppState| {
                                    toggle_favorite(
                                        s,
                                        remove_id.clone(),
                                        remove_title.clone(),
                                        remove_kind.clone(),
                                        remove_poster.clone(),
                                        false,
                                    );
                                })
                                .child(icon_close(11.0, fg_secondary())),
                        ),
                    ),
            );
        }
    }

    section.child(
        row()
            .key("watch-saved-grid")
            .w_full()
            .flex_wrap()
            .gaps(crate::shared_layout::GRID_GAP_Y, crate::shared_layout::GRID_GAP_X)
            .children(cards),
    )
}

fn legacy_saved_card(entry: &WatchEntry, idx: usize, width: f32) -> El {
    let query = entry.title.clone();
    col()
        .key(format!("watch-legacy-saved-{idx}"))
        .role("button")
        .label(format!("Find {} on server", entry.title))
        .w(width)
        .h((width * 1.5).round())
        .padding(14.0)
        .gap(10.0)
        .justify_between()
        .radius(12.0)
        .continuous_corners()
        .fill(BG)
        .hit()
        .focusable(true)
        .focus_ring(2.0, 2.0, exo_kit::focus_ring_color())
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| open_search_with_query(s, query.clone()))
        .child(status_text("Before Jellyfin".into(), Tone::Neutral))
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(
                    text(entry.title.clone())
                        .font(type_label())
                        .color(FG)
                        .w_full()
                        .max_lines(3)
                        .wrap(),
                )
                .child(
                    row()
                        .gap(5.0)
                        .center_y()
                        .child(icon_search(12.0, fg_secondary()))
                        .child(
                            text("Find on server")
                                .font(type_label())
                                .color(fg_secondary()),
                        ),
                ),
        )
}

fn history_section(state: &AppState, items: &[WatchEntry], _w: f32) -> El {
    let section = col()
        .key("watch-history-section")
        .w_full()
        .gap(14.0)
        .child(crate::shared_layout::section_head(
            "watch-history",
            "History",
            Some(
                text(items.len().to_string())
                    .font(type_label())
                    .color(fg_tertiary()),
            ),
            None,
        ));

    if items.is_empty() {
        return section.child(
            col().w_full().py(24.0).center().child(empty_state(
                "No history yet",
                Some("Films and episodes you finish show up here."),
                None,
                EmptyTone::Neutral,
                Vec::new(),
            )),
        );
    }

    let mut card = col()
        .w_full()
        .max_w(1240.0)
        .radius(22.0)
        .continuous_corners()
        .clip_rounded(22.0)
        .fill(BG);

    for (idx, entry) in items.iter().enumerate() {
        if idx > 0 {
            card = card.child(divider());
        }
        let legacy = is_legacy_entry(entry);
        let (show_name, tail) = split_episode_title(&entry.title);
        let art_url = entry
            .poster
            .as_deref()
            .or(entry.thumbnail.as_deref())
            .or(entry.background.as_deref());
        let thumb = el()
            .w(44.0)
            .h(62.0)
            .radius(RADIUS_SMALL)
            .continuous_corners()
            .clip_rounded(RADIUS_SMALL)
            .child(art_layer(
                state,
                art_url,
                ArtRoom::Browse,
                140.0,
                1.0,
                RADIUS_SMALL,
                44.0,
                62.0,
            ));
        let kind = entry.kind.as_deref().unwrap_or("movie");

        let mut meta_parts: Vec<String> = Vec::new();
        if let (Some(s), Some(e)) = (entry.season, entry.episode) {
            meta_parts.push(episode_code(s, e));
        }
        if let Some(ep_name) = tail
            && !ep_name.is_empty()
        {
            meta_parts.push(ep_name.to_string());
        }
        if meta_parts.is_empty() {
            meta_parts.push(if kind == "series" {
                "Series".into()
            } else {
                "Movie".into()
            });
        }
        let when = format_day(entry.at);
        let source_label = if legacy || entry.source != "jellyfin" {
            "Before Jellyfin"
        } else {
            "Jellyfin"
        };

        let target_id = entry
            .show_id
            .clone()
            .or_else(|| entry.id.clone())
            .unwrap_or_default();
        let target_season = entry.season;
        let lookup_title = show_name.to_string();
        let title_words = entry.title.clone();
        let meta_words = meta_parts.join(" · ");

        card = card.child(
            row()
                .key(format!("watch-history-row-{idx}"))
                .role("button")
                .label(entry.title.clone())
                .w_full()
                .px(16.0)
                .py(10.0)
                .gap(14.0)
                .center_y()
                .fill(BG)
                .hover(exo_kit::hover_fill())
                .press(exo_kit::pressed_fill())
                .hover_motion(exo_kit::MOTION_OUT, exo_kit::MOTION_IN)
                .hit()
                .focusable(true)
                .focus_ring(2.0, 2.0, exo_kit::focus_ring_color())
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    if legacy || target_id.is_empty() {
                        open_search_with_query(s, lookup_title.clone());
                    } else {
                        open_detail(s, target_id.clone(), target_season);
                    }
                })
                .child(thumb)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(3.0)
                        .child(
                            text(show_name.to_string())
                                .font(type_control())
                                .color(FG)
                                .w_full()
                                .truncate()
                                .help(title_words),
                        )
                        .child(
                            text(meta_words.clone())
                                .font(type_label())
                                .color(fg_secondary())
                                .w_full()
                                .truncate()
                                .help(meta_words),
                        ),
                )
                .child(
                    row()
                        .gap(10.0)
                        .center_y()
                        .child(status_text(source_label.into(), Tone::Neutral))
                        .child(
                            row()
                                .gap(5.0)
                                .center_y()
                                .child(icon_clock(12.0, fg_tertiary()))
                                .child(text(when).font(type_mono()).color(fg_tertiary())),
                        ),
                ),
        );
    }

    section.child(card)
}
