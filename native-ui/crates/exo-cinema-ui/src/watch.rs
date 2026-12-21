use crate::image_cache::ArtRoom;
use crate::shared_art::art_layer;
use crate::shared_layout::{page_head, page_shell};
use crate::shared_shelf::{poster_tile, wide_shelf};
use crate::shell::{
    current_unix_ms, effective_watch, episode_code, find_catalog_cards, format_day_at, open_detail,
    open_search_with_query, split_episode_title, toggle_favorite,
};
use crate::state::{AppState, Route};
use cinema_rpc::{CatalogCard, WatchData, WatchEntry};
use exo_kit::{
    BG, Btn, COVER_RATIO, Chip, EmptyState, FG, IconBtn, RADIUS_COVER, RADIUS_SMALL, ROW_H,
    SPACE_4, SPACE_8, SPACE_12, SPACE_16, SPACE_24, Section, SelectableRow, Tone, chip_row,
    fg_secondary, fg_tertiary, focus_rings, hairline, hover_fill, hover_mark_anim, icon_clock,
    icon_close, icon_search, pressed_fill, status_text, type_label, type_mono,
};
use rune::{Cursor, Cx, El, col, el, row, text};
use std::borrow::Cow;
use std::cell::RefCell;
use std::sync::Arc;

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
        Chip::new("watch-tab-watchlist", "Up Next", tab == WatchTab::Watchlist)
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
    let shown_total = match tab {
        WatchTab::All => total,
        WatchTab::Watchlist => watch.watchlist.len(),
        WatchTab::History => watch.history.len(),
    };
    if total > 0 {
        crate::shell::content_frame(state);
    }
    let mut blocks: Vec<El> = vec![
        page_head("watch", "Watch", Some(shown_total), None),
        el().w_full().child(tabs),
    ];

    let mut tab_sections: Vec<El> = Vec::new();
    if tab == WatchTab::All && !watch.continue_watching.is_empty() {
        tab_sections.push(wide_shelf(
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
        tab_sections.push(watchlist_section(state, &watch.watchlist, w));
    }

    if matches!(tab, WatchTab::All | WatchTab::History) {
        tab_sections.push(history_section(state, &watch, w));
    }

    let tab_key = match tab {
        WatchTab::All => "watch-pane-all",
        WatchTab::Watchlist => "watch-pane-watchlist",
        WatchTab::History => "watch-pane-history",
    };
    blocks.push(exo_kit::swap_pane(
        col()
            .key(tab_key)
            .w_full()
            .gap(crate::shared_layout::SECTION_GAP)
            .children(tab_sections),
        8.0,
        exo_kit::motion_reduced(),
    ));

    page_shell("cinema-watch", blocks, w, h)
}

fn is_legacy_entry(entry: &WatchEntry) -> bool {
    entry.id.as_deref().is_none_or(str::is_empty)
        && entry.show_id.as_deref().is_none_or(str::is_empty)
}

fn watchlist_section(state: &AppState, items: &[WatchEntry], w: f32) -> El {
    let section = Section::counted("Up Next", Some(items.len().to_string()))
        .key("watch-watchlist-section")
        .title_key("watch-watchlist-head");

    if items.is_empty() {
        return section
            .child(
                col().w_full().py(SPACE_24).child(
                    EmptyState::new(
                        "Up Next is empty",
                        "Add a film or show to Up Next and it waits here.",
                    )
                    .action(
                        Btn::quiet("watch-empty-browse", "Go home")
                            .on_press(|s: &mut AppState| s.navigate(Route::Home)),
                    )
                    .build(),
                ),
            )
            .build();
    }

    let (_, each) = crate::shared_layout::fitted_tile(
        crate::shared_layout::content_w(w),
        crate::shared_layout::poster_w(w),
        crate::shared_layout::GRID_GAP_X,
        24,
    );
    let ids: Vec<&str> = items
        .iter()
        .filter(|entry| !is_legacy_entry(entry))
        .map(|entry| {
            entry
                .show_id
                .as_deref()
                .or(entry.id.as_deref())
                .unwrap_or(entry.pid.as_str())
        })
        .collect();
    let mut catalog_cards = find_catalog_cards(state, &ids);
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
            let card = catalog_cards.remove(&id).unwrap_or_else(|| CatalogCard {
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
                el().w(each)
                    .child(poster_tile(state, &card, format!("watch-saved-{i}"), each))
                    .child(
                        el().pin(None, Some(SPACE_8), Some(SPACE_8), None)
                            .hover_alone()
                            .child(
                                IconBtn::quiet(
                                    format!("watch-remove-{i}"),
                                    "Remove from Up Next",
                                    icon_close(12.0, FG),
                                )
                                .answer(state.answers.get(&format!("save:{remove_id}")))
                                .icon_size(12.0)
                                .size_px(28.0)
                                .on_art(true)
                                .on_press(
                                    move |s: &mut AppState| {
                                        toggle_favorite(
                                            s,
                                            remove_id.clone(),
                                            remove_title.clone(),
                                            remove_kind.clone(),
                                            remove_poster.clone(),
                                            false,
                                        );
                                    },
                                ),
                            ),
                    ),
            );
        }
    }

    section
        .child(
            row()
                .key("watch-saved-grid")
                .w_full()
                .flex_wrap()
                .gaps(
                    crate::shared_layout::GRID_GAP_Y,
                    crate::shared_layout::GRID_GAP_X,
                )
                .children(cards),
        )
        .build()
}

