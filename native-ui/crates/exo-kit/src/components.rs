use crate::button::{Btn, IconBtn};
use crate::icons::{icon_close, icon_minimize, icon_play, icon_win_maximize, icon_win_restore};
use crate::material::{Ground, Material, material};
use crate::tokens::{
    ACTIVITY_PERIOD, FG, FOCUS_RING_OFFSET, FOCUS_RING_WIDTH, INFO_CHIP_H, MOTION_IN, MOTION_OUT,
    PAGER_DOT_ACTIVE_W, PAGER_DOT_GAP, PAGER_DOT_H, PAGER_DOT_W, PRESS_SCALE, PRIMARY_FG,
    PROGRESS_H, PROGRESS_RADIUS, RADIUS_PILL, TOP_BAR_CAPSULE_H, TOP_BAR_H, TOP_BAR_X, TRANSPARENT,
    bad, chip_ink, fg_on_art, focus_ring_color, hover_fill, info_chip_fill, media_chip_fill,
    motion_reduced, pager_dot_fill, pressed_fill, primary_hover_fill, primary_press_fill,
    track_fill, type_control, type_label, type_tag,
};
use rune::{
    Align, CaptionGlyph, CaptionStyle, Color, Cursor, Effect, El, LoopSpec, Side, Span, SpringPair,
    Titlebar, Transition, Vec2, el, row, text,
};

pub const CAPTION_BUTTON_WIDTH: f32 = 34.0;
pub const CAPTION_BUTTON_HEIGHT: f32 = 28.0;
pub const CAPTION_BUTTON_GAP: f32 = 2.0;
pub const CAPTION_CAPSULE_PAD: f32 = 4.0;
pub const CAPTION_TRAILING_INSET: f32 = TOP_BAR_X + CAPTION_CAPSULE_PAD;
pub const TOP_TAB_H: f32 = 28.0;

pub fn caption_glyph(glyph: CaptionGlyph, color: Color) -> El {
    match glyph {
        CaptionGlyph::Minimize => icon_minimize(16.0, color),
        CaptionGlyph::Maximize => icon_win_maximize(16.0, color),
        CaptionGlyph::Restore => icon_win_restore(16.0, color),
        CaptionGlyph::Close => icon_close(16.0, color),
    }
}

pub fn caption_style() -> CaptionStyle {
    CaptionStyle::new()
        .button_width(CAPTION_BUTTON_WIDTH)
        .button_height(CAPTION_BUTTON_HEIGHT)
        .gap(CAPTION_BUTTON_GAP)
        .trailing_inset(CAPTION_TRAILING_INSET)
        .radius(RADIUS_PILL)
        .hover_fill(hover_fill())
        .press_fill(pressed_fill())
        .hover_symbol(FG)
        .press_symbol(FG)
        .close_hover_fill(hover_fill())
        .close_press_fill(pressed_fill())
        .close_hover_symbol(bad())
        .close_press_symbol(bad())
        .glyph(caption_glyph)
}

pub fn exo_titlebar() -> Titlebar {
    Titlebar::new(TOP_BAR_H).caption_style(caption_style())
}

pub fn popover_origin(side: Side, align: Align) -> Vec2 {
    let along = match align {
        Align::Start => 0.0,
        Align::Center => 0.5,
        Align::End => 1.0,
    };
    match side {
        Side::Bottom => Vec2::new(along, 0.0),
        Side::Top => Vec2::new(along, 1.0),
        Side::Right => Vec2::new(0.0, along),
        Side::Left => Vec2::new(1.0, along),
    }
}

pub fn popover_transition() -> Transition {
    popover_transition_for(Side::Bottom, Align::End)
}

pub fn popover_transition_for(side: Side, align: Align) -> Transition {
    popover_transition_from(popover_origin(side, align))
}

pub fn scale_enter(scale: f32, anchor: Vec2) -> Transition {
    if motion_reduced() {
        return Transition::none();
    }
    Transition {
        insertion: Effect {
            scale,
            anchor,
            ..Effect::IDENTITY
        },
        ..Transition::scale_anchor(scale, anchor)
    }
}

pub fn popover_transition_from(anchor: Vec2) -> Transition {
    if motion_reduced() {
        return Transition::none();
    }
    let slide = Vec2::new((0.5 - anchor.x) * 4.0, (0.5 - anchor.y) * 6.0);
    let mut enter = scale_enter(0.97, anchor);
    enter.insertion.offset = slide;
    let exit =
        Transition::scale_anchor(0.97, anchor).combined(Transition::offset(slide.x, slide.y));
    Transition::asymmetric(enter, exit).springs(SpringPair::new(MOTION_IN, MOTION_OUT))
}

pub fn modal_scrim_transition() -> Transition {
    Transition::asymmetric(Transition::opacity(), Transition::opacity())
        .springs(SpringPair::new(MOTION_IN, MOTION_OUT))
}

