use crate::image_cache::ArtRoom;
use crate::shell::{
    art_placeholder_box, effective_watch, episode_code, find_catalog_card, format_day, open_detail,
    open_search_with_query, poster_card, resolve_art, split_episode_title, toggle_favorite,
    wide_watch_card,
};
use crate::state::{AppState, Route};
use cinema_rpc::{CatalogCard, WatchEntry};
use exo_kit::{
    BG, BadgeTone, Btn, Chip, EmptyTone, ExoScrollBar, FG, FOCUS_RING_OFFSET, FOCUS_RING_WIDTH,
    IconBtn, PAGE_GUTTER, RADIUS_CARD, RADIUS_PANEL, RADIUS_PILL, RADIUS_SMALL, SPRING_BASE,
    SPRING_QUICK, card_border, chip_row, divider, empty_state, fg_faint, fg_muted,
    focus_ring_color, hairline, hover_fill, icon_bookmark, icon_clock, icon_close, icon_search,
    page_scroll_fade, pressed_fill, status_badge, type_control, type_label, type_mono, type_page,
    type_section, type_small, type_title,
};
use rune::{Cursor, Cx, El, ScrollSpec, col, el, row, text};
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

pub fn view(state: &AppState, cx: &mut Cx<AppState>) -> El {
    let scale = cx.env().scale;
    let watch = effective_watch(state);
    let tab = WATCH_TAB.with(|c| *c.borrow());

    let tabs = chip_row([
        Chip::new("watch-tab-all", "All", tab == WatchTab::All).on_press(|_: &mut AppState| {
            WATCH_TAB.with(|c| *c.borrow_mut() = WatchTab::All);
        }),
        Chip::new(
            "watch-tab-watchlist",
            format!("Watchlist ({})", watch.watchlist.len()),
            tab == WatchTab::Watchlist,
        )
        .on_press(|_: &mut AppState| {
            WATCH_TAB.with(|c| *c.borrow_mut() = WatchTab::Watchlist);
        }),
        Chip::new(
            "watch-tab-history",
            format!("History ({})", watch.history.len()),
            tab == WatchTab::History,
        )
        .on_press(|_: &mut AppState| {
            WATCH_TAB.with(|c| *c.borrow_mut() = WatchTab::History);
        }),
    ]);

    let header = row()
        .w_full()
        .justify_between()
        .center_y()
        .gap(16.0)
        .flex_wrap()
        .child(
            row()
                .gap(10.0)
                .center_y()
                .child(icon_bookmark(20.0, fg_muted()))
                .child(text("Watch").font(type_page()).color(FG)),
        )
        .child(tabs);

    let mut inner = col().w_full().gap(24.0).child(header);

    if tab == WatchTab::All && !watch.continue_watching.is_empty() {
        let cards: Vec<El> = watch
            .continue_watching
            .iter()
            .enumerate()
            .map(|(i, e)| {
                wide_watch_card(state, e, format!("watch-continue-{i}"), 288.0, scale, false)
            })
            .collect();
        inner = inner.child(
            col()
                .w_full()
                .gap(12.0)
                .child(section_title(
                    "Continue watching",
                    watch.continue_watching.len(),
                ))
                .child(
                    row()
                        .key("watch-continue-rail")
                        .w_full()
                        .gap(14.0)
                        .pb(10.0)
                        .scroll_x()
                        .scroll_edge_fade(24.0)
                        .children(cards)
                        .amoled_scroll_bar_horizontal(),
                ),
        );
    }

    if matches!(tab, WatchTab::All | WatchTab::Watchlist) {
        inner = inner.child(watchlist_section(state, &watch.watchlist, scale));
    }

    if matches!(tab, WatchTab::All | WatchTab::History) {
        inner = inner.child(history_section(state, &watch.history, scale));
    }

    col()
        .key("cinema-watch")
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(BG)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .scroll_fade(page_scroll_fade())
        .child(
            col()
                .w_full()
                .px(PAGE_GUTTER)
                .pt(20.0)
                .pb(48.0)
                .child(inner),
        )
        .amoled_page_scroll_bar()
}

fn section_title(title: &str, count: usize) -> El {
    row()
        .w_full()
        .gap(10.0)
        .center_y()
        .child(text(title.to_string()).font(type_title()).color(FG))
        .child(
            el().h(20.0)
                .px(7.0)
                .radius(RADIUS_PILL)
                .center()
                .fill(BG)
                .border(1.0, hairline())
                .child(text(count.to_string()).font(type_label()).color(fg_muted())),
        )
}

fn is_legacy_entry(entry: &WatchEntry) -> bool {
    entry.id.as_deref().is_none_or(str::is_empty)
        && entry.show_id.as_deref().is_none_or(str::is_empty)
}