fn legacy_saved_card(entry: &WatchEntry, idx: usize, width: f32) -> El {
    let query = entry.title.clone();
    let (enter, exit) = hover_mark_anim();
    focus_rings(
        col()
            .key(format!("watch-legacy-saved-{idx}"))
            .role("button")
            .label(format!("Find {} on server", entry.title))
            .w(width)
            .h((width * COVER_RATIO).round())
            .padding(SPACE_16)
            .gap(SPACE_12)
            .justify_between()
            .radius(RADIUS_COVER)
            .continuous_corners()
            .fill(BG)
            .border(1.0, hairline())
            .hover(hover_fill())
            .press(pressed_fill())
            .hover_motion(enter, exit)
            .hit()
            .focusable(true)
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
            ),
        RADIUS_COVER,
    )
}

fn history_row(state: &AppState, entry: &WatchEntry, idx: usize, total: usize, now_ms: i64) -> El {
    let legacy = is_legacy_entry(entry);
    let (show_name, tail) = split_episode_title(&entry.title);
    let art_url = entry
        .poster
        .as_deref()
        .or(entry.thumbnail.as_deref())
        .or(entry.background.as_deref());
    let thumb = el()
        .w(40.0)
        .h(56.0)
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
            40.0,
            56.0,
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
    let when = format_day_at(entry.at, now_ms);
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
    let meta_words = meta_parts.join(" · ");

    let trailing = row()
        .gap(SPACE_12)
        .center_y()
        .child(status_text(source_label.into(), Tone::Neutral))
        .child(
            row()
                .gap(SPACE_4)
                .center_y()
                .child(icon_clock(12.0, fg_tertiary()))
                .child(text(when).font(type_mono()).color(fg_tertiary())),
        );

    SelectableRow::standard(format!("watch-history-row-{idx}"), show_name.to_string())
        .subtitle(meta_words)
        .leading(thumb)
        .trailing(trailing)
        .divider(idx + 1 < total)
        .aria_label(entry.title.clone())
        .on_press(move |s: &mut AppState| {
            if legacy || target_id.is_empty() {
                open_search_with_query(s, lookup_title.clone());
            } else {
                open_detail(s, target_id.clone(), target_season);
            }
        })
}

fn history_section(state: &AppState, watch: &Arc<WatchData>, w: f32) -> El {
    let items = &watch.history;
    let section = Section::counted("History", Some(items.len().to_string()))
        .key("watch-history-section")
        .title_key("watch-history-head");

    if items.is_empty() {
        return section
            .child(
                col().w_full().py(SPACE_24).child(
                    EmptyState::new(
                        "No history yet",
                        "Films and episodes you finish show up here.",
                    )
                    .build(),
                ),
            )
            .build();
    }

    let now_ms = current_unix_ms();
    let total = items.len();
    let max_w = (w * 0.62).clamp(720.0, 1720.0);
    let list = if total > 24 {
        let watch_for_rows = Arc::clone(watch);
        let generation = if state.rpc.is_some() {
            crate::shell::live_store_generation()
        } else {
            state.library.generation
        };
        col()
            .key("watch-history-rows")
            .w_full()
            .max_w(max_w)
            .growth(rune::GrowthSpec::default())
            .virtual_rows(
                total,
                ROW_H,
                |_: &AppState, idx| Cow::Owned(format!("watch-history-row-{idx}")),
                move |s: &AppState, idx| {
                    let Some(entry) = watch_for_rows.history.get(idx) else {
                        return el().w_full().h(ROW_H);
                    };
                    history_row(s, entry, idx, total, now_ms)
                },
            )
            .virtual_rows_version((generation, total))
    } else {
        let rows: Vec<El> = items
            .iter()
            .enumerate()
            .map(|(idx, entry)| history_row(state, entry, idx, total, now_ms))
            .collect();
        col().w_full().max_w(max_w).children(rows)
    };

    section.child(list).build()
}
