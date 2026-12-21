use crate::image_cache::ArtRoom;
use crate::state::{AppState, PeekPreviewState, Route, SkipPromptState};
use crate::{player_stats, player_tracks};
use cinema_rpc::GlassRect;
use exo_kit::{
    BG, Btn, CONTROL_H, FG, Ground, IconBtn, MOTION_OUT, PRIMARY_FG, RADIUS_FLOAT, RADIUS_PILL,
    RADIUS_RAISED, RADIUS_SMALL, TRANSPARENT, Tone, apply_drawer_motion, apply_popover_motion,
    apply_sheet_motion, bad, fg_secondary, fg_tertiary, focus_rings, glass_hover_fill,
    hairline_strong, hover_mark_anim, icon_back, icon_close, icon_fullscreen, icon_fullscreen_exit,
    icon_info, icon_pause, icon_play, icon_skip_forward, icon_sliders, icon_volume,
    icon_volume_low, icon_volume_off, pressed_fill, progress_bar_fill, scrim_fill,
    slider_drag_fraction, slider_range, slider_track, spinner, status_text, toast_transition,
    track_fill, type_control, type_label, type_mono, type_section, warn,
};
use rune::{
    Color, Cursor, Cx, Edge, El, Image, Key, KeyEvent, Phase, SurfaceFit, Tx, Vec2, col, el, row,
    text,
};
use std::cell::RefCell;

const PEEK_WIDTH: f32 = 224.0;
const PEEK_HEIGHT: f32 = 126.0;
const VOLUME_SLIDER_W: f32 = 76.0;
const SCRUB_MIN_W: f32 = 120.0;
const BAR_TIME_MIN_W: f32 = 54.0;
const BAR_TIME_MIN_W_COMPACT: f32 = 44.0;
const BOTTOM_BAR_FULL_MIN_W: f32 = 23.0
    + 7.0 * 12.0
    + 40.0
    + 2.0 * BAR_TIME_MIN_W
    + SCRUB_MIN_W
    + 3.0 * CONTROL_H
    + CONTROL_H
    + 6.0
    + VOLUME_SLIDER_W;
const BOTTOM_BAR_COMPACT_DOCK_W: f32 = BOTTOM_BAR_FULL_MIN_W + 12.0;
const UP_NEXT_TRIGGER_S: f64 = 30.0;
const UP_NEXT_COUNTDOWN_S: f64 = 10.0;
const UP_NEXT_MIN_DURATION_S: f64 = 120.0;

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

#[derive(Default)]
struct PlayerUiLocal {
    scrub_dragging: bool,
    scrub_hovering: bool,
    scrub_hover_frac: f32,
    scrub_hover_time: f64,
    scrub_width: f32,
    scrub_saved_position: Option<f64>,
    volume_dragging: bool,
    last_peek_bucket: Option<i64>,
    peek_image: Option<(i32, i64, String, Image)>,
    window_h: f64,
    scale: f64,
    stage_synced_h: f64,
    stage_synced_scale: f64,
    controls_top: Option<f32>,
    glass_ipc_dirty: bool,
    glass_ipc_scale: f64,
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
        let pw = half_px(f64::from(w) * dpr);
        let ph = half_px(f64::from(h) * dpr);
        if pw <= 0.0 || ph <= 0.0 {
            continue;
        }
        let max_r = (w * 0.5).min(h * 0.5);
        let r = radius.clamp(0.0, max_r);
        rects.push(GlassRect {
            x: half_px(f64::from(x) * dpr),
            y: half_px(f64::from(y) * dpr),
            w: pw,
            h: ph,
            r: half_px(f64::from(r) * dpr).min(pw * 0.5).min(ph * 0.5),
            k: kind.shader_kind(),
            a: 1.0,
        });
    }
    (rects, lift)
}

pub(crate) fn report_controls_top(state: &mut AppState, top: f32) {
    let changed = PLAYER_UI.with(|cell| {
        let mut local = cell.borrow_mut();
        if local.controls_top.is_some_and(|y| (y - top).abs() < 0.25) {
            return None;
        }
        local.controls_top = Some(top);
        Some((local.scale, local.window_h))
    });
    if let Some((scale, window_h)) = changed {
        sync_glass_rects(state, scale, window_h);
    }
}

