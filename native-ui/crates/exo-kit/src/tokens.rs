use crate::theme::theme;
use rune::color::srgb_decode;
use rune::text::{FaceWeights, set_face_weights};
use rune::{Color, Family, Spring, SpringPair, TextStyle};
use std::cell::Cell;
use std::sync::{LazyLock, Once};

static SRGB_LUT: LazyLock<[f32; 256]> =
    LazyLock::new(|| std::array::from_fn(|i| srgb_decode(i as f32 / 255.0)));

pub const ALLO_FONT: &[u8] = include_bytes!("../assets/fonts/AlloVariable.ttf");
pub const HUBOT_SANS_EXPANDED_SEMIBOLD_FONT: &[u8] =
    include_bytes!("../assets/fonts/HubotSansExpanded-SemiBold.ttf");
pub const MONA_SANS_MONO_REGULAR_FONT: &[u8] =
    include_bytes!("../assets/fonts/MonaSansMono-Regular.ttf");
pub const MONA_SANS_MONO_MEDIUM_FONT: &[u8] =
    include_bytes!("../assets/fonts/MonaSansMono-Medium.ttf");

pub const FONTS: &[&[u8]] = &[
    ALLO_FONT,
    HUBOT_SANS_EXPANDED_SEMIBOLD_FONT,
    MONA_SANS_MONO_REGULAR_FONT,
    MONA_SANS_MONO_MEDIUM_FONT,
];
pub const UI_FAMILY: &str = "Allo Variable";
pub const DISPLAY_FAMILY: &str = "Hubot Sans Expanded";
pub const MONO_FAMILY: &str = "Mona Sans Mono";
pub const FONT_FAMILIES: (&str, &str) = (UI_FAMILY, MONO_FAMILY);

pub const FACE_WEIGHTS: &[FaceWeights] = &[
    FaceWeights {
        family: DISPLAY_FAMILY,
        weight: 600.0,
        range: (100.0, 600.0),
    },
    FaceWeights {
        family: MONO_FAMILY,
        weight: 400.0,
        range: (100.0, 400.0),
    },
    FaceWeights {
        family: MONO_FAMILY,
        weight: 500.0,
        range: (401.0, 500.0),
    },
];

static EMBEDDED_FONTS: Once = Once::new();

pub fn install_embedded_fonts() {
    EMBEDDED_FONTS.call_once(|| set_face_weights(FACE_WEIGHTS));
}

thread_local! {
    static TEXT_SCALE: Cell<f32> = const { Cell::new(1.0) };
    static ICON_STROKE: Cell<f32> = const { Cell::new(ICON_STROKE_AT_16) };
    static MOTION_REDUCED: Cell<bool> = const { Cell::new(false) };
}

pub fn set_motion_reduced(on: bool) {
    MOTION_REDUCED.with(|cell| cell.set(on));
}

pub fn motion_reduced() -> bool {
    MOTION_REDUCED.with(Cell::get)
}

pub fn set_text_scale(scale: f32) {
    let clamped = if scale.is_finite() {
        scale.clamp(0.75, 1.5)
    } else {
        1.0
    };
    TEXT_SCALE.with(|cell| cell.set(clamped));
}

pub fn text_scale() -> f32 {
    TEXT_SCALE.with(Cell::get)
}

pub fn scaled(px: f32) -> f32 {
    px * text_scale()
}

pub const ICON_STROKE_AT_16: f32 = 1.75;
pub const ICON_STROKE_AT_20: f32 = 2.0;

pub fn set_icon_stroke(width_at_16: f32) {
    let w = if width_at_16.is_finite() {
        width_at_16.clamp(1.0, 3.0)
    } else {
        ICON_STROKE_AT_16
    };
    ICON_STROKE.with(|cell| cell.set(w));
}

pub fn icon_stroke(size: f32) -> f32 {
    let at_16 = ICON_STROKE.with(Cell::get);
    let at_20 = at_16 * (ICON_STROKE_AT_20 / ICON_STROKE_AT_16);
    if size <= 16.0 {
        at_16
    } else if size >= 20.0 {
        at_20
    } else {
        at_16 + (at_20 - at_16) * (size - 16.0) / 4.0
    }
}

pub fn srgb(r: u8, g: u8, b: u8, a: f32) -> Color {
    let lut = &*SRGB_LUT;
    Color {
        r: lut[r as usize],
        g: lut[g as usize],
        b: lut[b as usize],
        a,
    }
}

pub fn hex(rgb: u32, a: f32) -> Color {
    srgb(
        ((rgb >> 16) & 0xff) as u8,
        ((rgb >> 8) & 0xff) as u8,
        (rgb & 0xff) as u8,
        a,
    )
}

pub const BG: Color = Color {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 1.0,
};
pub const TRANSPARENT: Color = Color::TRANSPARENT;

fn black_theme() -> bool {
    theme() == crate::Theme::Black
}

pub fn glass_fill() -> Color {
    BG.alpha(0.55)
}

pub fn fg() -> Color {
    hex(theme().spec().text, 1.0)
}

pub fn fg_secondary() -> Color {
    if black_theme() {
        return Color::WHITE.alpha(0.7);
    }
    hex(theme().spec().quiet, 1.0)
}

pub fn fg_tertiary() -> Color {
    if black_theme() {
        return Color::WHITE.alpha(0.5);
    }
    hex(theme().spec().tertiary, 1.0)
}

pub fn fg_quiet() -> Color {
    if black_theme() {
        return Color::WHITE.alpha(0.7);
    }
    hex(theme().spec().quiet, 1.0)
}

pub fn fg_disabled() -> Color {
    if black_theme() {
        return Color::WHITE.alpha(0.38);
    }
    hex(theme().spec().disabled, 1.0)
}

pub fn chip_ink() -> Color {
    fg()
}

pub fn chip_count_on_primary() -> Color {
    on_accent()
}

/// Spec 1 A: the window controls are 10 px glyphs in 75% white.
pub fn window_glyph_ink() -> Color {
    Color::WHITE.alpha(0.75)
}

pub fn silver_top() -> Color {
    hex(theme().spec().accent_top, 1.0)
}

pub fn silver_mid() -> Color {
    hex(theme().spec().accent, 1.0)
}

pub fn silver_bottom() -> Color {
    hex(theme().spec().accent_bottom, 1.0)
}

pub fn accent() -> Color {
    silver_mid()
}

pub fn accent_top() -> Color {
    silver_top()
}

pub fn accent_bottom() -> Color {
    silver_bottom()
}

pub fn on_accent() -> Color {
    hex(theme().spec().on_accent, 1.0)
}

pub fn progress_from() -> Color {
    hex(theme().spec().progress_from, 1.0)
}

pub fn progress_to() -> Color {
    hex(theme().spec().progress_to, 1.0)
}

pub fn status_on() -> Color {
    fg_secondary()
}

pub fn raised_hover() -> Color {
    if black_theme() {
        return Color::WHITE.alpha(0.06);
    }
    hex(theme().spec().control, 1.0)
}

pub fn raised_press() -> Color {
    if black_theme() {
        return Color::WHITE.alpha(0.1);
    }
    hex(theme().spec().hairline, 1.0)
}

pub fn fg_on_art() -> Color {
    Color::WHITE.alpha(0.88)
}

pub fn fg_on_art_faint() -> Color {
    fg().alpha(0.55)
}

pub fn raised() -> Color {
    hex(theme().spec().raised, 1.0)
}

pub fn control_fill() -> Color {
    raised()
}

pub fn control_fill_raised() -> Color {
    if black_theme() {
        return BG;
    }
    raised_hover()
}

pub fn control_hover() -> Color {
    raised_hover()
}

pub fn control_pressed() -> Color {
    raised_press()
}

pub fn segment_selected() -> Color {
    if black_theme() {
        return Color::WHITE.alpha(0.1);
    }
    hex(theme().spec().segment, 1.0)
}

pub fn segment_selected_on_glass() -> Color {
    fg().alpha(0.21)
}

pub const ON_ART_BACKDROP: f32 = 0.36;
pub const ON_ART_VEIL: f32 = 0.08;
pub const ON_ART_SELECTED_BACKDROP: f32 = 0.19;
pub const ON_ART_SELECTED_VEIL: f32 = 0.31;
pub const SMOKE_BACKDROP: f32 = 0.18;
pub const HEADER_BACKDROP: f32 = 0.38;
pub const SMOKE_BLUR: f32 = 50.0;
pub const SMOKE_SATURATION: f32 = 1.7;
pub const HEADER_BLUR: f32 = 40.0;
pub const HEADER_SATURATION: f32 = 1.5;
pub const PANEL_BLUR: f32 = 50.0;
pub const PANEL_SATURATION: f32 = 1.5;
pub const CONTROL_BLUR: f32 = 30.0;
pub const BAR_BLUR: f32 = 30.0;
pub const BAR_SATURATION: f32 = 1.4;

