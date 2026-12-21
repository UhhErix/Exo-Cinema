use crate::image_cache::ArtRoom;
use crate::shared_art::{art_piece, framed};
use crate::shared_layout::{HIT_MIN, READ_MAX, cast_w, episode_cols, poster_w, wide_w};
use crate::shell::{
    episode_code, format_elapsed_ms, format_remaining_ms, open_detail, progress_fraction,
    split_episode_title,
};
use crate::state::AppState;
use cinema_rpc::{CatalogCard, EpisodeItem, PersonCard, WatchEntry};
use exo_kit::AnswerControl;
use exo_kit::{
    ART_RING_GAP, ART_RING_WIDTH, BG, CONTROL_H, CoverTile, FG, Ground, IconBtn, Lift, MOTION_OUT,
    Material, RADIUS_COVER, RADIUS_PILL, RADIUS_SMALL, SPACE_8, SPACE_12, SPACE_16, Section,
    chip_on_glass, fg_secondary, fg_tertiary, focus_rings, good, hairline, hover_fill,
    hover_mark_anim, icon_check, icon_chevron_left, icon_chevron_right, icon_play, material,
    missing_art_face, on_art_fill, placeholder_fill, pressed_fill, progress_bar_fill,
    section_action, type_control, type_detail, type_label, type_mono, type_row_title,
};
use rune::{Cursor, El, Shadow, Tx, col, el, row, text};

const RAIL_EDGE_FADE: f32 = SPACE_8;

fn poster_art(w: f32) -> (f32, f32) {
    let inner = w - 8.0;
    (inner, (inner * 1.5).round())
}

fn wide_art(w: f32) -> (f32, f32) {
    let inner = w - 8.0;
    (inner, (inner * 9.0 / 16.0).round())
}

#[derive(Clone, Copy)]
pub(crate) struct RailSize {
    height: f32,
    art_center: f32,
}

impl RailSize {
    fn cover(art: f32) -> Self {
        Self {
            height: art + 18.0 + type_control().line_px() + type_label().line_px(),
            art_center: 4.0 + art * 0.5,
        }
    }

    fn cast(art: f32) -> Self {
        Self {
            height: art + 12.0 + type_label().line_px() + type_detail().line_px(),
            art_center: art * 0.5,
        }
    }
}

pub(crate) fn poster_rail(w: f32) -> RailSize {
    RailSize::cover(poster_art(w).1)
}

pub(crate) fn poster_tile_h(w: f32) -> f32 {
    poster_rail(w).height
}

const SHELF_TILE_CAP: usize = 24;

fn shelf_tile_count(total: usize) -> usize {
    total.min(SHELF_TILE_CAP)
}

