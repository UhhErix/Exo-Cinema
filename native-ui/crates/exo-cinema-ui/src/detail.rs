use crate::shared_hero::Hero;
use crate::shared_layout::{SECTION_GAP, gutter, page_head, page_shell};
use crate::shared_shelf::{cast_row, poster_shelf};
use crate::shell::{
    effective_detail, effective_versions, episode_code, format_bitrate, format_bytes,
    format_channels, format_elapsed_ms, format_remaining_ms, play_item, progress_fraction,
    toggle_favorite, toggle_watched,
};
use crate::state::AppState;
use cinema_rpc::{EpisodeItem, MediaVersion, TitleDetail};
use exo_kit::{
    BG, Btn, Chip, EmptyTone, ExoScrollBar, FG, Ground, PRIMARY_FG, Tone, divider, empty_state,
    fg_secondary, focus_ring_color, good, hover_fill, icon_back, icon_bookmark,
    icon_bookmark_filled, icon_check, icon_chevron_down, icon_chevron_up, icon_play, panel,
    pressed_fill, status_text, type_body, type_label, type_mono,
};
use rune::{Cursor, Cx, El, col, el, row, text};
use std::collections::BTreeSet;

pub fn view(state: &AppState, id: &str, _cx: &mut Cx<AppState>) -> El {
    let w = state.window_width;
    let h = state.window_height;
    let g = gutter(w);
    let (detail_opt, loading) = effective_detail(state, id);

    let Some(detail) = detail_opt else {
        return if loading {
            loading_page(state)
        } else {
            page_shell(
                "cinema-detail",
                vec![el().w_full().py(40.0).child(empty_state(
                    "This title is unavailable",
                    Some("The server did not return it. Go back and pick another."),
                    None,
                    EmptyTone::Neutral,
                    vec![
                        Btn::quiet("detail-empty-back", "Go back")
                            .icon(icon_back(14.0, FG))
                            .on_press(|s: &mut AppState| {
                                s.go_back();
                            }),
                    ],
                ))],
                w,
                h,
            )
        };
    };

    let versions = effective_versions(state, &detail.id);
    let is_series = detail.kind == "series" || !detail.videos.is_empty();
    let seasons = collect_seasons(&detail.videos);
    let up_next = is_series.then(|| next_to_watch(&detail.videos)).flatten();
    let active_season = if seasons.contains(&state.library.selected_season) {
        state.library.selected_season
    } else if let Some(ep) = up_next {
        ep.season
    } else {
        seasons
            .iter()
            .copied()
            .find(|&s| s > 0)
            .or_else(|| seasons.first().copied())
            .unwrap_or(1)
    };

    let hero = hero(
        state, &detail, &versions, is_series, &seasons, up_next, w, h,
    );
    let back = el()
        .key("detail-back-overlay")
        .pin(Some(g), Some(12.0), None, None)
        .child(
            el().key("detail-back")
                .role("button")
                .label("Back".to_string())
                .h(32.0)
                .px(14.0)
                .gap(6.0)
                .center_y()
                .radius(999.0)
                .fill(exo_kit::on_art_fill())
                .hit()
                .focusable(true)
                .focus_ring(2.0, 2.0, focus_ring_color())
                .cursor(Cursor::Pointer)
                .hover(hover_fill())
                .motion(exo_kit::MOTION_OUT)
                .on_press(|s: &mut AppState| {
                    s.go_back();
                })
                .child(icon_back(14.0, FG))
                .child(text("Back").font(type_label()).color(FG)),
        );

    let mut blocks: Vec<El> = Vec::new();

    if state.library.versions_sheet_open && !versions.is_empty() {
        let target_play_id = if is_series {
            up_next
                .map(|e| e.id.clone())
                .unwrap_or_else(|| detail.id.clone())
        } else {
            detail.id.clone()
        };
        let target_title = if is_series {
            up_next
                .map(|e| format!("{} · {}", detail.name, episode_code(e.season, e.episode)))
                .unwrap_or_else(|| detail.name.clone())
        } else {
            detail.name.clone()
        };
        let show_id = is_series.then(|| detail.id.clone());
        blocks.push(el().w_full().max_w(760.0).child(versions_panel(
            &versions,
            target_play_id,
            target_title,
            show_id,
        )));
    }

    if is_series {
        let season_episodes: Vec<&EpisodeItem> = detail
            .videos
            .iter()
            .filter(|ep| ep.season == active_season)
            .collect();
        blocks.push(
            col()
                .w_full()
                .gap(14.0)
                .child(seasons_header(
                    &seasons,
                    active_season,
                    season_episodes.len(),
                    w,
                ))
                .child(crate::shared_shelf::episode_grid(
                    state,
                    &detail,
                    &season_episodes,
                    w,
                )),
        );
    }

    if !detail.people.is_empty() {
        blocks.push(cast_row(state, "detail-cast", &detail.people, w));
    }

    if !detail.similar.is_empty() {
        blocks.push(poster_shelf(
            state,
            "detail-similar",
            "More like this",
            &detail.similar,
            w,
            None,
        ));
    }

    col()
        .key("cinema-detail")
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(BG)
        .scroll(rune::ScrollSpec {
            stick_bottom: false,
        })
        .scroll_fade(exo_kit::page_scroll_fade())
        .child(
            col()
                .w_full()
                .pb(60.0)
                .child(el().w_full().child(hero).child(back))
                .child(
                    col()
                        .w_full()
                        .px(g)
                        .mt(-crate::shared_layout::SHELF_RISE)
                        .gap(SECTION_GAP)
                        .children(blocks),
                ),
        )
        .exo_page_scroll_bar()
}