pub fn modal_card_transition() -> Transition {
    if motion_reduced() {
        return Transition::none();
    }
    let mut enter = scale_enter(0.98, Vec2::new(0.5, 0.5));
    enter.insertion.offset = Vec2::new(0.0, 6.0);
    let exit = Transition::scale(0.98).combined(Transition::offset(0.0, 4.0));
    Transition::asymmetric(enter, exit).springs(SpringPair::new(MOTION_IN, MOTION_OUT))
}

pub fn bar_capsule(key: impl Into<String>, ground: Ground) -> El {
    material(
        row()
            .key(key)
            .h(TOP_BAR_CAPSULE_H)
            .px(CAPTION_CAPSULE_PAD)
            .gap(2.0)
            .center_y(),
        Material::Bar,
        ground,
    )
}

pub fn top_tab(key: impl Into<String>, label: impl Into<String>, active: bool) -> El {
    let label = label.into();
    row()
        .key(key)
        .role("tab")
        .label(label.clone())
        .checked(active)
        .focus_selected(active)
        .focusable(true)
        .focus_ring(FOCUS_RING_WIDTH, FOCUS_RING_OFFSET, focus_ring_color())
        .child(crate::focus::focus_contrast(RADIUS_PILL, FOCUS_RING_OFFSET))
        .hit()
        .cursor(Cursor::Pointer)
        .press_on_down()
        .press_scale(PRESS_SCALE)
        .h(TOP_TAB_H)
        .px(13.0)
        .center_y()
        .radius(RADIUS_PILL)
        .fill(if active { FG } else { TRANSPARENT })
        .hover(if active {
            primary_hover_fill()
        } else {
            hover_fill()
        })
        .press(if active {
            primary_press_fill()
        } else {
            pressed_fill()
        })
        .hover_motion(MOTION_IN, MOTION_OUT)
        .motion(MOTION_OUT)
        .child(
            text(label)
                .font(type_control())
                .color(if active { PRIMARY_FG } else { FG }),
        )
}

pub fn floating_panel(key: impl Into<String>, width: f32) -> El {
    material(
        rune::col().key(key).w(width).hit().cursor(Cursor::Default),
        Material::Smoke,
        Ground::Void,
    )
}

pub fn primary_button(key: &'static str, label: &'static str, icon: Option<El>) -> El {
    primary_button_dyn(key, label, icon)
}

pub fn primary_button_dyn(
    key: impl Into<String>,
    label: impl Into<String>,
    icon: Option<El>,
) -> El {
    Btn::primary(key, label).icon_opt(icon).build()
}

pub fn art_button(key: &'static str, label: &'static str, icon: Option<El>) -> El {
    quiet_button(key, label, icon, true)
}

pub fn quiet_button(
    key: impl Into<String>,
    label: impl Into<String>,
    icon: Option<El>,
    over_art: bool,
) -> El {
    Btn::quiet(key, label)
        .icon_opt(icon)
        .on_art(over_art)
        .build()
}

pub fn destructive_button(
    key: impl Into<String>,
    label: impl Into<String>,
    icon: Option<El>,
) -> El {
    Btn::destructive(key, label).icon_opt(icon).build()
}

pub fn art_icon_button(key: &'static str, label: &'static str, size: f32, icon: El) -> El {
    quiet_icon_button(key, label, size, icon, true)
}

pub fn quiet_icon_button(
    key: &'static str,
    label: &'static str,
    size: f32,
    icon: El,
    over_art: bool,
) -> El {
    IconBtn::quiet(key, label, icon)
        .on_art(over_art)
        .size_px(size)
        .build()
}

pub fn info_chip(label: impl Into<String>) -> El {
    row()
        .h(INFO_CHIP_H)
        .px(13.0)
        .center_y()
        .radius(RADIUS_PILL)
        .fill(info_chip_fill())
        .child(text(label.into()).font(type_control()).color(chip_ink()))
}

pub fn media_chip(label: impl Into<String>) -> El {
    row()
        .h(28.0)
        .pl(10.0)
        .pr(12.0)
        .gap(6.0)
        .center_y()
        .radius(RADIUS_PILL)
        .fill(media_chip_fill())
        .child(icon_play(16.0, FG))
        .child(text(label.into()).font(type_tag()).color(FG))
}

