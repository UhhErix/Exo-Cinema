use crate::shared_hero::{Hero, hero_button};
use crate::shared_layout::{COPY_MAX, SECTION_GAP, page_head, page_shell};
use crate::shared_shelf::{cast_row, poster_shelf};
use crate::shell::{
    effective_detail, effective_versions, episode_code, format_bitrate, format_bytes,
    format_channels, format_elapsed_ms, format_remaining_ms, play_item, progress_fraction,
    toggle_favorite, toggle_watched,
};
use crate::state::AppState;
use cinema_rpc::{EpisodeItem, MediaVersion, TitleDetail};
use exo_kit::{
    BG, Btn, BtnSize, CONTROL_GAP, Chip, EmptyState, ExoScrollBar, FG, PAGE_BOTTOM, PRIMARY_FG,
    SPACE_8, SPACE_12, SPACE_32, Section, SelectableRow, Skeleton, Tone, fg_secondary, icon_back,
    icon_bookmark, icon_bookmark_filled, icon_check, icon_chevron_down, icon_chevron_left,
    icon_chevron_up, icon_play, room_gutter, status_text, type_body, type_label,
};
use rune::{Cx, El, col, el, row, text};
use std::collections::BTreeSet;

thread_local! {
    static PLAY_INTENT: std::cell::RefCell<Option<(String, std::time::Instant)>> = const { std::cell::RefCell::new(None) };
}

/// The host keeps a look at a link for a minute; the same title is said again only after most of it has passed.
const PLAY_INTENT_EVERY: std::time::Duration = std::time::Duration::from_secs(50);

/// The pointer rests on Play: the host looks at the link Play would open, so Play doesn't wait for it. Only on the
/// pointer's say, never when a page opens: a link looked at can make its host start fetching the file.
fn play_intent(s: &AppState, id: &str) {
    let fresh = PLAY_INTENT.with(|cell| {
        let mut last = cell.borrow_mut();
        if last
            .as_ref()
            .is_some_and(|(sent, at)| sent == id && at.elapsed() < PLAY_INTENT_EVERY)
        {
            return false;
        }
        *last = Some((id.to_string(), std::time::Instant::now()));
        true
    });
    if fresh && let Some(ref rpc) = s.rpc {
        let _ = rpc.send_play_intent(id);
    }
}

#[cfg(test)]
pub(crate) fn play_intent_said() -> Option<String> {
    PLAY_INTENT.with(|cell| cell.borrow().as_ref().map(|(id, _)| id.clone()))
}

