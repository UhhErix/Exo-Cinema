use crate::image_cache::ArtRoom;
use crate::shell::{
    adaptive_hero_button, art_placeholder_box, effective_detail, effective_versions, episode_code,
    format_bitrate, format_bytes, format_channels, format_elapsed_ms, format_remaining_ms,
    play_item, progress_fraction, resolve_art, title_accent_tint, toggle_favorite, toggle_watched,
};
use crate::state::AppState;
use cinema_rpc::{EpisodeItem, MediaVersion, TitleDetail};
use exo_kit::{
    BG, BadgeTone, Btn, Chip, EmptyTone, ExoScrollBar, FG, FOCUS_RING_OFFSET, FOCUS_RING_WIDTH,
    IconBtn, PAGE_GUTTER, PRIMARY_FG, RADIUS_CARD, RADIUS_PANEL, RADIUS_PILL, RADIUS_SMALL,
    SPRING_BASE, SPRING_QUICK, accent, border_elevated, card_border, chip_row, divider,
    empty_state, fg_faint, fg_muted, fg_secondary, focus_ring_color, good, hairline, hex,
    hover_fill, icon_back, icon_bookmark, icon_bookmark_filled, icon_check, icon_chevron_down,
    icon_chevron_up, icon_play, icon_star_filled, page_scroll_fade, pressed_fill,
    progress_bar_fill, spinner, status_badge, type_body, type_control, type_display, type_label,
    type_mono, type_read, type_section, type_small, type_title, warn,
};
use rune::{Cursor, Cx, El, ScrollSpec, SurfaceFit, col, el, row, text};
use std::collections::BTreeSet;

