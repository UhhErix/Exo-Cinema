use crate::button::{Btn, Chip, IconBtn};
use crate::glass::{ExoGlass, GlassBackdrop, apply_glass_over};
use crate::icons::{icon_close, icon_minimize, icon_win_maximize, icon_win_restore};
use crate::layout::ListRow;
use crate::tokens::{
    ACTIVITY_PERIOD, BG, DISABLED_ALPHA, FG, FOCUS_RING_OFFSET, FOCUS_RING_WIDTH, GAP, PRESS_SCALE,
    PRIMARY_FG, PROGRESS_H, PROGRESS_RADIUS, RADIUS_CARD, RADIUS_PANEL, RADIUS_PILL, SPRING_BASE,
    SPRING_MOVE, SPRING_POPOVER, SPRING_QUICK, SPRING_SMOOTH, SWITCH_COMPACT_H,
    SWITCH_COMPACT_HIT_H, SWITCH_COMPACT_KNOB, SWITCH_COMPACT_W, SWITCH_H, SWITCH_KNOB, SWITCH_W,
    TITLEBAR_HEIGHT, TRANSPARENT, bad, card_border, fg_muted, focus_ring_color, good, hover_fill,
    pressed_fill, primary_hover_fill, primary_press_fill, selected_fill, surface_card, track_fill,
    type_section, type_small, warn,
};
use rune::{
    Align, CaptionGlyph, CaptionStyle, Color, Cursor, Effect, El, LoopSpec, Side, SpringPair,
    Titlebar, Transition, Tx, Vec2, col, el, row, text,
};

pub const CAPTION_BUTTON_WIDTH: f32 = 34.0;
pub const CAPTION_BUTTON_HEIGHT: f32 = 30.0;
pub const CAPTION_BUTTON_GAP: f32 = 2.0;
pub const CAPTION_CAPSULE_PAD: f32 = 3.0;
pub const CAPTION_TRAILING_INSET: f32 = GAP + CAPTION_CAPSULE_PAD;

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
    Titlebar::new(TITLEBAR_HEIGHT).caption_style(caption_style())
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

pub fn glass_enter(scale: f32, anchor: Vec2) -> Transition {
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
    let slide = Vec2::new((0.5 - anchor.x) * 4.0, (0.5 - anchor.y) * 8.0);
    let mut enter = glass_enter(0.965, anchor);
    enter.insertion.offset = slide;
    let exit =
        Transition::scale_anchor(0.965, anchor).combined(Transition::offset(slide.x, slide.y));
    Transition::asymmetric(enter, exit).springs(SpringPair::new(SPRING_POPOVER, SPRING_QUICK))
}

pub fn modal_scrim_transition() -> Transition {
    Transition::asymmetric(Transition::opacity(), Transition::opacity())
        .springs(SpringPair::new(SPRING_BASE, SPRING_QUICK))
}

pub fn modal_card_transition() -> Transition {
    let mut enter = glass_enter(0.97, Vec2::new(0.5, 0.5));
    enter.insertion.offset = Vec2::new(0.0, 8.0);
    let exit = Transition::scale(0.97).combined(Transition::offset(0.0, 5.0));
    Transition::asymmetric(enter, exit).springs(SpringPair::new(SPRING_SMOOTH, SPRING_QUICK))
}

pub fn glass_capsule(key: &'static str) -> El {
    glass_capsule_over(key, GlassBackdrop::Media)
}

pub fn glass_capsule_over(key: &'static str, backdrop: GlassBackdrop) -> El {
    let capsule = row()
        .key(key)
        .h(36.0)
        .px(3.0)
        .gap(2.0)
        .center_y()
        .radius(RADIUS_PILL);
    apply_glass_over(capsule, ExoGlass::Bar, backdrop)
}

pub fn glass_panel(key: impl Into<String>, width: f32) -> El {
    glass_panel_over(key, width, GlassBackdrop::Black)
}

pub fn glass_panel_over(key: impl Into<String>, width: f32, backdrop: GlassBackdrop) -> El {
    let panel = rune::col()
        .key(key)
        .w(width)
        .radius(RADIUS_PANEL)
        .continuous_corners()
        .clip_rounded(RADIUS_PANEL)
        .hit()
        .cursor(Cursor::Default);
    apply_glass_over(panel, ExoGlass::Panel, backdrop)
}

pub fn amoled_card(radius: f32) -> El {
    col()
        .radius(radius)
        .continuous_corners()
        .fill(surface_card())
        .border(1.0, card_border())
}

