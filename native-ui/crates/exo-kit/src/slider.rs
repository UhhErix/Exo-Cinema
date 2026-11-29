use crate::tokens::{
    DISABLED_ALPHA, FG, RADIUS_PILL, SLIDER_HIT, SLIDER_THUMB, SLIDER_THUMB_REST_SCALE,
    SLIDER_TRACK, SPRING_BASE, SPRING_QUICK, float_line, track_fill,
};
use rune::{Anim, Cursor, Drag, El, Live, Phase, el};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::time::Duration;

const THUMB_GROWTH_KEYS: usize = 128;

thread_local! {
    static MOTION_REDUCED: Cell<bool> = const { Cell::new(false) };
    static THUMB_GROWTH: RefCell<HashMap<String, Live<f32>>> = RefCell::new(HashMap::new());
}

pub fn set_motion_reduced(on: bool) {
    MOTION_REDUCED.with(|cell| cell.set(on));
}

fn motion_reduced() -> bool {
    MOTION_REDUCED.with(Cell::get)
}

fn thumb_growth(key: &str) -> Live<f32> {
    THUMB_GROWTH.with(|cell| {
        let mut map = cell.borrow_mut();
        if let Some(live) = map.get(key) {
            return live.clone();
        }
        if map.len() >= THUMB_GROWTH_KEYS {
            map.clear();
        }
        let live = Live::new(1.0);
        map.insert(key.to_owned(), live.clone());
        live
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Axis {
    Across,
    Up,
}

fn unit(fraction: f32) -> f32 {
    if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn thumb_center(len: f32, at: f32) -> f32 {
    let r = SLIDER_THUMB * 0.5;
    at.clamp(r, (len - r).max(r))
}

fn grab_fraction(phase: Phase, pos: f32, len: f32, fraction: f32, grab: &mut f32) -> f32 {
    let len = len.max(1.0);
    if phase == Phase::Down {
        let at = len * unit(fraction);
        let on_thumb = (pos - thumb_center(len, at)).abs() <= SLIDER_THUMB * 0.5;
        *grab = if on_thumb { pos - at } else { 0.0 };
    }
    ((pos - *grab) / len).clamp(0.0, 1.0)
}

pub fn slider_drag_fraction(d: &mut Drag, fraction: f32) -> f32 {
    grab_fraction(d.phase, d.x, d.w, fraction, &mut d.data)
}

pub fn slider_drag_fraction_vertical(d: &mut Drag, fraction: f32) -> f32 {
    grab_fraction(d.phase, d.h - d.y, d.h, fraction, &mut d.data)
}

pub fn slider_track(
    key: impl Into<String>,
    label: impl Into<String>,
    width: f32,
    fraction: f32,
    dragging: bool,
    disabled: bool,
) -> El {
    slider_body(
        key.into(),
        label.into(),
        width,
        fraction,
        dragging,
        disabled,
        Axis::Across,
    )
}

pub fn slider_track_vertical(
    key: impl Into<String>,
    label: impl Into<String>,
    height: f32,
    fraction: f32,
    dragging: bool,
    disabled: bool,
) -> El {
    slider_body(
        key.into(),
        label.into(),
        height,
        fraction,
        dragging,
        disabled,
        Axis::Up,
    )
}

fn slider_body(
    key: String,
    label: String,
    len: f32,
    fraction: f32,
    dragging: bool,
    disabled: bool,
    axis: Axis,
) -> El {
    let len = len.max(SLIDER_THUMB);
    let filled = len * unit(fraction);
    let thumb_at = thumb_center(len, filled) - SLIDER_THUMB * 0.5;
    let bar_at = (SLIDER_HIT - SLIDER_TRACK) * 0.5;
    let thumb_side = (SLIDER_HIT - SLIDER_THUMB) * 0.5;
    let across = axis == Axis::Across;

    let fill = el().radius(RADIUS_PILL).fill(FG).motion(SPRING_QUICK);
    let fill = if across {
        fill.w(filled).h(SLIDER_TRACK)
    } else {
        fill.absolute(0.0, len - filled).w(SLIDER_TRACK).h(filled)
    };
    let bar = el()
        .key("bar")
        .a11y_hidden()
        .radius(RADIUS_PILL)
        .clip_rounded(RADIUS_PILL)
        .fill(track_fill())
        .child(fill);
    let bar = if across {
        bar.absolute(0.0, bar_at).w(len).h(SLIDER_TRACK)
    } else {
        bar.absolute(bar_at, 0.0).w(SLIDER_TRACK).h(len)
    };

    let root = el()
        .key(key.clone())
        .role("slider")
        .label(label)
        .focusable(!disabled)
        .disabled(disabled)
        .hit()
        .radius(RADIUS_PILL)
        .cursor(if disabled {
            Cursor::NotAllowed
        } else {
            Cursor::Pointer
        });
    let root = if across {
        root.w(len).h(SLIDER_HIT)
    } else {
        root.w(SLIDER_HIT).h(len)
    };

    if disabled {
        return root.child(bar.dim(DISABLED_ALPHA));
    }

    let growth = thumb_growth(&key);
    let (x, y) = if across {
        (thumb_at, thumb_side)
    } else {
        (thumb_side, len - SLIDER_THUMB - thumb_at)
    };
    let thumb = el()
        .key("thumb")
        .a11y_hidden()
        .absolute(x, y)
        .size(SLIDER_THUMB, SLIDER_THUMB)
        .radius(RADIUS_PILL)
        .fill(FG)
        .border(1.0, float_line())
        .motion(SPRING_QUICK)
        .group_opacity(if dragging { 1.0 } else { 0.0 }, 1.0)
        .live_scale(growth.smooth_with(Anim::INSTANT).rest(SPRING_BASE));

    root.hover_group()
        .hover_motion(SPRING_QUICK, SPRING_BASE)
        .on_hover_change_any(move |inside, tx| {
            if inside && !motion_reduced() {
                growth.pulse(SLIDER_THUMB_REST_SCALE, 1.0, Duration::ZERO);
            }
            tx.live_only();
        })
        .child(bar)
        .child(thumb)
}

pub fn slider_range<S: 'static>(
    track: El,
    value: f64,
    min: f64,
    max: f64,
    step: f64,
    enabled: bool,
    set: impl Fn(&mut S, f64) + Clone + 'static,
) -> El {
    let track = track.range_value(value, min, max).range_step(step);
    if !enabled {
        return track;
    }
    let stepped = set.clone();
    track
        .on_step(move |s: &mut S, delta, _| {
            stepped(s, slider_stepped(value, min, max, step, delta));
        })
        .on_set_value(move |s: &mut S, target, _| set(s, target))
}

pub fn slider_stepped(value: f64, min: f64, max: f64, step: f64, delta: i32) -> f64 {
    let lo = if min.is_finite() {
        min
    } else if max.is_finite() {
        max
    } else {
        0.0
    };
    let hi = if max.is_finite() { max.max(lo) } else { lo };
    let base = if value.is_finite() { value } else { lo };
    let st = if step.is_finite() { step } else { 0.0 };
    let next = base + f64::from(delta) * st;
    if next.is_finite() {
        next.clamp(lo, hi)
    } else if next.is_sign_positive() {
        hi
    } else {
        lo
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Key, KeyEvent, Mods, Runtime, col};

    #[derive(Default)]
    struct Probe {
        value: f32,
        dragging: bool,
        disabled: bool,
    }

    const W: f32 = 200.0;

    fn view(s: &Probe, _: &mut Cx<Probe>) -> El {
        let shown = s.value;
        let track = slider_track("probe", "Probe", W, shown, s.dragging, s.disabled).on_drag(
            move |s: &mut Probe, d, _| {
                s.value = slider_drag_fraction(d, shown);
                s.dragging = d.phase != Phase::Up;
            },
        );
        col()
            .padding(40.0)
            .child(el().key("before").focusable(true).size(20.0, 20.0))
            .child(slider_range(
                track,
                f64::from(shown),
                0.0,
                1.0,
                0.1,
                !s.disabled,
                |s: &mut Probe, v| s.value = v as f32,
            ))
    }

    fn runtime(probe: Probe) -> Runtime<Probe> {
        let mut rt = Runtime::new(probe, view, (400.0, 200.0), Env::new(true, 1.0));
        settle(&mut rt);
        rt
    }

    fn settle(rt: &mut Runtime<Probe>) {
        for _ in 0..40 {
            rt.frame(1.0 / 60.0);
        }
    }

    fn thumb_opacity(rt: &Runtime<Probe>) -> f32 {
        rt.presented("probe/thumb").expect("thumb").1
    }

    fn slider_rect(rt: &Runtime<Probe>) -> [f32; 4] {
        rt.presented("probe").expect("slider").0
    }

    fn half() -> Probe {
        Probe {
            value: 0.5,
            ..Probe::default()
        }
    }

    #[test]
    fn at_rest_the_bar_shows_and_the_thumb_does_not() {
        let rt = runtime(half());
        assert_eq!(thumb_opacity(&rt), 0.0);
        let bar = rt.presented("probe/bar").expect("bar").0;
        assert_eq!(bar[3], SLIDER_TRACK);
        assert_eq!(bar[2], W);
        assert_eq!(slider_rect(&rt)[3], SLIDER_HIT);
    }

    #[test]
    fn hover_reveals_the_thumb_without_moving_the_layout() {
        let mut rt = runtime(half());
        let before = slider_rect(&rt);
        let (x, y) = rt.find("probe").expect("slider");
        rt.pointer_move(x - 60.0, y);
        settle(&mut rt);
        assert!((thumb_opacity(&rt) - 1.0).abs() < 1e-3);
        let pose = rt.presented_pose("probe/thumb").expect("thumb pose");
        assert!((pose.scale() - 1.0).abs() < 1e-3);
        assert_eq!(slider_rect(&rt), before);
        let thumb = rt.presented("probe/thumb").expect("thumb").0;
        assert_eq!(thumb[2], SLIDER_THUMB);

        rt.pointer_leave();
        settle(&mut rt);
        assert_eq!(thumb_opacity(&rt), 0.0);
    }

    #[test]
    fn hover_grows_the_thumb_from_its_rest_scale() {
        let mut rt = runtime(half());
        let (x, y) = rt.find("probe").expect("slider");
        rt.pointer_move(x - 60.0, y);
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        let early = rt
            .presented_pose("probe/thumb")
            .expect("thumb pose")
            .scale();
        assert!((SLIDER_THUMB_REST_SCALE - 1e-3..1.0).contains(&early));
        settle(&mut rt);
        let rested = rt
            .presented_pose("probe/thumb")
            .expect("thumb pose")
            .scale();
        assert!((rested - 1.0).abs() < 1e-3);
    }

    #[test]
    fn keyboard_focus_reveals_the_thumb_and_arrows_step() {
        let mut rt = runtime(half());
        let tab = || KeyEvent {
            key: Key::Tab,
            mods: Mods::default(),
        };
        rt.key(tab());
        rt.key(tab());
        settle(&mut rt);
        assert!((thumb_opacity(&rt) - 1.0).abs() < 1e-3);
        rt.key(KeyEvent {
            key: Key::Right,
            mods: Mods::default(),
        });
        settle(&mut rt);
        assert!((rt.state.value - 0.6).abs() < 1e-4);
    }

    #[test]
    fn dragging_keeps_the_thumb_and_tracks_the_pointer() {
        let mut rt = runtime(half());
        let [left, top, _, h] = slider_rect(&rt);
        let y = top + h * 0.5;
        let on_thumb = left + W * 0.5 + 3.0;
        rt.pointer_move(on_thumb, y);
        rt.pointer_down(on_thumb, y);
        rt.frame(1.0 / 60.0);
        assert!((rt.state.value - 0.5).abs() < 1e-4);
        rt.pointer_move(on_thumb + 20.0, y + 80.0);
        settle(&mut rt);
        assert!((rt.state.value - 0.6).abs() < 1e-4);
        assert!(rt.state.dragging);
        assert!((thumb_opacity(&rt) - 1.0).abs() < 1e-3);
        rt.pointer_up(on_thumb + 20.0, y + 80.0);
        rt.pointer_move(on_thumb + 20.0, y + 80.0);
        settle(&mut rt);
        assert!(!rt.state.dragging);
        assert_eq!(thumb_opacity(&rt), 0.0);

        let on_track = left + W * 0.2;
        rt.pointer_move(on_track, y);
        rt.pointer_down(on_track, y);
        rt.frame(1.0 / 60.0);
        assert!((rt.state.value - 0.2).abs() < 1e-4);
        rt.pointer_up(on_track, y);
        settle(&mut rt);
    }

    #[test]
    fn disabled_dims_the_bar_and_never_shows_a_thumb() {
        let mut rt = runtime(Probe {
            disabled: true,
            ..half()
        });
        let (x, y) = rt.find("probe").expect("slider");
        rt.pointer_move(x, y);
        settle(&mut rt);
        assert!(rt.presented("probe/thumb").is_none());
        assert!(rt.presented("probe/bar").is_some());
    }

    #[test]
    fn reduced_motion_reveals_the_thumb_at_full_size() {
        set_motion_reduced(true);
        let mut rt = runtime(half());
        rt.set_system_reduced_motion(true);
        let (x, y) = rt.find("probe").expect("slider");
        rt.pointer_move(x - 60.0, y);
        rt.frame(1.0 / 60.0);
        let scale = rt
            .presented_pose("probe/thumb")
            .expect("thumb pose")
            .scale();
        set_motion_reduced(false);
        assert!((scale - 1.0).abs() < 1e-3);
    }

    #[test]
    fn grab_fraction_jumps_on_the_track_and_keeps_the_grab_on_the_thumb() {
        let mut grab = 0.0;
        assert_eq!(
            grab_fraction(Phase::Down, 50.0, 200.0, 0.5, &mut grab),
            0.25
        );
        assert_eq!(grab, 0.0);
        assert_eq!(
            grab_fraction(Phase::Move, 70.0, 200.0, 0.5, &mut grab),
            0.35
        );

        let mut grab = 0.0;
        assert_eq!(
            grab_fraction(Phase::Down, 105.0, 200.0, 0.5, &mut grab),
            0.5
        );
        assert_eq!(grab, 5.0);
        assert_eq!(
            grab_fraction(Phase::Move, 125.0, 200.0, 0.5, &mut grab),
            0.6
        );
        assert_eq!(grab_fraction(Phase::Up, 500.0, 200.0, 0.5, &mut grab), 1.0);

        let mut grab = 0.0;
        assert_eq!(grab_fraction(Phase::Down, 3.0, 200.0, 0.0, &mut grab), 0.0);
        assert_eq!(grab_fraction(Phase::Move, 23.0, 200.0, 0.0, &mut grab), 0.1);
        assert_eq!(
            grab_fraction(Phase::Move, -40.0, 200.0, 0.0, &mut grab),
            0.0
        );
    }

    #[test]
    fn thumb_stays_inside_the_bar() {
        assert_eq!(thumb_center(200.0, 0.0), SLIDER_THUMB * 0.5);
        assert_eq!(thumb_center(200.0, 200.0), 200.0 - SLIDER_THUMB * 0.5);
        assert_eq!(thumb_center(200.0, 100.0), 100.0);
        assert_eq!(unit(f32::NAN), 0.0);
        assert_eq!(unit(2.0), 1.0);
    }

    #[test]
    fn stepped_value_math_is_unchanged() {
        assert!((slider_stepped(0.5, 0.0, 1.0, 0.05, 1) - 0.55).abs() < 1e-9);
        assert_eq!(slider_stepped(0.98, 0.0, 1.0, 0.05, 1), 1.0);
        assert_eq!(slider_stepped(0.02, 0.0, 1.0, 0.05, -1), 0.0);
        assert_eq!(slider_stepped(5.0, 10.0, 0.0, 1.0, 0), 10.0);
    }
}
