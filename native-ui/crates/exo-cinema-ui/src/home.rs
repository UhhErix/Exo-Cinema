use crate::shared_hero::{Hero, hero_button};
use crate::shared_layout::{SECTION_GAP, SHELF_RISE, content_w, hero_h};
use crate::shared_shelf::{
    poster_rail, poster_shelf, see_all, shelf_rail, skeleton_poster_tile, wide_shelf,
};
use crate::shell::{
    effective_catalog, effective_jellyfin, effective_library_state, effective_rows,
    effective_watch, find_catalog_card, find_catalog_cards, format_remaining_ms, open_detail,
    play_item, progress_fraction, retry_live_library, split_episode_title, toggle_favorite,
};
use crate::state::{AppState, Route};
use cinema_rpc::{CatalogCard, WatchData, WatchEntry};
use exo_kit::{
    BG, Btn, EmptyState, ExoScrollBar, FG, PAGE_BOTTOM, PRIMARY_FG, SHELF_HEAD_TO_CONTENT,
    SPACE_16, SPACE_32, Skeleton, TOP_BAR_H, icon_bookmark, icon_bookmark_filled, icon_info,
    icon_play, room_gutter, room_scroll_fade,
};
use rune::{Cx, El, ScrollSpec, col, el, row};
use std::sync::Arc;