pub fn exo_play_button(key: &'static str, label: &'static str, icon: Option<El>) -> El {
    let mut btn = row()
        .key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .focus_ring(FOCUS_RING_WIDTH, FOCUS_RING_OFFSET, focus_ring_color())
        .hit()
        .cursor(Cursor::Pointer)
        .press_on_down()
        .press_scale(PRESS_SCALE)
        .h(40.0)
        .min_w(112.0)
        .px(24.0)
        .gap(8.0)
        .justify_center()
        .center_y()
        .radius(RADIUS_PILL)
        .fill(FG)
        .hover(primary_hover_fill())
        .press(primary_press_fill())
        .hover_motion(SPRING_QUICK, SPRING_BASE)
        .motion(SPRING_QUICK);
    if let Some(ic) = icon {
        btn = btn.child(ic);
    }
    btn.child(text(label).font(type_section()).color(PRIMARY_FG))
}

pub fn glass_icon_circle(key: &'static str, label: &'static str, size: f32, icon: El) -> El {
    glass_icon_circle_opt(key, label, size, icon, true)
}

pub fn glass_icon_circle_opt(
    key: &'static str,
    label: &'static str,
    size: f32,
    icon: El,
    blur: bool,
) -> El {
    IconBtn::secondary(key, label, icon)
        .glass(blur)
        .custom_size(size)
        .build()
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

pub fn glass_button(key: &'static str, label: &'static str, icon: Option<El>) -> El {
    glass_button_opt(key, label, icon, true)
}

pub fn glass_button_dyn(
    key: impl Into<String>,
    label: impl Into<String>,
    icon: Option<El>,
    blur: bool,
) -> El {
    Btn::secondary(key, label)
        .icon_opt(icon)
        .glass(blur)
        .build()
}

pub fn danger_button_dyn(key: impl Into<String>, label: impl Into<String>, icon: Option<El>) -> El {
    Btn::danger(key, label).icon_opt(icon).build()
}

pub fn glass_button_opt(
    key: &'static str,
    label: &'static str,
    icon: Option<El>,
    blur: bool,
) -> El {
    Btn::secondary(key, label)
        .icon_opt(icon)
        .glass(blur)
        .build()
}

pub fn filter_pill(key: impl Into<String>, label: impl Into<String>, active: bool) -> El {
    Chip::new(key, label, active).build()
}

pub fn nav_tab(key: &'static str, label: &'static str, active: bool, icon: El) -> El {
    row()
        .key(key)
        .role("tab")
        .label(label)
        .checked(active)
        .focus_selected(active)
        .focusable(true)
        .focus_ring(FOCUS_RING_WIDTH, FOCUS_RING_OFFSET, focus_ring_color())
        .hit()
        .cursor(Cursor::Pointer)
        .press_on_down()
        .press_scale(PRESS_SCALE)
        .h(30.0)
        .px(10.0)
        .gap(6.0)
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
        .focus_fill(if active {
            primary_hover_fill()
        } else {
            selected_fill()
        })
        .hover_motion(SPRING_QUICK, SPRING_BASE)
        .motion(SPRING_QUICK)
        .child(icon)
        .child(
            text(label)
                .font(type_section())
                .color(if active { PRIMARY_FG } else { FG }),
        )
}

pub fn danger_button(key: &'static str, label: &'static str, icon: Option<El>) -> El {
    Btn::danger(key, label).icon_opt(icon).build()
}

pub fn discount_badge(discount: i32) -> El {
    el().h(22.0)
        .px(8.0)
        .radius(RADIUS_PILL)
        .center()
        .fill(good())
        .child(
            text(format!("-{discount}%"))
                .font(type_small())
                .color(PRIMARY_FG),
        )
}

pub fn stat_chip(label: &'static str, value: String) -> El {
    col()
        .px(14.0)
        .py(10.0)
        .gap(2.0)
        .radius(RADIUS_CARD)
        .continuous_corners()
        .fill(surface_card())
        .border(1.0, card_border())
        .child(text(label).font(type_small()).color(fg_muted()))
        .child(
            text(value)
                .font(crate::tokens::type_tabular(type_section()))
                .color(FG),
        )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwitchSize {
    Standard,
    Compact,
}

impl SwitchSize {
    pub const fn track_size(self) -> (f32, f32) {
        match self {
            Self::Standard => (SWITCH_W, SWITCH_H),
            Self::Compact => (SWITCH_COMPACT_W, SWITCH_COMPACT_H),
        }
    }

    pub const fn hit_size(self) -> (f32, f32) {
        match self {
            Self::Standard => (SWITCH_W, SWITCH_H),
            Self::Compact => (SWITCH_COMPACT_W, SWITCH_COMPACT_HIT_H),
        }
    }

    pub const fn knob_size(self) -> f32 {
        match self {
            Self::Standard => SWITCH_KNOB,
            Self::Compact => SWITCH_COMPACT_KNOB,
        }
    }
}

pub struct Switch {
    key: String,
    label: String,
    on: bool,
    size: SwitchSize,
    disabled: bool,
}

impl Switch {
    pub fn new(key: impl Into<String>, label: impl Into<String>, on: bool) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            on,
            size: SwitchSize::Standard,
            disabled: false,
        }
    }

    pub fn size(mut self, size: SwitchSize) -> Self {
        self.size = size;
        self
    }

    pub fn compact(mut self) -> Self {
        self.size = SwitchSize::Compact;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn build(self) -> El {
        let interactive = !self.disabled;
        let (track_w, track_h) = self.size.track_size();
        let (hit_w, hit_h) = self.size.hit_size();
        let knob_sz = self.size.knob_size();
        let inset = (track_h - knob_sz) * 0.5;
        let knob_x = if self.on {
            track_w - knob_sz - inset
        } else {
            inset
        };
        let knob = el()
            .size(knob_sz, knob_sz)
            .radius(knob_sz * 0.5)
            .fill(FG)
            .absolute(knob_x, inset)
            .motion(SPRING_MOVE);

        let track_bg = if self.on { good() } else { track_fill() };
        let hover_bg = hover_fill();
        let press_bg = if self.on {
            BG.alpha(0.14)
        } else {
            pressed_fill()
        };

        let mut root = if self.size == SwitchSize::Standard {
            let mut node = el()
                .size(hit_w, hit_h)
                .radius(RADIUS_PILL)
                .fill(track_bg)
                .motion(SPRING_QUICK);
            if interactive {
                node = node
                    .hover(hover_bg)
                    .press(press_bg)
                    .hover_motion(SPRING_QUICK, SPRING_BASE);
            }
            node.child(knob)
        } else {
            let mut track = el()
                .size(track_w, track_h)
                .radius(RADIUS_PILL)
                .fill(track_bg)
                .motion(SPRING_QUICK);
            if interactive {
                track = track.child(
                    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                        .radius(RADIUS_PILL)
                        .fill(hover_bg)
                        .group_opacity(0.0, 1.0)
                        .a11y_hidden(),
                );
            }
            track = track.child(knob);
            let mut wrap = el().size(hit_w, hit_h).center().radius(RADIUS_PILL);
            if interactive {
                wrap = wrap.hover_group().hover_motion(SPRING_QUICK, SPRING_BASE);
            }
            wrap.child(track)
        };

        root = root
            .key(self.key)
            .role("switch")
            .label(self.label)
            .checked(self.on)
            .hit()
            .disabled(self.disabled)
            .focusable(interactive)
            .cursor(if interactive {
                Cursor::Pointer
            } else {
                Cursor::NotAllowed
            });

        if interactive {
            root.press_on_down().press_scale(PRESS_SCALE).focus_ring(
                FOCUS_RING_WIDTH,
                FOCUS_RING_OFFSET,
                focus_ring_color(),
            )
        } else {
            root.opacity(DISABLED_ALPHA)
        }
    }

    pub fn on_press<S: 'static>(self, f: impl Fn(&mut S) + 'static) -> El {
        let interactive = !self.disabled;
        let node = self.build();
        if interactive { node.on_press(f) } else { node }
    }

    pub fn on_press_tx<S: 'static>(self, f: impl Fn(&mut S, &mut Tx) + 'static) -> El {
        let interactive = !self.disabled;
        let node = self.build();
        if interactive {
            node.on_press_tx(f)
        } else {
            node
        }
    }
}