pub fn on_art_veil() -> Color {
    fg().alpha(ON_ART_VEIL)
}

fn veiled_art(backdrop: f32, veil: f32) -> Color {
    let a = 1.0 - backdrop * (1.0 - veil);
    let ink = srgb_decode(veil / a);
    Color {
        r: ink,
        g: ink,
        b: ink,
        a,
    }
}

pub fn on_art_fill() -> Color {
    veiled_art(ON_ART_BACKDROP, ON_ART_VEIL)
}

pub fn on_art_selected_fill() -> Color {
    veiled_art(ON_ART_SELECTED_BACKDROP, ON_ART_SELECTED_VEIL)
}

pub fn selected_dim_hover() -> Color {
    BG.alpha(0.08)
}

pub fn selected_dim_pressed() -> Color {
    BG.alpha(0.14)
}

pub fn on_art_hover() -> Color {
    if black_theme() {
        return Color::WHITE.alpha(0.06);
    }
    fg().alpha(0.068)
}

pub fn on_art_pressed() -> Color {
    if black_theme() {
        return Color::WHITE.alpha(0.1);
    }
    fg().alpha(0.09)
}

pub fn bar_fill() -> Color {
    raised()
}
pub fn bar_still() -> Color {
    raised()
}

pub fn smoke_tint() -> Color {
    raised()
}

pub fn smoke_still() -> Color {
    raised()
}

pub fn header_still() -> Color {
    raised()
}

pub fn on_art_still() -> Color {
    hairline_strong()
}

pub fn header_glass_tint() -> Color {
    raised()
}

pub fn panel_tint() -> Color {
    raised()
}

pub fn panel_still() -> Color {
    raised()
}

pub fn panel_highlight() -> Color {
    fg().alpha(0.10)
}

pub fn quiet_on_glass() -> Color {
    fg().alpha(0.10)
}

pub fn chip_on_glass() -> Color {
    fg().alpha(0.08)
}

pub fn hover_fill() -> Color {
    if black_theme() {
        return Color::WHITE.alpha(0.06);
    }
    raised()
}

pub fn pressed_fill() -> Color {
    if black_theme() {
        return Color::WHITE.alpha(0.1);
    }
    raised_hover()
}

pub fn row_hover_on_art() -> Color {
    if black_theme() {
        return Color::WHITE.alpha(0.06);
    }
    hairline().alpha(0.70)
}

pub fn row_press_on_art() -> Color {
    if black_theme() {
        return Color::WHITE.alpha(0.1);
    }
    hairline().alpha(0.90)
}

pub fn row_hover_on_panel() -> Color {
    if black_theme() {
        return Color::WHITE.alpha(0.06);
    }
    segment_selected().alpha(0.50)
}

pub fn row_press_on_panel() -> Color {
    if black_theme() {
        return Color::WHITE.alpha(0.1);
    }
    segment_selected().alpha(0.80)
}

pub fn selected_fill() -> Color {
    if black_theme() {
        return Color::WHITE.alpha(0.1);
    }
    control_fill_raised()
}

pub fn selection_veil() -> Color {
    Color::WHITE.alpha(15.0 / 236.0)
}

pub fn selected_fill_raised() -> Color {
    if black_theme() {
        return Color::WHITE.alpha(0.1);
    }
    hairline()
}

pub fn placeholder_fill() -> Color {
    raised()
}

pub fn hairline() -> Color {
    if black_theme() {
        return Color::WHITE.alpha(0.08);
    }
    hex(theme().spec().hairline, 1.0)
}

pub fn hairline_strong() -> Color {
    if black_theme() {
        return Color::WHITE.alpha(0.14);
    }
    hex(theme().spec().hairline_strong, 1.0)
}

pub fn track_fill() -> Color {
    hairline()
}

pub fn tag_fill() -> Color {
    fg().alpha(0.14)
}

pub fn info_chip_fill() -> Color {
    fg().alpha(0.08)
}

pub fn pager_dot_fill() -> Color {
    fg().alpha(0.28)
}

pub fn fg_on_art_body() -> Color {
    fg().alpha(0.84)
}

pub const LEGIBLE_TEXT: f32 = 0.088;
pub const LEGIBLE_LARGE: f32 = 0.21;
pub const LEGIBLE_PANEL: f32 = 0.035;
pub const LEGIBLE_RAMP: f32 = 80.0;
pub const BAR_BACKDROP: f32 = 0.25;
pub const ROW_ART_LIMIT: u8 = 0x24;
pub const ROW_PANEL_LIMIT: u8 = 0x3c;
pub const AMBIENT_GROUND_CAP: f32 = 30.0;
pub const AMBIENT_TEXT_CAP: f32 = 72.0;
pub const AMBIENT_FLOOR_AT: f32 = 0.70;
pub const AMBIENT_FADE_AT_MOST: f32 = 0.75;
pub const HERO_SHADE_PAD: f32 = 88.0;
pub const HERO_SHADE_BLUR: f32 = 48.0;

pub fn art_shade_fill() -> Color {
    BG.alpha(0.18)
}

pub fn media_chip_fill() -> Color {
    Color::BLACK.alpha(0.6)
}

pub fn switch_off_fill() -> Color {
    BG
}

pub fn switch_off_knob() -> Color {
    fg_disabled()
}

pub fn switch_off_hairline() -> Color {
    hairline_strong()
}

pub fn switch_on_fill() -> Color {
    silver_mid()
}

pub fn switch_on_knob() -> Color {
    on_accent()
}

pub fn scrim_fill() -> Color {
    BG.alpha(0.62)
}

pub fn shadow_deep() -> Color {
    Color::BLACK.alpha(0.60)
}

pub fn shadow_contact() -> Color {
    Color::BLACK.alpha(0.35)
}

pub fn shadow_cover_lifted() -> Color {
    Color::BLACK.alpha(0.55)
}

pub fn cover_veil() -> Color {
    Color::BLACK.alpha(0.86)
}

pub fn shadow_raised() -> Color {
    Color::BLACK.alpha(0.70)
}

pub fn raised_highlight() -> Color {
    fg().alpha(0.06)
}

pub fn top_highlight() -> Color {
    fg().alpha(0.08)
}

pub fn scrollbar_thumb_fill() -> Color {
    fg_disabled()
}

pub fn scrollbar_thumb_hover_fill() -> Color {
    fg_secondary()
}

pub fn primary_hover_fill() -> Color {
    BG.alpha(0.06)
}

pub fn primary_press_fill() -> Color {
    BG.alpha(0.11)
}

pub fn status_offline() -> Color {
    fg_disabled()
}

pub fn palette_tile_fill() -> Color {
    fg().alpha(0.08)
}
pub fn danger_hover_fill() -> Color {
    hover_fill()
}

pub fn focus_ring_color() -> Color {
    silver_mid()
}

pub fn focus_ring_contrast() -> Color {
    BG
}

pub fn art_ring() -> Color {
    fg()
}

pub fn md_code_bg() -> Color {
    control_fill()
}

pub fn md_code_block_bg() -> Color {
    raised()
}

pub fn md_code_fg() -> Color {
    window_glyph_ink()
}

pub fn md_code_keyword() -> Color {
    fg()
}

pub fn md_code_comment() -> Color {
    fg_tertiary()
}

pub fn md_mention_bg() -> Color {
    fg().alpha(0.10)
}

pub fn md_mention_fg() -> Color {
    fg()
}

pub fn md_link_fg() -> Color {
    fg()
}

pub fn md_link_underline() -> Color {
    fg().alpha(0.30)
}

pub fn md_spoiler_hidden_bg() -> Color {
    if black_theme() {
        return BG;
    }
    hairline_strong()
}

pub fn md_quote_bar() -> Color {
    segment_selected()
}

pub const FOCUS_RING_WIDTH: f32 = 2.0;
pub const FOCUS_RING_OFFSET: f32 = 2.0;
pub const ART_RING_WIDTH: f32 = 2.0;
pub const ART_RING_GAP: f32 = 3.0;