pub(crate) fn shelf_rail(state: &AppState, key: &str, tiles: Vec<El>, size: RailSize) -> El {
    let (can_prev, can_next) = state.shelf_can_page(key);
    let cell = state.shelf_scroll(key);
    let rail_key = format!("{key}-rail");
    let ring = ART_RING_WIDTH + ART_RING_GAP;
    let track = row()
        .key(format!("{rail_key}-track"))
        .w_full()
        .h(size.height + ring * 2.0)
        .pt(ring)
        .pb(ring)
        .items_end()
        .scroll_x()
        .clip_fade_linear(
            if can_prev { RAIL_EDGE_FADE } else { 0.0 },
            0.0,
            if can_next { RAIL_EDGE_FADE } else { 0.0 },
            0.0,
        )
        .on_scroll_offset(move |pos| cell.set(pos))
        .child(row().gap(SPACE_16).children(tiles));
    let mut rail = el()
        .key(rail_key.clone())
        .w_full()
        .hover_group()
        .child(track);
    let pager_y = ring + size.art_center - CONTROL_H * 0.5;
    if can_prev {
        let prev_key = key.to_string();
        rail = rail.child(
            el().key(format!("{rail_key}-prev-wrap"))
                .pin(Some(SPACE_8), Some(pager_y), None, None)
                .group_opacity(0.0, 1.0)
                .child(
                    IconBtn::quiet(
                        format!("{rail_key}-prev"),
                        "Show earlier",
                        icon_chevron_left(16.0, FG),
                    )
                    .ground(Ground::Void)
                    .on_press_tx(move |s: &mut AppState, tx: &mut Tx| {
                        s.page_shelf(&prev_key, -1.0, tx);
                    }),
                ),
        );
    }
    if can_next {
        let next_key = key.to_string();
        rail = rail.child(
            el().key(format!("{rail_key}-next-wrap"))
                .pin(None, Some(pager_y), Some(SPACE_8), None)
                .group_opacity(0.0, 1.0)
                .child(
                    IconBtn::quiet(
                        format!("{rail_key}-next"),
                        "Show later",
                        icon_chevron_right(16.0, FG),
                    )
                    .ground(Ground::Void)
                    .on_press_tx(move |s: &mut AppState, tx: &mut Tx| {
                        s.page_shelf(&next_key, 1.0, tx);
                    }),
                ),
        );
    }
    rail
}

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
fn caption(
    title: String,
    meta: Option<String>,
    detail: Option<String>,
    width: f32,
    key: &str,
) -> El {
    let mut c = col().key("caption").w_full().gap(2.0).px(2.0).child(
        text(title.clone())
            .key(format!("{key}-caption"))
            .font(type_control())
            .color(FG)
            .w_full()
            .max_w(width)
            .truncate()
            .help_when_truncated(title),
    );
    if let Some(meta) = meta.filter(|m| !m.is_empty()) {
        let line = match detail {
            Some(full) => text(meta).help(full),
            None => text(meta.clone()).help_when_truncated(meta),
        };
        c = c.child(
            line.key(format!("{key}-meta"))
                .font(type_label())
                .color(fg_tertiary())
                .w_full()
                .max_w(width)
                .truncate(),
        );
    }
    c
}

fn metadata_line(
    year: Option<&str>,
    runtime: Option<&str>,
    rating: Option<&str>,
    compact: bool,
) -> Option<String> {
    let mut line = String::with_capacity(36);
    let mut append = |parts: &[&str]| {
        if !line.is_empty() {
            line.push_str(" · ");
        }
        line.extend(parts.iter().copied());
    };
    if let Some(year) = year.filter(|s| !s.is_empty()) {
        append(&[year]);
    }
    if let Some(time) = runtime.filter(|s| !s.is_empty()) {
        if compact && let Some(value) = time.strip_suffix(" min") {
            match value.split_once(" h ") {
                Some((hours, "0" | "00")) => append(&[hours, "h"]),
                Some((hours, minutes)) => append(&[hours, "h ", minutes, "m"]),
                None => append(&[value, "m"]),
            }
        } else {
            append(&[time]);
        }
    }
    if let Some(rating) = rating.filter(|s| !s.is_empty()) {
        append(&[rating, if compact { "/10" } else { " rating" }]);
    }
    (!line.is_empty()).then_some(line)
}

pub fn card_meta(card: &CatalogCard) -> Option<String> {
    metadata_line(
        card.year.as_deref(),
        card.runtime.as_deref(),
        card.imdb_rating.as_deref(),
        false,
    )
}

fn poster_meta(
    card: &CatalogCard,
    width: f32,
    by_rating: bool,
) -> (Option<String>, Option<String>) {
    let year = card.year.as_deref().filter(|s| !s.is_empty());
    let runtime = card.runtime.as_deref().filter(|s| !s.is_empty());
    let rating = card.imdb_rating.as_deref().filter(|s| !s.is_empty());
    let all = year.is_some() && runtime.is_some() && rating.is_some();
    if width >= exo_kit::scaled(if all { 190.0 } else { 120.0 }) {
        return (card_meta(card), None);
    }
    let omit = all && width < exo_kit::scaled(150.0);
    let line = metadata_line(
        year,
        runtime.filter(|_| !omit || !by_rating),
        rating.filter(|_| !omit || by_rating),
        true,
    );
    (line, if omit { card_meta(card) } else { None })
}