pub fn switch(key: impl Into<String>, label: impl Into<String>, on: bool) -> Switch {
    Switch::new(key, label, on)
}

pub fn switch_pill(key: &'static str, label: &'static str, on: bool) -> El {
    switch_pill_keyed(key, label, on)
}

pub fn switch_track(on: bool) -> El {
    let inset = (SWITCH_H - SWITCH_KNOB) * 0.5;
    let knob = el()
        .size(SWITCH_KNOB, SWITCH_KNOB)
        .radius(SWITCH_KNOB * 0.5)
        .fill(FG)
        .absolute(
            if on {
                SWITCH_W - SWITCH_KNOB - inset
            } else {
                inset
            },
            inset,
        )
        .motion(SPRING_MOVE);

    el().size(SWITCH_W, SWITCH_H)
        .radius(RADIUS_PILL)
        .fill(if on { good() } else { track_fill() })
        .motion(SPRING_QUICK)
        .child(knob)
}

pub fn switch_pill_keyed(key: impl Into<String>, label: impl Into<String>, on: bool) -> El {
    Switch::new(key, label, on).build()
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
        .range_value(f64::from(frac), 0.0, 1.0)
        .fill(track_fill())
        .child(
            el().w(fill_w)
                .h(PROGRESS_H)
                .radius(PROGRESS_RADIUS)
                .fill(FG)
                .motion(SPRING_MOVE),
        )
}

