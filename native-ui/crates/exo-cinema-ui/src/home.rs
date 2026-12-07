use crate::shared_hero::Hero;
use crate::shared_layout::{SECTION_GAP, content_w, gutter, hero_h, page_shell};
use crate::shared_shelf::{poster_shelf, see_all, wide_shelf};
use crate::shell::{
    effective_catalog, effective_jellyfin, effective_rows, effective_watch, find_catalog_card,
    format_remaining_ms, open_detail, play_item, progress_fraction, split_episode_title,
    toggle_favorite,
};
use crate::state::{AppState, Route};
use cinema_rpc::{CatalogCard, WatchEntry};
use exo_kit::{
    BG, Btn, EmptyTone, ExoScrollBar, FG, PAGE_BOTTOM, PRIMARY_FG, empty_state, icon_bookmark,
    icon_bookmark_filled, icon_info, icon_play, page_scroll_fade,
};
use rune::{Cx, El, ScrollSpec, col, el, row};

pub fn view(state: &AppState, cx: &mut Cx<AppState>) -> El {
    let _ = cx;
    let w = state.window_width;
    let h = state.window_height;
    let watch = effective_watch(state);
    let rows = effective_rows(state);
    let nothing_yet = watch.continue_watching.is_empty()
        && watch.next_up.is_empty()
        && watch.airing.is_empty()
        && watch.watchlist.is_empty()
        && rows
            .iter()
            .all(|r| effective_catalog(state, &r.id).is_empty());
    if state.library.loading && nothing_yet && state.library.error.is_none() {
        return loading_skeleton(state);
    }
    let hero_model = pick_hero(state, &watch.continue_watching, &rows);
    let g = gutter(w);

    let mut shelves: Vec<El> = Vec::new();

    if !watch.continue_watching.is_empty() {
        let action = see_all("shelf-continue", "See all", Route::Watch);
        shelves.push(wide_shelf(
            state,
            "shelf-continue",
            "Up Next",
            &watch.continue_watching,
            w,
            false,
            Some(action),
        ));
    }

    if !watch.next_up.is_empty() {
        shelves.push(wide_shelf(
            state,
            "shelf-next-up",
            "Next episodes",
            &watch.next_up,
            w,
            false,
            None,
        ));
    }

    if !watch.airing.is_empty() {
        shelves.push(wide_shelf(
            state,
            "shelf-airing",
            "Airing soon",
            &watch.airing,
            w,
            true,
            None,
        ));
    }

    if !watch.watchlist.is_empty() {
        let cards: Vec<CatalogCard> = watch
            .watchlist
            .iter()
            .take(24)
            .filter_map(|entry| {
                let id = entry.show_id.clone().or_else(|| entry.id.clone())?;
                if let Some(card) = find_catalog_card(state, &id) {
                    return Some(card);
                }
                Some(CatalogCard {
                    id,
                    kind: entry.kind.clone().unwrap_or_else(|| "movie".into()),
                    name: entry.title.clone(),
                    poster: entry.poster.clone(),
                    background: entry.background.clone(),
                    ..Default::default()
                })
            })
            .collect();
        if !cards.is_empty() {
            shelves.push(poster_shelf(
                state,
                "shelf-watchlist",
                "In Up Next",
                &cards,
                w,
                Some(see_all("shelf-watchlist", "See all", Route::Watch)),
            ));
        }
    }

    let home_rows: Vec<_> = rows.iter().filter(|r| !r.room).collect();
    let display_rows: Vec<_> = if home_rows.is_empty() {
        rows.iter().collect()
    } else {
        home_rows
    };

    for row_def in display_rows {
        let items = effective_catalog(state, &row_def.id);
        if items.is_empty() {
            continue;
        }
        let action = if row_def.id.contains("show") || row_def.kind == "series" {
            Some(see_all(
                &format!("shelf-{}", row_def.id),
                "See all",
                Route::Shows,
            ))
        } else if row_def.id.contains("movie") || row_def.kind == "movie" {
            Some(see_all(
                &format!("shelf-{}", row_def.id),
                "See all",
                Route::Movies,
            ))
        } else {
            None
        };
        shelves.push(poster_shelf(
            state,
            &format!("shelf-{}", row_def.id),
            &row_def.title,
            &items,
            w,
            action,
        ));
    }

    let hero_block = hero_for(state, hero_model, w, h);
    let empty = shelves.is_empty();

    let mut page = col()
        .key("cinema-home")
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(BG)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .scroll_fade(page_scroll_fade());

    page = page.child(
        col()
            .w_full()
            .pb(PAGE_BOTTOM)
            .child(hero_block)
            .child(
                col()
                    .w_full()
                    .px(g)
                    .mt(-crate::shared_layout::SHELF_RISE)
                    .gap(SECTION_GAP)
                    .children(shelves),
            ),
    );

    if empty {
        page = page.child(col().w_full().px(g).py(40.0).child(empty_home(state)));
    }

    page.exo_page_scroll_bar()
}