pub const RADIUS_PILL: f32 = 999.0;
pub const RADIUS_RAISED: f32 = 22.0;
pub const RADIUS_FLOAT: f32 = 16.0;
pub const RADIUS_TOOLTIP: f32 = 10.0;
pub const RADIUS_COVER: f32 = 14.0;
pub const RADIUS_FIELD: f32 = 18.0;
pub const RADIUS_MENU_ROW: f32 = 10.0;
pub const RADIUS_SMALL: f32 = 8.0;
pub const RADIUS_TAG: f32 = 6.0;

pub const SPACE_4: f32 = 4.0;
pub const SPACE_8: f32 = 8.0;
pub const SPACE_12: f32 = 12.0;
pub const SPACE_16: f32 = 16.0;
pub const SPACE_24: f32 = 24.0;
pub const SPACE_32: f32 = 32.0;
pub const SPACE_48: f32 = 48.0;
pub const SPACE_64: f32 = 64.0;

pub const TOP_BAR_H: f32 = 60.0;
/// The floating bar's own height: it overlays the room, so the room's first 72 px sit
/// under it while it is revealed.
pub const TOP_BAR_FLOAT_H: f32 = 72.0;
pub const TOP_BAR_CAPSULE_H: f32 = 36.0;
pub const TOP_BAR_CAPSULE_Y: f32 = (TOP_BAR_H - TOP_BAR_CAPSULE_H) * 0.5;
pub const TOP_BAR_X: f32 = 14.0;
pub const PAGE_X: f32 = 40.0;
// Principle 4: one room template. Rooms start at the top edge (the floating bar overlays
// them) and share these paddings, title and row sizes.
pub const ROOM_PAD_TOP: f32 = 32.0;
pub const ROOM_TITLE_SIZE: f32 = 28.0;
pub const ROOM_SECTION_SIZE: f32 = 13.0;
pub const PAGE_TOP: f32 = ROOM_PAD_TOP;
pub const PAGE_BOTTOM: f32 = SPACE_32;
pub const SECTION_GAP: f32 = SPACE_48;
pub const COLUMN_GAP: f32 = SPACE_48;
pub const CONTROL_GAP: f32 = SPACE_8;
pub const LABEL_VALUE_GAP: f32 = SPACE_8;
pub const SECTION_HEAD_PAD: f32 = SPACE_12;
pub const SECTION_HEAD_TO_ROWS: f32 = SPACE_16;
pub const SECTION_STATUS_GAP: f32 = SPACE_4;
pub const ROW_PAD_Y: f32 = SPACE_16;
pub const ROW_MIN_H: f32 = 56.0;
pub const ROW_GAP: f32 = SPACE_24;
pub const PASSIVE_VALUE_GAP: f32 = SPACE_16;
pub const LIST_ROW_PAD_X: f32 = SPACE_12;
pub const LIST_ROW_H: f32 = 40.0;
pub const STACK_GAP: f32 = SPACE_24;
pub const INSET_X: f32 = SPACE_16;
pub const INSET_Y: f32 = SPACE_16;
pub const INSET_GAP: f32 = SPACE_12;
pub const GAP: f32 = SPACE_8;
pub const CHIP_PAD_X: f32 = SPACE_16;
pub const CHIP_MIN_W: f32 = 48.0;
pub const SETTINGS_SHEET_W: f32 = 1000.0;
pub const SETTINGS_SHEET_H: f32 = 740.0;
pub const SETTINGS_SHEET_TOP: f32 = 76.0;
pub const SETTINGS_SHEET_BOTTOM: f32 = SPACE_32;
pub const SETTINGS_SHEET_SIDE: f32 = SPACE_64;
pub const SETTINGS_NAV_H: f32 = 40.0;
pub const SETTINGS_SEARCH_H: f32 = 38.0;
pub const SETTINGS_FIELD_W: f32 = 280.0;
pub const SETTINGS_FIELD_COMPACT_W: f32 = 180.0;
pub const SETTINGS_HOURS_FIELD_W: f32 = 120.0;
pub const ACCOUNT_SHEET_W: f32 = 480.0;
pub const QR_TILE: f32 = 160.0;
pub const CAPTURE_MENU_W: f32 = 264.0;
pub const NOTICE_W: f32 = 340.0;
pub const NOTICE_ICON: f32 = 16.0;
pub const NOTICE_AVATAR: f32 = 32.0;
pub const SHEET_HEAD_X: f32 = 28.0;
pub const SHEET_HEAD_TOP: f32 = 28.0;
pub const SHEET_HEAD_BOTTOM: f32 = SPACE_12;
pub const SHEET_BODY_PAD_Y: f32 = SPACE_8;
pub const SHEET_SECTION_GAP: f32 = SPACE_48;
pub const DOWNLOADS_W: f32 = 880.0;
pub const KEY_SHEET_W: f32 = 480.0;
pub const DOWNLOAD_ART_W: f32 = 40.0;
pub const CAPTURE_SHEET_W: f32 = 1280.0;
pub const CAPTURE_SHEET_H: f32 = 900.0;
pub const CAPTURE_STAGE_X: f32 = 12.0;
pub const CAPTURE_STAGE_PAD: f32 = 16.0;
pub const CAPTURE_TILE_W: f32 = 232.0;
pub const CAPTURE_TILE_GAP: f32 = 16.0;
pub const CAPTURE_INFO_W: f32 = 280.0;
pub const PERSON_MENU_W: f32 = 220.0;
pub const PERSON_SLIDER_W: f32 = 188.0;
pub const SETTINGS_CONTENT_PAD_END: f32 = SPACE_32;
pub const SETTINGS_SIDEBAR_W: f32 = 252.0;
pub const SETTINGS_CONTENT_PAD_X: f32 = SPACE_32;
pub const SETTINGS_COLUMN_MAX_W: f32 = 780.0;
pub const SETTINGS_ROW_PAD_X: f32 = 0.0;
pub const SETTINGS_ROW_PAD_Y: f32 = 12.0;
pub const SETTINGS_SLIDER_W: f32 = 200.0;
pub const PAGE_SCROLL_FADE_TOP: f32 = 16.0;
pub const PAGE_SCROLL_FADE_BOTTOM: f32 = 28.0;

pub const CONTROL_H: f32 = 34.0;
pub const CONTROL_H_HERO: f32 = 44.0;
pub const CONTROL_H_COMPACT: f32 = 30.0;
pub const CONTROL_PAD_X: f32 = 16.0;
pub const CONTROL_PAD_X_HERO: f32 = 22.0;
pub const CONTROL_PAD_X_COMPACT: f32 = 13.0;
pub const CONTROL_ICON_GAP: f32 = 8.0;
pub const CONTROL_ICON_SIDE_PAD_RATIO: f32 = 0.75;
pub const PRIMARY_HERO_PAD_X: f32 = 44.0;
pub const HERO_PRIMARY_MIN_W: f32 = 128.0;
pub const PRIMARY_STORE_PAD_X: f32 = PAGE_X;
pub const SEGMENT_PAD: f32 = 3.0;
pub const TAB_H: f32 = 38.0;
pub const TAB_GAP: f32 = 28.0;
pub const TAG_H: f32 = 20.0;
pub const FIELD_MIN_W: f32 = 78.0;

pub const SWITCH_W: f32 = 44.0;
pub const SWITCH_H: f32 = 26.0;
pub const SWITCH_KNOB: f32 = 20.0;
pub const SLIDER_TRACK: f32 = 4.0;
pub const SLIDER_THUMB: f32 = 18.0;
pub const SLIDER_HIT: f32 = 24.0;
pub const PROGRESS_H: f32 = 4.0;
pub const PROGRESS_RADIUS: f32 = 2.0;

pub const ROW_PAD_Y_OPEN: f32 = SPACE_16;
pub const ROW_MIN_H_OPEN: f32 = ROW_MIN_H;
pub const OPEN_LINE_HEIGHT: f32 = 1.35;
pub const ROW_VALUE_INSET: f32 = 6.0;

pub const METRIC_PAD_X: f32 = 22.0;
pub const METRIC_PAD_X_DENSE: f32 = 14.0;
pub const METRIC_HIT_X: f32 = 10.0;
pub const METRIC_HIT_Y: f32 = 8.0;
pub const METRIC_UNIT_GAP: f32 = 3.0;
pub const METRIC_UNIT_W: f32 = 64.0;
pub const METRIC_DETAIL_GAP: f32 = 8.0;
pub const METRIC_LIST_DETAIL_GAP: f32 = 4.0;
pub const METRIC_LIST_UNIT_GAP: f32 = 4.0;

pub const CHANGED_DOT: f32 = 6.0;
pub const CHANGED_DOT_GAP: f32 = 7.0;
pub const CHANGED_INLINE_GAP: f32 = 12.0;

