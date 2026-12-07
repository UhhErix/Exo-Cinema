use crate::image_cache::ArtRoom;
use crate::shared_art::{art_layer, framed};
use crate::shared_layout::{
    GRID_GAP_X, HIT_MIN, READ_MAX, SECTION_HEAD_GAP, cast_w, episode_cols, poster_w, section_head,
    wide_w,
};
use crate::shell::{
    episode_code, format_elapsed_ms, format_remaining_ms, open_detail, progress_fraction,
    split_episode_title,
};
use crate::state::AppState;
use crate::shared_layout::rail;
use cinema_rpc::{CatalogCard, EpisodeItem, PersonCard, WatchEntry};
use exo_kit::{
    BG, Btn, CoverTile, FG, FOCUS_RING_OFFSET, FOCUS_RING_WIDTH, Lift, MOTION_IN, MOTION_OUT,
    PRIMARY_FG, RADIUS_COVER, RADIUS_PILL, RADIUS_SMALL, chip_on_glass,
    fg_on_art, fg_secondary, fg_tertiary, focus_ring_color, good, hover_fill, icon_check, icon_play,
    on_art_fill, pressed_fill, progress_bar_fill, section_action, type_control, type_detail,
    type_label, type_mono,
};
use rune::{Cursor, El, col, el, row, text};

pub fn chip(words: impl Into<String>, over_art: bool) -> El {
    text(words.into())
        .font(type_label())
        .color(if over_art { FG } else { fg_secondary() })
        .px(8.0)
        .py(3.0)
        .radius(RADIUS_SMALL)
        .fill(if over_art {
            on_art_fill()
        } else {
            chip_on_glass()
        })
        .h(22.0)
}

pub fn chips_row(items: Vec<El>) -> El {
    row().gap(6.0).center_y().flex_wrap().children(items)
}

pub fn meta_line(words: String, over_art: bool) -> El {
    text(words)
        .font(type_label())
        .color(if over_art { fg_on_art() } else { fg_tertiary() })
        .min_w(0.0)
        .truncate()
        .help(String::new())
}

fn caption(title: String, meta: Option<String>, width: f32, key: &str) -> El {
    let mut c = col()
        .w_full()
        .gap(2.0)
        .px(2.0)
        .child(
        text(title.clone())
            .key(format!("{key}-caption"))
            .font(type_control())
            .color(FG)
            .w_full()
            .max_w(width)
            .truncate()
            .help(title),
    );
    if let Some(meta) = meta.filter(|m| !m.is_empty()) {
        c = c.child(
            text(meta.clone())
                .key(format!("{key}-meta"))
                .font(type_label())
                .color(fg_tertiary())
                .w_full()
                .max_w(width)
                .truncate()
                .help(meta),
        );
    }
    c
}

pub fn card_meta(card: &CatalogCard) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    if let Some(ref y) = card.year
        && !y.is_empty()
    {
        parts.push(y.clone());
    }
    if let Some(ref r) = card.runtime
        && !r.is_empty()
    {
        parts.push(r.clone());
    }
    if let Some(ref g) = card.imdb_rating
        && !g.is_empty()
    {
        parts.push(format!("{g} rating"));
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" · "))
    }
}

pub fn poster_tile(state: &AppState, card: &CatalogCard, key: String, w: f32) -> El {
    let h = (w * 1.5).round();
    let art = art_layer(
        state,
        card.poster.as_deref(),
        ArtRoom::Browse,
        h * 1.25,
        1.0,
        RADIUS_COVER,
        w,
        h,
    );
    let cover = CoverTile::new(format!("{key}-cover"), card.name.clone(), art)
        .width(w)
        .ratio(h / w)
        .lift(Lift::Grid)
        .hover_ring(true)
        .veil(false)
        .build_with(|surface| surface.inert().a11y_hidden());
    let tooltip = match card.year.as_deref() {
        Some(y) if !y.is_empty() => format!("{} ({})", card.name, y),
        _ => card.name.clone(),
    };
    let open_id = card.id.clone();
    let meta = card_meta(card);
    col()
        .key(key.clone())
        .role("button")
        .label(tooltip.clone())
        .help(tooltip)
        .w(w)
        .gap(8.0)
        .padding(4.0)
        .radius(RADIUS_COVER + 4.0)
        .continuous_corners()
        .fill(BG)
        .hover(hover_fill())
        .press(pressed_fill())
        .hover_motion(MOTION_IN, MOTION_OUT)
        .hit()
        .focusable(true)
        .focus_ring(FOCUS_RING_WIDTH, FOCUS_RING_OFFSET, focus_ring_color())
        .cursor(Cursor::Pointer)
        .press_on_down()
        .press_scale(0.985)
        .motion(MOTION_OUT)
        .on_press(move |s: &mut AppState| open_detail(s, open_id.clone(), None))
        .child(cover)
        .child(caption(card.name.clone(), meta, w - 8.0, &key))
}

