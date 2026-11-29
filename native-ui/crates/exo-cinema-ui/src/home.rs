use crate::image_cache::ArtRoom;
use crate::shell::{
    adaptive_hero_button, effective_catalog, effective_jellyfin, effective_rows, effective_watch,
    find_catalog_card, format_remaining_ms, hero_badge_pill, open_detail, play_item, poster_card,
    progress_fraction, resolve_art, split_episode_title, title_accent_tint, toggle_favorite,
    wide_watch_card,
};
use crate::state::{AppState, Route};
use cinema_rpc::{CatalogCard, WatchEntry};
use exo_kit::{
    BG, Btn, ExoScrollBar, FG, PAGE_GUTTER, PRIMARY_FG, RADIUS_PILL, accent, card_border,
    empty_state, exo_play_button, fg_muted, fg_secondary, hairline, hex, icon_bookmark,
    icon_bookmark_filled, icon_chevron_right, icon_info, icon_play, icon_star_filled,
    page_scroll_fade, progress_bar_fill, type_label, type_read, type_small, type_title, warn,
    EmptyTone,
};
use rune::{Cx, El, ScrollSpec, SurfaceFit, TextStyle, col, el, row, text};

struct HeroContent {
    id: String,
    play_id: String,
    show_id: Option<String>,
    kind: String,
    title: String,
    kicker: String,
    subtitle_line: Option<String>,
    year: Option<String>,
    runtime: Option<String>,
    rating: Option<String>,
    genres: Vec<String>,
    overview: Option<String>,
    backdrop: Option<String>,
    poster: Option<String>,
    resuming: bool,
    progress: Option<f32>,
    saved: bool,
    season: Option<i32>,
}

pub fn view(state: &AppState, cx: &mut Cx<AppState>) -> El {
    let scale = cx.env().scale;
    let watch = effective_watch(state);
    let rows = effective_rows(state);
    let hero_model = pick_hero(state, &watch.continue_watching, &rows);

    let mut shelves: Vec<El> = Vec::new();

    if !watch.continue_watching.is_empty() {
        shelves.push(watch_shelf(
            state,
            "shelf-continue",
            "Continue watching",
            &watch.continue_watching,
            scale,
            false,
            None,
        ));
    }

    if !watch.next_up.is_empty() {
        shelves.push(watch_shelf(
            state,
            "shelf-next-up",
            "Next up",
            &watch.next_up,
            scale,
            false,
            None,
        ));
    }

    if !watch.airing.is_empty() {
        shelves.push(watch_shelf(
            state,
            "shelf-airing",
            "Airing soon",
            &watch.airing,
            scale,
            true,
            None,
        ));
    }

    if !watch.watchlist.is_empty() {
        let preview_cards: Vec<CatalogCard> = watch
            .watchlist
            .iter()
            .take(18)
            .filter_map(|w| {
                let id = w.show_id.clone().or_else(|| w.id.clone())?;
                if let Some(card) = find_catalog_card(state, &id) {
                    return Some(card);
                }
                Some(CatalogCard {
                    id,
                    kind: w.kind.clone().unwrap_or_else(|| "movie".into()),
                    name: w.title.clone(),
                    poster: w.poster.clone(),
                    background: w.background.clone(),
                    ..Default::default()
                })
            })
            .collect();
        if !preview_cards.is_empty() {
            shelves.push(poster_shelf(
                state,
                "shelf-watchlist",
                "Watchlist",
                &preview_cards,
                scale,
                Some(("See all", Route::Watch)),
            ));
        }
    }

    let home_rows: Vec<_> = rows.iter().filter(|r| !r.room).collect();
    let display_rows = if home_rows.is_empty() {
        rows.iter().collect::<Vec<_>>()
    } else {
        home_rows
    };

    for row_def in display_rows {
        let items = effective_catalog(state, &row_def.id);
        if items.is_empty() {
            continue;
        }
        let target_route = if row_def.id.contains("show") || row_def.kind == "series" {
            Some(("Browse Shows", Route::Shows))
        } else if row_def.id.contains("movie") || row_def.kind == "movie" {
            Some(("Browse Movies", Route::Movies))
        } else {
            None
        };
        shelves.push(poster_shelf(
            state,
            &format!("shelf-{}", row_def.id),
            &row_def.title,
            &items,
            scale,
            target_route,
        ));
    }

    let mut content = col().w_full().pb(48.0).gap(28.0);

    if let Some(hero) = hero_model {
        content = content.child(hero_banner(state, hero, scale));
    }

    if shelves.is_empty() {
        let server_connected = effective_jellyfin(state).is_some() || state.app_info.server;
        let (title, body, actions) = if !server_connected {
            (
                "Connect your Jellyfin server",
                "Sign in to browse your movies, shows, and watch progress.",
                vec![
                    Btn::primary("home-empty-signin", "Sign in to Jellyfin")
                        .on_press(|s: &mut AppState| s.navigate(Route::SignIn)),
                ],
            )
        } else {
            (
                "Your library is quiet",
                "Add movies or shows to your Jellyfin server and they will appear here.",
                vec![
                    Btn::secondary("home-empty-movies", "Browse Movies")
                        .on_press(|s: &mut AppState| s.navigate(Route::Movies)),
                ],
            )
        };
        content = content.child(
            el().w_full()
                .pt(80.0)
                .child(empty_state(title, Some(body), None, EmptyTone::Neutral, actions)),
        );
    } else {
        content = content.child(
            col()
                .w_full()
                .px(PAGE_GUTTER)
                .gap(28.0)
                .children(shelves),
        );
    }

    col()
        .key("cinema-home")
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(BG)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .scroll_fade(page_scroll_fade())
        .child(content)
        .amoled_page_scroll_bar()
}