fn titled_placeholder(title: &str, height: f32) -> El {
    let label = type_row_title();
    let title_room = SPACE_16 + label.line_height * 2.0;
    missing_art_face(
        title,
        height < title_room + exo_kit::type_display().line_height,
    )
    .w_full()
    .h_full()
    .pb(title_room)
    .child(
        text(title.to_owned())
            .pin(Some(SPACE_12), None, Some(SPACE_12), Some(SPACE_16))
            .font(label)
            .color(FG)
            .max_lines(2)
            .wrap(),
    )
}

pub fn poster_tile(state: &AppState, card: &CatalogCard, key: String, w: f32) -> El {
    catalog_poster(state, card, key, w, false)
}

pub(crate) fn catalog_poster(
    state: &AppState,
    card: &CatalogCard,
    key: String,
    w: f32,
    by_rating: bool,
) -> El {
    let (inner, h) = poster_art(w);
    let piece = art_piece(
        state,
        card.poster.as_deref(),
        ArtRoom::Browse,
        h * 1.25,
        1.0,
        RADIUS_COVER,
        inner,
        h,
    );
    let art = if piece.blank {
        framed(titled_placeholder(&card.name, h), RADIUS_COVER)
    } else {
        piece.layer
    };
    let cover = CoverTile::new(format!("{key}-cover"), card.name.clone(), art)
        .width(inner)
        .ratio(h / inner)
        .lift(Lift::Grid)
        .veil(false)
        .build_with(|surface| surface.inert().a11y_hidden());
    let label = match card.year.as_deref() {
        Some(y) if !y.is_empty() => format!("{} ({})", card.name, y),
        _ => card.name.clone(),
    };
    let open_id = card.id.clone();
    let (meta, detail) = poster_meta(card, w - 12.0, by_rating);
    let (enter, exit) = hover_mark_anim();
    focus_rings(
        col()
            .key(key.clone())
            .role("button")
            .label(label)
            .help_when_descendant_truncated(
                rune::child_path("caption", &format!("{key}-caption")),
                card.name.clone(),
                None,
            )
            .w(w)
            .gap(8.0)
            .padding(4.0)
            .radius(RADIUS_COVER + 4.0)
            .continuous_corners()
            .fill(BG)
            .hover(hover_fill())
            .hover_scale(1.02)
            .press(pressed_fill())
            .press_scale(0.985)
            .hover_motion(enter, exit)
            .hit()
            .focusable(true)
            .cursor(Cursor::Pointer)
            .press_on_down()
            .motion(MOTION_OUT)
            .on_press(move |s: &mut AppState| open_detail(s, open_id.clone(), None))
            .child(cover)
            .child(caption(card.name.clone(), meta, detail, w - 8.0, &key)),
        RADIUS_COVER + 4.0,
    )
}

pub(crate) fn skeleton_poster_tile(key: String, w: f32) -> El {
    let (inner, h) = poster_art(w);
    let title_line = type_control().line_height;
    let meta_line = type_label().line_height;
    let bone = |width: f32, height: f32| {
        el().w(width.max(1.0))
            .h(height)
            .radius(3.0)
            .fill(placeholder_fill())
    };
    col()
        .key(key.clone())
        .w(w)
        .gap(8.0)
        .padding(4.0)
        .child(
            el().key(format!("{key}-cover"))
                .w(inner)
                .h(h)
                .radius(RADIUS_COVER)
                .fill(placeholder_fill()),
        )
        .child(
            col()
                .key(format!("{key}-caption"))
                .w_full()
                .gap(2.0)
                .px(2.0)
                .child(
                    row()
                        .w_full()
                        .h(title_line)
                        .center_y()
                        .child(bone((w - 12.0) * 0.7, 10.0)),
                )
                .child(
                    row()
                        .w_full()
                        .h(meta_line)
                        .center_y()
                        .child(bone((w - 12.0) * 0.45, 9.0)),
                ),
        )
}