fn watchlist_section(state: &AppState, items: &[WatchEntry], scale: f32) -> El {
    let mut section = col()
        .key("watch-watchlist-section")
        .w_full()
        .gap(14.0)
        .child(section_title("Watchlist", items.len()));

    if items.is_empty() {
        return section.child(
            el().w_full()
                .py(28.0)
                .radius(RADIUS_PANEL)
                .fill(BG)
                .border(1.0, hairline())
                .child(empty_state(
                    "Your watchlist is empty",
                    Some("Save movies and shows from any title page to keep them ready to watch."),
                    None,
                    EmptyTone::Neutral,
                    vec![
                        Btn::secondary("watch-empty-browse", "Explore Home")
                            .on_press(|s: &mut AppState| s.navigate(Route::Home)),
                    ],
                )),
        );
    }

    let mut cards: Vec<El> = Vec::with_capacity(items.len());
    for (i, entry) in items.iter().enumerate() {
        if is_legacy_entry(entry) {
            cards.push(legacy_saved_card(entry, i));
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
            let card_el = el()
                .w(168.0)
                .child(poster_card(
                    state,
                    &card,
                    format!("watch-saved-{i}"),
                    168.0,
                    scale,
                ))
                .child(
                    el().pin(Some(10.0), Some(10.0), None, None).child(
                        IconBtn::secondary(
                            format!("watch-remove-{i}"),
                            "Remove from watchlist",
                            icon_close(11.0, fg_muted()),
                        )
                        .size_px(24.0)
                        .on_press(move |s: &mut AppState| {
                            toggle_favorite(
                                s,
                                remove_id.clone(),
                                remove_title.clone(),
                                remove_kind.clone(),
                                remove_poster.clone(),
                                false,
                            );
                        }),
                    ),
                );
            cards.push(card_el);
        }
    }

    section = section.child(row().w_full().flex_wrap().gaps(18.0, 14.0).children(cards));
    section
}

fn legacy_saved_card(entry: &WatchEntry, idx: usize) -> El {
    let query = entry.title.clone();
    col()
        .key(format!("watch-legacy-saved-{idx}"))
        .role("button")
        .label(format!("Find {} on server", entry.title))
        .w(168.0)
        .h(296.0)
        .padding(14.0)
        .gap(10.0)
        .justify_between()
        .radius(RADIUS_CARD)
        .continuous_corners()
        .fill(BG)
        .border(1.0, card_border())
        .hover(hover_fill())
        .press(pressed_fill())
        .hover_motion(SPRING_QUICK, SPRING_BASE)
        .hit()
        .focusable(true)
        .focus_ring(FOCUS_RING_WIDTH, FOCUS_RING_OFFSET, focus_ring_color())
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| open_search_with_query(s, query.clone()))
        .child(status_badge("Exo Watch".into(), BadgeTone::Neutral))
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(
                    text(entry.title.clone())
                        .font(type_section())
                        .color(FG)
                        .w_full()
                        .max_lines(3)
                        .wrap(),
                )
                .child(
                    row()
                        .gap(5.0)
                        .center_y()
                        .child(icon_search(12.0, fg_muted()))
                        .child(text("Find on server").font(type_small()).color(fg_muted())),
                ),
        )
}

fn history_section(state: &AppState, items: &[WatchEntry], scale: f32) -> El {
    let section = col()
        .key("watch-history-section")
        .w_full()
        .gap(14.0)
        .child(section_title("History", items.len()));

    if items.is_empty() {
        return section.child(
            el().w_full()
                .py(28.0)
                .radius(RADIUS_PANEL)
                .fill(BG)
                .border(1.0, hairline())
                .child(empty_state(
                    "No watch history yet",
                    Some("Movies and episodes you finish will be logged here."),
                    None,
                    EmptyTone::Neutral,
                    Vec::new(),
                )),
        );
    }

    let mut card = col()
        .w_full()
        .radius(RADIUS_PANEL)
        .continuous_corners()
        .clip_rounded(RADIUS_PANEL)
        .fill(BG)
        .border(1.0, card_border());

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
        let img = resolve_art(state, art_url, ArtRoom::Browse, 120.0, scale);
        let kind = entry.kind.as_deref().unwrap_or("movie");
        let thumb = art_placeholder_box(show_name, kind, 40.0, 58.0, RADIUS_SMALL, img);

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
            "Exo Watch"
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
                .hover(hover_fill())
                .press(pressed_fill())
                .hover_motion(SPRING_QUICK, SPRING_BASE)
                .hit()
                .focusable(true)
                .focus_ring(FOCUS_RING_WIDTH, FOCUS_RING_OFFSET, focus_ring_color())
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
                                .truncate(),
                        )
                        .child(
                            text(meta_parts.join(" · "))
                                .font(type_small())
                                .color(fg_muted())
                                .w_full()
                                .truncate(),
                        ),
                )
                .child(
                    row()
                        .gap(10.0)
                        .center_y()
                        .child(status_badge(source_label.into(), BadgeTone::Neutral))
                        .child(
                            row()
                                .gap(5.0)
                                .center_y()
                                .child(icon_clock(12.0, fg_faint()))
                                .child(text(when).font(type_mono()).color(fg_faint())),
                        ),
                ),
        );
    }

    section.child(card)
}