pub fn view(state: &AppState, id: &str, cx: &mut Cx<AppState>) -> El {
    let scale = cx.env().scale;
    let window_width = cx.window_size().0;
    let (detail_opt, loading) = effective_detail(state, id);

    let Some(detail) = detail_opt else {
        let body = if loading {
            row()
                .w_full()
                .py(120.0)
                .center()
                .gap(12.0)
                .child(spinner("detail-loading-spin", 18.0, FG))
                .child(
                    text("Loading title details...")
                        .font(type_body())
                        .color(fg_muted()),
                )
        } else {
            el().w_full().pt(96.0).child(empty_state(
                "Title unavailable",
                Some("We could not load metadata for this item from your Jellyfin server."),
                None,
                EmptyTone::Neutral,
                vec![
                    Btn::secondary("detail-empty-back", "Go back")
                        .icon(icon_back(14.0, FG))
                        .on_press(|s: &mut AppState| {
                            s.go_back();
                        }),
                ],
            ))
        };
        return col()
            .key("cinema-detail")
            .w_full()
            .h_full()
            .fill(BG)
            .child(body);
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

    let hero = detail_hero(
        state,
        &detail,
        &versions,
        is_series,
        &seasons,
        up_next,
        scale,
        window_width,
    );

    let mut content = col().w_full().pb(56.0).gap(24.0).child(hero);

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
        content = content.child(el().w_full().px(PAGE_GUTTER + 8.0).child(versions_panel(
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
        content = content.child(
            col()
                .w_full()
                .px(PAGE_GUTTER + 8.0)
                .gap(16.0)
                .child(seasons_header(
                    &seasons,
                    active_season,
                    season_episodes.len(),
                ))
                .child(episodes_list(state, &detail, &season_episodes, scale)),
        );
    }

    col()
        .key("cinema-detail")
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

#[allow(clippy::too_many_arguments)]
fn detail_hero(
    state: &AppState,
    detail: &TitleDetail,
    versions: &[MediaVersion],
    is_series: bool,
    seasons: &[i32],
    up_next: Option<&EpisodeItem>,
    scale: f32,
    window_width: f32,
) -> El {
    let backdrop_url = detail.background.as_deref().or(detail.poster.as_deref());
    let backdrop_img = resolve_art(
        state,
        backdrop_url,
        ArtRoom::Detail,
        (window_width * scale).ceil().clamp(1440.0, 3840.0),
        scale,
    );
    let tint = title_accent_tint(&detail.name);

    let art_layer = if let Some(image) = backdrop_img {
        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .pixels_fit(image.pixels(), SurfaceFit::Fill)
    } else {
        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .linear_gradient(
                135.0,
                [
                    (0.0, hex(0x0c1423, 1.0)),
                    (0.45, tint),
                    (0.84, hex(0x06090f, 1.0)),
                    (1.0, BG),
                ],
            )
    };

    let bottom_scrim = el()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .linear_gradient(
            180.0,
            [
                (0.0, BG.alpha(0.24)),
                (0.45, BG.alpha(0.55)),
                (0.86, BG.alpha(0.95)),
                (1.0, BG),
            ],
        );

    let left_scrim = el()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .linear_gradient(
            90.0,
            [
                (0.0, BG.alpha(0.84)),
                (0.52, BG.alpha(0.42)),
                (1.0, BG.alpha(0.10)),
            ],
        );

    let poster_img = resolve_art(
        state,
        detail.poster.as_deref(),
        ArtRoom::Detail,
        420.0,
        scale,
    );
    let poster = art_placeholder_box(
        &detail.name,
        &detail.kind,
        180.0,
        270.0,
        RADIUS_CARD,
        poster_img,
    );

    let mut meta_parts: Vec<El> = Vec::new();
    if let Some(ref year) = detail.year
        && !year.is_empty()
    {
        meta_parts.push(text(year.clone()).font(type_small()).color(fg_secondary()));
    }
    let season_count = seasons.iter().filter(|&&s| s > 0).count();
    if is_series && season_count > 0 {
        if !meta_parts.is_empty() {
            meta_parts.push(text("·").font(type_small()).color(fg_muted()));
        }
        let s_lbl = if season_count == 1 {
            "1 season".to_string()
        } else {
            format!("{season_count} seasons")
        };
        meta_parts.push(text(s_lbl).font(type_small()).color(fg_secondary()));
    } else if let Some(ref rt) = detail.runtime
        && !rt.is_empty()
    {
        if !meta_parts.is_empty() {
            meta_parts.push(text("·").font(type_small()).color(fg_muted()));
        }
        meta_parts.push(text(rt.clone()).font(type_mono()).color(fg_secondary()));
    }
    if let Some(ref rating) = detail.imdb_rating
        && !rating.is_empty()
    {
        if !meta_parts.is_empty() {
            meta_parts.push(text("·").font(type_small()).color(fg_muted()));
        }
        meta_parts.push(
            row()
                .gap(4.0)
                .center_y()
                .child(icon_star_filled(12.0, warn()))
                .child(text(rating.clone()).font(type_small()).color(FG)),
        );
    }

    let watched = detail.watched_at.is_some()
        || (is_series
            && !detail.videos.is_empty()
            && detail.videos.iter().all(|ep| ep.watched_at.is_some()));

    if watched {
        meta_parts.push(status_badge("Watched".into(), BadgeTone::Good));
    }

    let genre_pills: Vec<El> = detail
        .genres
        .iter()
        .map(|g| {
            el().h(24.0)
                .px(10.0)
                .radius(RADIUS_PILL)
                .center()
                .fill(BG.alpha(0.55))
                .border(1.0, hairline())
                .child(text(g.clone()).font(type_label()).color(fg_secondary()))
        })
        .collect();

    let (play_id, play_title, play_show_id, play_resume, play_label) = if is_series {
        if let Some(ep) = up_next {
            let resumable = ep.position.as_ref().is_some_and(|p| p.ms > 0);
            let code = episode_code(ep.season, ep.episode);
            let label = if resumable {
                format!("Resume {code}")
            } else {
                format!("Play {code}")
            };
            (
                ep.id.clone(),
                format!("{} · {code}", detail.name),
                Some(detail.id.clone()),
                resumable,
                label,
            )
        } else {
            (
                detail.id.clone(),
                detail.name.clone(),
                Some(detail.id.clone()),
                false,
                "Play".into(),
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
        )
    };

    let play_cta = row()
        .key("detail-play")
        .role("button")
        .label(play_label.clone())
        .focusable(true)
        .focus_ring(FOCUS_RING_WIDTH, FOCUS_RING_OFFSET, focus_ring_color())
        .hit()
        .cursor(Cursor::Pointer)
        .press_on_down()
        .press_scale(0.97)
        .h(40.0)
        .min_w(124.0)
        .px(22.0)
        .gap(8.0)
        .justify_center()
        .center_y()
        .radius(RADIUS_PILL)
        .fill(FG)
        .hover(exo_kit::primary_hover_fill())
        .press(exo_kit::primary_press_fill())
        .hover_motion(SPRING_QUICK, SPRING_BASE)
        .motion(SPRING_QUICK)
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
        .child(icon_play(15.0, PRIMARY_FG))
        .child(text(play_label).font(type_section()).color(PRIMARY_FG));

    let watched_id = detail.id.clone();
    let next_watched = !watched;
    let watched_btn = adaptive_hero_button(
        "detail-watched",
        if watched { "Watched" } else { "Mark watched" },
        icon_check(14.0, if watched { good() } else { FG }),
        watched,
    )
    .on_press(move |s: &mut AppState| toggle_watched(s, watched_id.clone(), next_watched));

    let fav_id = detail.id.clone();
    let fav_title = detail.name.clone();
    let fav_kind = detail.kind.clone();
    let fav_poster = detail.poster.clone();
    let fav_next = !detail.saved;
    let fav_btn = adaptive_hero_button(
        "detail-watchlist",
        if detail.saved {
            "In Watchlist"
        } else {
            "Watchlist"
        },
        if detail.saved {
            icon_bookmark_filled(14.0, accent())
        } else {
            icon_bookmark(14.0, FG)
        },
        detail.saved,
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
    });

    let mut actions = row()
        .mt(4.0)
        .gap(10.0)
        .center_y()
        .flex_wrap()
        .child(play_cta);

    if versions.len() > 1 {
        let best = versions
            .iter()
            .find(|v| v.best)
            .or_else(|| versions.first());
        let ver_summary = best
            .map(version_short_label)
            .unwrap_or_else(|| format!("{} versions", versions.len()));
        let open = state.library.versions_sheet_open;
        let ver_btn = adaptive_hero_button(
            "detail-versions-toggle",
            ver_summary,
            if open {
                icon_chevron_up(14.0, FG)
            } else {
                icon_chevron_down(14.0, FG)
            },
            open,
        )
        .on_press(|s: &mut AppState| {
            s.library.versions_sheet_open = !s.library.versions_sheet_open;
        });
        actions = actions.child(ver_btn);
    }

    actions = actions.child(watched_btn).child(fav_btn);

    let mut info_col = col().grow(1.0).min_w(0.0).gap(12.0).child(
        text(detail.name.clone())
            .font(type_display())
            .color(FG)
            .w_full()
            .wrap(),
    );

    if !meta_parts.is_empty() {
        info_col = info_col.child(row().gap(8.0).center_y().flex_wrap().children(meta_parts));
    }

    if !genre_pills.is_empty() {
        info_col = info_col.child(row().gap(6.0).flex_wrap().children(genre_pills));
    }

    if let Some(ref overview) = detail.description
        && !overview.is_empty()
    {
        info_col = info_col.child(
            text(overview.clone())
                .font(type_read())
                .color(fg_secondary())
                .w_full()
                .max_w(700.0)
                .wrap(),
        );
    }

    let active_pos = if is_series {
        up_next.and_then(|e| e.position.as_ref())
    } else {
        detail.position.as_ref()
    };
    if let Some(pos) = active_pos {
        let frac = progress_fraction(pos);
        if frac > 0.0 {
            let mut progress_note = format!("{} watched", format_elapsed_ms(pos.ms));
            if let Some(left) = format_remaining_ms(pos) {
                progress_note.push_str(" · ");
                progress_note.push_str(&left);
            }
            info_col = info_col.child(
                col()
                    .w(340.0)
                    .gap(6.0)
                    .child(progress_bar_fill(frac))
                    .child(text(progress_note).font(type_small()).color(fg_muted())),
            );
        }
    }

    info_col = info_col.child(actions);

    el().key("detail-hero")
        .w_full()
        .min_h(388.0)
        .clip_rounded(0.0)
        .fill(BG)
        .child(art_layer)
        .child(bottom_scrim)
        .child(left_scrim)
        .child(
            col()
                .w_full()
                .px(PAGE_GUTTER + 8.0)
                .pt(20.0)
                .pb(28.0)
                .gap(20.0)
                .child(
                    row().w_full().justify_between().center_y().child(
                        adaptive_hero_button("detail-back", "Back", icon_back(14.0, FG), false)
                            .on_press(|s: &mut AppState| {
                                s.go_back();
                            }),
                    ),
                )
                .child(
                    row()
                        .w_full()
                        .gap(28.0)
                        .items_end()
                        .child(poster)
                        .child(info_col),
                ),
        )
}

fn version_short_label(v: &MediaVersion) -> String {
    let mut parts = Vec::new();
    if let Some(h) = v.height {
        parts.push(format!("{h}p"));
    }
    if let Some(ref r) = v.range
        && !r.is_empty()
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
    let mut card = col()
        .key("detail-versions-panel")
        .w_full()
        .radius(RADIUS_PANEL)
        .continuous_corners()
        .clip_rounded(RADIUS_PANEL)
        .fill(BG)
        .border(1.0, border_elevated())
        .child(
            row()
                .w_full()
                .px(18.0)
                .py(12.0)
                .justify_between()
                .center_y()
                .child(text("Choose version").font(type_section()).color(FG))
                .child(
                    text(format!("{} available", versions.len()))
                        .font(type_small())
                        .color(fg_muted()),
                ),
        )
        .child(divider());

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

        card = card.child(
            row()
                .key(format!("detail-version-row-{idx}"))
                .role("button")
                .label(name.clone())
                .w_full()
                .px(18.0)
                .py(12.0)
                .gap(12.0)
                .center_y()
                .justify_between()
                .fill(BG)
                .hover(hover_fill())
                .press(pressed_fill())
                .hover_motion(SPRING_QUICK, SPRING_BASE)
                .hit()
                .focusable(true)
                .cursor(Cursor::Pointer)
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
                                .child(text(name).font(type_control()).color(FG).truncate())
                                .children(
                                    v.best.then(|| status_badge("Best".into(), BadgeTone::Good)),
                                ),
                        )
                        .child(
                            text(specs.join(" · "))
                                .font(type_mono())
                                .color(fg_muted())
                                .truncate(),
                        ),
                )
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(icon_play(13.0, fg_muted()))
                        .child(text("Play").font(type_small()).color(fg_muted())),
                ),
        );
    }
    card
}