fn empty_home(state: &AppState) -> El {
    let server = effective_jellyfin(state).is_some() || state.app_info.server;
    if !server {
        return empty_state(
            "No server yet",
            Some("Sign in to your Jellyfin server to see your films and shows."),
            None,
            EmptyTone::Neutral,
            vec![
                Btn::primary("home-empty-signin", "Sign in")
                    .on_press(|s: &mut AppState| s.navigate(Route::SignIn)),
            ],
        );
    }
    empty_state(
        "Nothing here yet",
        Some("Your library arrives as soon as the server has something in it."),
        None,
        EmptyTone::Neutral,
        vec![
            Btn::quiet("home-empty-movies", "Browse movies")
                .on_press(|s: &mut AppState| s.navigate(Route::Movies)),
            Btn::quiet("home-empty-shows", "Browse shows")
                .on_press(|s: &mut AppState| s.navigate(Route::Shows)),
        ],
    )
}

struct HeroModel {
    id: String,
    play_id: String,
    show_id: Option<String>,
    title: String,
    logo: Option<String>,
    kicker: Option<String>,
    subtitle: Option<String>,
    meta: Vec<String>,
    badges: Vec<String>,
    overview: Option<String>,
    progress: Option<(f32, String)>,
    backdrop: Option<String>,
    saved: bool,
    kind: String,
    poster: Option<String>,
    resuming: bool,
    season: Option<i32>,
}

fn hero_for(state: &AppState, hero: Option<HeroModel>, w: f32, _h: f32) -> El {
    let Some(hero) = hero else {
        return el()
            .key("home-hero")
            .w_full()
            .h((w * 0.16).clamp(90.0, 200.0));
    };
    let play_id = hero.play_id.clone();
    let play_title = hero.title.clone();
    let play_show = hero.show_id.clone();
    let resuming = hero.resuming;
    let details_id = hero.id.clone();
    let details_season = hero.season;
    let fav_id = hero.id.clone();
    let fav_title = hero.title.clone();
    let fav_kind = hero.kind.clone();
    let fav_poster = hero.poster.clone();
    let fav_next = !hero.saved;
    let saved = hero.saved;
    let saved_key = "hero-watchlist";

    Hero::new("home-hero", hero.title)
        .logo(hero.logo)
        .kicker(hero.kicker)
        .subtitle(hero.subtitle)
        .meta(hero.meta)
        .badges(hero.badges)
        .overview(hero.overview)
        .progress(
            hero.progress.as_ref().map(|(f, _)| *f),
            hero.progress.as_ref().map(|(_, n)| n.clone()),
        )
        .backdrop(hero.backdrop)
        .action(
            Btn::primary("hero-play", if resuming { "Resume" } else { "Play" })
                .hero()
                .icon(icon_play(15.0, PRIMARY_FG))
                .on_press(move |s: &mut AppState| {
                    play_item(
                        s,
                        play_id.clone(),
                        resuming,
                        None,
                        play_title.clone(),
                        play_show.clone(),
                    );
                }),
        )
        .action(
            Btn::quiet("hero-details", "Details")
                .hero()
                .icon(icon_info(15.0, FG))
                .on_press(move |s: &mut AppState| {
                    open_detail(s, details_id.clone(), details_season);
                }),
        )
        .action(
            Btn::quiet(
                saved_key,
                if saved {
                    "In Up Next"
                } else {
                    "Add to Up Next"
                },
            )
            .hero()
            .icon(if saved {
                icon_bookmark_filled(15.0, FG)
            } else {
                icon_bookmark(15.0, FG)
            })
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
        )
        .build(state, w, state.window_height)
}