#[allow(clippy::too_many_arguments)]
fn hero(
    state: &AppState,
    detail: &TitleDetail,
    versions: &[MediaVersion],
    is_series: bool,
    seasons: &[i32],
    up_next: Option<&EpisodeItem>,
    w: f32,
    h: f32,
) -> El {
    let mut meta: Vec<String> = Vec::new();
    if let Some(ref year) = detail.year
        && !year.is_empty()
    {
        meta.push(year.clone());
    }
    let season_count = seasons.iter().filter(|&&s| s > 0).count();
    if is_series && season_count > 0 {
        meta.push(if season_count == 1 {
            "1 season".to_string()
        } else {
            format!("{season_count} seasons")
        });
    } else if let Some(ref rt) = detail.runtime
        && !rt.is_empty()
    {
        meta.push(rt.clone());
    }
    if let Some(ref rating) = detail.imdb_rating
        && !rating.is_empty()
    {
        meta.push(format!("{rating} rating"));
    }
    for genre in detail.genres.iter().take(3) {
        meta.push(genre.clone());
    }

    let watched = detail.watched_at.is_some()
        || (is_series
            && !detail.videos.is_empty()
            && detail.videos.iter().all(|ep| ep.watched_at.is_some()));

    let (play_id, play_title, play_show_id, play_resume, play_label, play_sub) = if is_series {
        if let Some(ep) = up_next {
            let resumable = ep.position.as_ref().is_some_and(|p| p.ms > 0);
            let code = episode_code(ep.season, ep.episode);
            (
                ep.id.clone(),
                format!("{} · {code}", detail.name),
                Some(detail.id.clone()),
                resumable,
                if resumable {
                    format!("Resume {code}")
                } else {
                    format!("Play {code}")
                },
                ep.name.clone(),
            )
        } else {
            (
                detail.id.clone(),
                detail.name.clone(),
                Some(detail.id.clone()),
                false,
                "Play".into(),
                None,
            )
        }
    } else {
        let resumable = detail.position.as_ref().is_some_and(|p| p.ms > 0);
        (
            detail.id.clone(),
            detail.name.clone(),
            None,
            resumable,
            if resumable {
                "Resume".into()
            } else {
                "Play".into()
            },
            None,
        )
    };

    let pos = if is_series {
        up_next.and_then(|e| e.position.as_ref())
    } else {
        detail.position.as_ref()
    };
    let progress = pos.map(|p| {
        let frac = progress_fraction(p);
        let note = match format_remaining_ms(p) {
            Some(left) => format!("{} watched · {left}", format_elapsed_ms(p.ms)),
            None => format!("{} watched", format_elapsed_ms(p.ms)),
        };
        (frac, note)
    });

    let watched_id = detail.id.clone();
    let next_watched = !watched;
    let fav_id = detail.id.clone();
    let fav_title = detail.name.clone();
    let fav_kind = detail.kind.clone();
    let fav_poster = detail.poster.clone();
    let fav_next = !detail.saved;

    let tight = crate::shared_layout::hero_h(w, h) < 340.0;
    let mut builder = Hero::new("detail-hero", detail.name.clone())
        .logo(detail.logo.clone())
        .kicker((!tight).then(|| if is_series { "Series" } else { "Film" }.to_string()))
        .subtitle(play_sub)
        .meta(meta)
        .badges(detail.badges.clone())
        .overview(detail.description.clone())
        .backdrop(detail.background.clone().or_else(|| detail.poster.clone()))
        .action(
            Btn::primary("detail-play", play_label)
                .hero()
                .icon(icon_play(15.0, PRIMARY_FG))
                .on_press(move |s: &mut AppState| {
                    play_item(
                        s,
                        play_id.clone(),
                        play_resume,
                        None,
                        play_title.clone(),
                        play_show_id.clone(),
                    );
                }),
        )
        .action(
            Btn::quiet(
                "detail-watched",
                if watched { "Watched" } else { "Mark watched" },
            )
            .hero()
            .icon(icon_check(14.0, if watched { good() } else { FG }))
            .on_press(move |s: &mut AppState| {
                toggle_watched(s, watched_id.clone(), next_watched);
            }),
        )
        .action(
            Btn::quiet(
                "detail-watchlist",
                if detail.saved {
                    "In Up Next"
                } else {
                    "Add to Up Next"
                },
            )
            .hero()
            .icon(if detail.saved {
                icon_bookmark_filled(14.0, FG)
            } else {
                icon_bookmark(14.0, FG)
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
        );

    if tight {
        builder = builder
            .clear_top(exo_kit::TOP_BAR_H + 52.0)
            .min_height(304.0);
    }

    if versions.len() > 1 && !tight {
        let best = versions
            .iter()
            .find(|v| v.best)
            .or_else(|| versions.first());
        let summary = best
            .map(version_short_label)
            .unwrap_or_else(|| format!("{} versions", versions.len()));
        let open = state.library.versions_sheet_open;
        builder = builder.action(
            Btn::quiet("detail-versions-toggle", summary)
                .hero()
                .icon(if open {
                    icon_chevron_up(14.0, FG)
                } else {
                    icon_chevron_down(14.0, FG)
                })
                .on_press(|s: &mut AppState| {
                    s.library.versions_sheet_open = !s.library.versions_sheet_open;
                }),
        );
    }

    if let Some((frac, note)) = progress {
        builder = builder.progress(Some(frac), Some(note));
    }

    builder.build(state, w, h)
}

fn loading_page(state: &AppState) -> El {
    let w = state.window_width;
    let hero = crate::shared_layout::hero_h(w, state.window_height);
    let bar = |key: &str, width: f32, height: f32| {
        el().key(key.to_string())
            .w(width)
            .h(height)
            .radius(4.0)
            .fill(exo_kit::placeholder_fill())
    };
    page_shell(
        "cinema-detail",
        vec![
            el().key("detail-skeleton-hero")
                .w_full()
                .h(hero)
                .fill(exo_kit::placeholder_fill()),
            col()
                .w_full()
                .gap(12.0)
                .child(bar("detail-skeleton-title", (w * 0.3).min(320.0), 20.0))
                .child(bar("detail-skeleton-copy", (w * 0.5).min(520.0), 12.0))
                .child(bar("detail-skeleton-copy-2", (w * 0.4).min(420.0), 12.0))
                .child(
                    text("Loading this title…")
                        .key("detail-skeleton-words")
                        .font(type_body())
                        .color(fg_secondary()),
                ),
        ],
        w,
        state.window_height,
    )
}

fn collect_seasons(videos: &[EpisodeItem]) -> Vec<i32> {
    let mut set = BTreeSet::new();
    for ep in videos {
        set.insert(ep.season);
    }
    let mut list: Vec<i32> = set.into_iter().filter(|&s| s > 0).collect();
    if videos.iter().any(|v| v.season == 0) {
        list.push(0);
    }
    list
}

fn next_to_watch(videos: &[EpisodeItem]) -> Option<&EpisodeItem> {
    let numbered: Vec<&EpisodeItem> = videos.iter().filter(|v| v.season > 0).collect();
    let pool = if numbered.is_empty() {
        videos.iter().collect::<Vec<_>>()
    } else {
        numbered
    };
    if pool.is_empty() {
        return None;
    }
    let in_progress = pool
        .iter()
        .copied()
        .filter(|v| v.position.as_ref().is_some_and(|p| p.ms > 0))
        .max_by_key(|v| v.position.as_ref().and_then(|p| p.at).unwrap_or(0));
    let last_watched_idx = pool
        .iter()
        .enumerate()
        .filter_map(|(i, v)| v.watched_at.map(|at| (i, at)))
        .max_by_key(|(_, at)| *at)
        .map(|(i, _)| i);
    if let Some(under_way) = in_progress {
        let under_way_at = under_way.position.as_ref().and_then(|p| p.at).unwrap_or(0);
        let last_at = last_watched_idx
            .and_then(|i| pool[i].watched_at)
            .unwrap_or(0);
        if under_way_at >= last_at {
            return Some(under_way);
        }
    }
    if let Some(last_idx) = last_watched_idx
        && let Some(next) = pool[last_idx + 1..]
            .iter()
            .copied()
            .find(|v| v.watched_at.is_none())
    {
        return Some(next);
    }
    pool.iter()
        .copied()
        .find(|v| v.watched_at.is_none())
        .or_else(|| pool.first().copied())
}

fn version_short_label(v: &MediaVersion) -> String {
    let mut parts = Vec::new();
    if let Some(h) = v.height {
        parts.push(format!("{h}p"));
    }
    if let Some(ref r) = v.range
        && !r.is_empty()
        && r != "SDR"
    {
        parts.push(r.clone());
    }
    if let Some(ref ac) = v.audio_codec
        && !ac.is_empty()
    {
        parts.push(ac.to_ascii_uppercase());
    }
    if parts.is_empty() {
        v.name.clone().unwrap_or_else(|| "Source".into())
    } else {
        parts.join(" · ")
    }
}

fn versions_panel(
    versions: &[MediaVersion],
    play_id: String,
    title_hint: String,
    show_id: Option<String>,
) -> El {
    let mut card = panel(
        "detail-versions-panel",
        Some("Play a version"),
        Ground::Void,
    );
    for (idx, v) in versions.iter().enumerate() {
        if idx > 0 {
            card = card.child(divider());
        }
        let mut specs = Vec::new();
        if let Some(h) = v.height {
            specs.push(format!("{h}p"));
        }
        if let Some(ref r) = v.range
            && !r.is_empty()
        {
            specs.push(r.clone());
        }
        if let Some(ref vc) = v.video_codec
            && !vc.is_empty()
        {
            specs.push(vc.to_ascii_uppercase());
        }
        if let Some(ref ac) = v.audio_codec
            && !ac.is_empty()
        {
            let mut audio = ac.to_ascii_uppercase();
            if let Some(ch) = v.channels {
                let ch_str = format_channels(ch);
                if !ch_str.is_empty() {
                    audio.push(' ');
                    audio.push_str(ch_str);
                }
            }
            specs.push(audio);
        }
        if let Some(br) = v.bitrate {
            let b = format_bitrate(br);
            if !b.is_empty() {
                specs.push(b);
            }
        }
        if let Some(sz) = v.size {
            let s = format_bytes(sz);
            if !s.is_empty() {
                specs.push(s);
            }
        }
        let name = v
            .name
            .clone()
            .unwrap_or_else(|| format!("Version {}", idx + 1));
        let pid = play_id.clone();
        let th = title_hint.clone();
        let sid = show_id.clone();
        let source_id = v.id;
        let specs_line = specs.join(" · ");
        card = card.child(
            row()
                .key(format!("detail-version-row-{idx}"))
                .role("button")
                .label(name.clone())
                .w_full()
                .px(10.0)
                .py(12.0)
                .gap(12.0)
                .center_y()
                .justify_between()
                .fill(BG)
                .hover(hover_fill())
                .press(pressed_fill())
                .hover_motion(exo_kit::MOTION_OUT, exo_kit::MOTION_IN)
                .hit()
                .focusable(true)
                .cursor(Cursor::Pointer)
                .focus_ring(2.0, 2.0, focus_ring_color())
                .on_press(move |s: &mut AppState| {
                    play_item(
                        s,
                        pid.clone(),
                        true,
                        Some(source_id),
                        th.clone(),
                        sid.clone(),
                    );
                })
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(4.0)
                        .child(
                            row()
                                .gap(8.0)
                                .center_y()
                                .child(
                                    text(name.clone())
                                        .font(type_body())
                                        .color(FG)
                                        .max_w(420.0)
                                        .truncate()
                                        .help(name),
                                )
                                .children(v.best.then(|| status_text("Best".into(), Tone::Good))),
                        )
                        .child(
                            text(specs_line.clone())
                                .font(type_mono())
                                .color(fg_secondary())
                                .max_w(520.0)
                                .truncate()
                                .help(specs_line),
                        ),
                )
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(icon_play(13.0, fg_secondary()))
                        .child(text("Play").font(type_label()).color(fg_secondary())),
                ),
        );
    }
    card
}

fn seasons_header(seasons: &[i32], active_season: i32, episode_count: usize, w: f32) -> El {
    let tabs = row()
        .gap(6.0)
        .flex_wrap()
        .children(seasons.iter().map(|&season_num| {
            let label = if season_num == 0 {
                "Specials".to_string()
            } else {
                format!("Season {season_num}")
            };
            Chip::new(
                format!("detail-season-{season_num}"),
                label,
                season_num == active_season,
            )
            .on_press(move |s: &mut AppState| {
                s.library.selected_season = season_num;
            })
        }));
    let _ = w;
    col()
        .w_full()
        .gap(10.0)
        .child(page_head(
            "detail-episodes",
            "Episodes",
            Some(episode_count),
            None,
        ))
        .child(tabs)
}