pub fn wide_tile(state: &AppState, entry: &WatchEntry, key: String, w: f32, airing: bool) -> El {
    let h = (w * 9.0 / 16.0).round();
    let art_url = entry
        .thumbnail
        .as_deref()
        .or(entry.background.as_deref())
        .or(entry.poster.as_deref());
    let art = art_layer(
        state,
        art_url,
        ArtRoom::Browse,
        w * 1.25,
        1.0,
        RADIUS_COVER,
        w,
        h,
    );
    let (show_name, ep_tail) = split_episode_title(&entry.title);
    let mut surface = el()
        .w(w)
        .h(h)
        .radius(RADIUS_COVER)
        .continuous_corners()
        .clip_rounded(RADIUS_COVER)
        .child(framed(art, RADIUS_COVER));
    if let Some(ref pos) = entry.position {
        let frac = progress_fraction(pos);
        if frac > 0.0 {
            surface = surface.child(
                col()
                    .pin(Some(10.0), None, Some(10.0), Some(10.0))
                    .child(progress_bar_fill(frac)),
            );
        }
    }
    let badge = if airing {
        entry
            .air_day
            .clone()
            .filter(|d| !d.is_empty())
            .map(|d| format!("{d}"))
    } else if entry.position.is_some() {
        Some(String::new())
    } else {
        None
    };
    if let Some(words) = badge {
        surface = surface.child(
            row()
                .pin(None, Some(10.0), Some(10.0), None)
                .h(24.0)
                .px(8.0)
                .center_y()
                .radius(RADIUS_PILL)
                .fill(on_art_fill())
                .child(if words.is_empty() {
                    icon_play(12.0, FG)
                } else {
                    text(words).font(type_label()).color(FG)
                }),
        );
    }
    let subtitle = if airing {
        let mut parts = Vec::new();
        if let (Some(s), Some(e)) = (entry.season, entry.episode) {
            parts.push(episode_code(s, e));
        }
        if let Some(ref d) = entry.air_day {
            let mut when = d.clone();
            if let Some(ref t) = entry.air_time {
                when.push(' ');
                when.push_str(t);
            }
            parts.push(when);
        }
        parts.join(" · ")
    } else if let (Some(s), Some(e)) = (entry.season, entry.episode) {
        let mut parts = vec![episode_code(s, e)];
        if let Some(tail) = ep_tail {
            let cleaned = tail.trim_start_matches(&episode_code(s, e)).trim();
            if !cleaned.is_empty() {
                parts.push(cleaned.to_string());
            }
        }
        if let Some(ref pos) = entry.position
            && let Some(left) = format_remaining_ms(pos)
        {
            parts.push(left);
        }
        parts.join(" · ")
    } else if let Some(ref pos) = entry.position
        && let Some(left) = format_remaining_ms(pos)
    {
        left
    } else if entry.kind.as_deref() == Some("series") {
        "Up next".into()
    } else {
        "Continue".into()
    };

    let target_id = entry
        .show_id
        .clone()
        .or_else(|| entry.id.clone())
        .unwrap_or_else(|| entry.pid.clone());
    let season = entry.season;
    let name = show_name.to_string();
    col()
        .key(key.clone())
        .role("button")
        .label(entry.title.clone())
        .help(entry.title.clone())
        .w(w)
        .gap(8.0)
        .padding(4.0)
        .radius(RADIUS_COVER + 4.0)
        .continuous_corners()
        .fill(BG)
        .hover(hover_fill())
        .press(pressed_fill())
        .hover_motion(MOTION_IN, MOTION_OUT)
        .hit()
        .focusable(true)
        .focus_ring(FOCUS_RING_WIDTH, FOCUS_RING_OFFSET, focus_ring_color())
        .cursor(Cursor::Pointer)
        .press_on_down()
        .press_scale(0.985)
        .motion(MOTION_OUT)
        .on_press(move |s: &mut AppState| open_detail(s, target_id.clone(), season))
        .child(surface)
        .child(caption(name, Some(subtitle), w - 8.0, &key))
}

pub fn poster_shelf(
    state: &AppState,
    key: &str,
    title: &str,
    cards: &[CatalogCard],
    w: f32,
    action: Option<El>,
) -> El {
    let tile = poster_w(w);
    let mut tiles: Vec<El> = Vec::new();
    for (i, card) in cards.iter().enumerate() {
        tiles.push(poster_tile(state, card, format!("{key}-{i}"), tile));
    }
    col()
        .key(key.to_string())
        .w_full()
        .gap(SECTION_HEAD_GAP)
        .child(section_head(key, title, None, action))
        .child(rail(key, tiles, w))
}

