use crate::image_cache::ArtRoom;
use crate::state::{AppState, MaterialMode, PlayerState};
use crate::{player_stats, player_tracks};
use cinema_rpc::GlassRect;
use exo_kit::{
    BG, BadgeTone, Btn, FG, FG_PURE, IconBtn, PRIMARY_FG, RADIUS_CARD, RADIUS_PANEL, RADIUS_PILL,
    RADIUS_SMALL, SPRING_BASE, SPRING_QUICK, TRANSPARENT, bad, border_elevated, control_border,
    fg_faint, fg_muted, hover_fill, icon_back, icon_close, icon_fullscreen_enter,
    icon_fullscreen_exit, icon_info, icon_pause, icon_play, icon_skip_forward, icon_sliders,
    icon_volume, icon_volume_low, icon_volume_off, pressed_fill, primary_hover_fill,
    primary_press_fill, progress_bar_fill, selected_fill, slider_drag_fraction, slider_range,
    slider_track, spinner, status_badge, track_fill, type_control, type_label, type_mono,
    type_section, type_small, warn,
};
use rune::{Color, Cursor, Cx, El, Image, Key, Phase, SurfaceFit, Tx, col, el, row, text};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::time::Duration;

pub const OSD_IDLE_SECS: f64 = 2.5;
const PEEK_WIDTH: f32 = 224.0;
const PEEK_HEIGHT: f32 = 126.0;
const VOLUME_SLIDER_W: f32 = 76.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlassSurfaceKind {
    Pill,
    Panel,
}