fn seasons_header(seasons: &[i32], active_season: i32, episode_count: usize) -> El {
    let ep_count_text = if episode_count == 1 {
        "1 episode".to_string()
    } else {
        format!("{episode_count} episodes")
    };

    let tabs = chip_row(seasons.iter().map(|&season_num| {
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

    row()
        .w_full()
        .justify_between()
        .center_y()
        .gap(16.0)
        .flex_wrap()
        .child(
            row()
                .gap(12.0)
                .center_y()
                .child(text("Episodes").font(type_title()).color(FG))
                .child(
                    el().h(22.0)
                        .px(8.0)
                        .radius(RADIUS_PILL)
                        .center()
                        .fill(BG)
                        .border(1.0, hairline())
                        .child(text(ep_count_text).font(type_label()).color(fg_muted())),
                ),
        )
        .child(tabs)
}

fn episodes_list(
    state: &AppState,
    detail: &TitleDetail,
    episodes: &[&EpisodeItem],
    scale: f32,
) -> El {
    if episodes.is_empty() {
        return el().w_full().py(32.0).child(
            text("No episodes available for this season.")
                .font(type_body())
                .color(fg_muted()),
        );
    }

    let cards: Vec<El> = episodes
        .iter()
        .enumerate()
        .map(|(i, ep)| episode_card(state, detail, ep, i, scale))
        .collect();

    col()
        .key("detail-episodes-list")
        .w_full()
        .gap(10.0)
        .children(cards)
}

fn episode_card(
    state: &AppState,
    detail: &TitleDetail,
    ep: &EpisodeItem,
    idx: usize,
    scale: f32,
) -> El {
    let still_url = ep.thumbnail.as_deref().or(detail.background.as_deref());
    let still_img = resolve_art(state, still_url, ArtRoom::Detail, 420.0, scale);
    let ep_title = ep
        .name
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("Untitled episode");
    let code = episode_code(ep.season, ep.episode);
    let mut still = art_placeholder_box(ep_title, "series", 208.0, 117.0, RADIUS_SMALL, still_img);

    still = still.child(
        row()
            .pin(Some(8.0), Some(8.0), None, None)
            .h(20.0)
            .px(7.0)
            .center_y()
            .radius(RADIUS_PILL)
            .fill(BG.alpha(0.84))
            .border(1.0, hairline())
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

    let is_watched = ep.watched_at.is_some();
    let status_el = if is_watched {
        Some(
            row()
                .gap(5.0)
                .center_y()
                .child(icon_check(12.0, good()))
                .child(text("Watched").font(type_small()).color(good())),
        )
    } else if let Some(ref pos) = ep.position
        && let Some(left) = format_remaining_ms(pos)
    {
        Some(
            text(format!("{} watched · {left}", format_elapsed_ms(pos.ms)))
                .font(type_small())
                .color(accent()),
        )
    } else if let Some(ref released) = ep.released
        && !released.is_empty()
    {
        Some(text(released.clone()).font(type_small()).color(fg_faint()))
    } else {
        None
    };

    let play_id = ep.id.clone();
    let play_resume = ep.position.as_ref().is_some_and(|p| p.ms > 0);
    let play_title = format!("{} · {code} {ep_title}", detail.name);
    let play_show_id = Some(detail.id.clone());

    let play_btn_id = play_id.clone();
    let play_btn_title = play_title.clone();
    let play_btn_show = play_show_id.clone();

    let watch_ep_id = ep.id.clone();
    let next_watched = !is_watched;

    let mut text_col = col().grow(1.0).min_w(0.0).gap(5.0).child(
        row()
            .gap(8.0)
            .center_y()
            .child(
                text(format!("{}. {ep_title}", ep.episode))
                    .font(type_section())
                    .color(FG)
                    .truncate(),
            )
            .child(text(code).font(type_mono()).color(fg_faint())),
    );

    if let Some(ref ov) = ep.overview
        && !ov.is_empty()
    {
        text_col = text_col.child(
            text(ov.clone())
                .font(type_body())
                .color(fg_muted())
                .w_full()
                .max_lines(2)
                .wrap(),
        );
    }

    if let Some(st) = status_el {
        text_col = text_col.child(st);
    }

    row()
        .key(format!("detail-ep-{idx}"))
        .role("button")
        .label(format!("{}. {ep_title}", ep.episode))
        .w_full()
        .padding(12.0)
        .gap(16.0)
        .center_y()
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
        .press_on_down()
        .press_scale(0.992)
        .motion(SPRING_QUICK)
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
        .child(still)
        .child(text_col)
        .child(
            row()
                .gap(8.0)
                .center_y()
                .hover_alone()
                .child(
                    IconBtn::secondary(
                        format!("detail-ep-play-{idx}"),
                        "Play episode",
                        icon_play(14.0, FG),
                    )
                    .size_px(36.0)
                    .on_press(move |s: &mut AppState| {
                        play_item(
                            s,
                            play_btn_id.clone(),
                            play_resume,
                            None,
                            play_btn_title.clone(),
                            play_btn_show.clone(),
                        );
                    }),
                )
                .child(
                    IconBtn::quiet(
                        format!("detail-ep-watched-{idx}"),
                        if is_watched {
                            "Mark unwatched"
                        } else {
                            "Mark watched"
                        },
                        icon_check(15.0, if is_watched { good() } else { fg_muted() }),
                    )
                    .checked(is_watched)
                    .size_px(36.0)
                    .on_press(move |s: &mut AppState| {
                        toggle_watched(s, watch_ep_id.clone(), next_watched);
                    }),
                ),
        )
}