fn pick_hero(
    state: &AppState,
    continue_watching: &[WatchEntry],
    rows: &[cinema_rpc::RowDef],
) -> Option<HeroContent> {
    let watch = effective_watch(state);
    if let Some(entry) = continue_watching.first() {
        let detail_id = entry
            .show_id
            .clone()
            .or_else(|| entry.id.clone())
            .unwrap_or_else(|| entry.pid.clone());
        let catalog_hit = find_catalog_card(state, &detail_id);
        let (show_title, ep_tail) = split_episode_title(&entry.title);
        let remaining = entry.position.as_ref().and_then(format_remaining_ms);
        let subtitle_line = match (ep_tail, remaining) {
            (Some(ep), Some(rem)) => Some(format!("{ep} · {rem}")),
            (Some(ep), None) => Some(ep.to_string()),
            (None, Some(rem)) => Some(rem),
            (None, None) => None,
        };
        let saved = watch
            .watchlist
            .iter()
            .any(|w| w.id.as_deref() == Some(detail_id.as_str()) || w.pid == detail_id);
        return Some(HeroContent {
            id: detail_id.clone(),
            play_id: entry.id.clone().unwrap_or(detail_id),
            show_id: entry.show_id.clone(),
            kind: entry
                .kind
                .clone()
                .or_else(|| catalog_hit.as_ref().map(|c| c.kind.clone()))
                .unwrap_or_else(|| "movie".into()),
            title: show_title.to_string(),
            kicker: "CONTINUE WATCHING".into(),
            subtitle_line,
            year: catalog_hit.as_ref().and_then(|c| c.year.clone()),
            runtime: catalog_hit.as_ref().and_then(|c| c.runtime.clone()),
            rating: catalog_hit.as_ref().and_then(|c| c.imdb_rating.clone()),
            genres: catalog_hit
                .as_ref()
                .map(|c| c.genres.clone())
                .unwrap_or_default(),
            overview: catalog_hit.as_ref().and_then(|c| c.description.clone()),
            backdrop: entry
                .background
                .clone()
                .or_else(|| catalog_hit.as_ref().and_then(|c| c.background.clone()))
                .or_else(|| entry.thumbnail.clone()),
            poster: entry
                .poster
                .clone()
                .or_else(|| catalog_hit.as_ref().and_then(|c| c.poster.clone())),
            resuming: true,
            progress: entry.position.as_ref().map(progress_fraction),
            saved,
            season: entry.season,
        });
    }

    for r in rows {
        let items = effective_catalog(state, &r.id);
        if let Some(card) = items.first() {
            let saved = watch
                .watchlist
                .iter()
                .any(|w| w.id.as_deref() == Some(card.id.as_str()) || w.pid == card.id);
            return Some(HeroContent {
                id: card.id.clone(),
                play_id: card.id.clone(),
                show_id: None,
                kind: card.kind.clone(),
                title: card.name.clone(),
                kicker: if card.kind == "series" {
                    "FEATURED SERIES".into()
                } else {
                    "FEATURED MOVIE".into()
                },
                subtitle_line: None,
                year: card.year.clone(),
                runtime: card.runtime.clone(),
                rating: card.imdb_rating.clone(),
                genres: card.genres.clone(),
                overview: card.description.clone(),
                backdrop: card.background.clone().or_else(|| card.poster.clone()),
                poster: card.poster.clone(),
                resuming: false,
                progress: None,
                saved,
                season: None,
            });
        }
    }
    None
}