pub const STATUS_DOT: f32 = 8.0;
pub const STATUS_DOT_GAP: f32 = 10.0;

pub const TRACE_W: f32 = 1.5;
pub const CHART_H: f32 = 72.0;
pub const CHART_PLOT_H: f32 = 176.0;
pub const CHART_PLOT_PAD: f32 = 14.0;
pub const CHART_AXIS_W: f32 = 44.0;
pub const CHART_POINT: f32 = 9.0;
pub const CHART_POINT_CORE: f32 = 5.0;
pub const CHART_POINT_SELECTED: f32 = 12.0;

pub const FACTS_POPOVER_W: f32 = 360.0;
pub const SHEET_W: f32 = 560.0;
pub const SHEET_WIDE_W: f32 = 720.0;
pub const SHEET_PAD_X: f32 = 24.0;
pub const FACTS_POPOVER_BODY_H: f32 = 480.0;
pub const SHEET_SLIDER_W: f32 = 180.0;
pub const SHEET_VALUE_W: f32 = 80.0;

pub const MENU_MAX_W: f32 = 432.0;
pub const MENU_ROW_H: f32 = 34.0;
pub const MENU_ROW_PAD_X: f32 = 10.0;
pub const MENU_ROW_GAP: f32 = 11.0;
pub const MENU_PAD: f32 = 6.0;
pub const POPOVER_PAD: f32 = 8.0;
pub const TOOLS_W: f32 = 186.0;
pub const TOOLS_RECORDING_W: f32 = 250.0;
pub const VOLUME_POPOVER_W: f32 = 216.0;
pub const VOLUME_POPOVER_SLIDER_W: f32 = 124.0;
pub const TOOLTIP_H: f32 = 30.0;
pub const TOAST_H: f32 = 46.0;
pub const PENDING_BAR_H: f32 = 52.0;
pub const PALETTE_QUERY_H: f32 = 64.0;
pub const PALETTE_W: f32 = 1120.0;
pub const PALETTE_DETAIL_SHARE: f32 = 0.4;
pub const CHIP_STRIP_FADE: f32 = 24.0;
pub const PALETTE_MAX_H: f32 = 780.0;
pub const PALETTE_TOP_GAP: f32 = 36.0;
pub const PALETTE_ROW_H: f32 = 48.0;
pub const PALETTE_TILE: f32 = 36.0;
pub const RADIUS_PALETTE_TILE: f32 = 7.0;
pub const DIALOG_MAX_W: f32 = 400.0;

pub const NAV_PILL_H: f32 = 32.0;
pub const NAV_PILL_PAD_START: f32 = 10.0;
pub const NAV_PILL_PAD_END: f32 = 15.0;
pub const NAV_PILL_GAP: f32 = 6.0;
pub const STATUS_ROW_H: f32 = 16.0;
pub const STATUS_WORDS_GAP: f32 = 8.0;

pub const OPEN_ROW_BLEED: f32 = 16.0;
pub const DEVICE_ROW_PAD_Y: f32 = 22.0;
pub const DEVICE_IDENTITY_SHARE: f32 = 1.5;
pub const DEVICE_IDENTITY_MIN_W: f32 = 300.0;
pub const DEVICE_TRAILING_W: f32 = 170.0;
pub const DEVICE_LIST_TRAILING_W: f32 = 176.0;
pub const DEVICE_TRAILING_GAP: f32 = 14.0;
pub const DEVICE_CHEVRON: f32 = 16.0;
pub const DEVICE_ADVICE_W: f32 = 300.0;
pub const DEVICE_ADVICE_GAP: f32 = 8.0;
pub const DEVICE_WIDE_W: f32 = 1120.0;
pub const DEVICE_MEDIUM_W: f32 = 920.0;
pub const DEVICE_CATEGORY_LH: f32 = 16.0;
pub const DEVICE_NAME_LH: f32 = 26.0;
pub const DEVICE_NAME_GAP: f32 = 4.0;
pub const DEVICE_STATUS_GAP: f32 = 8.0;
pub const DEVICE_FIGURE_LH: f32 = 38.0;
pub const DEVICE_FIGURE_DROP: f32 = 16.0;
pub const DEVICE_LIST_TOP: f32 = 11.0;
pub const DEVICE_HEADER_BOTTOM: f32 = PAGE_TOP + 51.0 + DEVICE_LIST_TOP;
pub const DEVICE_EMPTY_MIN_H: f32 = 300.0;
pub const DEVICE_SKELETON_ROWS: usize = 3;
pub const SKELETON_CATEGORY: (f32, f32) = (56.0, 11.0);
pub const SKELETON_NAME: (f32, f32) = (190.0, 18.0);
pub const SKELETON_STATUS: (f32, f32) = (124.0, 12.0);
pub const SKELETON_FIGURE: (f32, f32) = (76.0, 28.0);
pub const SKELETON_LABEL: (f32, f32) = (52.0, 11.0);

pub const DETAIL_TOP: f32 = PAGE_TOP;
pub const DETAIL_BAND_TOP: f32 = SPACE_24;
pub const DETAIL_BAND_GAP: f32 = SPACE_48;
pub const DETAIL_BAND_STACK_GAP: f32 = SPACE_16;
pub const DETAIL_BAND_PAD: f32 = SPACE_24;
pub const DETAIL_NAME_MIN_W: f32 = 320.0;
pub const DETAIL_TITLE_LINES: usize = 2;
pub const DETAIL_BOTTOM: f32 = PAGE_BOTTOM;
pub const DETAIL_PENDING_CLEARANCE: f32 = ROW_MIN_H;
pub const DETAIL_SECTIONS_TOP: f32 = SPACE_32;
pub const DETAIL_SECTION_GAP: f32 = SPACE_48;
pub const DETAIL_COLUMN_GAP: f32 = SPACE_48;
pub const DETAIL_TWO_COLUMN_W: f32 = 1120.0;
pub const DETAIL_ROW_STACK_W: f32 = 560.0;
pub const DETAIL_HEAD_WEIGHT: f32 = 89.0;
pub const DETAIL_ROW_WEIGHT: f32 = 58.0;
pub const DETAIL_KEYMAP_WEIGHT: f32 = 220.0;
pub const DETAIL_SCOPE_WEIGHT: f32 = 90.0;
pub const NOTE_PAD_Y: f32 = 14.0;
pub const KEYCAP_H: f32 = 28.0;
pub const KEYCAP_GAP: f32 = 4.0;
pub const SELECT_MENU_W: f32 = 240.0;
pub const SPINNER_ROW: f32 = 16.0;
pub const KEY_LED_W: f32 = 5.0;
pub const KEY_LED_H: f32 = 4.0;
pub const KEY_NOTE_MIN_H: f32 = 38.0;
pub const DIALOG_CALIBRATE_W: f32 = 480.0;
pub const DIALOG_EDITOR_W: f32 = 500.0;
pub const DETAIL_SLIDER_MIN_W: f32 = 190.0;
pub const DETAIL_SLIDER_MAX_W: f32 = 360.0;
pub const DETAIL_SLIDER_SHARE: f32 = 0.36;
pub const SCOPE_SIZE: f32 = 112.0;

pub const COVER_RATIO: f32 = 1.5;
pub const COVER_LIFT_SCALE: f32 = 196.0 / 160.0;
pub const COVER_GRID_SCALE: f32 = 1.045;
pub const SHELF_GAP: f32 = 16.0;
pub const SHELF_MAX_COVER_H: f32 = 300.0;
pub const GRID_GAP_X: f32 = SPACE_16;
pub const GRID_GAP_Y: f32 = SPACE_24;

pub const PANEL_PAD_X: f32 = 22.0;
pub const PANEL_PAD_TOP: f32 = 18.0;
pub const PANEL_PAD_BOTTOM: f32 = 8.0;
pub const PANEL_GAP: f32 = 10.0;
pub const PANEL_ROW_PAD_Y: f32 = 12.0;