pub fn wide_tile(state: &AppState, entry: &WatchEntry, key: String, w: f32, airing: bool) -> El {
    let (inner, h) = wide_art(w);
    let art_url = entry
        .thumbnail
        .as_deref()
        .or(entry.background.as_deref())
        .or(entry.poster.as_deref());
    let piece = art_piece(
        state,
        art_url,
        ArtRoom::Browse,
        inner * 1.25,
        1.0,
        RADIUS_COVER,
        inner,
        h,
    );
    let art = if piece.blank {
        titled_placeholder(&entry.title, h)
    } else {
        piece.layer
    };
    let (show_name, ep_tail) = split_episode_title(&entry.title);
    let mut surface = el()
        .w(inner)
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
            .map(|d| d.to_string())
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
    let (enter, exit) = hover_mark_anim();
    focus_rings(
        col()
            .key(key.clone())
            .role("button")
            .label(entry.title.clone())
            .help_when_descendant_truncated(
                rune::child_path("caption", &format!("{key}-caption")),
                name.clone(),
                None,
            )
            .w(w)
            .gap(8.0)
            .padding(4.0)
            .radius(RADIUS_COVER + 4.0)
            .continuous_corners()
            .fill(BG)
            .hover(hover_fill())
            .hover_scale(1.02)
            .press(pressed_fill())
            .press_scale(0.985)
            .hover_motion(enter, exit)
            .hit()
            .focusable(true)
            .cursor(Cursor::Pointer)
            .press_on_down()
            .motion(MOTION_OUT)
            .on_press(move |s: &mut AppState| open_detail(s, target_id.clone(), season))
            .child(surface)
            .child(caption(name, Some(subtitle), None, w - 8.0, &key)),
        RADIUS_COVER + 4.0,
    )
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
    for (i, card) in cards.iter().take(shelf_tile_count(cards.len())).enumerate() {
        tiles.push(poster_tile(state, card, format!("{key}-{i}"), tile));
    }
    let rail = poster_rail(tile);
    Section::shelf(title)
        .key(key)
        .title_key(format!("{key}-head"))
        .action_opt(action)
        .child(shelf_rail(state, key, tiles, rail))
        .build()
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
    for (i, entry) in entries
        .iter()
        .take(shelf_tile_count(entries.len()))
        .enumerate()
    {
        tiles.push(wide_tile(state, entry, format!("{key}-{i}"), tile, airing));
    }
    let rail = RailSize::cover(wide_art(tile).1);
    Section::shelf(title)
        .key(key)
        .title_key(format!("{key}-head"))
        .action_opt(action)
        .child(shelf_rail(state, key, tiles, rail))
        .build()
}

pub fn see_all(key: &str, label: &str, route: crate::state::Route) -> El {
    section_action(format!("{key}-action"), label, label.to_string())
        .on_press(move |s: &mut AppState| s.navigate(route.clone()))
}

pub(crate) fn person_initials(name: &str) -> String {
    let mut parts = name
        .split_whitespace()
        .filter_map(|word| word.chars().find(|c| c.is_alphanumeric()));
    let mut out = String::new();
    if let Some(first) = parts.next() {
        for c in first.to_uppercase() {
            out.push(c);
        }
    }
    if let Some(last) = parts.next_back() {
        for c in last.to_uppercase() {
            out.push(c);
        }
    }
    out
}