fn hero_banner(state: &AppState, hero: HeroContent, scale: f32) -> El {
    let backdrop_img = resolve_art(state, hero.backdrop.as_deref(), ArtRoom::Browse, 1440.0, scale);
    let tint = title_accent_tint(&hero.title);

    let art_layer = if let Some(image) = backdrop_img {
        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .pixels_fit(image.pixels(), SurfaceFit::Fill)
    } else {
        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .linear_gradient(
                135.0,
                [
                    (0.0, hex(0x0c1524, 1.0)),
                    (0.45, tint),
                    (0.82, hex(0x070a10, 1.0)),
                    (1.0, BG),
                ],
            )
    };

    let bottom_scrim = el()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .linear_gradient(
            180.0,
            [
                (0.0, BG.alpha(0.18)),
                (0.42, BG.alpha(0.45)),
                (0.84, BG.alpha(0.92)),
                (1.0, BG),
            ],
        );

    let left_scrim = el()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .linear_gradient(
            90.0,
            [
                (0.0, BG.alpha(0.88)),
                (0.48, BG.alpha(0.46)),
                (0.78, BG.alpha(0.08)),
                (1.0, BG.alpha(0.0)),
            ],
        );

    let mut meta_items: Vec<El> = Vec::new();
    if let Some(ref y) = hero.year {
        meta_items.push(text(y.clone()).font(type_small()).color(fg_secondary()));
    }
    if let Some(ref rt) = hero.runtime {
        if !meta_items.is_empty() {
            meta_items.push(text("·").font(type_small()).color(fg_muted()));
        }
        meta_items.push(text(rt.clone()).font(type_small()).color(fg_secondary()));
    }
    if let Some(ref rating) = hero.rating {
        if !meta_items.is_empty() {
            meta_items.push(text("·").font(type_small()).color(fg_muted()));
        }
        meta_items.push(
            row()
                .gap(4.0)
                .center_y()
                .child(icon_star_filled(12.0, warn()))
                .child(text(rating.clone()).font(type_small()).color(FG)),
        );
    }
    for g in hero.genres.iter().take(3) {
        if !meta_items.is_empty() {
            meta_items.push(text("·").font(type_small()).color(fg_muted()));
        }
        meta_items.push(text(g.clone()).font(type_small()).color(fg_muted()));
    }

    let play_id = hero.play_id.clone();
    let play_title = hero.title.clone();
    let play_show_id = hero.show_id.clone();
    let resuming = hero.resuming;
    let details_id = hero.id.clone();
    let details_season = hero.season;
    let fav_id = hero.id.clone();
    let fav_title = hero.title.clone();
    let fav_kind = hero.kind.clone();
    let fav_poster = hero.poster.clone();
    let fav_next = !hero.saved;

    let mut kicker_row = row()
        .gap(10.0)
        .center_y()
        .child(hero_badge_pill(
            hero.kicker,
            if hero.resuming { accent() } else { FG },
        ));
    if let Some(ref sub) = hero.subtitle_line {
        kicker_row = kicker_row.child(text(sub.clone()).font(type_small()).color(fg_secondary()));
    }

    let mut body = col()
        .w_full()
        .max_w(640.0)
        .gap(12.0)
        .child(kicker_row)
        .child(
            text(hero.title.clone())
                .font(TextStyle::new(36.0, 680.0))
                .color(FG)
                .w_full()
                .wrap(),
        );

    if !meta_items.is_empty() {
        body = body.child(row().gap(8.0).center_y().flex_wrap().children(meta_items));
    }

    if let Some(ref overview) = hero.overview
        && !overview.is_empty()
    {
        body = body.child(
            text(overview.clone())
                .font(type_read())
                .color(fg_secondary())
                .w_full()
                .max_lines(2)
                .wrap(),
        );
    }

    if let Some(frac) = hero.progress
        && frac > 0.0
    {
        body = body.child(
            row()
                .w(280.0)
                .gap(10.0)
                .center_y()
                .child(el().grow(1.0).child(progress_bar_fill(frac)))
                .child(
                    text(format!("{}%", (frac * 100.0).round() as i32))
                        .font(type_label())
                        .color(fg_muted()),
                ),
        );
    }

    let actions = row()
        .mt(4.0)
        .gap(10.0)
        .center_y()
        .flex_wrap()
        .child(
            exo_play_button(
                "hero-play",
                if resuming { "Resume" } else { "Play" },
                Some(icon_play(15.0, PRIMARY_FG)),
            )
            .on_press(move |s: &mut AppState| {
                play_item(
                    s,
                    play_id.clone(),
                    resuming,
                    None,
                    play_title.clone(),
                    play_show_id.clone(),
                );
            }),
        )
        .child(
            adaptive_hero_button("hero-details", "Details", icon_info(15.0, FG), false)
                .on_press(move |s: &mut AppState| {
                    open_detail(s, details_id.clone(), details_season);
                }),
        )
        .child(
            adaptive_hero_button(
                "hero-watchlist",
                if hero.saved {
                    "In Watchlist"
                } else {
                    "Watchlist"
                },
                if hero.saved {
                    icon_bookmark_filled(15.0, accent())
                } else {
                    icon_bookmark(15.0, FG)
                },
                hero.saved,
            )
            .on_press(move |s: &mut AppState| {
                toggle_favorite(
                    s,
                    fav_id.clone(),
                    fav_title.clone(),
                    fav_kind.clone(),
                    fav_poster.clone(),
                    fav_next,
                );
            }),
        );

    body = body.child(actions);

    let mut right_art_card = None;
    if let Some(ref poster_url) = hero.poster
        && let Some(poster_img) = resolve_art(state, Some(poster_url), ArtRoom::Browse, 340.0, scale)
    {
        right_art_card = Some(
            el().w(148.0)
                .h(222.0)
                .radius(14.0)
                .continuous_corners()
                .clip_rounded(14.0)
                .border(1.0, card_border())
                .pixels_fit(poster_img.pixels(), SurfaceFit::Fill),
        );
    }

    el().key("home-hero")
        .w_full()
        .h(348.0)
        .clip_rounded(0.0)
        .fill(BG)
        .border_sides([0.0, 0.0, 1.0, 0.0], hairline())
        .child(art_layer)
        .child(bottom_scrim)
        .child(left_scrim)
        .child(
            row()
                .pin(
                    Some(PAGE_GUTTER + 8.0),
                    Some(28.0),
                    Some(PAGE_GUTTER + 8.0),
                    Some(28.0),
                )
                .items_end()
                .justify_between()
                .gap(24.0)
                .child(body)
                .children(right_art_card),
        )
}