pub const STRIP_GAP: f32 = 14.0;
pub const CAPSULE_RATIO: f32 = 215.0 / 460.0;
pub const CAPSULE_MIN_W: f32 = 210.0;
pub const SHOT_RATIO: f32 = 9.0 / 16.0;
pub const ROW_ART_W: f32 = 92.0;
pub const SEARCH_FIELD_W: f32 = 232.0;
pub const BACK_PILL_TOP: f32 = PAGE_TOP;
pub const INFO_CHIP_H: f32 = 30.0;
pub const PAGER_DOT_W: f32 = 18.0;
pub const PAGER_DOT_ACTIVE_W: f32 = 28.0;
pub const PAGER_DOT_H: f32 = 3.0;
pub const PAGER_DOT_GAP: f32 = 5.0;
pub const HERO_COPY_MAX_W: f32 = 440.0;
pub const READ_MAX_W: f32 = 640.0;
pub const SHELF_ROOM_X: f32 = PAGE_X;
pub const SHELF_EDGE_FADE: f32 = SPACE_8;
pub const SHELF_PAGE_FADE: f32 = SPACE_32;
pub const SHELF_ROOM_TOP: f32 = SPACE_24;
pub const SHELF_ROOM_BOTTOM: f32 = PAGE_BOTTOM;

pub const SCROLLBAR_W: f32 = 4.0;
pub const SCROLLBAR_HOVER_W: f32 = 6.0;
pub const SCROLLBAR_MIN_THUMB: f32 = 28.0;

pub const PRESS_SCALE: f32 = 0.97;
pub const ROW_PRESS_SCALE: f32 = 0.985;
pub const DISABLED_ALPHA: f32 = 0.4;

pub const MOTION_IN: Spring = Spring::new(0.16, 0.0);
pub const MOTION_OUT: Spring = Spring::new(0.10, 0.0);
pub const MOTION_PAIR: SpringPair = SpringPair::new(MOTION_IN, MOTION_OUT);
pub const MOTION_FLIGHT: Spring = Spring::new(0.30, 0.0);
pub const MOTION_HOVER: Spring = Spring::new(0.12, 0.0);
pub const MOTION_ART_FADE: Spring = Spring::new(0.45, 0.0);
pub const MOTION_INTRO: Spring = MOTION_IN;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IntroBeat {
    pub start: f32,
    pub secs: f32,
}

impl IntroBeat {
    pub const fn new(start: f32, secs: f32) -> Self {
        Self { start, secs }
    }

    pub const fn end(self) -> f32 {
        self.start + self.secs
    }

    pub fn progress(self, elapsed: f32) -> f32 {
        intro_ease(elapsed - self.start, self.secs)
    }
}

pub struct IntroTimeline {
    pub bars_in: IntroBeat,
    pub bar_stagger: f32,
    pub drift_in: IntroBeat,
    pub drift_period: f32,
    pub flight: IntroBeat,
    pub reveal: IntroBeat,
    pub hold_secs: f32,
    pub reduced: IntroBeat,
}

pub const INTRO_TIMELINE: IntroTimeline = IntroTimeline {
    bars_in: IntroBeat::new(0.0, 0.12),
    bar_stagger: 0.02,
    drift_in: IntroBeat::new(0.0, 0.14),
    drift_period: 1.44,
    flight: IntroBeat::new(0.16, 0.14),
    reveal: IntroBeat::new(0.30, 0.20),
    hold_secs: 1.5,
    reduced: IntroBeat::new(0.0, 0.12),
};

pub const INTRO_TOTAL_SECS: f32 = INTRO_TIMELINE.reveal.end();
pub const INTRO_HOLD_SECS: f32 = INTRO_TIMELINE.hold_secs;
pub const INTRO_FRAME_SECS: f64 = 1.0 / 60.0;
pub const INTRO_MARK_SIZE: f32 = 168.0;
pub const INTRO_BAR_ENTRY_X: [f32; 3] = [-28.0, 32.0, -24.0];
pub const INTRO_BAR_DRIFT_X: f32 = 11.0;
pub const INTRO_MARK_DRIFT: [f32; 2] = [8.0, 5.0];
pub const INTRO_MARK_FLIGHT: [f32; 2] = [-156.0, -88.0];
pub const INTRO_MARK_END_SCALE: f32 = 0.46;

pub fn intro_ease(elapsed: f32, secs: f32) -> f32 {
    if elapsed <= 0.0 || elapsed.is_nan() {
        return 0.0;
    }
    if elapsed >= secs - 1e-6 {
        return 1.0;
    }
    let spring = Spring::new(secs, 0.0);
    let end = spring.sample(0.0, 0.0, 1.0, secs).0;
    spring.sample(0.0, 0.0, 1.0, elapsed).0 / end
}
pub const STAGGER_STEP: f32 = 0.03;
pub const ACTIVITY_PERIOD: f32 = 1.2;

pub const OT_UI: &str = "'calt' 1, 'tnum' 1";
pub const OT_MONO: &str = "'tnum' 1, 'zero' 1";

fn text(size: f32, weight: f32) -> TextStyle {
    TextStyle::new(scaled(size), weight)
}

pub fn ui_font(size: f32, weight: f32) -> TextStyle {
    TextStyle::new(size, weight)
        .features(OT_UI)
        .variations("'ROND' 40")
}

fn sans(size: f32, weight: f32) -> TextStyle {
    ui_font(scaled(size), weight)
}

fn display(size: f32, weight: f32) -> TextStyle {
    text(size, weight)
        .features(OT_UI)
        .family(Family::Named(DISPLAY_FAMILY))
}

fn mono(size: f32, weight: f32) -> TextStyle {
    text(size, weight).mono().features(OT_MONO)
}

pub fn type_display() -> TextStyle {
    let s = display(44.0, 600.0).letter_spacing(-0.02);
    s.lh(s.size * 1.05)
}

pub fn type_page_title() -> TextStyle {
    sans(24.0, 600.0).letter_spacing(-0.02)
}

pub fn type_room_title() -> TextStyle {
    display(ROOM_TITLE_SIZE, 600.0).letter_spacing(-0.02)
}

pub fn type_page_title_compact() -> TextStyle {
    sans(18.0, 600.0).letter_spacing(-0.015)
}

pub fn type_title() -> TextStyle {
    sans(17.0, 600.0).letter_spacing(-0.015)
}

pub fn type_dialog_title() -> TextStyle {
    sans(15.0, 600.0).letter_spacing(-0.015)
}

pub fn type_metric() -> TextStyle {
    let s = sans(36.0, 500.0);
    s.lh(s.size)
}

pub fn type_metric_unit() -> TextStyle {
    sans(13.0, 400.0)
}

pub fn type_metric_compact() -> TextStyle {
    let s = sans(28.0, 500.0);
    s.lh(s.size)
}

pub fn type_metric_list() -> TextStyle {
    sans(28.0, 500.0).lh(scaled(DEVICE_FIGURE_LH))
}

pub fn type_metric_list_unit() -> TextStyle {
    sans(12.0, 400.0)
}

pub fn type_panel_title() -> TextStyle {
    sans(14.0, 600.0).letter_spacing(-0.015)
}

pub fn type_section() -> TextStyle {
    sans(ROOM_SECTION_SIZE, 600.0)
        .letter_spacing(0.08)
        .lh(scaled(15.0))
}

pub fn type_row_title() -> TextStyle {
    sans(13.0, 600.0)
}

pub fn type_body() -> TextStyle {
    sans(13.0, 400.0)
}

pub fn type_chat_body() -> TextStyle {
    sans(16.0, 400.0).lh(scaled(22.0))
}

pub fn type_chat_name() -> TextStyle {
    sans(16.0, 500.0)
}

pub fn type_body_on_art() -> TextStyle {
    sans(13.0, 400.0)
}

pub fn type_read() -> TextStyle {
    let s = sans(13.0, 400.0);
    s.lh(s.size * 1.55)
}

pub fn type_control() -> TextStyle {
    sans(13.0, 500.0)
}

pub fn type_pitch() -> TextStyle {
    let s = sans(14.0, 400.0);
    s.lh(s.size * 1.45)
}

pub fn type_hero_meta() -> TextStyle {
    sans(12.0, 400.0)
}

pub fn type_control_hero() -> TextStyle {
    sans(14.0, 500.0)
}

pub fn type_menu() -> TextStyle {
    sans(13.0, 500.0)
}

pub fn type_label() -> TextStyle {
    sans(12.0, 500.0)
}

pub fn type_detail() -> TextStyle {
    sans(12.0, 400.0)
}

pub fn type_tag() -> TextStyle {
    sans(12.0, 500.0)
}

pub fn type_count() -> TextStyle {
    sans(12.0, 500.0)
}

pub fn type_device_name() -> TextStyle {
    let s = display(32.0, 600.0).letter_spacing(-0.02);
    s.lh(s.size * 1.1)
}

pub fn type_tooltip() -> TextStyle {
    sans(12.0, 500.0)
}

pub fn type_mono() -> TextStyle {
    mono(12.0, 400.0)
}