fn pick_hero(
    state: &AppState,
    continue_watching: &[WatchEntry],
    rows: &[cinema_rpc::RowDef],
) -> Option<HeroModel> {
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
        let subtitle = match (ep_tail, remaining.clone()) {
            (Some(ep), Some(rem)) => Some(format!("{ep} · {rem}")),
            (Some(ep), None) => Some(ep.to_string()),
            (None, Some(rem)) => Some(rem),
            (None, None) => None,
        };
        let saved = watch
            .watchlist
            .iter()
            .any(|we| we.id.as_deref() == Some(detail_id.as_str()) || we.pid == detail_id);
        let mut meta: Vec<String> = Vec::new();
        if let Some(card) = catalog_hit.as_ref() {
            if let Some(ref y) = card.year
                && !y.is_empty()
            {
                meta.push(y.clone());
            }
            if let Some(ref r) = card.runtime
                && !r.is_empty()
            {
                meta.push(r.clone());
            }
            if let Some(ref g) = card.imdb_rating
                && !g.is_empty()
            {
                meta.push(format!("{g} rating"));
            }
            if let Some(g) = card.genres.first() {
                meta.push(g.clone());
            }
        }
        let progress = entry
            .position
            .as_ref()
            .map(|p| (progress_fraction(p), remaining.clone().unwrap_or_default()));
        return Some(HeroModel {
            id: detail_id.clone(),
            play_id: entry.id.clone().unwrap_or(detail_id),
            show_id: entry.show_id.clone(),
            title: show_title.to_string(),
            logo: entry
                .logo
                .clone()
                .or_else(|| catalog_hit.as_ref().and_then(|c| c.logo.clone())),
            kicker: Some("Continue watching".into()),
            subtitle,
            meta,
            badges: catalog_hit
                .as_ref()
                .map(|c| c.badges.clone())
                .unwrap_or_default(),
            overview: catalog_hit.as_ref().and_then(|c| c.description.clone()),
            progress,
            backdrop: entry
                .background
                .clone()
                .or_else(|| catalog_hit.as_ref().and_then(|c| c.background.clone()))
                .or_else(|| entry.thumbnail.clone()),
            saved,
            kind: entry
                .kind
                .clone()
                .or_else(|| catalog_hit.as_ref().map(|c| c.kind.clone()))
                .unwrap_or_else(|| "movie".into()),
            poster: entry
                .poster
                .clone()
                .or_else(|| catalog_hit.as_ref().and_then(|c| c.poster.clone())),
            resuming: true,
            season: entry.season,
        });
    }

    for r in rows {
        let items = effective_catalog(state, &r.id);
        if let Some(card) = items.first() {
            let saved = watch
                .watchlist
                .iter()
                .any(|we| we.id.as_deref() == Some(card.id.as_str()) || we.pid == card.id);
            let mut meta: Vec<String> = Vec::new();
            if let Some(ref y) = card.year
                && !y.is_empty()
            {
                meta.push(y.clone());
            }
            if let Some(ref rt) = card.runtime
                && !rt.is_empty()
            {
                meta.push(rt.clone());
            }
            if let Some(ref g) = card.imdb_rating
                && !g.is_empty()
            {
                meta.push(format!("{g} rating"));
            }
            for genre in card.genres.iter().take(2) {
                meta.push(genre.clone());
            }
            return Some(HeroModel {
                id: card.id.clone(),
                play_id: card.id.clone(),
                show_id: None,
                title: card.name.clone(),
                logo: card.logo.clone(),
                kicker: Some(if card.kind == "series" {
                    "Featured series".into()
                } else {
                    "Featured movie".into()
                }),
                subtitle: None,
                meta,
                badges: card.badges.clone(),
                overview: card.description.clone(),
                progress: None,
                backdrop: card.background.clone().or_else(|| card.poster.clone()),
                saved,
                kind: card.kind.clone(),
                poster: card.poster.clone(),
                resuming: false,
                season: None,
            });
        }
    }
    None
}

pub fn loading_skeleton(state: &AppState) -> El {
    let w = state.window_width;
    let g = gutter(w);
    let hero = hero_h(w, state.window_height);
    let tile = crate::shared_layout::poster_w(w);
    let mut shelves: Vec<El> = Vec::new();
    let count = crate::shared_layout::columns(content_w(w), tile, 16.0).min(9);
    for s in 0..2 {
        let mut tiles: Vec<El> = Vec::new();
        for i in 0..count {
            tiles.push(
                col()
                    .key(format!("skeleton-{s}-{i}"))
                    .w(tile)
                    .gap(8.0)
                    .child(
                        el().w(tile)
                            .h(tile * 1.5)
                            .radius(12.0)
                            .fill(exo_kit::placeholder_fill()),
                    )
                    .child(
                        el().w(tile * 0.7)
                            .h(10.0)
                            .radius(3.0)
                            .fill(exo_kit::placeholder_fill()),
                    ),
            );
        }
        shelves.push(
            col()
                .w_full()
                .gap(12.0)
                .child(
                    el().w((tile * 1.6).min(160.0))
                        .h(12.0)
                        .radius(3.0)
                        .fill(exo_kit::placeholder_fill()),
                )
                .child(row().w_full().gap(16.0).children(tiles)),
        );
    }
    page_shell(
        "cinema-home",
        vec![
            el().key("home-skeleton-hero")
                .w_full()
                .h(hero)
                .fill(exo_kit::placeholder_fill()),
            col().w_full().gap(SECTION_GAP).children(shelves),
        ],
        w,
        state.window_height,
    )
    .child(el().pin(Some(g), None, Some(g), Some(24.0)).h(0.0))
}