pub fn cast_row(state: &AppState, key: &str, people: &[PersonCard], w: f32) -> El {
    let size = cast_w(w);
    let mut tiles: Vec<El> = Vec::new();
    for (i, person) in people
        .iter()
        .take(shelf_tile_count(people.len()))
        .enumerate()
    {
        let piece = art_piece(
            state,
            person.portrait.as_deref(),
            ArtRoom::Detail,
            size * 2.0,
            1.0,
            size * 0.5,
            size,
            size,
        );
        let portrait = if piece.blank {
            el().w_full()
                .h_full()
                .center()
                .fill(placeholder_fill())
                .box_shadow(Shadow {
                    spread: 1.0,
                    color: hairline(),
                    inset: true,
                    ..Shadow::default()
                })
                .child(
                    text(person_initials(&person.name))
                        .font(type_row_title())
                        .color(fg_tertiary()),
                )
        } else {
            piece.layer
        };
        tiles.push(
            col()
                .key(format!("{key}-{i}"))
                .w(size)
                .gap(6.0)
                .items_center()
                .child(
                    el().size(size, size)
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
                        .help_when_truncated(person.name.clone()),
                )
                .children(person.role.clone().filter(|r| !r.is_empty()).map(|role| {
                    text(role.clone())
                        .font(type_detail())
                        .color(fg_tertiary())
                        .max_w(size)
                        .truncate()
                        .help_when_truncated(role)
                })),
        );
    }
    let rail = RailSize::cast(size);
    Section::shelf("Cast")
        .key(format!("{key}-block"))
        .title_key(format!("{key}-head"))
        .child(shelf_rail(state, key, tiles, rail))
        .build()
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
    let title = ep
        .name
        .clone()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Untitled episode".into());
    let code = episode_code(ep.season, ep.episode);
    let still_url = ep.thumbnail.as_deref().or(show.background.as_deref());
    let piece = art_piece(
        state,
        still_url,
        ArtRoom::Detail,
        still_w * 1.3,
        1.0,
        RADIUS_SMALL,
        still_w,
        still_h,
    );
    let art = if piece.blank {
        titled_placeholder(&title, still_h)
    } else {
        piece.layer
    };
    let mut still = framed(art, RADIUS_SMALL);
    still = still.child(
        row()
            .pin(Some(8.0), Some(8.0), None, None)
            .h(20.0)
            .px(7.0)
            .center_y()
            .radius(RADIUS_PILL)
            .fill(on_art_fill())
            .child(text(format!("E{}", ep.episode)).font(type_mono()).color(FG)),
    );
    if let Some(ref pos) = ep.position {
        let frac = progress_fraction(pos);
        if frac > 0.0 {
            still = still.child(
                el().pin(Some(8.0), None, Some(8.0), Some(8.0))
                    .child(progress_bar_fill(frac)),
            );
        }
    }
    let runtime = ep.runtime.clone().filter(|s| !s.is_empty()).or_else(|| {
        ep.position
            .as_ref()
            .and_then(|p| p.runtime)
            .map(format_elapsed_ms)
    });
    let caption_w = if horizontal {
        w - still_w - 22.0
    } else {
        w - 8.0
    };
    let mut meta = String::with_capacity(48);
    meta.push_str(&code);
    if let Some(rt) = runtime.as_deref() {
        meta.push_str(" · ");
        meta.push_str(rt);
    }
    let status = if let Some(ref pos) = ep.position {
        format_remaining_ms(pos)
    } else if ep.watched_at.is_some() {
        Some("Watched".into())
    } else {
        ep.released.as_deref().map(format_release_date)
    };
    if let Some(status) = status.filter(|s| !s.is_empty()) {
        meta.push_str(if runtime.is_some() && caption_w < exo_kit::scaled(194.0) {
            "\n"
        } else {
            " · "
        });
        meta.push_str(&status);
    }

    let play_id = ep.id.clone();
    let play_resume = ep.position.as_ref().is_some_and(|p| p.ms > 0);
    let play_action = if play_resume {
        "Resume episode"
    } else {
        "Play episode"
    };
    let play_title = format!("{} · {code} {title}", show.name);
    let show_id = Some(show.id.clone());
    let play = move |s: &mut AppState| {
        crate::shell::play_item(
            s,
            play_id.clone(),
            play_resume,
            None,
            play_title.clone(),
            show_id.clone(),
        );
    };
    let watched_id = ep.id.clone();
    let is_watched = ep.watched_at.is_some();
    let watch_action = if is_watched {
        "Mark unwatched"
    } else {
        "Mark watched"
    };
    let mark = if is_watched {
        el().size(18.0, 18.0)
            .radius(RADIUS_PILL)
            .fill(FG)
            .center()
            .child(icon_check(14.0, BG))
    } else {
        icon_check(16.0, fg_tertiary())
    };

    let still_block = el()
        .key(format!("{key}-still"))
        .w(still_w)
        .h(still_h)
        .child(still);
    let (enter, exit) = hover_mark_anim();
    let actions = row()
        .gap(4.0)
        .center_y()
        .hover_alone()
        .child(focus_rings(
            material(
                el().key(format!("{key}-play"))
                    .role("button")
                    .label(play_action)
                    .help(play_action)
                    .size(HIT_MIN, HIT_MIN)
                    .center(),
                Material::Control,
                Ground::Void,
            )
            .hit()
            .focusable(true)
            .cursor(Cursor::Pointer)
            .hover(hover_fill())
            .press(pressed_fill())
            .hover_motion(enter, exit)
            .motion(MOTION_OUT)
            .on_press(play.clone())
            .answer_icon(
                &format!("{key}-play"),
                icon_play(14.0, FG),
                14.0,
                good(),
                state.answers.get(&format!("play:{}", ep.id)),
            ),
            RADIUS_PILL,
        ))
        .child(focus_rings(
            el().key(format!("{key}-watched"))
                .role("checkbox")
                .checked(is_watched)
                .label(watch_action)
                .help(watch_action)
                .size(HIT_MIN, HIT_MIN)
                .center()
                .radius(RADIUS_PILL)
                .hit()
                .focusable(true)
                .cursor(Cursor::Pointer)
                .hover(hover_fill())
                .press(pressed_fill())
                .hover_motion(enter, exit)
                .motion(MOTION_OUT)
                .answer_icon(
                    &format!("{key}-watched"),
                    mark,
                    16.0,
                    good(),
                    state.answers.get(&format!("watched:{watched_id}")),
                )
                .on_press(move |s: &mut AppState| {
                    crate::shell::toggle_watched(s, watched_id.clone(), !is_watched);
                }),
            RADIUS_PILL,
        ));
    let mut body = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(4.0)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(SPACE_8)
                .child(
                    text(title.clone())
                        .font(type_control())
                        .color(FG)
                        .grow(1.0)
                        .min_w(0.0)
                        .max_lines(2)
                        .wrap()
                        .help_when_truncated(title.clone()),
                )
                .child(actions),
        )
        .child(
            text(meta.clone())
                .font(type_label())
                .color(fg_secondary())
                .w_full()
                .max_lines(2)
                .wrap()
                .help_when_truncated(meta),
        );
    if let Some(ref overview) = ep.overview
        && !overview.is_empty()
    {
        body = body.child(
            text(overview.clone())
                .font(type_detail())
                .color(fg_tertiary())
                .w_full()
                .max_w(READ_MAX)
                .max_lines(2)
                .wrap(),
        );
    }

    let card = focus_rings(
        (if horizontal {
            row().center_y().gap(14.0)
        } else {
            col().gap(SPACE_8)
        })
        .key(key)
        .role("button")
        .label(format!("{code} {title}"))
        .w(w)
        .padding(4.0)
        .radius(RADIUS_COVER)
        .continuous_corners()
        .fill(BG)
        .hover(hover_fill())
        .hover_scale(1.02)
        .press(pressed_fill())
        .press_scale(0.985)
        .hover_motion(enter, exit)
        .hit()
        .focusable(true)
        .cursor(Cursor::Pointer)
        .press_on_down()
        .motion(MOTION_OUT)
        .on_press(play),
        RADIUS_COVER,
    );
    card.child(still_block).child(body)
}

