use crate::tokens::motion_reduced;
use rune::{Effect, Spring, SpringPair, Transition, Vec2};

pub const PRESS: Spring = Spring::new(0.10, 0.0);
pub const HOVER: Spring = Spring::new(0.16, 0.0);
pub const TAB_INDICATOR: Spring = crate::tokens::MOTION_IN;
pub const MENU_IN: Spring = Spring::new(0.16, 0.0);
pub const MENU_OUT: Spring = Spring::new(0.10, 0.0);
pub const MENU: SpringPair = SpringPair::new(MENU_IN, MENU_OUT);
pub const PAGE_IN: Spring = Spring::new(0.22, 0.0);
pub const PAGE_OUT: Spring = Spring::new(0.14, 0.0);
pub const PAGE: SpringPair = SpringPair::new(PAGE_IN, PAGE_OUT);
pub const PAGE_TRAVEL: f32 = 12.0;
pub const SHEET_IN: Spring = Spring::new(0.26, 0.0);
pub const SHEET_OUT: Spring = Spring::new(0.16, 0.0);
pub const SHEET: SpringPair = SpringPair::new(SHEET_IN, SHEET_OUT);
pub const SHEET_SCALE: f32 = 0.98;
pub const SHEET_TRAVEL: f32 = 8.0;
pub const IMAGE: Spring = Spring::new(0.30, 0.0);
pub const LIST_IN: Spring = Spring::new(0.18, 0.0);
pub const LIST_OUT: Spring = Spring::new(0.12, 0.0);
pub const LIST: SpringPair = SpringPair::new(LIST_IN, LIST_OUT);
pub const FLIGHT: Spring = Spring::new(0.30, 0.0);
pub const MORPH_IN: Spring = Spring::new(0.30, 0.0);
pub const MORPH_OUT: Spring = Spring::new(0.27, 0.0);
pub const MORPH: SpringPair = SpringPair::new(MORPH_IN, MORPH_OUT);
pub const MORPH_CONTENT_OPEN_DELAY_SECS: f32 = 0.18;
pub const MORPH_CONTENT_CLOSE_SECS: f32 = 0.12;
pub const MORPH_PRESENCE_SECS: f32 = 0.30;

pub fn page_transition(dir: f32) -> Transition {
    if motion_reduced() {
        return Transition::opacity();
    }
    let enter = Transition::offset(PAGE_TRAVEL * dir, 0.0).combined(Transition::opacity());
    let exit = Transition::opacity();
    Transition::asymmetric(enter, exit).springs(PAGE)
}

pub fn menu_transition(anchor: Vec2) -> Transition {
    if motion_reduced() {
        return Transition::opacity();
    }
    let slide = Vec2::new((0.5 - anchor.x) * 4.0, (0.5 - anchor.y) * 6.0);
    let enter = Transition {
        insertion: Effect {
            scale: 0.97,
            anchor,
            offset: slide,
            ..Effect::IDENTITY
        },
        ..Transition::scale_anchor(0.97, anchor)
    };
    let exit =
        Transition::scale_anchor(0.97, anchor).combined(Transition::offset(slide.x, slide.y));
    Transition::asymmetric(enter, exit).springs(MENU)
}

pub fn sheet_transition() -> Transition {
    if motion_reduced() {
        return Transition::opacity();
    }
    let anchor = Vec2::new(0.5, 0.5);
    let enter = Transition {
        insertion: Effect {
            scale: SHEET_SCALE,
            anchor,
            offset: Vec2::new(0.0, SHEET_TRAVEL),
            ..Effect::IDENTITY
        },
        ..Transition::scale_anchor(SHEET_SCALE, anchor)
    };
    let exit = Transition::scale(SHEET_SCALE).combined(Transition::offset(0.0, SHEET_TRAVEL));
    Transition::asymmetric(enter, exit).springs(SHEET)
}

pub fn image_transition() -> Transition {
    if motion_reduced() {
        return Transition::none();
    }
    Transition::opacity().springs(SpringPair::new(IMAGE, MENU_OUT))
}

pub fn list_transition() -> Transition {
    if motion_reduced() {
        return Transition::opacity();
    }
    Transition::opacity().springs(LIST)
}