pub fn type_tabular(style: TextStyle) -> TextStyle {
    TextStyle {
        family: Family::Sans,
        variations: "'ROND' 40",
        features: OT_UI,
        ..style
    }
}

pub const FOLDER_COLOR_IDS: [&str; 8] = [
    "gray", "red", "orange", "yellow", "green", "teal", "blue", "pink",
];

pub fn normalize_folder_color(color: Option<&str>) -> &'static str {
    match color {
        Some("red") => "red",
        Some("orange") => "orange",
        Some("yellow") => "yellow",
        Some("green") => "green",
        Some("teal") => "teal",
        Some("blue") => "blue",
        Some("pink") => "pink",
        _ => "gray",
    }
}

pub fn folder_color_rgb(color: &str) -> (u8, u8, u8) {
    match color {
        "red" => (255, 69, 58),
        "orange" => (255, 159, 10),
        "yellow" => (255, 214, 10),
        "green" => (48, 209, 88),
        "teal" => (64, 200, 224),
        "blue" => (10, 132, 255),
        "pink" => (255, 55, 95),
        _ => (142, 142, 147),
    }
}

pub fn folder_color_swatch(color: &str, alpha: f32) -> Color {
    let (r, g, b) = folder_color_rgb(color);
    srgb(r, g, b, alpha)
}

pub fn folder_color_mix_black(color: &str, pct: f32) -> Color {
    let (r, g, b) = folder_color_rgb(color);
    let k = pct.clamp(0.0, 1.0);
    srgb(
        (r as f32 * k).round() as u8,
        (g as f32 * k).round() as u8,
        (b as f32 * k).round() as u8,
        1.0,
    )
}

pub fn folder_color_label(color: &str) -> &'static str {
    match color {
        "red" => "Red",
        "orange" => "Orange",
        "yellow" => "Yellow",
        "green" => "Green",
        "teal" => "Teal",
        "blue" => "Blue",
        "pink" => "Pink",
        _ => "Gray",
    }
}

pub fn avatar_fill(seed: &str) -> Color {
    let mut h = 2166136261u32;
    for b in seed.bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(16777619);
    }
    let greys = [0x2a2a2a, 0x333333, 0x3a3a3a];
    hex(greys[(h as usize) % greys.len()], 1.0)
}

pub fn app_icon_fill() -> Color {
    control_fill()
}

pub fn pill_pad_x(height: f32, base_pad: f32) -> f32 {
    let r = height / 2.0;
    base_pad + r * (1.0 - std::f32::consts::PI / 4.0) * 0.5
}

pub fn control_pad_icon_side(text_pad: f32) -> f32 {
    (text_pad * CONTROL_ICON_SIDE_PAD_RATIO).round()
}

pub fn control_sides_pad(text_pad: f32, leading_icon: bool, trailing_icon: bool) -> (f32, f32) {
    let icon_pad = control_pad_icon_side(text_pad);
    match (leading_icon, trailing_icon) {
        (false, false) => (text_pad, text_pad),
        (true, false) => (icon_pad, text_pad),
        (false, true) => (text_pad, icon_pad),
        (true, true) => (icon_pad, icon_pad),
    }
}

pub const BG_VOID: u32 = 0x000000;
pub const FG_PURE: Color = Color::WHITE;
pub const FG: Color = Color {
    r: 0.8879231,
    g: 0.8962694,
    b: 0.9130987,
    a: 1.0,
};
pub const PRIMARY_FG: Color = Color::BLACK;

pub fn fg_muted() -> Color {
    fg_secondary()
}

pub fn fg_faint() -> Color {
    fg_tertiary()
}

pub fn accent_hover() -> Color {
    accent_top()
}

pub fn accent_fill() -> Color {
    accent().alpha(0.14)
}

pub fn accent_border() -> Color {
    accent().alpha(0.34)
}

pub fn info() -> Color {
    accent()
}

pub fn good() -> Color {
    hex(0x3ad992, 1.0)
}

pub fn good_fill() -> Color {
    good().alpha(0.14)
}

pub fn good_border() -> Color {
    good().alpha(0.34)
}

pub fn voice_speaking() -> Color {
    hex(0x2ee88d, 1.0)
}

pub fn warn() -> Color {
    hex(0xfbc24e, 1.0)
}

pub fn warn_fill() -> Color {
    warn().alpha(0.14)
}

pub fn warn_border() -> Color {
    warn().alpha(0.34)
}

pub fn bad() -> Color {
    hex(0xff7575, 1.0)
}

pub fn recording() -> Color {
    hex(0xff5c77, 1.0)
}

pub fn recording_fill() -> Color {
    recording().alpha(0.16)
}

pub fn recording_border() -> Color {
    recording().alpha(0.38)
}

pub fn streaming() -> Color {
    hex(0xb89eff, 1.0)
}

pub fn glass_control_fill() -> Color {
    BG.alpha(0.54)
}

pub fn glass_panel_fill() -> Color {
    BG.alpha(0.76)
}

pub fn glass_plate_fill() -> Color {
    BG.alpha(0.74)
}

pub fn glass_still_control_fill() -> Color {
    if black_theme() { BG } else { raised() }
}

pub fn glass_still_panel_fill() -> Color {
    if black_theme() { BG } else { raised() }
}

pub fn glass_rim_top() -> Color {
    FG_PURE.alpha(0.20)
}

pub fn glass_rim_bottom() -> Color {
    FG_PURE.alpha(0.09)
}

pub fn glass_rim() -> Color {
    FG_PURE.alpha(0.14)
}

pub fn card_border() -> Color {
    FG_PURE.alpha(0.12)
}

pub fn control_border() -> Color {
    FG_PURE.alpha(0.15)
}

pub fn border_elevated() -> Color {
    FG_PURE.alpha(0.20)
}

pub fn border_strong() -> Color {
    if black_theme() {
        FG_PURE.alpha(0.24)
    } else {
        hairline_strong()
    }
}

pub fn float_line() -> Color {
    FG_PURE.alpha(0.06)
}

pub fn surface_recessed() -> Color {
    BG
}

pub fn surface_card() -> Color {
    raised()
}

pub fn surface_elevated() -> Color {
    raised()
}

pub fn surface_elevated_hi() -> Color {
    raised_hover()
}

pub fn surface_control() -> Color {
    raised()
}

pub fn surface_sidebar() -> Color {
    BG
}

pub fn art_surface_fill() -> Color {
    BG
}

pub fn subtle_fill() -> Color {
    FG_PURE.alpha(0.045)
}

pub fn danger_fill() -> Color {
    bad().alpha(0.14)
}

pub fn danger_press_fill() -> Color {
    bad().alpha(0.32)
}

pub fn danger_border() -> Color {
    bad().alpha(0.36)
}

pub fn danger_armed_hover_fill() -> Color {
    BG.alpha(0.10)
}

pub fn danger_armed_press_fill() -> Color {
    BG.alpha(0.18)
}

pub const BTN_H: f32 = 32.0;
pub const BTN_H_COMPACT: f32 = 28.0;
pub const BTN_PAD_X: f32 = 14.0;
pub const BTN_PAD_X_COMPACT: f32 = 12.0;
pub const BTN_GAP: f32 = 6.0;
pub const ICON_BTN_SIZE: f32 = 32.0;
pub const ICON_BTN_SIZE_COMPACT: f32 = 28.0;
pub const SEARCH_FIELD_H: f32 = 34.0;
pub const SWITCH_COMPACT_W: f32 = 38.0;
pub const SWITCH_COMPACT_H: f32 = 22.0;
pub const SWITCH_COMPACT_HIT_H: f32 = 24.0;
pub const SWITCH_COMPACT_KNOB: f32 = 18.0;
pub const MODAL_DEFAULT_MAX_W: f32 = 520.0;
pub const CHIP_H: f32 = 28.0;
pub const CHIP_GAP: f32 = 6.0;
pub const CARD_PAD_X: f32 = 20.0;
pub const CARD_PAD_Y: f32 = 16.0;
pub const CARD_GAP: f32 = 12.0;
pub const SECTION_HEAD_MIN_H: f32 = 24.0;
pub const SECTION_HEAD_GAP: f32 = 6.0;
pub const ROW_INNER_MIN_H: f32 = 36.0;
pub const ROW_PAD_X: f32 = 18.0;
pub const ROW_CONTROL_GAP: f32 = 8.0;
pub const PAGE_GAP: f32 = 16.0;
pub const PAGE_TITLE_GAP: f32 = 12.0;
pub const PANEL_GUTTER: f32 = 10.0;
pub const MENU_ROW_MIN_H: f32 = 34.0;
pub const MENU_SURFACE_PAD: f32 = 6.0;
pub const MENU_SURFACE_GAP: f32 = 2.0;
pub const RADIUS_CARD: f32 = 14.0;
pub const RADIUS_PANEL: f32 = 18.0;
pub const RADIUS_SHEET: f32 = 24.0;
pub const PAGE_GUTTER: f32 = 24.0;
pub const TITLEBAR_HEIGHT: f32 = 52.0;
pub const SETTINGS_ROW_MIN_H: f32 = 36.0;
pub const GLASS_CONTAINER_SPACING: f32 = 0.0;
pub const EXO_MAX_BACKDROP_BLURS: usize = 16;
pub const SLIDER_THUMB_REST_SCALE: f32 = 0.6;