pub fn clear_all_glass_rects(state: &mut AppState) {
    reset_peek_for_item(state);
    let scale = PLAYER_UI.with(|cell| {
        let mut local = cell.borrow_mut();
        local.controls_top = None;
        local.glass_ipc_dirty = false;
        local.stage_synced_h = 0.0;
        local.stage_synced_scale = 0.0;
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

pub fn reset_peek_for_item(state: &mut AppState) {
    state.player.peek.reset_for_item();
    PLAYER_UI.with(|cell| {
        let mut local = cell.borrow_mut();
        local.last_peek_bucket = None;
        local.peek_image = None;
        local.scrub_dragging = false;
        local.scrub_hovering = false;
        local.scrub_saved_position = None;
    });
}

pub fn ask_peek_ahead(state: &mut AppState) -> bool {
    let duration = state.player.duration;
    if state.player.peek.ahead_asked || duration <= 0.0 || !duration.is_finite() {
        return false;
    }
    let Some(ref rpc) = state.rpc else {
        return false;
    };
    state.player.peek.ahead_asked = true;
    let _ = rpc.send_peek_ahead(
        duration,
        peek_step(duration),
        304,
        171,
        Some(state.player.peek.generation),
    );
    true
}

pub(crate) fn player_surface_edge() -> rune::Shadow {
    rune::Shadow {
        spread: 1.0,
        color: hairline_strong(),
        inset: true,
        ..rune::Shadow::default()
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
    let controls_top = PLAYER_UI.with(|cell| cell.borrow().controls_top);
    let (rects, lift) = build_glass_rects(
        state.player.osd_visible,
        true,
        scale,
        window_h,
        controls_top,
        &[],
    );

    if state.player.glass_rects != rects || (state.player.subtitle_lift - lift).abs() > 0.25 {
        state.player.glass_rects = rects;
        state.player.subtitle_lift = lift;
        if state.rpc.is_some() {
            PLAYER_UI.with(|cell| {
                let mut local = cell.borrow_mut();
                local.glass_ipc_dirty = true;
                local.glass_ipc_scale = scale.max(1.0);
            });
        }
    }
}

fn flush_glass_ipc(state: &AppState) {
    let pending = PLAYER_UI.with(|cell| {
        let mut local = cell.borrow_mut();
        if local.glass_ipc_dirty {
            local.glass_ipc_dirty = false;
            Some(local.glass_ipc_scale.max(1.0))
        } else {
            None
        }
    });
    if let Some(scale) = pending
        && let Some(ref rpc) = state.rpc
    {
        let _ = rpc.send_glass(
            state.player.glass_rects.clone(),
            scale,
            state.player.subtitle_lift,
        );
    }
}

pub fn refresh_glass_rects(state: &mut AppState) {
    let (scale, window_h) = PLAYER_UI.with(|cell| {
        let local = cell.borrow();
        (local.scale, local.window_h)
    });
    sync_glass_rects(state, scale, window_h);
}

pub fn player_surface_fill(_state: &AppState, _kind: GlassSurfaceKind) -> Color {
    BG
}

fn wake_osd(state: &mut AppState, tx: &mut Tx) {
    crate::shell::wake_media_chrome(state, tx);
}

pub fn scrub_dragging() -> bool {
    PLAYER_UI.with(|c| c.borrow().scrub_dragging)
}

pub fn media_dragging() -> bool {
    PLAYER_UI.with(|c| {
        let local = c.borrow();
        local.scrub_dragging || local.volume_dragging
    })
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

pub(crate) fn leave_player(state: &mut AppState) {
    state.go_back();
}

pub(crate) fn finish_session(state: &mut AppState) {
    clear_all_glass_rects(state);
    state.player.tracks_menu_open = false;
    state.player.stats_open = false;
    state.player.up_next = None;
    state.player.up_next_for = None;
    state.player.up_next_countdown = None;
    state.player.up_next_dismissed_for = None;
    state.player.up_next_play_on_answer = false;
    state.player.awaiting_load = false;
    state.player.speed = 1.0;
    state.player.stats.dropped_frames = 0;
    state.player.segments.clear();
    state.player.segments_for = None;
}

pub fn tick_playback(state: &mut AppState, now: f64, dt: f64, tx: &mut Tx) -> bool {
    if state.route == Route::Player {
        flush_glass_ipc(state);
    }
    let (changed, wake_at) = tick_playback_inner(state, now, dt);
    if let Some(at) = wake_at {
        tx.wake_at(at);
    }
    changed
}

fn tick_playback_inner(state: &mut AppState, now: f64, dt: f64) -> (bool, Option<f64>) {
    if state.route != Route::Player || !state.player.active || state.player.awaiting_load {
        return (false, None);
    }
    let mut changed = false;
    let mut wake_at = None;

    if let Some(item_id) = state.player.item_id.clone()
        && state.player.segments_for.as_deref() != Some(item_id.as_str())
        && state.rpc.is_some()
    {
        state.player.segments_for = Some(item_id.clone());
        crate::shell::request_segments(state, item_id);
    }

    let prompt = skip_prompt_at(state);
    if prompt != state.player.skip_prompt {
        state.player.skip_prompt = prompt;
        changed = true;
    }

    let remaining = state.player.duration - state.player.position;
    let near_end = state.player.duration > UP_NEXT_MIN_DURATION_S
        && (0.0..=UP_NEXT_TRIGGER_S).contains(&remaining);
    let item_id = state.player.item_id.clone();

    if state.player.up_next_countdown.is_some()
        && state.player.duration > 0.0
        && remaining > UP_NEXT_TRIGGER_S
    {
        state.player.up_next_countdown = None;
        state.player.up_next_play_on_answer = false;
        changed = true;
    }

    if near_end
        && state.player.show_id.is_some()
        && let Some(id) = item_id.clone()
        && state.player.up_next_for.as_deref() != Some(id.as_str())
        && state.rpc.is_some()
    {
        state.player.up_next_for = Some(id.clone());
        crate::shell::request_up_next(state, id, false);
    }

    let dismissed =
        item_id.is_some() && state.player.up_next_dismissed_for.as_deref() == item_id.as_deref();
    if state.player.up_next.is_some()
        && state.player.up_next_countdown.is_none()
        && !dismissed
        && state.prefs.autoplay_next
    {
        if near_end && remaining <= 0.5 && !state.player.paused {
            changed = state.play_up_next() || changed;
        } else if near_end {
            state.player.up_next_countdown = Some(UP_NEXT_COUNTDOWN_S);
            changed = true;
        }
    }

    if let Some(countdown) = state.player.up_next_countdown
        && !state.player.paused
    {
        let next = countdown - dt.clamp(0.0, 2.0);
        if next <= 0.0 {
            if state.prefs.autoplay_next {
                changed = state.play_up_next() || changed;
            } else {
                state.player.up_next_countdown = None;
                state.player.up_next_dismissed_for = state.player.item_id.clone();
                changed = true;
            }
        } else {
            state.player.up_next_countdown = Some(next);
            wake_at = Some(now + 0.25);
            changed = true;
        }
    }
    (changed, wake_at)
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

fn apply_volume(state: &mut AppState, value: f64) -> bool {
    if state.player.stats.audio_out_format.starts_with("spdif-") {
        return false;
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
    true
}

fn set_volume(state: &mut AppState, value: f64, tx: &mut Tx) {
    if apply_volume(state, value) {
        wake_osd(state, tx);
    }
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

fn peek_step(duration: f64) -> f64 {
    if !duration.is_finite() || duration <= 0.0 {
        return 1.0;
    }
    (duration / 600.0).round().max(1.0)
}

fn peek_bucket(duration: f64, time: f64) -> i64 {
    let step = peek_step(duration);
    ((time / step) + 1e-9).floor() as i64
}

fn peek_image_current(
    generation: i32,
    bucket: i64,
    path: &str,
    peek: &PeekPreviewState,
    hover_bucket: i64,
) -> bool {
    generation == peek.generation
        && bucket == hover_bucket
        && !peek.none
        && peek.path.as_deref() == Some(path)
}

fn request_peek_for_time(state: &mut AppState, time: f64, frac: f32) {
    let dur = state.player.duration;
    let step = peek_step(dur);
    let bucket = peek_bucket(dur, time);
    let should_send = PLAYER_UI.with(|cell| {
        let mut local = cell.borrow_mut();
        local.scrub_hovering = true;
        local.scrub_hover_frac = frac.clamp(0.0, 1.0);
        local.scrub_hover_time = time;
        if local.last_peek_bucket != Some(bucket) {
            local.last_peek_bucket = Some(bucket);
            state.player.peek.generation = state.player.peek.generation.wrapping_add(1);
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
        && let Some(ref rpc) = state.rpc
    {
        let snapped = (bucket as f64 * step).clamp(0.0, dur);
        let _ = rpc.send_peek(
            snapped,
            304,
            171,
            Some(dur),
            Some(state.player.peek.generation),
        );
        let _ = rpc.send_seek_intent(time);
    }
    if state.player.peek.none || state.player.peek.path.is_none() {
        PLAYER_UI.with(|cell| {
            cell.borrow_mut().peek_image = None;
        });
    } else if let Some(path) = state.player.peek.path.clone() {
        let generation = state.player.peek.generation;
        let response_bucket = peek_bucket(dur, state.player.peek.response_time);
        if response_bucket == bucket {
            let already = PLAYER_UI.with(|cell| {
                cell.borrow()
                    .peek_image
                    .as_ref()
                    .is_some_and(|(g, b, p, _)| {
                        *g == generation && *b == response_bucket && p == &path
                    })
            });
            if !already
                && let Some(img) = crate::shell::resolve_art(
                    state,
                    Some(path.as_str()),
                    ArtRoom::Player,
                    320.0,
                    1.0,
                )
            {
                PLAYER_UI.with(|cell| {
                    cell.borrow_mut().peek_image = Some((generation, response_bucket, path, img));
                });
            }
        }
    }
}

fn title_has_word(title: &str, word: &str) -> bool {
    title
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|token| token == word)
}

fn is_intro_title(raw: &str) -> bool {
    let title = raw.trim().to_lowercase();
    matches!(
        title.as_str(),
        "intro" | "opening" | "op" | "title sequence"
    ) || title_has_word(&title, "opening")
}

fn is_outro_title(raw: &str) -> bool {
    let title = raw.trim().to_lowercase();
    matches!(
        title.as_str(),
        "outro" | "ending" | "ed" | "credits" | "end credits"
    ) || title_has_word(&title, "ending")
        || title_has_word(&title, "credits")
}

pub(crate) fn skip_prompt_at(state: &AppState) -> Option<SkipPromptState> {
    let position = state.player.position;
    for segment in &state.player.segments {
        if segment.end <= segment.start || position < segment.start || position >= segment.end - 1.0
        {
            continue;
        }
        let label = match segment.kind.as_str() {
            "Intro" => "Skip intro",
            "Outro" => "Skip credits",
            _ => continue,
        };
        return Some(SkipPromptState {
            label: label.to_string(),
            target_time: segment.end,
        });
    }
    let chapters = &state.player.chapters;
    for (index, chapter) in chapters.iter().enumerate() {
        let end = chapters
            .get(index + 1)
            .map(|next| next.time)
            .unwrap_or(state.player.duration);
        if end <= chapter.time || position < chapter.time || position >= end - 1.0 {
            continue;
        }
        let Some(title) = chapter.title.as_deref() else {
            continue;
        };
        let label = if is_intro_title(title) {
            "Skip intro"
        } else if is_outro_title(title) {
            "Skip credits"
        } else {
            continue;
        };
        return Some(SkipPromptState {
            label: label.to_string(),
            target_time: end,
        });
    }
    None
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
    IconBtn::quiet(key, label, icon)
        .checked(active)
        .ground(Ground::Glass)
        .build()
}

fn osd_title(state: &AppState) -> El {
    let pill_bg = player_surface_fill(state, GlassSurfaceKind::Pill);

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
            .child(text("·").font(type_label()).color(fg_tertiary()))
            .child(
                text(state.player.subtitle.clone())
                    .font(type_label())
                    .color(fg_secondary())
                    .truncate(),
            );
    }

    let mut line = row()
        .key("player-osd-title")
        .w_full()
        .max_w(crate::shared_layout::dock_w(state.window_width))
        .h(38.0)
        .pl(4.0)
        .pr(14.0)
        .gap(6.0)
        .center_y()
        .radius(RADIUS_PILL)
        .fill(pill_bg)
        .box_shadow(player_surface_edge())
        .hit()
        .child(
            osd_icon_button("player-back", "Back", false, icon_back(16.0, FG))
                .on_press(leave_player),
        )
        .child(title_row);

    if state.player.hdr {
        line = line.child(status_text("HDR10".into(), Tone::Good));
    }
    if state.player.rtx_hdr {
        line = line.child(status_text("RTX HDR".into(), Tone::Good));
    } else if state.player.rtx_vsr {
        line = line.child(status_text("RTX VSR".into(), Tone::Good));
    }
    if state.player.anime {
        line = line.child(status_text("ArtCNN".into(), Tone::Neutral));
    }
    line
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

    let (dragging, hovering, hover_frac, hover_time, scrub_w, hover_bucket, mut peek_img) =
        PLAYER_UI.with(|c| {
            let l = c.borrow();
            let hover_bucket = peek_bucket(dur, l.scrub_hover_time);
            let img = l
                .peek_image
                .as_ref()
                .and_then(|(stored_gen, bucket, stored_path, im)| {
                    peek_image_current(
                        *stored_gen,
                        *bucket,
                        stored_path,
                        &state.player.peek,
                        hover_bucket,
                    )
                    .then(|| im.clone())
                });
            (
                l.scrub_dragging,
                l.scrub_hovering,
                l.scrub_hover_frac,
                l.scrub_hover_time,
                l.scrub_width.max(SCRUB_MIN_W),
                hover_bucket,
                img,
            )
        });
    if (hovering || dragging)
        && dur > 0.0
        && peek_img.is_none()
        && !state.player.peek.none
        && let Some(path) = state.player.peek.path.clone()
        && peek_bucket(dur, state.player.peek.response_time) == hover_bucket
        && let Some(img) =
            crate::shell::resolve_art(state, Some(path.as_str()), ArtRoom::Player, 320.0, 1.0)
    {
        let generation = state.player.peek.generation;
        PLAYER_UI.with(|c| {
            c.borrow_mut().peek_image = Some((generation, hover_bucket, path, img.clone()));
        });
        peek_img = Some(img);
    }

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
                .fill(FG.alpha(0.24)),
        )
        .child(
            el().key("player-scrub-played")
                .pin(Some(0.0), Some(0.0), None, Some(0.0))
                .w_frac(played_frac)
                .radius(RADIUS_PILL)
                .fill(FG),
        )
        .children(chapter_ticks);

    let mut thumb = el()
        .key("player-scrub-thumb")
        .absolute(thumb_x, 9.0)
        .size(14.0, 14.0)
        .radius(RADIUS_PILL)
        .fill(FG)
        .group_opacity(if dragging { 1.0 } else { 0.0 }, 1.0)
        .a11y_hidden();
    if !dragging && !exo_kit::motion_reduced() {
        thumb = thumb.motion(MOTION_OUT);
    }

    let (hover_enter, hover_exit) = hover_mark_anim();
    let mut scrub = focus_rings(
        el().key("player-scrub")
            .role("slider")
            .label("Seek")
            .grow(1.0)
            .min_w(SCRUB_MIN_W)
            .h(32.0)
            .center_y()
            .radius(RADIUS_PILL)
            .hit()
            .focusable(true)
            .cursor(if state.player.seekable {
                Cursor::Pointer
            } else {
                Cursor::NotAllowed
            })
            .hover_group()
            .hover_motion(hover_enter, hover_exit)
            .on_layout_tx(|_: &mut AppState, rect, tx| {
                PLAYER_UI.with(|c| {
                    c.borrow_mut().scrub_width = rect[2].max(SCRUB_MIN_W);
                });
                tx.live_only();
            })
            .on_pointer_move_local(|s: &mut AppState, ev, tx| {
                if !s.player.seekable || s.player.duration <= 0.0 {
                    wake_osd(s, tx);
                    return;
                }
                let w = PLAYER_UI.with(|c| c.borrow().scrub_width.max(SCRUB_MIN_W));
                let frac = (ev.x / w).clamp(0.0, 1.0);
                let t = f64::from(frac) * s.player.duration;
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
                            if !l.scrub_dragging {
                                l.scrub_saved_position = Some(s.player.position);
                            }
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
                        let saved_position = PLAYER_UI.with(|c| {
                            let mut l = c.borrow_mut();
                            l.scrub_dragging = false;
                            l.scrub_hovering = false;
                            l.scrub_saved_position.take()
                        });
                        s.player.peek.visible = false;
                        if !d.cancelled() {
                            seek_to(s, target, tx);
                        } else if let Some(saved_position) = saved_position {
                            s.player.position = saved_position;
                        }
                    }
                }
            })
            .child(track)
            .child(thumb),
        RADIUS_PILL,
    );

    scrub = slider_range(
        scrub,
        pos,
        0.0,
        dur.max(1.0),
        5.0,
        state.player.seekable && dur > 0.0,
        |s: &mut AppState, target| {
            let max_t = if s.player.duration > 0.0 {
                s.player.duration
            } else {
                target.max(0.0)
            };
            let clamped = target.clamp(0.0, max_t);
            s.player.position = clamped;
            if let Some(ref rpc) = s.rpc {
                let _ = rpc.send_seek(clamped, Some("absolute+exact"));
            }
            s.report_jellyfin_progress();
            crate::shell::wake_top_bar_from_input(s);
        },
    );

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
            .radius(RADIUS_FLOAT)
            .continuous_corners()
            .fill(player_surface_fill(state, GlassSurfaceKind::Panel))
            .box_shadow(player_surface_edge());

        if let Some(img) = peek_img {
            pop = pop.child(
                el().key("player-peek-image")
                    .size(PEEK_WIDTH, PEEK_HEIGHT)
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
                    .color(fg_secondary())
                    .truncate(),
            );
        }
        scrub = scrub.child(apply_popover_motion(pop, Vec2::new(0.5, 1.0)));
    }

    scrub
}

fn volume_controls(state: &AppState, compact: bool) -> El {
    let passthrough = state.player.stats.audio_out_format.starts_with("spdif-");
    if passthrough {
        return row()
            .key("player-volume-passthrough")
            .gap(6.0)
            .center_y()
            .child(icon_volume(15.0, fg_secondary()))
            .child(status_text("Passthrough".into(), Tone::Neutral));
    }

    let vol = if state.player.muted {
        0.0
    } else {
        state.player.volume.clamp(0.0, 100.0)
    };
    let frac = (vol / 100.0) as f32;
    let vol_dragging = PLAYER_UI.with(|c| c.borrow().volume_dragging);

    let vol_icon = if state.player.muted || vol <= 0.5 {
        icon_volume_off(16.0, fg_secondary())
    } else if vol < 45.0 {
        icon_volume_low(16.0, FG)
    } else {
        icon_volume(16.0, FG)
    };

    let mute_btn = osd_icon_button(
        "player-btn-mute",
        if state.player.muted { "Unmute" } else { "Mute" },
        false,
        vol_icon,
    )
    .on_press(toggle_mute);

    if compact {
        return row().key("player-volume").center_y().child(mute_btn);
    }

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

    let slider = slider_range(
        track,
        state.player.volume.clamp(0.0, 100.0),
        0.0,
        100.0,
        5.0,
        true,
        |s: &mut AppState, v| {
            if apply_volume(s, v) {
                crate::shell::wake_top_bar_from_input(s);
            }
        },
    );

    row()
        .key("player-volume")
        .gap(6.0)
        .center_y()
        .child(mute_btn)
        .child(slider)
}

fn bottom_bar_compact(state: &AppState) -> bool {
    crate::shared_layout::dock_w(state.window_width) < BOTTOM_BAR_COMPACT_DOCK_W
}

fn bottom_controls(state: &AppState) -> El {
    let compact = bottom_bar_compact(state);
    let time_min_w = if compact {
        BAR_TIME_MIN_W_COMPACT
    } else {
        BAR_TIME_MIN_W
    };
    let pill_bg = player_surface_fill(state, GlassSurfaceKind::Pill);

    let play_btn = IconBtn::primary(
        "player-btn-play",
        if state.player.paused { "Play" } else { "Pause" },
        if state.player.paused {
            el().pl(1.0).child(icon_play(16.0, PRIMARY_FG))
        } else {
            icon_pause(16.0, PRIMARY_FG)
        },
    )
    .size_px(40.0)
    .ground(Ground::Glass)
    .on_press_tx(toggle_pause);

    let bar = row()
        .key("player-osd-bar")
        .w_full()
        .max_w(crate::shared_layout::dock_w(state.window_width))
        .h(58.0)
        .pl(9.0)
        .pr(14.0)
        .gap(if compact { 8.0 } else { 12.0 })
        .center_y()
        .radius(RADIUS_PILL)
        .fill(pill_bg)
        .box_shadow(player_surface_edge())
        .hit()
        .on_layout_tx(|s: &mut AppState, rect, tx| {
            report_controls_top(s, rect[1]);
            tx.live_only();
        })
        .child(play_btn)
        .child(
            text(format_time(state.player.position))
                .key("player-time-pos")
                .font(type_mono())
                .color(FG)
                .min_w(time_min_w),
        )
        .child(scrub_bar(state))
        .child(
            text(format_time(state.player.duration))
                .key("player-time-dur")
                .font(type_mono())
                .color(fg_secondary())
                .min_w(time_min_w),
        )
        .child(
            osd_icon_button(
                "player-btn-tracks",
                "Tracks and picture",
                state.player.tracks_menu_open,
                icon_sliders(16.0, FG),
            )
            .on_press(|s: &mut AppState, tx: &mut Tx| {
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
            .on_press(|s: &mut AppState, tx: &mut Tx| {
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
                    icon_fullscreen(16.0, FG)
                },
            )
            .on_press(toggle_fullscreen),
        )
        .child(volume_controls(state, compact));

    apply_drawer_motion(
        row()
            .key("player-controls-dock")
            .pin(
                Some(crate::shared_layout::DOCK_SIDE),
                None,
                Some(crate::shared_layout::DOCK_SIDE),
                Some(22.0),
            )
            .justify_center()
            .child(
                col()
                    .w(crate::shared_layout::dock_w(state.window_width))
                    .gap(8.0)
                    .child(osd_title(state))
                    .child(bar),
            ),
        Edge::Bottom,
    )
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

    let (hover_enter, hover_exit) = hover_mark_anim();
    let pill = focus_rings(
        row()
            .key("player-skip-pill")
            .role("button")
            .label(label.clone())
            .h(40.0)
            .px(16.0)
            .gap(8.0)
            .center_y()
            .radius(RADIUS_PILL)
            .fill(player_surface_fill(state, GlassSurfaceKind::Pill))
            .box_shadow(player_surface_edge())
            .hover(glass_hover_fill())
            .press(pressed_fill())
            .hover_motion(hover_enter, hover_exit)
            .transition(toast_transition())
            .hit()
            .focusable(true)
            .cursor(Cursor::Pointer)
            .press_on_down()
            .on_press(move |s: &mut AppState, tx: &mut Tx| {
                s.player.skip_prompt = None;
                seek_to(s, target, tx);
            })
            .child(icon_skip_forward(15.0, FG))
            .child(text(label).font(type_control()).color(FG)),
        RADIUS_PILL,
    );

    Some(
        el().pin(
            None,
            None,
            Some(crate::shared_layout::dock_right(state.window_width)),
            Some(136.0),
        )
        .child(pill),
    )
}

fn up_next_card(state: &AppState) -> Option<El> {
    let next = state.player.up_next.as_ref()?;
    let countdown = state.player.up_next_countdown?;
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
    let card_w = (state.window_width * 0.24).clamp(260.0, 420.0);
    let still_w = card_w - 32.0;
    let still_h = (still_w * 9.0 / 16.0).round();
    let still = el()
        .key("player-up-next-still")
        .w(still_w)
        .h(still_h)
        .radius(RADIUS_SMALL)
        .continuous_corners()
        .clip_rounded(RADIUS_SMALL)
        .child(crate::shared_art::art_layer(
            state,
            next.thumbnail.as_deref(),
            crate::image_cache::ArtRoom::Player,
            still_w * 1.3,
            1.0,
            RADIUS_SMALL,
            still_w,
            still_h,
        ));

    let card = col()
        .key("player-up-next")
        .w(card_w)
        .padding(16.0)
        .gap(10.0)
        .radius(RADIUS_RAISED)
        .continuous_corners()
        .fill(player_surface_fill(state, GlassSurfaceKind::Panel))
        .box_shadow(player_surface_edge())
        .hit()
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(text("Up next").font(type_label()).color(fg_secondary()))
                .child(
                    text(format!("Playing in {:.0}s", countdown.ceil().max(0.0)))
                        .font(type_mono())
                        .color(fg_secondary()),
                ),
        )
        .child(still)
        .child(
            col()
                .gap(2.0)
                .child(
                    text(ep_title.clone())
                        .font(type_section())
                        .color(FG)
                        .max_w(still_w)
                        .truncate()
                        .help_when_truncated(ep_title),
                )
                .child(
                    text(show_line.clone())
                        .font(type_label())
                        .color(fg_secondary())
                        .max_w(still_w)
                        .truncate()
                        .help_when_truncated(show_line),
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
                        .on_press(|s: &mut AppState| {
                            s.play_up_next();
                        }),
                )
                .child(
                    IconBtn::quiet(
                        "player-up-next-dismiss",
                        "Not now",
                        icon_close(14.0, fg_secondary()),
                    )
                    .compact()
                    .on_press(|s: &mut AppState| {
                        s.player.up_next_dismissed_for = s.player.item_id.clone();
                        s.player.up_next_countdown = None;
                        s.player.up_next_play_on_answer = false;
                    }),
                ),
        );

    Some(
        el().pin(
            None,
            None,
            Some(crate::shared_layout::dock_right(state.window_width)),
            Some(136.0),
        )
        .child(apply_drawer_motion(card, Edge::Trailing)),
    )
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
        .radius(RADIUS_RAISED)
        .continuous_corners()
        .fill(player_surface_fill(state, GlassSurfaceKind::Panel))
        .box_shadow(player_surface_edge())
        .child(
            row()
                .gap(10.0)
                .center_y()
                .child(spinner("player-buffering-spin", 18.0, FG))
                .child(
                    text(if state.player.seeking {
                        "Seeking…"
                    } else {
                        "Buffering…"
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
            text("Your connection is slower than this video")
                .font(type_label())
                .color(warn())
                .wrap(),
        );
    }

    Some(
        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .center()
            .child(apply_popover_motion(card, Vec2::new(0.5, 0.5))),
    )
}

fn error_overlay(state: &AppState) -> Option<El> {
    let err = state.player.error.as_deref()?;
    let card = col()
        .key("player-error-card")
        .role("alertdialog")
        .label("Playback error")
        .w(380.0)
        .padding(20.0)
        .gap(12.0)
        .radius(RADIUS_RAISED)
        .continuous_corners()
        .fill(BG)
        .border(1.0, exo_kit::hairline())
        .hit()
        .modal_tx(true, |s: &mut AppState, _| leave_player(s))
        .modal_scrim(scrim_fill())
        .child(text("Playback error").font(type_section()).color(bad()))
        .child(
            text(err.to_string())
                .font(type_label())
                .color(fg_secondary())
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
            .child(apply_sheet_motion(card)),
    )
}

pub(crate) fn handle_key(state: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if ev.mods.ctrl || ev.mods.alt {
        return false;
    }
    match &ev.key {
        Key::Text(t) if t.eq_ignore_ascii_case("k") || t == " " => {
            toggle_pause(state, tx);
            true
        }
        Key::Text(t) if t.eq_ignore_ascii_case("i") => {
            state.player.stats_open = !state.player.stats_open;
            if state.player.stats_open {
                state.player.tracks_menu_open = false;
            }
            wake_osd(state, tx);
            true
        }
        Key::Text(t) if t.eq_ignore_ascii_case("t") => {
            state.player.tracks_menu_open = !state.player.tracks_menu_open;
            if state.player.tracks_menu_open {
                state.player.stats_open = false;
                if let Some(ref rpc) = state.rpc {
                    let _ = rpc.send_tracks();
                    let _ = rpc.send_chapters();
                    let _ = rpc.send_get("speed");
                }
            }
            wake_osd(state, tx);
            true
        }
        Key::Text(t) if t.eq_ignore_ascii_case("f") => {
            toggle_fullscreen(state, tx);
            true
        }
        Key::Text(t) if t.eq_ignore_ascii_case("m") => {
            toggle_mute(state, tx);
            true
        }
        Key::Text(t) if t.eq_ignore_ascii_case("j") => {
            seek_to(state, state.player.position - 10.0, tx);
            true
        }
        Key::Text(t) if t.eq_ignore_ascii_case("l") => {
            seek_to(state, state.player.position + 10.0, tx);
            true
        }
        Key::Left => {
            seek_to(state, state.player.position - 5.0, tx);
            true
        }
        Key::Right => {
            seek_to(state, state.player.position + 5.0, tx);
            true
        }
        Key::Up => {
            set_volume(state, state.player.volume + 5.0, tx);
            true
        }
        Key::Down => {
            set_volume(state, state.player.volume - 5.0, tx);
            true
        }
        Key::Backspace => {
            leave_player(state);
            true
        }
        _ => false,
    }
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

    let hide_cursor = state.player.active
        && !state.player.paused
        && !state.player.osd_visible
        && !state.player.tracks_menu_open
        && !state.player.stats_open
        && !crate::shell::modal_scrim_active(state);

    let stage_hit = el()
        .key("player-video-stage")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(TRANSPARENT)
        .hit()
        .cursor(if hide_cursor {
            Cursor::Hidden
        } else {
            Cursor::Default
        })
        .on_layout_tx(|s: &mut AppState, rect, tx| {
            let new_h = f64::from(rect[3]).max(1.0);
            let changed = PLAYER_UI.with(|c| {
                let mut l = c.borrow_mut();
                l.window_h = new_h;
                if (l.stage_synced_h - new_h).abs() > 0.25
                    || (l.stage_synced_scale - l.scale).abs() > 1e-4
                {
                    l.stage_synced_h = new_h;
                    l.stage_synced_scale = l.scale;
                    Some(l.scale)
                } else {
                    None
                }
            });
            if let Some(scale) = changed {
                sync_glass_rects(s, scale, new_h);
            }
            tx.live_only();
        })
        .on_pointer_move_local(|s: &mut AppState, _ev, tx| {
            wake_osd(s, tx);
        })
        .on_background_press(|s: &mut AppState, tx: &mut Tx| {
            if s.player.tracks_menu_open || s.player.stats_open {
                s.player.tracks_menu_open = false;
                s.player.stats_open = false;
                wake_osd(s, tx);
            } else {
                toggle_pause(s, tx);
            }
        })
        .on_double_press(toggle_fullscreen);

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
        root = root.child(bottom_controls(state));
    }

    if state.player.tracks_menu_open {
        root = root.child(player_tracks::view(state, cx));
    }
    if state.player.stats_open {
        root = root.child(player_stats::view(state, cx));
    }
    root
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peek_ahead_uses_the_hover_grid_and_is_latched_per_item() {
        assert_eq!(peek_step(5_400.0), 9.0);
        assert_eq!(peek_step(5_100.0), 9.0);
        assert_eq!(peek_step(1_200.0), 2.0);
        assert_eq!(peek_step(240.0), 1.0);

        let mut state = AppState::default();
        assert!(!ask_peek_ahead(&mut state));
        assert!(!state.player.peek.ahead_asked);
        state.player.duration = 5_400.0;
        assert!(!ask_peek_ahead(&mut state));
        assert!(!state.player.peek.ahead_asked);
        state.apply_host_message(cinema_rpc::HostMessage::Prop {
            name: "duration".into(),
            value: Some(serde_json::json!(5_400.0)),
        });
        assert_eq!(state.player.duration, 5_400.0);
        state.player.peek.ahead_asked = true;
        assert!(!ask_peek_ahead(&mut state));
        reset_peek_for_item(&mut state);
        assert!(!state.player.peek.ahead_asked);
    }

    proptest::proptest! {
        #[test]
        fn prop_build_glass_rects_enforces_visibility_solid_limit_and_radius_bounds(
            visible in proptest::bool::ANY,
            solid in proptest::bool::ANY,
            scale in -2.0f64..4.0,
            win_h in 0.0f64..2160.0,
            controls_top in proptest::option::of(0.0f32..2160.0),
            entries in proptest::collection::vec(
                (proptest::bool::ANY, 0.0f32..3840.0, 0.0f32..2160.0, -10.0f32..800.0, -10.0f32..400.0, -5.0f32..200.0),
                0..16,
            ),
        ) {
            let mapped: Vec<(GlassSurfaceKind, [f32; 4], f32)> = entries
                .into_iter()
                .map(|(pill, x, y, w, h, r)| (
                    if pill { GlassSurfaceKind::Pill } else { GlassSurfaceKind::Panel },
                    [x, y, w, h],
                    r,
                ))
                .collect();
            let (rects, lift) = build_glass_rects(visible, solid, scale, win_h, controls_top, &mapped);
            proptest::prop_assert!(lift.is_finite() && lift >= 0.0);
            if !visible {
                proptest::prop_assert!(rects.is_empty());
                proptest::prop_assert_eq!(lift, 0.0);
            } else if solid {
                proptest::prop_assert!(rects.is_empty());
            } else {
                proptest::prop_assert!(rects.len() <= 8);
                for r in &rects {
                    proptest::prop_assert!(r.w > 0.0 && r.h > 0.0);
                    proptest::prop_assert!(r.r >= 0.0 && r.r <= r.w.min(r.h) * 0.5 + 0.5);
                    proptest::prop_assert!(r.k == 0 || r.k == 1);
                }
            }
        }

        #[test]
        fn prop_format_time_and_peek_step_handle_all_floats_without_panicking(
            secs in proptest::prop_oneof![
                proptest::strategy::Just(f64::NAN),
                proptest::strategy::Just(f64::INFINITY),
                proptest::strategy::Just(f64::NEG_INFINITY),
                -1000.0f64..200_000.0,
            ]
        ) {
            let formatted = format_time(secs);
            proptest::prop_assert!(formatted.contains(':'));
            if !secs.is_finite() || secs <= 0.0 {
                proptest::prop_assert_eq!(formatted, "0:00");
            }
            let step = peek_step(secs);
            proptest::prop_assert!(step.is_finite() && step >= 1.0);
        }

        #[test]
        fn prop_awaiting_load_blocks_stale_peek_and_scrub_overwrite(
            duration in 60.0f64..14_400.0,
            position in 0.0f64..14_400.0,
        ) {
            let mut state = AppState::default();
            state.player.active = true;
            state.player.awaiting_load = true;
            state.player.duration = duration;
            state.player.position = position;
            let gen_before = state.player.peek.generation;
            reset_peek_for_item(&mut state);
            proptest::prop_assert_eq!(state.player.peek.generation, gen_before.wrapping_add(1));
            proptest::prop_assert!(!state.player.peek.visible);
            proptest::prop_assert!(!state.player.peek.ahead_asked);
            proptest::prop_assert!(state.player.peek.path.is_none());
        }
    }
}
