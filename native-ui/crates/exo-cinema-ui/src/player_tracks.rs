use crate::player::{
    GlassSurfaceKind, clear_glass_slot, format_time, player_surface_border, player_surface_fill,
    report_glass_slot,
};
use crate::state::AppState;
use cinema_rpc::{MediaTrack, SyncItem};
use exo_kit::{
    Chip, ExoScrollBar, FG, IconBtn, RADIUS_PANEL, RADIUS_SMALL, SPRING_BASE, SPRING_QUICK, Switch,
    TRANSPARENT, divider, fg_faint, fg_muted, hover_fill, icon_check, icon_close, pressed_fill,
    selected_fill, type_control, type_label, type_mono, type_section, type_small,
};
use rune::{Cursor, Cx, El, ScrollSpec, col, el, row, text};
use std::cell::Cell;

const SPEEDS: [f64; 6] = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0];
const DIALOGUE_FILTER: &str =
    "lavfi=[highpass=f=120,acompressor=threshold=-20dB:ratio=3:attack=10:release=150]";

thread_local! {
    static DIALOGUE_ENHANCE: Cell<bool> = const { Cell::new(false) };
}

pub fn dialogue_enhance_enabled() -> bool {
    DIALOGUE_ENHANCE.with(Cell::get)
}

fn language_label(code: &str) -> String {
    match code.to_ascii_lowercase().as_str() {
        "eng" | "en" => "English".into(),
        "jpn" | "ja" => "Japanese".into(),
        "spa" | "es" => "Spanish".into(),
        "fra" | "fre" | "fr" => "French".into(),
        "deu" | "ger" | "de" => "German".into(),
        "ita" | "it" => "Italian".into(),
        "por" | "pt" => "Portuguese".into(),
        "kor" | "ko" => "Korean".into(),
        "zho" | "chi" | "zh" => "Chinese".into(),
        "rus" | "ru" => "Russian".into(),
        "und" | "" => String::new(),
        other => other.to_uppercase(),
    }
}

pub fn format_track_label(track: &MediaTrack) -> String {
    let lang = track
        .lang
        .as_deref()
        .map(language_label)
        .filter(|s| !s.is_empty());
    let primary = track
        .title
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| lang.clone())
        .unwrap_or_else(|| format!("Track {}", track.id));
    let mut parts = vec![primary.clone()];
    if let Some(l) = lang
        && !primary
            .to_ascii_lowercase()
            .contains(&l.to_ascii_lowercase())
    {
        parts.push(l);
    }
    if track.kind == "audio"
        && let Some(ref ch) = track.channels
        && !ch.is_empty()
    {
        let ch_label = match ch.as_str() {
            "1" => "Mono".to_string(),
            "2" => "Stereo".to_string(),
            "6" => "5.1".to_string(),
            "8" => "7.1".to_string(),
            other => format!("{other} ch"),
        };
        parts.push(ch_label);
    }
    if track.forced {
        parts.push("Forced".into());
    }
    if track.hearing {
        parts.push("SDH".into());
    }
    parts.join(" · ")
}

fn section_label(label: &'static str) -> El {
    el().w_full()
        .px(10.0)
        .pt(8.0)
        .pb(4.0)
        .child(text(label).font(type_label()).color(fg_faint()))
}

fn selectable_row(key: String, label: String, selected: bool, detail: Option<String>) -> El {
    let mut r = row()
        .key(key)
        .role("menuitemradio")
        .label(label.clone())
        .checked(selected)
        .w_full()
        .min_h(34.0)
        .px(10.0)
        .py(6.0)
        .gap(10.0)
        .center_y()
        .radius(RADIUS_SMALL)
        .continuous_corners()
        .fill(if selected {
            selected_fill()
        } else {
            TRANSPARENT
        })
        .hover(hover_fill())
        .press(pressed_fill())
        .hover_motion(SPRING_QUICK, SPRING_BASE)
        .hit()
        .focusable(true)
        .cursor(Cursor::Pointer)
        .child(
            el().size(14.0, 14.0)
                .center()
                .children(selected.then(|| icon_check(14.0, FG))),
        )
        .child(
            text(label)
                .font(type_control())
                .color(if selected { FG } else { fg_muted() })
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        );
    if let Some(d) = detail {
        r = r.child(text(d).font(type_mono()).color(fg_faint()));
    }
    r
}