pub fn view(state: &AppState, cx: &mut Cx<AppState>) -> El {
    let _ = cx;
    let w = state.window_width;
    let h = state.window_height;
    let watch = effective_watch(state);
    let rows = effective_rows(state);
    let row_items: Vec<Arc<Vec<CatalogCard>>> = rows
        .iter()
        .map(|r| effective_catalog(state, &r.kind, &r.id))
        .collect();
    let nothing_yet = watch.continue_watching.is_empty()
        && watch.next_up.is_empty()
        && watch.airing.is_empty()
        && watch.watchlist.is_empty()
        && row_items.iter().all(|items| items.is_empty());
    let (loading, error) = effective_library_state(state);
    if nothing_yet && loading {
        return loading_skeleton(state);
    }
    let failed = !loading && error.is_some();
    if nothing_yet && failed && (state.app_info.server || effective_jellyfin(state).is_some()) {
        return col()
            .key("cinema-home")
            .w_full()
            .h_full()
            .px(room_gutter(w))
            .pt(TOP_BAR_H)
            .justify_center()
            .items_center()
            .child(empty_home(state, failed).max_w(184.0).items_center());
    }
    let hero_model = pick_hero(state, &watch, &row_items);
    if let Some(hero) = &hero_model
        && state.rpc.is_some()
        && let Ok(mut g) = crate::shell::live_store().lock()
        && g.from_snapshot
        && g.hero_id.as_deref() != Some(hero.id.as_str())
    {
        g.hero_id = Some(hero.id.clone());
    }
    if !nothing_yet {
        crate::shell::content_frame(state);
    }
    let g = room_gutter(w);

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
        let watchlist_slice: Vec<&WatchEntry> = watch.watchlist.iter().take(24).collect();
        let ids: Vec<&str> = watchlist_slice
            .iter()
            .filter_map(|entry| entry.show_id.as_deref().or(entry.id.as_deref()))
            .collect();
        let mut catalog_cards = find_catalog_cards(state, &ids);
        let cards: Vec<CatalogCard> = watchlist_slice
            .into_iter()
            .filter_map(|entry| {
                let id = entry.show_id.clone().or_else(|| entry.id.clone())?;
                if let Some(card) = catalog_cards.remove(&id) {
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

    let has_home_rows = rows.iter().any(|r| !r.room);
    for (row_def, items) in rows.iter().zip(row_items.iter()) {
        if has_home_rows && row_def.room {
            continue;
        }
        if items.is_empty() {
            continue;
        }
        let room_kind = row_def
            .id
            .strip_prefix("latest/")
            .and_then(|folder| {
                let mut rooms = rows
                    .iter()
                    .filter(|r| r.room && r.id.strip_prefix("library/") == Some(folder));
                let first = rooms.next()?;
                rooms.next().is_none().then_some(first.kind.as_str())
            })
            .unwrap_or(&row_def.kind);
        let room = match room_kind {
            "movie" => Some(Route::Movies),
            "series" => Some(Route::Shows),
            _ if row_def.id.contains("show") => Some(Route::Shows),
            _ if row_def.id.contains("movie") => Some(Route::Movies),
            _ => None,
        };
        let key = format!("shelf-{}", row_def.id);
        let action = room.map(|route| see_all(&key, "See all", route));
        shelves.push(poster_shelf(state, &key, &row_def.title, items, w, action));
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
        .scroll_margin(exo_kit::TOP_BAR_ROOM_INSET)
        .scroll_fade(room_scroll_fade());

    page = page.child(
        col().w_full().pb(PAGE_BOTTOM).child(hero_block).child(
            col()
                .w_full()
                .px(g)
                .mt(-crate::shared_layout::SHELF_RISE)
                .gap(SECTION_GAP)
                .children(shelves),
        ),
    );

    if empty {
        page = page.child(
            col()
                .w_full()
                .px(g)
                .py(SPACE_32)
                .child(empty_home(state, failed)),
        );
    }

    page.exo_page_scroll_bar()
}

fn empty_home(state: &AppState, failed: bool) -> El {
    if failed {
        let title = "Library unavailable";
        return EmptyState::new(title, "Check the server is online.")
            .key("home-library-error")
            .error(true)
            .action(Btn::primary("home-empty-retry", "Try again").on_press(retry_live_library))
            .build()
            .role("status")
            .label(title);
    }
    let server = effective_jellyfin(state).is_some() || state.app_info.server;
    if !server {
        return EmptyState::new(
            "No server yet",
            "Sign in to your Jellyfin server to see your films and shows.",
        )
        .action(
            Btn::primary("home-empty-signin", "Sign in")
                .on_press(|s: &mut AppState| s.navigate(Route::SignIn)),
        )
        .build();
    }
    EmptyState::new(
        "Nothing here yet",
        "Your library arrives as soon as the server has something in it.",
    )
    .action(
        Btn::primary("home-empty-movies", "Browse movies")
            .on_press(|s: &mut AppState| s.navigate(Route::Movies)),
    )
    .action(
        Btn::quiet("home-empty-shows", "Browse shows")
            .on_press(|s: &mut AppState| s.navigate(Route::Shows)),
    )
    .build()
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
                .answer(state.answers.get(&format!("play:{play_id}")))
                .hero()
                .icon(icon_play(exo_kit::BtnSize::Hero.icon_size(), PRIMARY_FG))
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
        .action(hero_button(
            state,
            true,
            Btn::quiet("hero-details", "Details")
                .hero()
                .icon(icon_info(18.0, FG)),
            move |s: &mut AppState| {
                open_detail(s, details_id.clone(), details_season);
            },
        ))
        .action(hero_button(
            state,
            true,
            Btn::quiet(
                saved_key,
                if saved {
                    "In Up Next"
                } else {
                    "Add to Up Next"
                },
            )
            .answer(state.answers.get(&format!("save:{fav_id}")))
            .hero()
            .icon(if saved {
                icon_bookmark_filled(18.0, FG)
            } else {
                icon_bookmark(18.0, FG)
            }),
            move |s: &mut AppState| {
                toggle_favorite(
                    s,
                    fav_id.clone(),
                    fav_title.clone(),
                    fav_kind.clone(),
                    fav_poster.clone(),
                    fav_next,
                );
            },
        ))
        .build(state, w, state.window_height)
}

fn pick_hero(
    state: &AppState,
    watch: &WatchData,
    row_items: &[Arc<Vec<CatalogCard>>],
) -> Option<HeroModel> {
    let continue_watching = &watch.continue_watching;
    let pinned = if state.rpc.is_some() {
        crate::shell::live_store()
            .lock()
            .ok()
            .and_then(|g| g.hero_id.clone())
    } else {
        None
    };
    let pinned_card = pinned
        .as_deref()
        .and_then(|id| find_catalog_card(state, id));
    let pinned_entry = pinned.as_ref().and_then(|id| {
        continue_watching
            .iter()
            .find(|e| e.show_id.as_ref().or(e.id.as_ref()).unwrap_or(&e.pid) == id)
    });
    if let Some(entry) =
        pinned_entry.or_else(|| continue_watching.first().filter(|_| pinned_card.is_none()))
    {
        let detail_id = entry
            .show_id
            .clone()
            .or_else(|| entry.id.clone())
            .unwrap_or_else(|| entry.pid.clone());
        let catalog_hit = find_catalog_card(state, &detail_id);
        let (show_title, ep_tail) = split_episode_title(&entry.title);
        let remaining = entry.position.as_ref().and_then(format_remaining_ms);
        let progress = entry
            .position
            .as_ref()
            .map(|p| (progress_fraction(p), remaining.clone().unwrap_or_default()));
        let progress_shows_remaining = progress
            .as_ref()
            .is_some_and(|(frac, note)| *frac > 0.0 && !note.is_empty());
        let subtitle = if progress_shows_remaining {
            ep_tail.map(str::to_string)
        } else {
            match (ep_tail, remaining.clone()) {
                (Some(ep), Some(rem)) => Some(format!("{ep} · {rem}")),
                (Some(ep), None) => Some(ep.to_string()),
                (None, Some(rem)) => Some(rem),
                (None, None) => None,
            }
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

    for items in row_items {
        if let Some(card) = pinned_card.as_ref().or_else(|| items.first()) {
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
    let g = room_gutter(w);
    let hero = hero_h(w, state.window_height);
    let tile = crate::shared_layout::poster_w(w);
    let count = crate::shared_layout::columns(content_w(w), tile, SPACE_16).min(16);
    let rail = poster_rail(tile);
    let mut shelves: Vec<El> = Vec::new();
    for s in 0..2 {
        let shelf_key = format!("skeleton-shelf-{s}");
        let tiles: Vec<El> = (0..count)
            .map(|i| skeleton_poster_tile(format!("skeleton-{s}-{i}"), tile))
            .collect();
        shelves.push(
            col()
                .key(shelf_key.clone())
                .w_full()
                .gap(SHELF_HEAD_TO_CONTENT)
                .child(
                    row()
                        .key(format!("{shelf_key}-head"))
                        .w_full()
                        .h(28.0)
                        .center_y()
                        .child(Skeleton::line((tile * 1.6).min(160.0))),
                )
                .child(
                    shelf_rail(state, &shelf_key, tiles, rail)
                        .inert()
                        .a11y_hidden(),
                ),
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
        .scroll_margin(exo_kit::TOP_BAR_ROOM_INSET)
        .scroll_fade(room_scroll_fade())
        .child(
            col()
                .w_full()
                .pb(PAGE_BOTTOM)
                .child(Skeleton::fill_rect(hero, 0.0).key("home-skeleton-hero"))
                .child(
                    col()
                        .w_full()
                        .px(g)
                        .mt(-SHELF_RISE)
                        .gap(SECTION_GAP)
                        .children(shelves),
                ),
        )
        .exo_page_scroll_bar()
}