pub fn wide_shelf(
    state: &AppState,
    key: &str,
    title: &str,
    entries: &[WatchEntry],
    w: f32,
    airing: bool,
    action: Option<El>,
) -> El {
    let tile = wide_w(w);
    let mut tiles: Vec<El> = Vec::new();
    for (i, entry) in entries.iter().enumerate() {
        tiles.push(wide_tile(state, entry, format!("{key}-{i}"), tile, airing));
    }
    col()
        .key(key.to_string())
        .w_full()
        .gap(SECTION_HEAD_GAP)
        .child(section_head(key, title, None, action))
        .child(rail(key, tiles, w))
}

pub fn see_all(key: &str, label: &str, route: crate::state::Route) -> El {
    section_action(format!("{key}-action"), label, label.to_string())
        .on_press(move |s: &mut AppState| s.navigate(route.clone()))
}

pub fn cast_row(state: &AppState, key: &str, people: &[PersonCard], w: f32) -> El {
    let size = cast_w(w);
    let mut tiles: Vec<El> = Vec::new();
    for (i, person) in people.iter().enumerate() {
        let portrait = art_layer(
            state,
            person.portrait.as_deref(),
            ArtRoom::Detail,
            size * 2.0,
            1.0,
            size * 0.5,
            size,
            size,
        );
        tiles.push(
            col()
                .key(format!("{key}-{i}"))
                .w(size)
                .gap(6.0)
                .items_center()
                .child(
                    el()
                        .size(size, size)
                        .radius(size * 0.5)
                        .clip_rounded(size * 0.5)
                        .child(portrait),
                )
                .child(
                    text(person.name.clone())
                        .font(type_label())
                        .color(FG)
                        .max_w(size)
                        .truncate()
                        .help(person.name.clone()),
                )
                .children(person.role.clone().filter(|r| !r.is_empty()).map(|role| {
                    text(role)
                        .font(type_detail())
                        .color(fg_tertiary())
                        .max_w(size)
                        .truncate()
                })),
        );
    }
    col()
        .key(format!("{key}-block"))
        .w_full()
        .gap(SECTION_HEAD_GAP)
        .child(section_head(key, "Cast", None, None))
        .child(rail(key, tiles, w))
}