fn remember_language(state: &mut AppState, is_audio: bool, lang: Option<String>) {
    let key = state
        .player
        .show_id
        .clone()
        .unwrap_or_else(|| "movies".to_string());
    let entry = state
        .prefs
        .show_languages
        .entry(key.clone())
        .or_insert((None, None));
    if is_audio {
        entry.0 = lang;
    } else {
        entry.1 = lang;
    }
    let (audio_lang, sub_lang) = entry.clone();
    if let Some(ref rpc) = state.rpc {
        let _ = rpc.send_sync_put(SyncItem {
            kind: "languages".into(),
            id: key,
            body: Some(serde_json::json!({
                "audio": audio_lang,
                "sub": sub_lang,
            })),
        });
    }
}

pub fn view(state: &AppState, _cx: &mut Cx<AppState>) -> El {
    let audio_tracks: Vec<&MediaTrack> = state
        .player
        .tracks
        .iter()
        .filter(|t| t.kind == "audio")
        .collect();
    let sub_tracks: Vec<&MediaTrack> = state
        .player
        .tracks
        .iter()
        .filter(|t| t.kind == "sub")
        .collect();
    let subs_off = !sub_tracks.iter().any(|t| t.selected);
    let dialogue_on = dialogue_enhance_enabled();

    let mut content = col().w_full().gap(2.0);

    if !audio_tracks.is_empty() {
        content = content.child(section_label("AUDIO"));
        for track in &audio_tracks {
            let id = track.id.clone();
            let lang = track.lang.clone();
            let codec = track.codec.clone();
            content = content.child(
                selectable_row(
                    format!("track-audio-{}", track.id),
                    format_track_label(track),
                    track.selected,
                    codec,
                )
                .on_press(move |s: &mut AppState| {
                    for t in &mut s.player.tracks {
                        if t.kind == "audio" {
                            t.selected = t.id == id;
                        }
                    }
                    if let Some(ref rpc) = s.rpc {
                        let _ = rpc.send_set("aid", id.clone());
                        let _ = rpc.send_tracks();
                    }
                    remember_language(s, true, lang.clone());
                }),
            );
        }
        content = content.child(el().py(4.0).child(divider()));
    }

    content = content.child(section_label("SUBTITLES")).child(
        selectable_row("track-sub-off".into(), "Off".into(), subs_off, None).on_press(
            |s: &mut AppState| {
                for t in &mut s.player.tracks {
                    if t.kind == "sub" {
                        t.selected = false;
                    }
                }
                if let Some(ref rpc) = s.rpc {
                    let _ = rpc.send_set("sid", "no");
                    let _ = rpc.send_tracks();
                }
                remember_language(s, false, Some("off".into()));
            },
        ),
    );
    for track in &sub_tracks {
        let id = track.id.clone();
        let lang = track.lang.clone();
        content = content.child(
            selectable_row(
                format!("track-sub-{}", track.id),
                format_track_label(track),
                track.selected,
                None,
            )
            .on_press(move |s: &mut AppState| {
                for t in &mut s.player.tracks {
                    if t.kind == "sub" {
                        t.selected = t.id == id;
                    }
                }
                if let Some(ref rpc) = s.rpc {
                    let _ = rpc.send_set("sid", id.clone());
                    let _ = rpc.send_tracks();
                }
                remember_language(s, false, lang.clone());
            }),
        );
    }

    content = content.child(el().py(4.0).child(divider()));
    content = content.child(section_label("PLAYBACK SPEED")).child(
        row()
            .w_full()
            .px(8.0)
            .py(4.0)
            .gap(5.0)
            .flex_wrap()
            .children(SPEEDS.into_iter().map(|spd| {
                let active = (state.player.speed - spd).abs() < 0.01;
                let label = if (spd - 1.0).abs() < 0.01 {
                    "1x".to_string()
                } else {
                    format!("{spd}x")
                };
                Chip::new(format!("speed-{}", (spd * 100.0) as i32), label, active)
                    .min_w(42.0)
                    .on_press(move |s: &mut AppState| {
                        s.player.speed = spd;
                        if let Some(ref rpc) = s.rpc {
                            let _ = rpc.send_set("speed", format!("{spd}"));
                        }
                    })
            })),
    );

    content = content.child(el().py(4.0).child(divider()));
    content = content
        .child(section_label("PICTURE & AUDIO"))
        .child(
            row()
                .w_full()
                .px(10.0)
                .py(6.0)
                .justify_between()
                .center_y()
                .child(
                    col()
                        .gap(1.0)
                        .child(text("Anime / ArtCNN").font(type_control()).color(FG))
                        .child(
                            text("Sharper lines and texture on 1080p anime")
                                .font(type_small())
                                .color(fg_muted()),
                        ),
                )
                .child(
                    Switch::new("tracks-anime-toggle", "Anime ArtCNN", state.player.anime)
                        .compact()
                        .on_press(|s: &mut AppState| {
                            s.player.anime = !s.player.anime;
                            if let Some(ref rpc) = s.rpc {
                                let _ = rpc.send_anime(s.player.anime);
                            }
                        }),
                ),
        )
        .child(
            row()
                .w_full()
                .px(10.0)
                .py(6.0)
                .justify_between()
                .center_y()
                .child(
                    col()
                        .gap(1.0)
                        .child(text("Smooth Motion").font(type_control()).color(FG))
                        .child(
                            text("Sync frame cadence to display refresh")
                                .font(type_small())
                                .color(fg_muted()),
                        ),
                )
                .child(
                    Switch::new("tracks-smooth-toggle", "Smooth Motion", state.player.smooth)
                        .compact()
                        .on_press(|s: &mut AppState| {
                            s.player.smooth = !s.player.smooth;
                            s.prefs.smooth_motion = s.player.smooth;
                            if let Some(ref rpc) = s.rpc {
                                let _ = rpc.send_smooth(s.player.smooth);
                                let _ = rpc.send_sync_put(SyncItem {
                                    kind: "setting".into(),
                                    id: "smooth".into(),
                                    body: Some(serde_json::json!(if s.player.smooth {
                                        "on"
                                    } else {
                                        "off"
                                    })),
                                });
                            }
                        }),
                ),
        )
        .child(
            row()
                .w_full()
                .px(10.0)
                .py(6.0)
                .justify_between()
                .center_y()
                .child(
                    col()
                        .gap(1.0)
                        .child(text("Dialogue Enhancement").font(type_control()).color(FG))
                        .child(
                            text("Lift vocal clarity in wide dynamic mixes")
                                .font(type_small())
                                .color(fg_muted()),
                        ),
                )
                .child(
                    Switch::new(
                        "tracks-dialogue-toggle",
                        "Dialogue Enhancement",
                        dialogue_on,
                    )
                    .compact()
                    .on_press(|s: &mut AppState| {
                        let next = DIALOGUE_ENHANCE.with(|c| {
                            let v = !c.get();
                            c.set(v);
                            v
                        });
                        if let Some(ref rpc) = s.rpc {
                            let _ = rpc.send_set("af", if next { DIALOGUE_FILTER } else { "" });
                        }
                    }),
                ),
        );

    if !state.player.chapters.is_empty() {
        content = content
            .child(el().py(4.0).child(divider()))
            .child(section_label("CHAPTERS"));
        for (idx, chapter) in state.player.chapters.iter().enumerate() {
            let t = chapter.time;
            let next_t = state
                .player
                .chapters
                .get(idx + 1)
                .map(|c| c.time)
                .unwrap_or(f64::INFINITY);
            let active = state.player.position >= t && state.player.position < next_t;
            let title = chapter
                .title
                .clone()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| format!("Chapter {}", idx + 1));
            content = content.child(
                selectable_row(
                    format!("track-chapter-{idx}"),
                    title,
                    active,
                    Some(format_time(t)),
                )
                .on_press(move |s: &mut AppState| {
                    s.player.position = t;
                    if let Some(ref rpc) = s.rpc {
                        let _ = rpc.send_seek(t, Some("absolute+exact"));
                    }
                }),
            );
        }
    }

    let panel = col()
        .key("player-tracks-panel")
        .w(396.0)
        .max_h(560.0)
        .radius(RADIUS_PANEL)
        .continuous_corners()
        .clip_rounded(RADIUS_PANEL)
        .fill(player_surface_fill(state, GlassSurfaceKind::Panel))
        .border(1.0, player_surface_border(state, GlassSurfaceKind::Panel))
        .hit()
        .on_layout_tx(|s: &mut AppState, rect, tx| {
            report_glass_slot(s, "tracks", GlassSurfaceKind::Panel, rect, RADIUS_PANEL);
            tx.live_only();
        })
        .child(
            row()
                .w_full()
                .px(14.0)
                .py(12.0)
                .justify_between()
                .center_y()
                .child(text("Tracks & Picture").font(type_section()).color(FG))
                .child(
                    IconBtn::quiet(
                        "player-tracks-close",
                        "Close tracks menu",
                        icon_close(14.0, fg_muted()),
                    )
                    .compact()
                    .on_press(|s: &mut AppState| {
                        s.player.tracks_menu_open = false;
                        clear_glass_slot(s, "tracks");
                    }),
                ),
        )
        .child(divider())
        .child(
            col()
                .key("player-tracks-scroll")
                .w_full()
                .shrink()
                .min_h(0.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(el().w_full().padding(8.0).child(content))
                .amoled_scroll_bar(),
        );

    el().pin(None, Some(58.0), Some(14.0), None).child(panel)
}
