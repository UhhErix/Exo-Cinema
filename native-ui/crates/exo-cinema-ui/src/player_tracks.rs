use crate::player::{GlassSurfaceKind, format_time, player_surface_edge, player_surface_fill};
use crate::state::AppState;
use cinema_rpc::{MediaTrack, SyncItem};
use exo_kit::{
    Chip, ExoScrollBar, FG, IconBtn, MENU_ROW_H, MENU_ROW_PAD_X, RADIUS_RAISED, RADIUS_SMALL,
    Switch, TOP_BAR_H, TRANSPARENT, apply_drawer_motion, divider, fg_secondary, fg_tertiary,
    focus_rings, hover_fill, hover_mark_anim, icon_check, icon_close, menu_section_label,
    pressed_fill, selected_fill, type_control, type_mono, type_section,
};
use rune::{Cursor, Cx, Edge, El, ScrollSpec, col, el, row, text};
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

fn selectable_row(
    state: &AppState,
    key: String,
    label: String,
    selected: bool,
    detail: Option<String>,
) -> El {
    if let Some(answer) = state.answers.get(&key) {
        return exo_kit::Btn::plain(key, label).answer(Some(answer)).build();
    }
    let (hover_enter, hover_exit) = hover_mark_anim();
    let mut r = row()
        .key(key)
        .role("menuitemradio")
        .label(label.clone())
        .checked(selected)
        .w_full()
        .min_h(MENU_ROW_H)
        .px(MENU_ROW_PAD_X)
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
        .hover_motion(hover_enter, hover_exit)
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
                .color(if selected { FG } else { fg_secondary() })
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        );
    if let Some(d) = detail {
        r = r.child(text(d).font(type_mono()).color(fg_tertiary()));
    }
    focus_rings(r, RADIUS_SMALL)
}