pub fn pager<S: 'static>(
    key: impl Into<String>,
    group_label: impl Into<String>,
    names: &[String],
    active: usize,
    on_select: impl Fn(&mut S, usize) + 'static,
) -> El {
    let key = key.into();
    let count = names.len();
    let on_select = std::rc::Rc::new(on_select);
    let dots = names.iter().enumerate().map(|(i, name)| {
        let on = i == active;
        let select = std::rc::Rc::clone(&on_select);
        let width = if on { PAGER_DOT_ACTIVE_W } else { PAGER_DOT_W };
        let dot = el()
            .key(format!("{key}-dot-{i}"))
            .role("button")
            .label(format!("Show {name}"))
            .help(format!("Show {name}"))
            .checked(on)
            .focusable(true)
            .focus_selected(on)
            .hit()
            .cursor(Cursor::Pointer)
            .press_on_down()
            .w((width + PAGER_DOT_GAP).max(24.0))
            .h(24.0)
            .center()
            .radius(RADIUS_PILL)
            .hover(hover_fill())
            .press(pressed_fill())
            .hover_motion(MOTION_IN, MOTION_OUT)
            .on_press(move |s: &mut S| select(s, i))
            .child(
                el().size(width, PAGER_DOT_H)
                    .radius(RADIUS_PILL)
                    .fill(if on { FG } else { pager_dot_fill() })
                    .motion(MOTION_OUT),
            );
        crate::focus::focus_rings(dot, RADIUS_PILL)
    });
    let current = (active + 1).min(count);
    let words = format!("{current} of {count}");
    let digits = current.to_string().len();
    row()
        .key(key.clone())
        .gap(12.0)
        .center_y()
        .child(
            text(words)
                .key(format!("{key}-count"))
                .font(type_label())
                .color(fg_on_art())
                .spans(vec![Span::new(0, digits).bold().color(FG)]),
        )
        .child(
            row()
                .role("group")
                .label(group_label.into())
                .focus_group()
                .center_y()
                .children(dots),
        )
}

fn clamp_fraction(fraction: f32) -> f32 {
    if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

pub fn progress_bar(width: f32, fraction: f32) -> El {
    let frac = clamp_fraction(fraction);
    let fill_w = if frac > 0.0 {
        (width * frac).max(PROGRESS_RADIUS).min(width)
    } else {
        0.0
    };
    el().w(width)
        .h(PROGRESS_H)
        .radius(PROGRESS_RADIUS)
        .clip_rounded(PROGRESS_RADIUS)
        .role("progressbar")
        .label("Progress")
        .range_value(f64::from(frac), 0.0, 1.0)
        .fill(track_fill())
        .child(
            el().w(fill_w)
                .h(PROGRESS_H)
                .radius(PROGRESS_RADIUS)
                .fill(FG)
                .motion(MOTION_IN),
        )
}

pub fn progress_bar_fill(fraction: f32) -> El {
    let frac = clamp_fraction(fraction);
    el().w_full()
        .h(PROGRESS_H)
        .radius(PROGRESS_RADIUS)
        .clip_rounded(PROGRESS_RADIUS)
        .role("progressbar")
        .label("Progress")
        .range_value(f64::from(frac), 0.0, 1.0)
        .fill(track_fill())
        .child(
            el().w_frac(frac)
                .h_full()
                .radius(PROGRESS_RADIUS)
                .fill(FG)
                .motion(MOTION_IN),
        )
}

pub fn progress_bar_indeterminate() -> El {
    el().w_full()
        .h(PROGRESS_H)
        .radius(PROGRESS_RADIUS)
        .clip_rounded(PROGRESS_RADIUS)
        .role("progressbar")
        .label("Progress")
        .fill(track_fill())
        .child(
            el().w_frac(0.3)
                .h_full()
                .radius(PROGRESS_RADIUS)
                .fill(FG)
                .looping(LoopSpec::slide(
                    f64::from(ACTIVITY_PERIOD),
                    [-1.0, 0.0],
                    [3.4, 0.0],
                )),
        )
}

pub fn activity_bar(fraction: Option<f32>) -> El {
    match fraction {
        Some(f) => progress_bar_fill(f),
        None => progress_bar_indeterminate(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caption_style_matches_the_window_capsule() {
        let style = caption_style();
        assert_eq!(
            style,
            CaptionStyle::new()
                .button_width(34.0)
                .button_height(28.0)
                .gap(2.0)
                .trailing_inset(18.0)
                .radius(RADIUS_PILL)
                .hover_fill(hover_fill())
                .press_fill(pressed_fill())
                .hover_symbol(FG)
                .press_symbol(FG)
                .close_hover_fill(hover_fill())
                .close_press_fill(pressed_fill())
                .close_hover_symbol(bad())
                .close_press_symbol(bad())
                .glyph(caption_glyph)
        );
        let tb = exo_titlebar();
        assert_eq!(tb.height(), TOP_BAR_H);
        assert_eq!(tb.caption(), style);
    }

    #[test]
    fn popover_origin_matches_side_and_align() {
        assert_eq!(
            popover_origin(Side::Bottom, Align::Start),
            Vec2::new(0.0, 0.0)
        );
        assert_eq!(
            popover_origin(Side::Bottom, Align::Center),
            Vec2::new(0.5, 0.0)
        );
        assert_eq!(popover_origin(Side::Top, Align::End), Vec2::new(1.0, 1.0));
        assert_eq!(
            popover_origin(Side::Right, Align::Start),
            Vec2::new(0.0, 0.0)
        );
        assert_eq!(popover_origin(Side::Left, Align::End), Vec2::new(1.0, 1.0));
    }
}