pub const SPRING_PRESS: Spring = Spring::new(0.075, 0.0);
pub const SPRING_QUICK: Spring = Spring::new(0.10, 0.0);
pub const SPRING_BASE: Spring = Spring::new(0.135, 0.0);
pub const SPRING_SNAPPY: Spring = Spring::new(0.145, 0.0);
pub const SPRING_POPOVER: Spring = Spring::new(0.15, 0.0);
pub const SPRING_MOVE: Spring = Spring::new(0.17, 0.0);
pub const SPRING_SMOOTH: Spring = Spring::new(0.195, 0.0);
pub const SPRING_FLIGHT: Spring = Spring::new(0.23, 0.0);
pub const SPRING_INTRO: Spring = Spring::new(0.25, 0.0);

pub fn app_icon_top() -> Color {
    hex(0x222226, 1.0)
}

pub fn app_icon_mid() -> Color {
    hex(0x0c0c0e, 1.0)
}

pub fn app_icon_bottom() -> Color {
    hex(0x040405, 1.0)
}

pub const OT_UI_NUM: &str = "'calt' 1, 'tnum' 1";

pub fn type_small() -> TextStyle {
    sans(12.0, 450.0)
}

pub fn type_page() -> TextStyle {
    display(26.0, 600.0).letter_spacing(-0.02)
}

pub fn type_first_run() -> TextStyle {
    display(32.0, 600.0).letter_spacing(-0.02)
}

pub fn type_telemetry() -> TextStyle {
    mono(12.0, 500.0)
}

pub fn type_stat_num() -> TextStyle {
    sans(20.0, 600.0)
}

pub const AVATAR_PALETTE_IDS: [&str; 6] = ["blue", "pink", "green", "orange", "red", "teal"];