fn shelf_header(title: &str, count: usize, action: Option<(&'static str, Route)>) -> El {
    let mut left = row()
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
        );
    left = left.grow(1.0).min_w(0.0);

    let mut header = row()
        .w_full()
        .justify_between()
        .center_y()
        .gap(12.0)
        .child(left);

    if let Some((label, route)) = action {
        header = header.child(
            Btn::quiet(format!("shelf-act-{title}"), label)
                .compact()
                .icon(icon_chevron_right(13.0, fg_muted()))
                .on_press(move |s: &mut AppState| s.navigate(route.clone())),
        );
    }
    header
}

fn watch_shelf(
    state: &AppState,
    key: &str,
    title: &str,
    items: &[WatchEntry],
    scale: f32,
    is_airing: bool,
    action: Option<(&'static str, Route)>,
) -> El {
    let cards: Vec<El> = items
        .iter()
        .enumerate()
        .map(|(i, entry)| {
            wide_watch_card(
                state,
                entry,
                format!("{key}-card-{i}"),
                292.0,
                scale,
                is_airing,
            )
        })
        .collect();

    col()
        .key(key.to_string())
        .w_full()
        .gap(12.0)
        .child(shelf_header(title, items.len(), action))
        .child(
            row()
                .key(format!("{key}-rail"))
                .w_full()
                .gap(14.0)
                .pb(10.0)
                .scroll_x()
                .scroll_edge_fade(24.0)
                .children(cards)
                .amoled_scroll_bar_horizontal(),
        )
}

fn poster_shelf(
    state: &AppState,
    key: &str,
    title: &str,
    items: &[CatalogCard],
    scale: f32,
    action: Option<(&'static str, Route)>,
) -> El {
    let cards: Vec<El> = items
        .iter()
        .enumerate()
        .map(|(i, card)| poster_card(state, card, format!("{key}-poster-{i}"), 164.0, scale))
        .collect();

    col()
        .key(key.to_string())
        .w_full()
        .gap(12.0)
        .child(shelf_header(title, items.len(), action))
        .child(
            row()
                .key(format!("{key}-rail"))
                .w_full()
                .gap(14.0)
                .pb(10.0)
                .scroll_x()
                .scroll_edge_fade(24.0)
                .children(cards)
                .amoled_scroll_bar_horizontal(),
        )
}