pub fn episode_grid(
    state: &AppState,
    show: &cinema_rpc::TitleDetail,
    episodes: &[&EpisodeItem],
    w: f32,
) -> El {
    let horizontal = episode_cols(w) == 1;
    let each = crate::shared_layout::episode_card_w(w);
    let cards: Vec<El> = episodes
        .iter()
        .enumerate()
        .map(|(i, ep)| episode_tile(state, show, ep, format!("detail-ep-{i}"), each, horizontal))
        .collect();
    crate::shared_layout::wrap_grid("detail-ep", cards, SPACE_12)
}

pub(crate) fn format_release_date(raw: &str) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let s = raw.trim();
    let bytes = s.as_bytes();
    if bytes.len() >= 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && (bytes.len() == 10 || matches!(bytes[10], b'T' | b't' | b' '))
        && bytes[0..4].iter().all(u8::is_ascii_digit)
        && bytes[5..7].iter().all(u8::is_ascii_digit)
        && bytes[8..10].iter().all(u8::is_ascii_digit)
        && let (Ok(year), Ok(month), Ok(day)) = (
            s[0..4].parse::<u16>(),
            s[5..7].parse::<usize>(),
            s[8..10].parse::<u8>(),
        )
        && (1..=12).contains(&month)
        && (1..=31).contains(&day)
    {
        return format!("{} {day}, {year:04}", MONTHS[month - 1]);
    }
    s.to_string()
}