fn remember_language(
    state: &mut AppState,
    control: &str,
    is_audio: bool,
    lang: Option<String>,
) -> bool {
    let key = state
        .player
        .show_id
        .clone()
        .unwrap_or_else(|| "movies".to_string());
    let mut entry = state
        .prefs
        .show_languages
        .get(&key)
        .cloned()
        .unwrap_or_default();
    if is_audio {
        entry.0 = lang;
    } else {
        entry.1 = lang;
    }
    let (audio_lang, sub_lang) = entry.clone();
    if let Some(ref rpc) = state.rpc
        && rpc
            .send_sync_put(SyncItem {
                kind: "languages".into(),
                id: key.clone(),
                body: Some(serde_json::json!({
                    "audio": audio_lang,
                    "sub": sub_lang,
                })),
            })
            .is_err()
    {
        state.answers.stage(
            control,
            exo_kit::Answer::failed(
                "Couldn't save",
                "That change could not be saved to the host.",
            ),
        );
        return false;
    }
    state.answers.clear(control);
    state
        .prefs
        .show_languages
        .insert(key, (audio_lang, sub_lang));
    true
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
        content = content.child(menu_section_label("Audio"));
        for track in &audio_tracks {
            let id = track.id.clone();
            let lang = track.lang.clone();
            let codec = track.codec.clone();
            content = content.child(
                selectable_row(
                    state,
                    format!("track-audio-{}", track.id),
                    format_track_label(track),
                    track.selected,
                    codec,
                )
                .on_press(move |s: &mut AppState| {
                    if !remember_language(s, &format!("track-audio-{id}"), true, lang.clone()) {
                        return;
                    }
                    for t in &mut s.player.tracks {
                        if t.kind == "audio" {
                            t.selected = t.id == id;
                        }
                    }
                    if let Some(ref rpc) = s.rpc {
                        let _ = rpc.send_set("aid", id.clone());
                        let _ = rpc.send_tracks();
                    }
                }),
            );
        }
        content = content.child(el().py(4.0).child(divider()));
    }

    content = content.child(menu_section_label("Subtitles")).child(
        selectable_row(state, "track-sub-off".into(), "Off".into(), subs_off, None).on_press(
            |s: &mut AppState| {
                if !remember_language(s, "track-sub-off", false, Some("off".into())) {
                    return;
                }
                for t in &mut s.player.tracks {
                    if t.kind == "sub" {
                        t.selected = false;
                    }
                }
                if let Some(ref rpc) = s.rpc {
                    let _ = rpc.send_set("sid", "no");
                    let _ = rpc.send_tracks();
                }
            },
        ),
    );
    for track in &sub_tracks {
        let id = track.id.clone();
        let lang = track.lang.clone();
        content = content.child(
            selectable_row(
                state,
                format!("track-sub-{}", track.id),
                format_track_label(track),
                track.selected,
                None,
            )
            .on_press(move |s: &mut AppState| {
                if !remember_language(s, &format!("track-sub-{id}"), false, lang.clone()) {
                    return;
                }
                for t in &mut s.player.tracks {
                    if t.kind == "sub" {
                        t.selected = t.id == id;
                    }
                }
                if let Some(ref rpc) = s.rpc {
                    let _ = rpc.send_set("sid", id.clone());
                    let _ = rpc.send_tracks();
                }
            }),
        );
    }

    content = content.child(el().py(4.0).child(divider()));
    content = content.child(menu_section_label("Playback speed")).child(
        row()
            .role("radiogroup")
            .label("Playback speed")
            .focus_group()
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
        .child(menu_section_label("Picture and sound"))
        .child(
            row()
                .w_full()
                .px(MENU_ROW_PAD_X)
                .py(6.0)
                .justify_between()
                .center_y()
                .child(text("Anime").font(type_control()).color(FG))
                .child(
                    Switch::new("tracks-anime-toggle", "Anime", state.player.anime)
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
                .px(MENU_ROW_PAD_X)
                .py(6.0)
                .justify_between()
                .center_y()
                .child(text("Smooth motion").font(type_control()).color(FG))
                .child(crate::settings_shell::toggle_control(
                    state,
                    "tracks-smooth-toggle",
                    "Smooth motion",
                    state.player.smooth,
                    |s: &mut AppState| {
                        s.player.smooth = !s.player.smooth;
                        s.prefs.smooth_motion = s.player.smooth;
                        if let Some(ref rpc) = s.rpc {
                            let _ = rpc.send_smooth(s.player.smooth);
                            if rpc
                                .send_sync_put(SyncItem {
                                    kind: "setting".into(),
                                    id: "smooth".into(),
                                    body: Some(serde_json::json!(if s.player.smooth {
                                        "on"
                                    } else {
                                        "off"
                                    })),
                                })
                                .is_err()
                            {
                                s.player.smooth = !s.player.smooth;
                                s.prefs.smooth_motion = s.player.smooth;
                                let _ = rpc.send_smooth(s.player.smooth);
                                s.answers.stage(
                                    "tracks-smooth-toggle",
                                    exo_kit::Answer::failed(
                                        "Couldn't save",
                                        "That change could not be saved to the host.",
                                    ),
                                );
                            }
                        }
                    },
                )),
        )
        .child(
            row()
                .w_full()
                .px(MENU_ROW_PAD_X)
                .py(6.0)
                .justify_between()
                .center_y()
                .child(text("Dialogue enhancement").font(type_control()).color(FG))
                .child(
                    Switch::new(
                        "tracks-dialogue-toggle",
                        "Dialogue enhancement",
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
            .child(menu_section_label("Chapters"));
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
                    state,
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

    let panel_h = 560.0_f32.min((state.window_height - 196.0).max(180.0));
    let panel = col()
        .key("player-tracks-panel")
        .role("complementary")
        .label("Tracks and picture")
        .w(396.0_f32.min((state.window_width - 28.0).max(240.0)))
        .max_h(panel_h)
        .radius(RADIUS_RAISED)
        .continuous_corners()
        .clip_rounded(RADIUS_RAISED)
        .fill(player_surface_fill(state, GlassSurfaceKind::Panel))
        .box_shadow(player_surface_edge())
        .hit()
        .child(
            row()
                .w_full()
                .px(14.0)
                .py(12.0)
                .justify_between()
                .center_y()
                .child(text("Tracks and picture").font(type_section()).color(FG))
                .child(
                    IconBtn::quiet(
                        "player-tracks-close",
                        "Close tracks menu",
                        icon_close(14.0, fg_secondary()),
                    )
                    .compact()
                    .on_press(|s: &mut AppState| {
                        s.player.tracks_menu_open = false;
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
                .max_h((panel_h - 49.0).max(120.0))
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(el().w_full().pl(8.0).pr(14.0).py(8.0).child(content))
                .exo_scroll_bar(),
        );

    el().pin(Some(TOP_BAR_H + 12.0), Some(58.0), None, None)
        .child(apply_drawer_motion(panel, Edge::Leading))
}

#[cfg(test)]
mod tests {
    use super::{format_track_label, language_label};
    use cinema_rpc::MediaTrack;

    fn track(kind: &str, lang: Option<&str>, title: Option<&str>) -> MediaTrack {
        MediaTrack {
            id: "1".into(),
            kind: kind.into(),
            lang: lang.map(str::to_string),
            title: title.map(str::to_string),
            ..Default::default()
        }
    }

    #[test]
    fn language_codes_become_lowercase_names() {
        assert_eq!(language_label("eng"), "English");
        assert_eq!(language_label("JPN"), "Japanese");
        assert_eq!(language_label("und"), "");
        assert_eq!(language_label("tlh"), "TLH");
    }

    #[test]
    fn a_track_label_never_repeats_its_language() {
        assert_eq!(
            format_track_label(&track("sub", Some("eng"), None)),
            "English"
        );
        assert_eq!(
            format_track_label(&track("sub", Some("eng"), Some("English SDH"))),
            "English SDH"
        );
        assert_eq!(
            format_track_label(&track("audio", Some("jpn"), Some("Japanese 5.1"))),
            "Japanese 5.1"
        );
    }

    #[test]
    fn audio_channels_and_accessibility_flags_stay_data() {
        let mut audio = track("audio", Some("eng"), Some("Main"));
        audio.channels = Some("6".into());
        assert_eq!(format_track_label(&audio), "Main · English · 5.1");

        let mut subs = track("sub", Some("eng"), Some("Signs"));
        subs.forced = true;
        subs.hearing = true;
        assert_eq!(format_track_label(&subs), "Signs · English · Forced · SDH");
    }
}