pub fn view(state: &AppState, id: &str, _cx: &mut Cx<AppState>) -> El {
    let w = state.window_width;
    let h = state.window_height;
    let g = room_gutter(w);
    let (detail_opt, loading) = effective_detail(state, id);

    if loading {
        return loading_page(state);
    }

    let Some(detail) = detail_opt else {
        return {
            page_shell(
                "cinema-detail",
                vec![
                    el().w_full().py(SPACE_32).child(
                        EmptyState::new(
                            "This title is unavailable",
                            state
                                .answers
                                .get(&format!("title:{id}"))
                                .and_then(exo_kit::Answer::reason)
                                .unwrap_or(
                                    "The server did not return it. Go back and pick another.",
                                ),
                        )
                        .action(
                            Btn::quiet("detail-empty-back", "Go back")
                                .icon(icon_back(14.0, FG))
                                .on_press(|s: &mut AppState| {
                                    s.go_back();
                                }),
                        )
                        .build(),
                    ),
                ],
                w,
                h,
            )
        };
    };

    let versions = effective_versions(state, &detail.id);
    let is_series = detail.kind == "series" || !detail.videos.is_empty();
    let seasons = collect_seasons(&detail.videos);
    let up_next = is_series.then(|| next_to_watch(&detail.videos)).flatten();
    let active_season = resolve_active_season(
        state.library.remembered_season(&detail.id),
        &seasons,
        up_next.map(|ep| ep.season),
    );

    let hero = hero(
        state, &detail, &versions, is_series, &seasons, up_next, w, h,
    );
    let back = el()
        .key("detail-back-overlay")
        .pin(Some(g), Some(exo_kit::TOP_BAR_ROOM_INSET), None, None)
        .child(hero_button(
            state,
            detail_over_art(&detail),
            Btn::quiet("detail-back", "Back")
                .compact()
                .icon(icon_chevron_left(16.0, FG).key("detail-back-icon")),
            |s: &mut AppState| {
                s.go_back();
            },
        ));

    let mut blocks: Vec<El> = Vec::new();

    if let Some(overview) = tight_overview(w, h, detail.description.as_deref()) {
        blocks.push(
            text(overview.to_string())
                .key("detail-overview")
                .pt(exo_kit::SPACE_4)
                .font(type_body())
                .color(fg_secondary())
                .w_full()
                .max_w(COPY_MAX)
                .max_lines(3)
                .wrap(),
        );
    }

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
        blocks.push(exo_kit::apply_sheet_motion(
            el().key("detail-versions-wrap")
                .w_full()
                .max_w(760.0)
                .child(versions_panel(
                    &versions,
                    target_play_id,
                    target_title,
                    show_id,
                )),
        ));
    }

    if is_series && !detail.videos.is_empty() {
        let season_episodes: Vec<&EpisodeItem> = detail
            .videos
            .iter()
            .filter(|ep| ep.season == active_season)
            .collect();
        blocks.push(
            col()
                .w_full()
                .gap(SPACE_12)
                .child(seasons_header(
                    &detail.id,
                    &seasons,
                    active_season,
                    season_episodes.len(),
                    w,
                ))
                .child(exo_kit::swap_pane(
                    el().key(format!("detail-season-pane-{}-{active_season}", detail.id))
                        .w_full()
                        .child(crate::shared_shelf::episode_grid(
                            state,
                            &detail,
                            &season_episodes,
                            w,
                        )),
                    8.0,
                    exo_kit::motion_reduced(),
                )),
        );
    } else if is_series {
        blocks.push(
            text("No episodes available")
                .key("detail-episodes-empty")
                .font(type_body())
                .color(fg_secondary())
                .wrap(),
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
        .scroll_margin(exo_kit::TOP_BAR_ROOM_INSET)
        .scroll_fade(exo_kit::room_scroll_fade())
        .child(
            col()
                .w_full()
                .pb(PAGE_BOTTOM)
                .child(el().w_full().child(hero).child(back))
                .child(
                    col()
                        .w_full()
                        .px(g)
                        .mt(if hero_is_tight(w, h) {
                            -SPACE_8
                        } else {
                            -crate::shared_layout::SHELF_RISE
                        })
                        .gap(SECTION_GAP)
                        .children(blocks),
                ),
        )
        .exo_page_scroll_bar()
}

pub(crate) fn detail_over_art(detail: &TitleDetail) -> bool {
    detail
        .background
        .as_deref()
        .filter(|url| !url.is_empty())
        .or_else(|| detail.poster.as_deref().filter(|url| !url.is_empty()))
        .is_some()
}

fn hero_is_tight(w: f32, h: f32) -> bool {
    crate::shared_layout::hero_h(w, h) < 340.0
}

fn tight_overview(w: f32, h: f32, description: Option<&str>) -> Option<&str> {
    if hero_is_tight(w, h) {
        description.filter(|words| !words.trim().is_empty())
    } else {
        None
    }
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

    let tight = hero_is_tight(w, h);
    let action_size = if tight && w < exo_kit::scaled(700.0) && versions.len() > 1 {
        BtnSize::Compact
    } else {
        BtnSize::Hero
    };
    let over_art = detail_over_art(detail);
    let intent_id = play_id.clone();
    let mut builder = Hero::new("detail-hero", detail.name.clone())
        .clear_top(exo_kit::TOP_BAR_H + 52.0)
        .logo(detail.logo.clone())
        .kicker((!tight).then(|| if is_series { "Series" } else { "Film" }.to_string()))
        .subtitle(play_sub)
        .meta(meta)
        .badges(detail.badges.clone())
        .overview(if tight {
            None
        } else {
            detail.description.clone()
        })
        .backdrop(detail.background.clone().or_else(|| detail.poster.clone()))
        .fallback_backdrop(detail.poster.clone())
        .action(
            Btn::primary("detail-play", play_label)
                .answer(state.answers.get(&format!("play:{play_id}")))
                .size(action_size)
                .icon(icon_play(action_size.icon_size(), PRIMARY_FG))
                .on_press(move |s: &mut AppState| {
                    play_item(
                        s,
                        play_id.clone(),
                        play_resume,
                        None,
                        play_title.clone(),
                        play_show_id.clone(),
                    );
                })
                .on_hover_change(move |s: &mut AppState, hovering, _tx: &mut rune::Tx| {
                    if hovering {
                        play_intent(s, &intent_id);
                    }
                }),
        )
        .action(hero_button(
            state,
            over_art,
            Btn::quiet(
                "detail-watched",
                if watched { "Watched" } else { "Mark watched" },
            )
            .size(action_size)
            .icon(icon_check(action_size.icon_size().min(18.0), FG))
            .answer(state.answers.get(&format!("watched:{watched_id}")))
            .checked(watched)
            .aria_label(if watched {
                "Mark unwatched"
            } else {
                "Mark watched"
            }),
            move |s: &mut AppState| {
                toggle_watched(s, watched_id.clone(), next_watched);
            },
        ))
        .action(hero_button(
            state,
            over_art,
            Btn::quiet(
                "detail-watchlist",
                if detail.saved {
                    "In Up Next"
                } else {
                    "Add to Up Next"
                },
            )
            .size(action_size)
            .icon(if detail.saved {
                icon_bookmark_filled(action_size.icon_size().min(18.0), FG)
            } else {
                icon_bookmark(action_size.icon_size().min(18.0), FG)
            })
            .answer(state.answers.get(&format!("save:{fav_id}")))
            .checked(detail.saved)
            .aria_label(if detail.saved {
                "Remove from Up Next"
            } else {
                "Add to Up Next"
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
        ));

    if tight {
        builder = builder.min_height(338.0);
    }

    if versions.len() > 1 {
        let best = versions
            .iter()
            .find(|v| v.best)
            .or_else(|| versions.first());
        let summary = best
            .map(version_short_label)
            .unwrap_or_else(|| format!("{} versions", versions.len()));
        let open = state.library.versions_sheet_open;
        builder = builder.action(hero_button(
            state,
            over_art,
            Btn::quiet("detail-versions-toggle", summary)
                .size(action_size)
                .icon(if open {
                    icon_chevron_up(action_size.icon_size().min(18.0), FG)
                } else {
                    icon_chevron_down(action_size.icon_size().min(18.0), FG)
                })
                .expanded(open),
            |s: &mut AppState| {
                s.library.versions_sheet_open = !s.library.versions_sheet_open;
            },
        ));
    }

    if let Some((frac, note)) = progress {
        builder = builder.progress(Some(frac), Some(note));
    }

    builder.build(state, w, h)
}

fn loading_page(state: &AppState) -> El {
    let w = state.window_width;
    let h = state.window_height;
    let g = room_gutter(w);
    let hero = crate::shared_layout::hero_h(w, h);
    let hero = if hero_is_tight(w, h) {
        hero.max(338.0).min(h)
    } else {
        hero
    };
    let bars = col()
        .w_full()
        .gap(SPACE_12)
        .child(Skeleton::line((w * 0.3).min(320.0)).key("detail-skeleton-title"))
        .child(Skeleton::line((w * 0.5).min(520.0)).key("detail-skeleton-copy"))
        .child(Skeleton::line((w * 0.4).min(420.0)).key("detail-skeleton-copy-2"))
        .child(
            text("Loading this title…")
                .key("detail-skeleton-words")
                .font(type_body())
                .color(fg_secondary()),
        );

    col()
        .key("cinema-detail")
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(BG)
        .scroll(rune::ScrollSpec {
            stick_bottom: false,
        })
        .scroll_margin(exo_kit::TOP_BAR_ROOM_INSET)
        .scroll_fade(exo_kit::room_scroll_fade())
        .child(
            col()
                .w_full()
                .pb(PAGE_BOTTOM)
                .child(
                    el().key("detail-skeleton-hero")
                        .w_full()
                        .h(hero)
                        .fill(exo_kit::placeholder_fill()),
                )
                .child(col().w_full().px(g).child(bars)),
        )
        .exo_page_scroll_bar()
}

fn resolve_active_season(
    remembered: Option<i32>,
    seasons: &[i32],
    up_next_season: Option<i32>,
) -> i32 {
    if let Some(season) = remembered.filter(|s| seasons.contains(s)) {
        return season;
    }
    if let Some(season) = up_next_season.filter(|s| seasons.contains(s)) {
        return season;
    }
    seasons
        .iter()
        .copied()
        .find(|&s| s > 0)
        .or_else(|| seasons.first().copied())
        .unwrap_or(1)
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
    let total = versions.len();
    let rows: Vec<El> = versions
        .iter()
        .enumerate()
        .map(|(idx, v)| {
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
            let trailing = row()
                .gap(SPACE_8)
                .center_y()
                .children(v.best.then(|| status_text("Best".into(), Tone::Good)))
                .child(icon_play(13.0, fg_secondary()))
                .child(text("Play").font(type_label()).color(fg_secondary()));
            SelectableRow::standard(format!("detail-version-row-{idx}"), name.clone())
                .subtitle(specs_line)
                .trailing(trailing)
                .divider(idx + 1 < total)
                .aria_label(name)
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
        })
        .collect();
    Section::titled("Play a version")
        .key("detail-versions-panel")
        .children(rows)
        .build()
}

fn seasons_header(
    detail_id: &str,
    seasons: &[i32],
    active_season: i32,
    episode_count: usize,
    w: f32,
) -> El {
    let tabs = el()
        .w_full()
        .min_w(0.0)
        .scroll_x()
        .scroll_edge_fade(exo_kit::SPACE_24)
        .scroll_margin(exo_kit::SPACE_24)
        .child(
            row()
                .role("tablist")
                .label("Seasons")
                .focus_group()
                .gap(CONTROL_GAP)
                .py(exo_kit::FOCUS_RING_WIDTH + exo_kit::FOCUS_RING_OFFSET)
                .children(seasons.iter().map(|&season_num| {
                    let label = if season_num == 0 {
                        "Specials".to_string()
                    } else {
                        format!("Season {season_num}")
                    };
                    let detail_id = detail_id.to_string();
                    Chip::new(
                        format!("detail-season-{season_num}"),
                        label,
                        season_num == active_season,
                    )
                    .on_press(move |s: &mut AppState| {
                        s.library.remember_season(&detail_id, season_num);
                    })
                })),
        );
    let _ = w;
    col()
        .w_full()
        .gap(SPACE_12)
        .child(page_head(
            "detail-episodes",
            "Episodes",
            Some(episode_count),
            None,
        ))
        .child(tabs)
}