impl GlassSurfaceKind {
    pub const fn shader_kind(self) -> i32 {
        match self {
            Self::Pill => 0,
            Self::Panel => 1,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct GlassSlot {
    kind: GlassSurfaceKind,
    rect: [f32; 4],
    radius: f32,
    priority: u8,
}

fn glass_priority(slot: &str) -> u8 {
    match slot {
        "controls" => 100,
        "tracks" | "stats" => 90,
        "buffering" => 80,
        "skip" | "up-next" => 70,
        _ => 50,
    }
}

#[derive(Default)]
struct PlayerUiLocal {
    scrub_dragging: bool,
    scrub_hovering: bool,
    scrub_hover_frac: f32,
    scrub_hover_time: f64,
    scrub_width: f32,
    volume_dragging: bool,
    last_peek_bucket: Option<i64>,
    peek_image: Option<(String, Image)>,
    window_h: f64,
    scale: f64,
    glass_slots: BTreeMap<&'static str, GlassSlot>,
}

thread_local! {
    static PLAYER_UI: RefCell<PlayerUiLocal> = RefCell::new(PlayerUiLocal::default());
}

fn half_px(v: f64) -> f64 {
    (v * 2.0).round() * 0.5
}

pub fn format_time(seconds: f64) -> String {
    let clamped = if seconds.is_finite() && seconds > 0.0 {
        seconds.floor() as u64
    } else {
        0
    };
    let h = clamped / 3600;
    let m = (clamped % 3600) / 60;
    let s = clamped % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

pub fn should_auto_hide_osd(player: &PlayerState, now: f64, dragging: bool) -> bool {
    player.osd_visible
        && !player.paused
        && !player.tracks_menu_open
        && !player.stats_open
        && !dragging
        && player.osd_last_activity > 0.0
        && now - player.osd_last_activity >= OSD_IDLE_SECS
}

pub fn build_glass_rects(
    visible: bool,
    solid_mode: bool,
    scale: f64,
    window_h: f64,
    controls_top: Option<f32>,
    entries: &[(GlassSurfaceKind, [f32; 4], f32)],
) -> (Vec<GlassRect>, f64) {
    if !visible {
        return (Vec::new(), 0.0);
    }
    let dpr = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let lift = controls_top
        .map(|top| {
            let from_bottom = (window_h - f64::from(top) + 8.0).max(0.0);
            half_px(from_bottom * dpr)
        })
        .unwrap_or(0.0);

    if solid_mode {
        return (Vec::new(), lift);
    }

    let mut rects = Vec::with_capacity(entries.len().min(8));
    for &(kind, [x, y, w, h], radius) in entries.iter().take(8) {
        if w <= 0.5 || h <= 0.5 {
            continue;
        }
        let max_r = (w * 0.5).min(h * 0.5);
        let r = radius.clamp(0.0, max_r);
        rects.push(GlassRect {
            x: half_px(f64::from(x) * dpr),
            y: half_px(f64::from(y) * dpr),
            w: half_px(f64::from(w) * dpr),
            h: half_px(f64::from(h) * dpr),
            r: half_px(f64::from(r) * dpr),
            k: kind.shader_kind(),
            a: 1.0,
        });
    }
    (rects, lift)
}

pub fn report_glass_slot(
    state: &mut AppState,
    slot: &'static str,
    kind: GlassSurfaceKind,
    rect: [f32; 4],
    radius: f32,
) {
    let (scale, window_h) = PLAYER_UI.with(|cell| {
        let mut local = cell.borrow_mut();
        local.glass_slots.insert(
            slot,
            GlassSlot {
                kind,
                rect,
                radius,
                priority: glass_priority(slot),
            },
        );
        (local.scale, local.window_h)
    });
    sync_glass_rects(state, scale, window_h);
}

pub fn clear_glass_slot(state: &mut AppState, slot: &'static str) {
    let (scale, window_h) = PLAYER_UI.with(|cell| {
        let mut local = cell.borrow_mut();
        local.glass_slots.remove(slot);
        (local.scale, local.window_h)
    });
    sync_glass_rects(state, scale, window_h);
}

pub fn clear_all_glass_rects(state: &mut AppState) {
    let scale = PLAYER_UI.with(|cell| {
        let mut local = cell.borrow_mut();
        local.glass_slots.clear();
        local.scrub_dragging = false;
        local.scrub_hovering = false;
        local.volume_dragging = false;
        if local.scale > 0.0 { local.scale } else { 1.0 }
    });
    if !state.player.glass_rects.is_empty() || state.player.subtitle_lift != 0.0 {
        state.player.glass_rects.clear();
        state.player.subtitle_lift = 0.0;
        if let Some(ref rpc) = state.rpc {
            let _ = rpc.send_glass(Vec::new(), scale, 0.0);
        }
    }
}

pub fn sync_glass_rects(state: &mut AppState, scale: f64, window_h: f64) {
    let hidden_window = state.window_minimized || !state.window_visible || !state.window_focused;
    if hidden_window {
        if !state.player.glass_rects.is_empty() || state.player.subtitle_lift != 0.0 {
            state.player.glass_rects.clear();
            state.player.subtitle_lift = 0.0;
            if let Some(ref rpc) = state.rpc {
                let _ = rpc.send_glass(Vec::new(), scale.max(1.0), 0.0);
            }
        }
        return;
    }
    let solid = state.game_running
        || state.prefs.material_mode() == MaterialMode::Solid
        || !state.player.stats.video_glass_ok;
    let (entries, controls_top) = PLAYER_UI.with(|cell| {
        let local = cell.borrow();
        let mut list = Vec::with_capacity(local.glass_slots.len());
        let mut ctrl_top = None;
        for (&name, slot) in &local.glass_slots {
            if name == "controls" {
                ctrl_top = Some(slot.rect[1]);
            }
            if name == "tracks" && !state.player.tracks_menu_open {
                continue;
            }
            if name == "stats" && !state.player.stats_open {
                continue;
            }
            if name == "skip" && state.player.skip_prompt.is_none() {
                continue;
            }
            if name == "up-next" && state.player.up_next_countdown.is_none() {
                continue;
            }
            if name == "buffering" && !state.player.buffering && !state.player.seeking {
                continue;
            }
            list.push((slot.priority, slot.kind, slot.rect, slot.radius));
        }
        list.sort_by_key(|a| std::cmp::Reverse(a.0));
        let list: Vec<(GlassSurfaceKind, [f32; 4], f32)> = list
            .into_iter()
            .map(|(_, kind, rect, radius)| (kind, rect, radius))
            .collect();
        (list, ctrl_top)
    });

    let osd_active = state.player.osd_visible
        || state.player.tracks_menu_open
        || state.player.stats_open
        || state.player.buffering
        || state.player.up_next_countdown.is_some();

    let (rects, lift) = build_glass_rects(
        osd_active,
        solid,
        scale,
        window_h,
        if state.player.osd_visible {
            controls_top
        } else {
            None
        },
        &entries,
    );

    if state.player.glass_rects != rects || (state.player.subtitle_lift - lift).abs() > 0.25 {
        state.player.glass_rects = rects.clone();
        state.player.subtitle_lift = lift;
        if let Some(ref rpc) = state.rpc {
            let _ = rpc.send_glass(rects, scale.max(1.0), lift);
        }
    }
}

pub fn refresh_glass_rects(state: &mut AppState) {
    let (scale, window_h) = PLAYER_UI.with(|cell| {
        let local = cell.borrow();
        (local.scale, local.window_h)
    });
    sync_glass_rects(state, scale, window_h);
}

pub fn player_surface_fill(state: &AppState, kind: GlassSurfaceKind) -> Color {
    let solid = state.game_running
        || state.prefs.material_mode() == MaterialMode::Solid
        || !state.player.stats.video_glass_ok;
    if solid {
        BG
    } else {
        match kind {
            GlassSurfaceKind::Pill => BG.alpha(0.58),
            GlassSurfaceKind::Panel => BG.alpha(0.76),
        }
    }
}

pub fn player_surface_border(state: &AppState, kind: GlassSurfaceKind) -> Color {
    let solid = state.game_running
        || state.prefs.material_mode() == MaterialMode::Solid
        || !state.player.stats.video_glass_ok;
    if solid {
        match kind {
            GlassSurfaceKind::Pill => control_border(),
            GlassSurfaceKind::Panel => border_elevated(),
        }
    } else {
        match kind {
            GlassSurfaceKind::Pill => TRANSPARENT,
            GlassSurfaceKind::Panel => border_elevated(),
        }
    }
}

fn wake_osd(state: &mut AppState, tx: &mut Tx) {
    let now = tx.clock();
    let was_hidden = !state.player.osd_visible;
    state.player.osd_visible = true;
    state.player.osd_last_activity = now;
    if was_hidden {
        let (scale, wh) = PLAYER_UI.with(|c| {
            let l = c.borrow();
            (l.scale, l.window_h)
        });
        sync_glass_rects(state, scale, wh);
    }
    tx.wake_after(Duration::from_secs_f64(OSD_IDLE_SECS + 0.1));
}

pub(crate) fn hide_osd_if_idle(state: &mut AppState, now: f64) -> bool {
    let dragging = PLAYER_UI.with(|c| {
        let l = c.borrow();
        l.scrub_dragging || l.volume_dragging
    });
    if should_auto_hide_osd(&state.player, now, dragging) {
        state.player.osd_visible = false;
        let (scale, wh) = PLAYER_UI.with(|c| {
            let l = c.borrow();
            (l.scale, l.window_h)
        });
        sync_glass_rects(state, scale, wh);
        return true;
    }
    false
}

pub(crate) fn rearm_osd_if_visible(state: &AppState, tx: &mut Tx, now: f64) -> bool {
    if !state.player.osd_visible
        || state.player.paused
        || state.player.tracks_menu_open
        || state.player.stats_open
        || state.player.osd_last_activity <= 0.0
    {
        return false;
    }
    let elapsed = now - state.player.osd_last_activity;
    let remaining = OSD_IDLE_SECS - elapsed;
    if remaining <= 0.0 {
        return false;
    }
    tx.wake_after(Duration::from_secs_f64(remaining + 0.05));
    true
}

fn toggle_pause(state: &mut AppState, tx: &mut Tx) {
    state.player.paused = !state.player.paused;
    if let Some(ref rpc) = state.rpc {
        let _ = rpc.send_toggle_pause();
    }
    state.report_jellyfin_progress();
    wake_osd(state, tx);
}

fn toggle_fullscreen(state: &mut AppState, tx: &mut Tx) {
    state.player.fullscreen = !state.player.fullscreen;
    if let Some(ref rpc) = state.rpc {
        let _ = rpc.send_fullscreen(state.player.fullscreen);
    }
    tx.toggle_full_screen();
    state.sync_video_viewport_forced();
    wake_osd(state, tx);
}

fn leave_player(state: &mut AppState) {
    clear_all_glass_rects(state);
    state.player.tracks_menu_open = false;
    state.player.stats_open = false;
    state.player.up_next_countdown = None;
    if let Some(ref rpc) = state.rpc {
        let client = rpc.clone();
        std::thread::spawn(move || {
            let _ = client.jf_stop(Duration::from_secs(5));
        });
    }
    state.go_back();
}

fn seek_to(state: &mut AppState, target: f64, tx: &mut Tx) {
    let max_t = if state.player.duration > 0.0 {
        state.player.duration
    } else {
        target.max(0.0)
    };
    let clamped = target.clamp(0.0, max_t);
    state.player.position = clamped;
    if let Some(ref rpc) = state.rpc {
        let _ = rpc.send_seek(clamped, Some("absolute+exact"));
    }
    state.report_jellyfin_progress();
    wake_osd(state, tx);
}

fn set_volume(state: &mut AppState, value: f64, tx: &mut Tx) {
    if state.player.stats.audio_out_format.starts_with("spdif-") {
        return;
    }
    let clamped = value.clamp(0.0, 100.0).round();
    state.player.volume = clamped;
    if clamped > 0.0 && state.player.muted {
        state.player.muted = false;
        if let Some(ref rpc) = state.rpc {
            let _ = rpc.send_set("mute", "no");
        }
    }
    if let Some(ref rpc) = state.rpc {
        let _ = rpc.send_set("volume", format!("{clamped:.0}"));
    }
    wake_osd(state, tx);
}

fn toggle_mute(state: &mut AppState, tx: &mut Tx) {
    if state.player.stats.audio_out_format.starts_with("spdif-") {
        return;
    }
    state.player.muted = !state.player.muted;
    if let Some(ref rpc) = state.rpc {
        let _ = rpc.send_set("mute", if state.player.muted { "yes" } else { "no" });
    }
    wake_osd(state, tx);
}

fn request_peek_for_time(state: &mut AppState, time: f64, frac: f32) {
    let dur = state.player.duration;
    let step = (dur / 600.0).round().max(1.0);
    let bucket = (time / step).floor() as i64;
    let should_send = PLAYER_UI.with(|cell| {
        let mut local = cell.borrow_mut();
        local.scrub_hovering = true;
        local.scrub_hover_frac = frac.clamp(0.0, 1.0);
        local.scrub_hover_time = time;
        if local.last_peek_bucket != Some(bucket) {
            local.last_peek_bucket = Some(bucket);
            true
        } else {
            false
        }
    });
    state.player.peek.visible = true;
    state.player.peek.time = time;
    state.player.peek.hover_x = frac;
    if should_send
        && dur > 0.0
        && !state.player.peek.none
        && let Some(ref rpc) = state.rpc
    {
        let _ = rpc.send_peek(
            bucket as f64 * step,
            304,
            171,
            Some(dur),
            Some(state.player.peek.generation),
        );
        let _ = rpc.send_seek_intent(time);
    }
    if let Some(path) = state.player.peek.path.clone() {
        let already = PLAYER_UI.with(|cell| {
            cell.borrow()
                .peek_image
                .as_ref()
                .is_some_and(|(p, _)| p == &path)
        });
        if !already
            && let Some(img) =
                crate::shell::resolve_art(state, Some(path.as_str()), ArtRoom::Player, 320.0, 1.0)
        {
            PLAYER_UI.with(|cell| {
                cell.borrow_mut().peek_image = Some((path, img));
            });
        }
    }
}

fn chapter_at(state: &AppState, time: f64) -> Option<&str> {
    state
        .player
        .chapters
        .iter()
        .rev()
        .find(|c| time >= c.time)
        .and_then(|c| c.title.as_deref())
        .filter(|t| !t.is_empty())
}

fn osd_icon_button(key: &'static str, label: &'static str, active: bool, icon: El) -> El {
    el().key(key)
        .role("button")
        .label(label)
        .size(34.0, 30.0)
        .center()
        .radius(RADIUS_PILL)
        .fill(if active { selected_fill() } else { TRANSPARENT })
        .hover(hover_fill())
        .press(pressed_fill())
        .hover_motion(SPRING_QUICK, SPRING_BASE)
        .hit()
        .focusable(true)
        .cursor(Cursor::Pointer)
        .press_on_down()
        .press_scale(0.96)
        .child(icon)
}

fn top_bar(state: &AppState) -> El {
    let pill_bg = player_surface_fill(state, GlassSurfaceKind::Pill);
    let pill_border = player_surface_border(state, GlassSurfaceKind::Pill);

    let mut title_row = row().gap(8.0).center_y().min_w(0.0).shrink().child(
        text(if state.player.title.is_empty() {
            "Now Playing".to_string()
        } else {
            state.player.title.clone()
        })
        .font(type_section())
        .color(FG)
        .truncate(),
    );
    if !state.player.subtitle.is_empty() {
        title_row = title_row
            .child(text("·").font(type_small()).color(fg_faint()))
            .child(
                text(state.player.subtitle.clone())
                    .font(type_small())
                    .color(fg_muted())
                    .truncate(),
            );
    }

    let mut left_capsule = row()
        .key("player-top-left")
        .h(38.0)
        .pl(4.0)
        .pr(14.0)
        .gap(6.0)
        .max_w(720.0)
        .center_y()
        .radius(RADIUS_PILL)
        .fill(pill_bg)
        .border(1.0, pill_border)
        .hit()
        .on_layout_tx(|s: &mut AppState, rect, tx| {
            report_glass_slot(s, "top-left", GlassSurfaceKind::Pill, rect, 19.0);
            tx.live_only();
        })
        .child(
            osd_icon_button("player-back", "Back", false, icon_back(16.0, FG))
                .on_press(leave_player),
        )
        .child(title_row);

    if state.player.hdr {
        left_capsule = left_capsule.child(status_badge("HDR10".into(), BadgeTone::Good));
    }
    if state.player.rtx_hdr {
        left_capsule = left_capsule.child(status_badge("RTX HDR".into(), BadgeTone::Good));
    } else if state.player.rtx_vsr {
        left_capsule = left_capsule.child(status_badge("RTX VSR".into(), BadgeTone::Good));
    }
    if state.player.anime {
        left_capsule = left_capsule.child(status_badge("ArtCNN".into(), BadgeTone::Neutral));
    }

    let right_capsule = row()
        .key("player-top-right")
        .h(38.0)
        .px(4.0)
        .gap(2.0)
        .center_y()
        .radius(RADIUS_PILL)
        .fill(pill_bg)
        .border(1.0, pill_border)
        .hit()
        .on_layout_tx(|s: &mut AppState, rect, tx| {
            report_glass_slot(s, "top-right", GlassSurfaceKind::Pill, rect, 19.0);
            tx.live_only();
        })
        .child(
            osd_icon_button(
                "player-btn-tracks",
                "Tracks and picture",
                state.player.tracks_menu_open,
                icon_sliders(16.0, FG),
            )
            .on_press_tx(|s: &mut AppState, tx| {
                s.player.tracks_menu_open = !s.player.tracks_menu_open;
                if s.player.tracks_menu_open {
                    s.player.stats_open = false;
                    if let Some(ref rpc) = s.rpc {
                        let _ = rpc.send_tracks();
                        let _ = rpc.send_chapters();
                        let _ = rpc.send_get("speed");
                    }
                }
                wake_osd(s, tx);
            }),
        )
        .child(
            osd_icon_button(
                "player-btn-stats",
                "Playback readings",
                state.player.stats_open,
                icon_info(16.0, FG),
            )
            .on_press_tx(|s: &mut AppState, tx| {
                s.player.stats_open = !s.player.stats_open;
                if s.player.stats_open {
                    s.player.tracks_menu_open = false;
                }
                wake_osd(s, tx);
            }),
        )
        .child(
            osd_icon_button(
                "player-btn-fullscreen",
                if state.player.fullscreen {
                    "Exit full screen"
                } else {
                    "Full screen"
                },
                state.player.fullscreen,
                if state.player.fullscreen {
                    icon_fullscreen_exit(16.0, FG)
                } else {
                    icon_fullscreen_enter(16.0, FG)
                },
            )
            .on_press_tx(toggle_fullscreen),
        );

    let trailing_inset = if state.player.fullscreen { 14.0 } else { 132.0 };
    row()
        .key("player-top-bar")
        .pin(Some(14.0), Some(10.0), Some(trailing_inset), None)
        .justify_between()
        .center_y()
        .gap(12.0)
        .window_drag()
        .child(left_capsule)
        .child(right_capsule)
}

fn scrub_bar(state: &AppState) -> El {
    let dur = state.player.duration.max(0.0);
    let pos = state
        .player
        .position
        .clamp(0.0, if dur > 0.0 { dur } else { 0.0 });
    let played_frac = if dur > 0.0 {
        (pos / dur).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    let buffered_frac = if dur > 0.0 {
        (state.player.buffered / dur).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };

    let (dragging, hovering, hover_frac, hover_time, scrub_w, peek_img) = PLAYER_UI.with(|c| {
        let l = c.borrow();
        let img = l.peek_image.as_ref().map(|(_, im)| im.clone());
        (
            l.scrub_dragging,
            l.scrub_hovering,
            l.scrub_hover_frac,
            l.scrub_hover_time,
            l.scrub_width.max(240.0),
            img,
        )
    });

    let mut chapter_ticks = Vec::new();
    if dur > 0.0 {
        for (idx, ch) in state.player.chapters.iter().enumerate() {
            if ch.time <= 1.0 || ch.time >= dur - 1.0 {
                continue;
            }
            let frac = (ch.time / dur).clamp(0.0, 1.0) as f32;
            chapter_ticks.push(
                el().key(format!("chapter-tick-{idx}"))
                    .absolute((scrub_w * frac).round(), 0.0)
                    .size(2.0, 6.0)
                    .fill(BG.alpha(0.75))
                    .a11y_hidden(),
            );
        }
    }

    let thumb_x = (scrub_w * played_frac - 7.0).clamp(0.0, (scrub_w - 14.0).max(0.0));

    let track = el()
        .key("player-scrub-track")
        .w_full()
        .h(6.0)
        .radius(RADIUS_PILL)
        .clip_rounded(RADIUS_PILL)
        .fill(track_fill())
        .child(
            el().key("player-scrub-cached")
                .pin(Some(0.0), Some(0.0), None, Some(0.0))
                .w_frac(buffered_frac)
                .radius(RADIUS_PILL)
                .fill(FG_PURE.alpha(0.24)),
        )
        .child(
            el().key("player-scrub-played")
                .pin(Some(0.0), Some(0.0), None, Some(0.0))
                .w_frac(played_frac)
                .radius(RADIUS_PILL)
                .fill(FG),
        )
        .children(chapter_ticks);

    let thumb = el()
        .key("player-scrub-thumb")
        .absolute(thumb_x, 9.0)
        .size(14.0, 14.0)
        .radius(RADIUS_PILL)
        .fill(FG)
        .border(1.0, BG.alpha(0.45))
        .group_opacity(if dragging { 1.0 } else { 0.0 }, 1.0)
        .motion(SPRING_QUICK)
        .a11y_hidden();

    let mut scrub = el()
        .key("player-scrub")
        .role("slider")
        .label("Seek")
        .grow(1.0)
        .min_w(120.0)
        .h(32.0)
        .center_y()
        .hit()
        .focusable(true)
        .cursor(if state.player.seekable {
            Cursor::Pointer
        } else {
            Cursor::NotAllowed
        })
        .hover_group()
        .hover_motion(SPRING_QUICK, SPRING_BASE)
        .on_layout_tx(|_: &mut AppState, rect, tx| {
            PLAYER_UI.with(|c| {
                c.borrow_mut().scrub_width = rect[2].max(120.0);
            });
            tx.live_only();
        })
        .on_pointer_move_local(|s: &mut AppState, ev, tx| {
            let w = PLAYER_UI.with(|c| c.borrow().scrub_width.max(120.0));
            let frac = (ev.x / w).clamp(0.0, 1.0);
            let t = f64::from(frac) * s.player.duration.max(0.0);
            request_peek_for_time(s, t, frac);
            wake_osd(s, tx);
        })
        .on_hover_change(|s: &mut AppState, inside, _| {
            if !inside {
                let dragging_now = PLAYER_UI.with(|c| {
                    let mut l = c.borrow_mut();
                    if !l.scrub_dragging {
                        l.scrub_hovering = false;
                    }
                    l.scrub_dragging
                });
                if !dragging_now {
                    s.player.peek.visible = false;
                }
            }
        })
        .on_drag(|s: &mut AppState, d, tx| {
            if !s.player.seekable || s.player.duration <= 0.0 {
                return;
            }
            let frac = (d.x / d.w.max(1.0)).clamp(0.0, 1.0);
            let target = f64::from(frac) * s.player.duration;
            match d.phase {
                Phase::Down | Phase::Move => {
                    PLAYER_UI.with(|c| {
                        let mut l = c.borrow_mut();
                        l.scrub_dragging = true;
                        l.scrub_hovering = true;
                        l.scrub_hover_frac = frac;
                        l.scrub_hover_time = target;
                    });
                    s.player.position = target;
                    request_peek_for_time(s, target, frac);
                    wake_osd(s, tx);
                }
                Phase::Up => {
                    PLAYER_UI.with(|c| {
                        let mut l = c.borrow_mut();
                        l.scrub_dragging = false;
                        l.scrub_hovering = false;
                    });
                    s.player.peek.visible = false;
                    if !d.cancelled() {
                        seek_to(s, target, tx);
                    }
                }
            }
        })
        .child(track)
        .child(thumb);

    if (hovering || dragging) && dur > 0.0 {
        let pop_w = if peek_img.is_some() {
            PEEK_WIDTH + 10.0
        } else {
            136.0
        };
        let pop_h = if peek_img.is_some() {
            PEEK_HEIGHT + 36.0
        } else {
            46.0
        };
        let pop_x = (scrub_w * hover_frac - pop_w * 0.5).clamp(0.0, (scrub_w - pop_w).max(0.0));
        let mut pop = col()
            .key("player-peek-popover")
            .absolute(pop_x, -(pop_h + 12.0))
            .w(pop_w)
            .padding(5.0)
            .gap(4.0)
            .items_center()
            .radius(RADIUS_CARD)
            .continuous_corners()
            .fill(BG.alpha(0.88))
            .border(1.0, border_elevated());

        if let Some(img) = peek_img {
            pop = pop.child(
                el().size(PEEK_WIDTH, PEEK_HEIGHT)
                    .radius(RADIUS_SMALL)
                    .clip_rounded(RADIUS_SMALL)
                    .fill(BG)
                    .pixels_fit(img.pixels(), SurfaceFit::Fill),
            );
        }

        pop = pop.child(text(format_time(hover_time)).font(type_mono()).color(FG));
        if let Some(ch_title) = chapter_at(state, hover_time) {
            pop = pop.child(
                text(ch_title.to_string())
                    .font(type_label())
                    .color(fg_muted())
                    .truncate(),
            );
        }
        scrub = scrub.child(pop);
    }

    scrub
}

fn volume_controls(state: &AppState) -> El {
    let passthrough = state.player.stats.audio_out_format.starts_with("spdif-");
    if passthrough {
        return row()
            .key("player-volume-passthrough")
            .gap(6.0)
            .center_y()
            .child(icon_volume(15.0, fg_muted()))
            .child(status_badge("Passthrough".into(), BadgeTone::Neutral));
    }

    let vol = if state.player.muted {
        0.0
    } else {
        state.player.volume.clamp(0.0, 100.0)
    };
    let frac = (vol / 100.0) as f32;
    let vol_dragging = PLAYER_UI.with(|c| c.borrow().volume_dragging);

    let vol_icon = if state.player.muted || vol <= 0.5 {
        icon_volume_off(16.0, fg_muted())
    } else if vol < 45.0 {
        icon_volume_low(16.0, FG)
    } else {
        icon_volume(16.0, FG)
    };

    let track = slider_track(
        "player-volume-slider",
        "Volume",
        VOLUME_SLIDER_W,
        frac,
        vol_dragging,
        false,
    )
    .on_drag(move |s: &mut AppState, d, tx| {
        let next = slider_drag_fraction(d, frac);
        PLAYER_UI.with(|c| {
            c.borrow_mut().volume_dragging = d.phase != Phase::Up;
        });
        set_volume(s, f64::from(next) * 100.0, tx);
    });

    let slider = slider_range(track, vol, 0.0, 100.0, 5.0, true, |s: &mut AppState, v| {
        let clamped = v.clamp(0.0, 100.0).round();
        s.player.volume = clamped;
        if let Some(ref rpc) = s.rpc {
            let _ = rpc.send_set("volume", format!("{clamped:.0}"));
        }
    });

    row()
        .key("player-volume")
        .gap(6.0)
        .center_y()
        .child(
            osd_icon_button(
                "player-btn-mute",
                if state.player.muted { "Unmute" } else { "Mute" },
                false,
                vol_icon,
            )
            .on_press_tx(toggle_mute),
        )
        .child(slider)
}

fn bottom_controls(state: &AppState) -> El {
    let pill_bg = player_surface_fill(state, GlassSurfaceKind::Pill);
    let pill_border = player_surface_border(state, GlassSurfaceKind::Pill);

    let play_btn = el()
        .key("player-btn-play")
        .role("button")
        .label(if state.player.paused { "Play" } else { "Pause" })
        .size(40.0, 40.0)
        .center()
        .radius(RADIUS_PILL)
        .fill(FG)
        .hover(primary_hover_fill())
        .press(primary_press_fill())
        .hover_motion(SPRING_QUICK, SPRING_BASE)
        .hit()
        .focusable(true)
        .cursor(Cursor::Pointer)
        .press_on_down()
        .press_scale(0.96)
        .on_press_tx(toggle_pause)
        .child(if state.player.paused {
            icon_play(16.0, PRIMARY_FG)
        } else {
            icon_pause(16.0, PRIMARY_FG)
        });

    let bar = row()
        .key("player-osd-bar")
        .w_full()
        .max_w(980.0)
        .h(58.0)
        .pl(9.0)
        .pr(14.0)
        .gap(12.0)
        .center_y()
        .radius(RADIUS_PILL)
        .fill(pill_bg)
        .border(1.0, pill_border)
        .hit()
        .on_layout_tx(|s: &mut AppState, rect, tx| {
            report_glass_slot(s, "controls", GlassSurfaceKind::Pill, rect, 29.0);
            tx.live_only();
        })
        .child(play_btn)
        .child(
            text(format_time(state.player.position))
                .key("player-time-pos")
                .font(type_mono())
                .color(FG)
                .min_w(54.0),
        )
        .child(scrub_bar(state))
        .child(
            text(format_time(state.player.duration))
                .key("player-time-dur")
                .font(type_mono())
                .color(fg_muted())
                .min_w(54.0),
        )
        .child(volume_controls(state));

    row()
        .key("player-controls-dock")
        .pin(Some(20.0), None, Some(20.0), Some(22.0))
        .justify_center()
        .child(bar)
}

fn skip_pill(state: &AppState) -> Option<El> {
    if state.player.up_next_countdown.is_some() {
        return None;
    }
    let prompt = state.player.skip_prompt.as_ref()?;
    let target = prompt.target_time;
    let label = if prompt.label.is_empty() {
        "Skip intro".to_string()
    } else {
        prompt.label.clone()
    };

    let pill = row()
        .key("player-skip-pill")
        .role("button")
        .label(label.clone())
        .h(40.0)
        .px(16.0)
        .gap(8.0)
        .center_y()
        .radius(RADIUS_PILL)
        .fill(player_surface_fill(state, GlassSurfaceKind::Pill))
        .border(1.0, player_surface_border(state, GlassSurfaceKind::Pill))
        .hover(hover_fill())
        .press(pressed_fill())
        .hover_motion(SPRING_QUICK, SPRING_BASE)
        .hit()
        .focusable(true)
        .cursor(Cursor::Pointer)
        .press_on_down()
        .press_scale(0.97)
        .on_layout_tx(|s: &mut AppState, rect, tx| {
            report_glass_slot(s, "skip", GlassSurfaceKind::Pill, rect, 20.0);
            tx.live_only();
        })
        .on_press_tx(move |s: &mut AppState, tx| {
            s.player.skip_prompt = None;
            clear_glass_slot(s, "skip");
            seek_to(s, target, tx);
        })
        .child(icon_skip_forward(15.0, FG))
        .child(text(label).font(type_control()).color(FG));

    Some(el().pin(None, None, Some(24.0), Some(98.0)).child(pill))
}

fn up_next_card(state: &AppState) -> Option<El> {
    let next = state.player.up_next.as_ref()?;
    let countdown = state.player.up_next_countdown?;
    let next_id = next.id.clone();
    let ep_code = format!("S{} · E{}", next.season, next.episode);
    let ep_title = next
        .name
        .clone()
        .unwrap_or_else(|| format!("Episode {}", next.episode));
    let show_line = next
        .show_name
        .as_deref()
        .map(|s| format!("{s} · {ep_code}"))
        .unwrap_or(ep_code);
    let frac = (1.0 - (countdown / 10.0).clamp(0.0, 1.0)) as f32;

    let card = col()
        .key("player-up-next")
        .w(320.0)
        .padding(16.0)
        .gap(10.0)
        .radius(RADIUS_PANEL)
        .continuous_corners()
        .fill(player_surface_fill(state, GlassSurfaceKind::Panel))
        .border(1.0, player_surface_border(state, GlassSurfaceKind::Panel))
        .hit()
        .on_layout_tx(|s: &mut AppState, rect, tx| {
            report_glass_slot(s, "up-next", GlassSurfaceKind::Panel, rect, RADIUS_PANEL);
            tx.live_only();
        })
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(text("Up Next").font(type_label()).color(fg_muted()))
                .child(
                    text(format!("Playing in {:.0}s", countdown.ceil().max(0.0)))
                        .font(type_mono())
                        .color(fg_muted()),
                ),
        )
        .child(
            col()
                .gap(2.0)
                .child(text(ep_title).font(type_section()).color(FG).truncate())
                .child(
                    text(show_line)
                        .font(type_small())
                        .color(fg_muted())
                        .truncate(),
                ),
        )
        .child(progress_bar_fill(frac))
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    Btn::primary("player-up-next-play", "Play next")
                        .compact()
                        .icon(icon_play(13.0, PRIMARY_FG))
                        .on_press(move |s: &mut AppState| {
                            s.player.up_next_countdown = None;
                            clear_glass_slot(s, "up-next");
                            if let Some(ref rpc) = s.rpc {
                                let client = rpc.clone();
                                let id = next_id.clone();
                                std::thread::spawn(move || {
                                    let _ =
                                        client.jf_play(&id, false, None, Duration::from_secs(10));
                                });
                            }
                        }),
                )
                .child(
                    IconBtn::quiet(
                        "player-up-next-dismiss",
                        "Not now",
                        icon_close(14.0, fg_muted()),
                    )
                    .compact()
                    .on_press(|s: &mut AppState| {
                        s.player.up_next_countdown = None;
                        clear_glass_slot(s, "up-next");
                    }),
                ),
        );

    Some(el().pin(None, None, Some(24.0), Some(98.0)).child(card))
}

fn buffering_overlay(state: &AppState) -> Option<El> {
    if !state.player.buffering && !state.player.seeking {
        return None;
    }
    let stats = &state.player.stats;
    let read_ahead = (state.player.buffered - state.player.position).max(0.0);
    let frac = if stats.buffer_wait > 0.0 {
        Some((read_ahead / stats.buffer_wait).clamp(0.0, 1.0) as f32)
    } else {
        None
    };

    let mut card = col()
        .key("player-buffering-pill")
        .w(280.0)
        .px(18.0)
        .py(14.0)
        .gap(10.0)
        .items_center()
        .radius(RADIUS_PANEL)
        .continuous_corners()
        .fill(player_surface_fill(state, GlassSurfaceKind::Panel))
        .border(1.0, player_surface_border(state, GlassSurfaceKind::Panel))
        .on_layout_tx(|s: &mut AppState, rect, tx| {
            report_glass_slot(s, "buffering", GlassSurfaceKind::Panel, rect, RADIUS_PANEL);
            tx.live_only();
        })
        .child(
            row()
                .gap(10.0)
                .center_y()
                .child(spinner("player-buffering-spin", 18.0, FG))
                .child(
                    text(if state.player.seeking {
                        "Seeking..."
                    } else {
                        "Loading ahead so it won't stop"
                    })
                    .font(type_control())
                    .color(FG),
                ),
        );

    if let Some(f) = frac {
        card = card.child(progress_bar_fill(f));
    }
    if stats.buffer_slow {
        card = card.child(
            text("Your connection or source is slower than this video")
                .font(type_small())
                .color(warn())
                .wrap(),
        );
    }

    Some(
        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .center()
            .child(card),
    )
}

fn error_overlay(state: &AppState) -> Option<El> {
    let err = state.player.error.as_deref()?;
    let card = col()
        .key("player-error-card")
        .w(380.0)
        .padding(20.0)
        .gap(12.0)
        .radius(RADIUS_PANEL)
        .continuous_corners()
        .fill(BG)
        .border(1.0, border_elevated())
        .child(text("Playback error").font(type_section()).color(bad()))
        .child(
            text(err.to_string())
                .font(type_small())
                .color(fg_muted())
                .wrap(),
        )
        .child(
            row()
                .justify_end()
                .child(Btn::primary("player-error-back", "Back").on_press(leave_player)),
        );
    Some(
        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .center()
            .child(card),
    )
}

pub fn view(state: &AppState, cx: &mut Cx<AppState>) -> El {
    let env_scale = f64::from(cx.env().scale.max(1.0));
    PLAYER_UI.with(|c| {
        let mut l = c.borrow_mut();
        l.scale = env_scale;
        if l.window_h <= 0.0 {
            l.window_h = 800.0;
        }
    });

    let stage_hit = el()
        .key("player-video-stage")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(TRANSPARENT)
        .hit()
        .cursor(Cursor::Default)
        .on_layout_tx(|s: &mut AppState, rect, tx| {
            let scale = PLAYER_UI.with(|c| {
                let mut l = c.borrow_mut();
                l.window_h = f64::from(rect[3]).max(1.0);
                l.scale
            });
            sync_glass_rects(s, scale, f64::from(rect[3]).max(1.0));
            tx.live_only();
        })
        .on_pointer_move_local(|s: &mut AppState, _ev, tx| {
            wake_osd(s, tx);
            hide_osd_if_idle(s, tx.clock());
        })
        .on_background_press_tx(|s: &mut AppState, tx| {
            if s.player.tracks_menu_open || s.player.stats_open {
                s.player.tracks_menu_open = false;
                s.player.stats_open = false;
                wake_osd(s, tx);
            } else {
                toggle_pause(s, tx);
            }
        })
        .on_double_press_tx(toggle_fullscreen)
        .on_key(|s: &mut AppState, ev, tx| {
            if ev.mods.ctrl || ev.mods.alt {
                return false;
            }
            match &ev.key {
                Key::Text(t) if t.eq_ignore_ascii_case("k") || t == " " => {
                    toggle_pause(s, tx);
                    true
                }
                Key::Text(t) if t.eq_ignore_ascii_case("i") => {
                    s.player.stats_open = !s.player.stats_open;
                    if s.player.stats_open {
                        s.player.tracks_menu_open = false;
                    }
                    wake_osd(s, tx);
                    true
                }
                Key::Text(t) if t.eq_ignore_ascii_case("t") => {
                    s.player.tracks_menu_open = !s.player.tracks_menu_open;
                    if s.player.tracks_menu_open {
                        s.player.stats_open = false;
                    }
                    wake_osd(s, tx);
                    true
                }
                Key::Text(t) if t.eq_ignore_ascii_case("f") => {
                    toggle_fullscreen(s, tx);
                    true
                }
                Key::Text(t) if t.eq_ignore_ascii_case("m") => {
                    toggle_mute(s, tx);
                    true
                }
                Key::Text(t) if t.eq_ignore_ascii_case("j") => {
                    seek_to(s, s.player.position - 10.0, tx);
                    true
                }
                Key::Text(t) if t.eq_ignore_ascii_case("l") => {
                    seek_to(s, s.player.position + 10.0, tx);
                    true
                }
                Key::Left => {
                    seek_to(s, s.player.position - 5.0, tx);
                    true
                }
                Key::Right => {
                    seek_to(s, s.player.position + 5.0, tx);
                    true
                }
                Key::Up => {
                    set_volume(s, s.player.volume + 5.0, tx);
                    true
                }
                Key::Down => {
                    set_volume(s, s.player.volume - 5.0, tx);
                    true
                }
                Key::Backspace => {
                    leave_player(s);
                    true
                }
                _ => false,
            }
        });

    let mut root = el()
        .key("cinema-player")
        .w_full()
        .h_full()
        .fill(TRANSPARENT)
        .child(stage_hit);

    if let Some(buf) = buffering_overlay(state) {
        root = root.child(buf);
    }
    if let Some(err) = error_overlay(state) {
        root = root.child(err);
    }
    if let Some(skip) = skip_pill(state) {
        root = root.child(skip);
    }
    if let Some(next) = up_next_card(state) {
        root = root.child(next);
    }

    if state.player.osd_visible {
        root = root.child(top_bar(state)).child(bottom_controls(state));
    }

    if state.player.tracks_menu_open {
        root = root.child(player_tracks::view(state, cx));
    }
    if state.player.stats_open {
        root = root.child(player_stats::view(state, cx));
    }
    root
}