#[cfg(test)]
mod tests {
    use super::{
        RailSize, SHELF_TILE_CAP, format_release_date, person_initials, poster_art, poster_rail,
        shelf_tile_count, wide_art,
    };
    use proptest::prelude::*;

    #[test]
    fn person_initials_extracts_clean_monograms() {
        assert_eq!(person_initials("Hirohiko Uesaka"), "HU");
        assert_eq!(person_initials("Madonna"), "M");
        assert_eq!(person_initials("Mary Jane Watson"), "MW");
        assert_eq!(person_initials("   "), "");
    }

    #[test]
    fn poster_metadata_fits_compact_tiles_and_keeps_the_sort_value() {
        let mut card = cinema_rpc::CatalogCard {
            year: Some("2025".into()),
            runtime: Some("2 h 14 min".into()),
            imdb_rating: Some("6.8".into()),
            ..Default::default()
        };
        let full = "2025 · 2 h 14 min · 6.8 rating";
        for scale in [1.0, 1.25, 1.5] {
            let _scope = exo_kit::TextScaleScope::enter(scale);
            let narrow = (super::poster_w(640.0) - 12.0) / scale;
            let mut unrated = card.clone();
            unrated.imdb_rating = None;
            let mut series = card.clone();
            series.runtime = None;
            series.imdb_rating = Some("10.0".into());
            let short = narrow < 120.0;
            for (entry, width, by_rating, label, detail) in [
                (&card, narrow, false, "2025 · 2h 14m", Some(full)),
                (&card, narrow, true, "2025 · 6.8/10", Some(full)),
                (&card, 150.0, false, "2025 · 2h 14m · 6.8/10", None),
                (&card, 190.0, false, full, None),
                (
                    &unrated,
                    narrow,
                    false,
                    if short {
                        "2025 · 2h 14m"
                    } else {
                        "2025 · 2 h 14 min"
                    },
                    None,
                ),
                (
                    &series,
                    narrow,
                    true,
                    if short {
                        "2025 · 10.0/10"
                    } else {
                        "2025 · 10.0 rating"
                    },
                    None,
                ),
            ] {
                let w = exo_kit::scaled(width);
                let (line, help) = super::poster_meta(entry, w, by_rating);
                assert_eq!(line.as_deref(), Some(label));
                assert_eq!(help.as_deref(), detail);
                let mut rt = exo_kit::proof::Proof::runtime(
                    (w, label),
                    |&(width, label), _| {
                        rune::col().w_full().child(
                            rune::text(label)
                                .key("metadata")
                                .font(exo_kit::type_label())
                                .w(width)
                                .truncate()
                                .help_when_truncated("clipped"),
                        )
                    },
                    (400.0, 80.0),
                    1.0,
                );
                exo_kit::proof::settle(&mut rt);
                let text = rt
                    .elements()
                    .into_iter()
                    .find(|e| e.key.as_deref() == Some("metadata"))
                    .unwrap();
                assert!(text.help.is_none(), "{width} at {scale}: {label}");
            }
        }
        for (runtime, expected) in [("1 h 00 min", "2025 · 1h"), ("44 min", "2025 · 44m")] {
            card.runtime = Some(runtime.into());
            assert_eq!(
                super::poster_meta(&card, 120.0, false).0.as_deref(),
                Some(expected)
            );
        }
        card.imdb_rating = None;
        assert_eq!(
            super::poster_meta(&card, 120.0, true),
            (Some("2025 · 44 min".into()), None)
        );
    }