pub fn episode_tile(
    state: &AppState,
    show: &cinema_rpc::TitleDetail,
    ep: &EpisodeItem,
    key: String,
    w: f32,
    horizontal: bool,
) -> El {
    let still_w = if horizontal {
        (w * 0.34).clamp(160.0, 260.0)
    } else {
        w - 8.0
    };
    let still_h = (still_w * 9.0 / 16.0).round();
    let still_url = ep.thumbnail.as_deref().or(show.background.as_deref());
    let art = art_layer(
        state,
        still_url,
        ArtRoom::Detail,
        still_w * 1.3,
        1.0,
        RADIUS_SMALL,
        still_w,
        still_h,
    );
    let mut still = framed(art, RADIUS_SMALL);
    still = still.child(
        row()
            .pin(Some(8.0), Some(8.0), None, None)
            .h(20.0)
            .px(7.0)
            .center_y()
            .radius(RADIUS_PILL)
            .fill(on_art_fill())
            .child(
                text(format!("E{}", ep.episode))
                    .font(type_mono())
                    .color(FG),
            ),
    );
    if let Some(ref pos) = ep.position {
        let frac = progress_fraction(pos);
        if frac > 0.0 {
            still = still.child(
                el()
                    .pin(Some(8.0), None, Some(8.0), Some(8.0))
                    .child(progress_bar_fill(frac)),
            );
        }
    }
    let title = ep
        .name
        .clone()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Untitled episode".into());
    let code = episode_code(ep.season, ep.episode);
    let mut facts: Vec<String> = Vec::new();
    if let Some(ref pos) = ep.position {
        facts.push(format!("{} watched", format_elapsed_ms(pos.ms)));
        if let Some(left) = format_remaining_ms(pos) {
            facts.push(left);
        }
    } else if ep.watched_at.is_some() {
        facts.push("Watched".into());
    } else if let Some(ref released) = ep.released
        && !released.is_empty()
    {
        facts.push(released.clone());
    }

    let mut body = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(4.0)
        .child(
            text(title.clone())
                .font(type_control())
                .color(FG)
                .w_full()
                .max_lines(if horizontal { 1 } else { 2 })
                .truncate()
                .help(title.clone()),
        )
        .child(
            text(format!("{code} · {}", facts.join(" · ")))
                .font(type_label())
                .color(if ep.watched_at.is_some() && ep.position.is_none() {
                    good()
                } else {
                    fg_secondary()
                })
                .w_full()
                .truncate()
                .help(format!("{code} · {}", facts.join(" · "))),
        );
    if let Some(ref overview) = ep.overview
        && !overview.is_empty()
    {
        let lines = if horizontal { 2 } else { 3 };
        body = body.child(
            text(overview.clone())
                .font(type_detail())
                .color(fg_tertiary())
                .w_full()
                .max_w(READ_MAX)
                .max_lines(lines)
                .wrap(),
        );
    }

    let play_id = ep.id.clone();
    let play_resume = ep.position.as_ref().is_some_and(|p| p.ms > 0);
    let play_title = format!("{} · {code} {title}", show.name);
    let show_id = Some(show.id.clone());
    let watched_id = ep.id.clone();
    let next_watched = ep.watched_at.is_none();
    let is_watched = ep.watched_at.is_some();

    let still_block = el()
        .key(format!("{key}-still"))
        .w(still_w)
        .h(still_h)
        .child(still);
    let mut card = row()
        .key(key.clone())
        .role("button")
        .label(format!("{code} {title}"))
        .w(w)
        .padding(4.0)
        .gap(14.0)
        .radius(RADIUS_COVER)
        .continuous_corners()
        .fill(BG)
        .hover(hover_fill())
        .press(pressed_fill())
        .hover_motion(MOTION_IN, MOTION_OUT)
        .hit()
        .focusable(true)
        .focus_ring(FOCUS_RING_WIDTH, FOCUS_RING_OFFSET, focus_ring_color())
        .cursor(Cursor::Pointer)
        .press_on_down()
        .press_scale(0.99)
        .motion(MOTION_OUT)
        .on_press(move |s: &mut AppState| {
            crate::shell::play_item(
                s,
                play_id.clone(),
                play_resume,
                None,
                play_title.clone(),
                show_id.clone(),
            );
        });
    card = if horizontal {
        card.center_y().child(still_block).child(body)
    } else {
        card.items_start()
            .flex_wrap()
            .child(still_block)
            .child(body)
    };
    card.child(
        row()
            .gap(4.0)
            .center_y()
            .hover_alone()
            .child(
                el()
                    .key(format!("{key}-play"))
                    .role("button")
                    .label("Play episode".to_string())
                    .size(HIT_MIN, HIT_MIN)
                    .center()
                    .radius(RADIUS_PILL)
                    .fill(on_art_fill())
                    .hit()
                    .focusable(true)
                    .focus_ring(FOCUS_RING_WIDTH, FOCUS_RING_OFFSET, focus_ring_color())
                    .cursor(Cursor::Pointer)
                    .hover(hover_fill())
                    .motion(MOTION_OUT)
                    .child(icon_play(14.0, FG)),
            )
            .child(
                el()
                    .key(format!("{key}-watched"))
                    .role("checkbox")
                    .checked(is_watched)
                    .label(if is_watched {
                        "Mark unwatched"
                    } else {
                        "Mark watched"
                    })
                    .size(HIT_MIN, HIT_MIN)
                    .center()
                    .radius(RADIUS_PILL)
                    .hit()
                    .focusable(true)
                    .focus_ring(FOCUS_RING_WIDTH, FOCUS_RING_OFFSET, focus_ring_color())
                    .cursor(Cursor::Pointer)
                    .hover(hover_fill())
                    .motion(MOTION_OUT)
                    .on_press(move |s: &mut AppState| {
                        crate::shell::toggle_watched(s, watched_id.clone(), next_watched);
                    })
                    .child(icon_check(
                        14.0,
                        if is_watched { good() } else { fg_tertiary() },
                    )),
            ),
    )
}

pub fn episode_grid(
    state: &AppState,
    show: &cinema_rpc::TitleDetail,
    episodes: &[&EpisodeItem],
    w: f32,
) -> El {
    let cols = episode_cols(w);
    let horizontal = cols == 1;
    let each = crate::shared_layout::episode_card_w(w);
    let _ = cols;
    let cards: Vec<El> = episodes
        .iter()
        .enumerate()
        .map(|(i, ep)| episode_tile(state, show, ep, format!("detail-ep-{i}"), each, horizontal))
        .collect();
    crate::shared_layout::wrap_grid("detail-ep", cards, 10.0)
}

pub fn primary_play(key: &str, label: &str, id: String, resume: bool, title: String, show: Option<String>) -> El {
    Btn::primary(key, label)
        .hero()
        .icon(icon_play(15.0, PRIMARY_FG))
        .on_press(move |s: &mut AppState| {
            crate::shell::play_item(s, id.clone(), resume, None, title.clone(), show.clone());
        })
}