pub fn progress_bar_fill(fraction: f32) -> El {
    let frac = clamp_fraction(fraction);
    el().w_full()
        .h(PROGRESS_H)
        .radius(PROGRESS_RADIUS)
        .clip_rounded(PROGRESS_RADIUS)
        .role("progressbar")
        .range_value(f64::from(frac), 0.0, 1.0)
        .fill(track_fill())
        .child(
            el().w_frac(frac)
                .h_full()
                .radius(PROGRESS_RADIUS)
                .fill(FG)
                .motion(SPRING_MOVE),
        )
}

pub fn progress_bar_indeterminate() -> El {
    el().w_full()
        .h(PROGRESS_H)
        .radius(PROGRESS_RADIUS)
        .clip_rounded(PROGRESS_RADIUS)
        .role("progressbar")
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadgeTone {
    Good,
    Warn,
    Bad,
    Neutral,
}

pub fn status_badge(label: String, tone: BadgeTone) -> El {
    let (bg, fg, rim) = match tone {
        BadgeTone::Good => (good().alpha(0.14), good(), good().alpha(0.30)),
        BadgeTone::Warn => (warn().alpha(0.14), warn(), warn().alpha(0.30)),
        BadgeTone::Bad => (bad().alpha(0.14), bad(), bad().alpha(0.32)),
        BadgeTone::Neutral => (BG, fg_muted(), card_border()),
    };
    el().h(22.0)
        .px(9.0)
        .radius(RADIUS_PILL)
        .center()
        .fill(bg)
        .border(1.0, rim)
        .child(text(label).font(type_small()).color(fg))
}

pub fn status_dot(tone: BadgeTone, size: f32, ring: Option<(f32, Color)>) -> El {
    let color = match tone {
        BadgeTone::Good => good(),
        BadgeTone::Warn => warn(),
        BadgeTone::Bad => bad(),
        BadgeTone::Neutral => fg_muted(),
    };
    status_dot_color(color, size, ring)
}

pub fn status_dot_color(color: Color, size: f32, ring: Option<(f32, Color)>) -> El {
    let mut dot = el().size(size, size).radius(RADIUS_PILL).fill(color);
    if let Some((ring_w, ring_color)) = ring
        && ring_w > 0.0
    {
        dot = dot.border(ring_w, ring_color);
    }
    dot
}

pub fn setting_row(title: &'static str, description: &'static str, control: El) -> El {
    ListRow::new(title)
        .detail(Some(description))
        .control(control)
        .build()
}

pub fn segmented_bar(segments: &[(f32, Color)]) -> El {
    row()
        .w_full()
        .h(8.0)
        .radius(4.0)
        .continuous_corners()
        .clip_rounded(4.0)
        .fill(track_fill())
        .gap(1.5)
        .children(
            segments
                .iter()
                .filter(|(f, _)| *f > 0.004)
                .map(|(frac, color)| el().grow(*frac).h(8.0).fill(*color)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caption_style_matches_exo_tokens() {
        let style = caption_style();
        let expected = CaptionStyle::new()
            .button_width(34.0)
            .button_height(30.0)
            .gap(2.0)
            .trailing_inset(13.0)
            .radius(RADIUS_PILL)
            .hover_fill(hover_fill())
            .press_fill(pressed_fill())
            .hover_symbol(FG)
            .press_symbol(FG)
            .close_hover_fill(hover_fill())
            .close_press_fill(pressed_fill())
            .close_hover_symbol(bad())
            .close_press_symbol(bad())
            .glyph(caption_glyph);
        assert_eq!(style, expected);
        assert_ne!(style, CaptionStyle::default());

        let tb = exo_titlebar();
        assert_eq!(tb.height(), TITLEBAR_HEIGHT);
        assert_eq!(tb.caption(), style);

        for kind in [
            CaptionGlyph::Minimize,
            CaptionGlyph::Maximize,
            CaptionGlyph::Restore,
            CaptionGlyph::Close,
        ] {
            let _ = caption_glyph(kind, fg_muted());
        }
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
        assert_eq!(
            popover_origin(Side::Bottom, Align::End),
            Vec2::new(1.0, 0.0)
        );
        assert_eq!(popover_origin(Side::Top, Align::Start), Vec2::new(0.0, 1.0));
        assert_eq!(popover_origin(Side::Top, Align::End), Vec2::new(1.0, 1.0));
        assert_eq!(
            popover_origin(Side::Right, Align::Start),
            Vec2::new(0.0, 0.0)
        );
        assert_eq!(popover_origin(Side::Left, Align::End), Vec2::new(1.0, 1.0));
    }
}