pub fn avatar_palette_fill(seed: &str) -> Color {
    let mut h = 2166136261u32;
    for b in seed.bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(16777619);
    }
    folder_color_mix_black(
        AVATAR_PALETTE_IDS[(h as usize) % AVATAR_PALETTE_IDS.len()],
        0.22,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::color::srgb_encode;

    fn mono_digit_advances_match(style: TextStyle) {
        let (adv, _, is_mono) = rune::text::ascii_metrics(style).expect("Mona Sans Mono");
        assert!(is_mono);
        let digits: Vec<f32> = (b'0'..=b'9').map(|d| adv[(d - 32) as usize]).collect();
        let first = digits[0];
        for w in digits {
            assert!((w - first).abs() < 0.05, "even digits at {:?}", style);
        }
    }

    fn advance_of(words: &str, style: TextStyle) -> f32 {
        rune::text::measure(words, &[], style, Some(10_000.0)).0
    }

    #[test]
    fn embedded_fonts_resolve_allo_hubot_and_mono_faces() {
        install_embedded_fonts();
        assert_eq!(FONT_FAMILIES, (UI_FAMILY, MONO_FAMILY));
        assert_eq!(UI_FAMILY, "Allo Variable");
        assert_eq!(DISPLAY_FAMILY, "Hubot Sans Expanded");
        assert_eq!(MONO_FAMILY, "Mona Sans Mono");
        let _guard = rune::text::with_fonts(FONTS, FONT_FAMILIES);
        let (ui_adv, _, ui_mono) =
            rune::text::ascii_metrics(TextStyle::new(14.0, 400.0)).expect("Allo regular");
        assert!(!ui_mono, "the interface face is proportional");
        let narrow = ui_adv[(b'i' - 32) as usize];
        let wide = ui_adv[(b'W' - 32) as usize];
        assert!(wide > narrow * 1.8, "Allo's i {narrow} and W {wide}");
        mono_digit_advances_match(TextStyle::new(14.0, 400.0).mono());
        mono_digit_advances_match(TextStyle::new(14.0, 500.0).mono());
        let title = advance_of("Exo", type_display());
        let plain = advance_of("Exo", TextStyle::new(type_display().size, 600.0));
        assert!(
            title > plain * 1.12,
            "the expanded cut sets titles wider: {title} vs {plain}"
        );
        let sans_bold =
            rune::text::primary_extents(TextStyle::new(14.0, 600.0)).expect("weight 600");
        assert!(sans_bold.0 > 0.0);
    }

    #[test]
    fn allo_raster_preserves_weight_roundness_and_italic_emphasis() {
        use crate::proof::{Proof, settle};

        let mut proof = Proof::new();
        let mut draw = |style: TextStyle| {
            let mut rt = Proof::runtime(
                style,
                |font, _| {
                    rune::el()
                        .w_full()
                        .h_full()
                        .fill(BG)
                        .center()
                        .child(rune::text("Hgyp").font(*font).color(fg()))
                },
                (160.0, 80.0),
                1.0,
            );
            settle(&mut rt);
            proof.render(&mut rt, (160, 80))
        };
        let regular = ui_font(40.0, 400.0);
        let upright = draw(regular);
        let coverage = |pixels: &[u8]| {
            pixels
                .as_chunks::<4>()
                .0
                .iter()
                .map(|p| u64::from(p[0]))
                .sum::<u64>()
        };
        let mut previous = coverage(&upright);
        for weight in [500.0, 600.0, 700.0] {
            let current = coverage(&draw(ui_font(40.0, weight)));
            assert!(
                current > previous,
                "wght {weight} should put more ink on screen"
            );
            previous = current;
        }
        assert!(
            draw(regular.italic()) != upright,
            "synthetic oblique should change the glyphs"
        );
        assert!(
            draw(regular.variations("'ROND' 0")) != upright,
            "ROND should change the glyphs"
        );
    }

    #[test]
    fn allo_tabular_roles_keep_equal_digit_advances() {
        install_embedded_fonts();
        let _guard = rune::text::with_fonts(FONTS, FONT_FAMILIES);
        for style in [
            type_detail(),
            type_tabular(type_control()),
            type_metric(),
            type_metric_compact(),
            type_metric_list(),
        ] {
            let reference = advance_of("00:00", style);
            for digit in '1'..='9' {
                let sample = format!("{digit}{digit}:{digit}{digit}");
                assert!(
                    (advance_of(&sample, style) - reference).abs() < 0.05,
                    "{sample} moved the timer at {style:?}"
                );
            }
        }
    }
    #[test]
    fn live_numbers_keep_their_columns() {
        install_embedded_fonts();
        let _guard = rune::text::with_fonts(FONTS, FONT_FAMILIES);
        let numbers = type_tabular(type_control());
        let digit = advance_of("0", numbers);
        let short = advance_of("8.2 MB/s", numbers);
        let long = advance_of("38.0 MB/s", numbers);
        assert!(
            ((long - short) - digit).abs() < 0.05,
            "one extra digit is one column: {short} to {long} at {digit}"
        );
        let speed = advance_of("128.4 MB/s", numbers);
        let slow = advance_of("0.9 MB/s", numbers);
        assert!(
            ((speed - slow) - 2.0 * digit).abs() < 0.05,
            "a right-aligned download column keeps its unit still: {slow} to {speed}"
        );
    }

    #[test]
    fn colour_tokens_are_the_stage_values() {
        crate::set_theme_id("silver");
        let enc = |c: Color| [c.r, c.g, c.b].map(|v| (srgb_encode(v) * 255.0).round() as u8);
        assert_eq!(enc(BG), [0, 0, 0]);
        assert_eq!(enc(fg()), [0xed, 0xef, 0xf3]);
        assert_eq!(enc(raised()), [0x10; 3]);
        assert_eq!(enc(control_fill()), [0x10; 3]);
        assert_eq!(enc(switch_off_fill()), [0, 0, 0]);
        assert_eq!(enc(switch_off_knob()), [0x5a, 0x5e, 0x66]);
        assert_eq!(enc(switch_on_fill()), [0xc9, 0xcd, 0xd3]);
        assert_eq!(enc(switch_on_knob()), enc(on_accent()));
        assert_eq!(enc(silver_top()), [0xf4, 0xf5, 0xf7]);
        assert_eq!(enc(silver_bottom()), [0xc9, 0xcd, 0xd3]);
        assert_eq!(enc(focus_ring_color()), [0xc9, 0xcd, 0xd3]);
        assert_eq!(enc(fg_secondary()), [0x8b, 0x90, 0x99]);
        assert_eq!(enc(fg_disabled()), [0x5a, 0x5e, 0x66]);
        assert_eq!(enc(hairline()), [0x20; 3]);
        assert_eq!(hairline().a, 1.0);
        assert_eq!(smoke_tint().a, 1.0);
        assert_eq!(enc(smoke_tint()), [0x10; 3]);
        assert_eq!(bar_fill().a, 1.0);
        assert_eq!(enc(on_accent()), [0x0a, 0x0a, 0x0a]);
        assert_eq!(BG.a, 1.0);
        assert!(enc(control_hover())[0] > enc(control_fill())[0]);
        assert!(enc(control_pressed())[0] >= enc(control_hover())[0]);
        assert!(on_art_hover().a < on_art_pressed().a);
    }

    #[test]
    fn srgb_lut_matches_srgb_decode_bit_for_bit() {
        for v in 0u8..=255 {
            let c = srgb(v, v, v, 0.5);
            let want = srgb_decode(f32::from(v) / 255.0);
            assert_eq!(c.r.to_bits(), want.to_bits(), "channel at {v}");
            assert_eq!(c.g.to_bits(), want.to_bits());
            assert_eq!(c.b.to_bits(), want.to_bits());
            assert_eq!(c.a.to_bits(), 0.5_f32.to_bits());
        }
    }

    #[test]
    fn control_icon_side_pad_ratio() {
        assert_eq!(control_pad_icon_side(16.0), 12.0);
        assert_eq!(control_pad_icon_side(12.0), 9.0);
        assert_eq!(control_pad_icon_side(8.0), 6.0);
        assert_eq!(control_sides_pad(16.0, true, false), (12.0, 16.0));
        assert_eq!(control_sides_pad(16.0, false, true), (16.0, 12.0));
        assert_eq!(control_sides_pad(22.0, true, true), (17.0, 17.0));
        assert_eq!(control_sides_pad(13.0, false, false), (13.0, 13.0));
    }

    #[test]
    fn pill_padding_credits_the_round_ends() {
        for (h, pad) in [
            (CONTROL_H, 14.0),
            (CONTROL_H_COMPACT, 12.0),
            (CONTROL_H_HERO, 18.0),
        ] {
            let got = pill_pad_x(h, pad);
            assert!(got > pad, "{h}: {got}");
            assert!(got < pad + h * 0.5 * (1.0 - std::f32::consts::PI / 4.0) + 1e-4);
        }
        assert!(pill_pad_x(44.0, 14.0) > pill_pad_x(28.0, 14.0));
    }

    #[test]
    fn control_overlays_land_on_the_designed_greys() {
        crate::set_theme(crate::Theme::Silver);
        let enc = |c: Color| [c.r, c.g, c.b].map(|v| (srgb_encode(v) * 255.0).round() as u8);
        assert_eq!(enc(control_hover()), [0x19; 3]);
        assert_eq!(enc(control_pressed()), [0x20; 3]);
        assert_eq!(enc(hover_fill()), [0x10; 3]);
        let art = on_art_fill();
        let white_part = art.a * srgb_encode(art.r);
        assert!((white_part - ON_ART_VEIL).abs() < 1e-4);
        assert!((art.a - (1.0 - ON_ART_BACKDROP * (1.0 - ON_ART_VEIL))).abs() < 1e-6);
    }

    #[test]
    fn type_scale_matches_the_design() {
        let cases = [
            (type_display(), 44.0, 600.0),
            (type_page_title(), 24.0, 600.0),
            (type_page_title_compact(), 18.0, 600.0),
            (type_metric(), 36.0, 500.0),
            (type_metric_unit(), 13.0, 400.0),
            (type_section(), 13.0, 600.0),
            (type_room_title(), 28.0, 600.0),
            (type_row_title(), 13.0, 600.0),
            (type_body(), 13.0, 400.0),
            (type_detail(), 12.0, 400.0),
            (type_metric_list(), 28.0, 500.0),
            (type_metric_list_unit(), 12.0, 400.0),
            (type_device_name(), 32.0, 600.0),
            (type_control(), 13.0, 500.0),
            (type_metric_compact(), 28.0, 500.0),
            (type_panel_title(), 14.0, 600.0),
        ];
        for (style, size, weight) in cases {
            assert_eq!((style.size, style.weight), (size, weight));
            assert!(style.size >= 12.0, "nothing under 12 px");
            assert!([400.0, 500.0, 600.0].contains(&style.weight));
        }
        assert!((type_display().tracking - 44.0 * -0.02).abs() < 1e-3);
        assert_eq!(type_metric().tracking, 0.0);
        assert!((type_section().tracking - ROOM_SECTION_SIZE * 0.08).abs() < 1e-3);
        for numbers in [
            type_metric(),
            type_metric_compact(),
            type_metric_list(),
            type_tabular(type_control()),
        ] {
            assert_eq!(numbers.family, Family::Sans);
            assert_eq!(numbers.features, OT_UI);
            assert_eq!(numbers.variations, "'ROND' 40");
        }
        for title in [type_display(), type_device_name()] {
            assert_eq!(
                title.family,
                Family::Named(DISPLAY_FAMILY),
                "28 px and up is the expanded cut"
            );
            assert!(title.size >= 28.0);
        }
        for small in [type_page_title(), type_body(), type_label()] {
            assert_eq!(small.family, Family::Sans, "under 28 px is Allo");
            assert!(small.size < 28.0);
        }
        for style in [
            type_label(),
            type_tag(),
            type_count(),
            type_tooltip(),
            type_mono(),
        ] {
            assert!(style.size >= 12.0);
        }
    }

    #[test]
    fn motion_is_160_in_100_out_with_no_bounce() {
        assert_eq!(MOTION_IN, Spring::new(0.16, 0.0));
        assert_eq!(MOTION_OUT, Spring::new(0.10, 0.0));
        for spring in [
            MOTION_IN,
            MOTION_OUT,
            MOTION_FLIGHT,
            MOTION_ART_FADE,
            MOTION_INTRO,
        ] {
            assert_eq!(spring, Spring::new(spring.duration, 0.0));
        }
    }

    #[test]
    fn intro_timeline_is_one_ordered_table_that_ends_at_the_total() {
        let tl = &INTRO_TIMELINE;
        const _: () = assert!(INTRO_TOTAL_SECS <= 0.5);
        assert_eq!(INTRO_HOLD_SECS, 1.5);
        assert_eq!(tl.bars_in.start, 0.0);
        assert!(tl.drift_in.start >= tl.bars_in.start);
        assert!(tl.flight.start >= tl.drift_in.end());
        assert!((tl.flight.end() - tl.reveal.start).abs() < 1e-6);
        assert_eq!(tl.reveal.end(), INTRO_TOTAL_SECS);
        assert!(tl.reduced.end() < tl.bars_in.end() + tl.bar_stagger);
        assert!(tl.bar_stagger > 0.0 && tl.bar_stagger < tl.bars_in.secs);
    }

    #[test]
    fn every_beat_eases_from_zero_to_one_and_holds() {
        for beat in [
            INTRO_TIMELINE.bars_in,
            INTRO_TIMELINE.flight,
            INTRO_TIMELINE.reveal,
        ] {
            assert_eq!(beat.progress(beat.start - 0.1), 0.0);
            assert_eq!(beat.progress(beat.end()), 1.0);
            assert_eq!(beat.progress(beat.end() + 5.0), 1.0);
            let mid = beat.progress(beat.start + beat.secs * 0.5);
            assert!(mid > 0.0 && mid < 1.0, "beat must ease, got {mid}");
        }
    }

    #[test]
    fn icon_stroke_is_a_kit_parameter() {
        assert_eq!(icon_stroke(16.0), 1.75);
        assert_eq!(icon_stroke(20.0), 2.0);
        set_icon_stroke(1.5);
        assert_eq!(icon_stroke(16.0), 1.5);
        set_icon_stroke(ICON_STROKE_AT_16);
        assert_eq!(icon_stroke(14.0), 1.75);
    }
}