    #[test]
    fn poster_help_only_reveals_clipped_text_and_the_label_keeps_the_year() {
        use crate::state::AppState;
        use cinema_rpc::CatalogCard;
        use rune::{Env, Runtime, row};

        const LONG: &str = "A Journey Across the Ocean and Back Again";
        let mut rt = Runtime::new(
            AppState::default(),
            move |s, _| {
                let poster = |key: &str, title: &str, runtime: &str| {
                    let card = CatalogCard {
                        name: title.into(),
                        year: Some("2026".into()),
                        runtime: Some(runtime.into()),
                        ..Default::default()
                    };
                    super::poster_tile(s, &card, key.into(), 180.0)
                };
                row()
                    .child(poster("short", "Bay", "1 h"))
                    .child(poster("shelf-latest/A-0", LONG, "1 h"))
                    .child(poster("meta", "Bay", "One hour and forty-five minutes"))
            },
            (640.0, 420.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        let elements = rt.elements();
        let get = |key: &str| {
            elements
                .iter()
                .find(|e| e.key.as_deref() == Some(key))
                .unwrap()
        };
        assert_eq!(get("short").label.as_deref(), Some("Bay (2026)"));
        for key in [
            "short",
            "short-caption",
            "short-meta",
            "shelf-latest/A-0-meta",
            "meta",
        ] {
            assert!(get(key).help.is_none(), "{key}");
        }
        assert_eq!(get("shelf-latest/A-0").help.as_deref(), Some(LONG));
        assert_eq!(get("shelf-latest/A-0-caption").help.as_deref(), Some(LONG));
        assert_eq!(
            get("meta-meta").help.as_deref(),
            Some("2026 · One hour and forty-five minutes")
        );
    }

    #[test]
    fn tile_art_fits_the_padded_content_box() {
        for w in [132.0, 180.0, 240.0] {
            let (inner, h) = poster_art(w);
            assert_eq!(inner, w - 8.0, "poster art at {w}");
            assert_eq!(h, (inner * 1.5).round(), "poster height at {w}");
            assert_eq!(poster_rail(w).height, h + 54.0, "poster rail at {w}");
            assert_eq!(poster_rail(w).art_center, 4.0 + h * 0.5);
        }
        for w in [250.0, 275.0, 300.0] {
            let (inner, h) = wide_art(w);
            assert_eq!(inner, w - 8.0, "wide art at {w}");
            assert_eq!(h, (inner * 9.0 / 16.0).round(), "wide height at {w}");
            assert_eq!(RailSize::cover(h).height, h + 54.0, "wide rail at {w}");
            assert_eq!(RailSize::cover(h).art_center, 4.0 + h * 0.5);
        }
    }

    #[test]
    fn shelf_tiles_are_capped_at_one_screenful() {
        assert_eq!(SHELF_TILE_CAP, 24);
        assert_eq!(shelf_tile_count(0), 0);
        assert_eq!(shelf_tile_count(7), 7);
        assert_eq!(shelf_tile_count(24), 24);
        assert_eq!(shelf_tile_count(25), 24);
        assert_eq!(shelf_tile_count(5_000), 24);
    }

    #[test]
    fn episode_release_dates_format_iso_timestamps_cleanly() {
        assert_eq!(
            format_release_date("2021-12-31T00:00:00.0000000Z"),
            "Dec 31, 2021"
        );
        assert_eq!(format_release_date("2022-01-07T00:00:00Z"), "Jan 7, 2022");
        assert_eq!(format_release_date("2024-05-09"), "May 9, 2024");
        assert_eq!(format_release_date("  2024  "), "2024");
        assert_eq!(format_release_date("2024-13-01"), "2024-13-01");
        assert_eq!(format_release_date("   "), "");
    }

    proptest! {
        #[test]
        fn format_release_date_iso_roundtrip_and_idempotence(
            year in 1900u16..=2100,
            month in 1u8..=12,
            day in 1u8..=31,
            suffix in prop_oneof![Just(""), Just("T00:00:00.0000000Z"), Just(" 12:34:56")]
        ) {
            let iso = format!("{year:04}-{month:02}-{day:02}{suffix}");
            let out = format_release_date(&iso);
            let expected_suffix = format!(", {year:04}");
            prop_assert!(!out.contains('T'));
            prop_assert!(out.ends_with(&expected_suffix));
            prop_assert_eq!(format_release_date(&out), out);
        }

        #[test]
        fn format_release_date_arbitrary_is_idempotent(raw in ".*") {
            let once = format_release_date(&raw);
            let twice = format_release_date(&once);
            prop_assert_eq!(once, twice);
        }
    }
}
