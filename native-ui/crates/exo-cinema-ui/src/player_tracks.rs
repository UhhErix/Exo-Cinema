use crate::player::{
    GlassSurfaceKind, clear_glass_slot, format_time, player_surface_fill, report_glass_slot,
};
use crate::state::AppState;
use cinema_rpc::{MediaTrack, SyncItem};
use exo_kit::{
    Chip, ExoScrollBar, FG, IconBtn, MENU_ROW_H, MENU_ROW_PAD_X, MOTION_IN, MOTION_OUT,
    RADIUS_RAISED, RADIUS_SMALL, Switch, TOP_BAR_H, TRANSPARENT, divider, fg_secondary,
    fg_tertiary, hover_fill, icon_check, icon_close, menu_section_label, pressed_fill,
    selected_fill, type_control, type_mono, type_section,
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

fn selectable_row(key: String, label: String, selected: bool, detail: Option<String>) -> El {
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
        .hover_motion(MOTION_OUT, MOTION_IN)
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
        content = content.child(menu_section_label("Audio"));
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

    content = content.child(menu_section_label("Subtitles")).child(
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
    content = content.child(menu_section_label("Playback speed")).child(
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
                .child(
                    Switch::new("tracks-smooth-toggle", "Smooth motion", state.player.smooth)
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
        .w(396.0_f32.min((state.window_width - 28.0).max(240.0)))
        .max_h(panel_h)
        .radius(RADIUS_RAISED)
        .continuous_corners()
        .clip_rounded(RADIUS_RAISED)
        .fill(player_surface_fill(state, GlassSurfaceKind::Panel))
        .hit()
        .on_layout_tx(|s: &mut AppState, rect, tx| {
            report_glass_slot(s, "tracks", GlassSurfaceKind::Panel, rect, RADIUS_RAISED);
            tx.live_only();
        })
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
                .max_h((panel_h - 49.0).max(120.0))
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(el().w_full().padding(8.0).child(content))
                .exo_scroll_bar(),
        );

    el().pin(Some(TOP_BAR_H + 12.0), Some(58.0), None, None)
        .child(panel)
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
