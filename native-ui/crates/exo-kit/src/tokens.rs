use rune::color::srgb_decode;
use rune::{Color, Spring, SpringPair, TextStyle};
use std::cell::Cell;
use std::sync::LazyLock;

static SRGB_LUT: LazyLock<[f32; 256]> =
    LazyLock::new(|| std::array::from_fn(|i| srgb_decode(i as f32 / 255.0)));

pub const KATAGAMI_SANS_FONT: &[u8] = include_bytes!("../assets/fonts/KatagamiSans-Variable.ttf");
pub const KATAGAMI_SANS_ITALIC_FONT: &[u8] =
    include_bytes!("../assets/fonts/KatagamiSans-Italic-Variable.ttf");
pub const KATAGAMI_MONO_FONT: &[u8] = include_bytes!("../assets/fonts/KatagamiMono-Variable.ttf");
pub const KATAGAMI_MONO_ITALIC_FONT: &[u8] =
    include_bytes!("../assets/fonts/KatagamiMono-Italic-Variable.ttf");

pub const FONTS: &[&[u8]] = &[
    KATAGAMI_SANS_FONT,
    KATAGAMI_SANS_ITALIC_FONT,
    KATAGAMI_MONO_FONT,
    KATAGAMI_MONO_ITALIC_FONT,
];
pub const FONT_FAMILIES: (&str, &str) = ("Katagami Sans", "Katagami Mono");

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
    r: 0.0021246,
    g: 0.0021246,
    b: 0.0021246,
    a: 1.0,
};
pub const FG: Color = Color::WHITE;
pub const PRIMARY_FG: Color = Color::BLACK;
pub const TRANSPARENT: Color = Color::TRANSPARENT;

pub fn fg_secondary() -> Color {
    hex(0xa6a6a6, 1.0)
}

pub fn fg_tertiary() -> Color {
    hex(0x8a8a8a, 1.0)
}

pub fn fg_quiet() -> Color {
    hex(0xd8d8d8, 1.0)
}

pub fn chip_ink() -> Color {
    hex(0xdcdcdc, 1.0)
}

pub fn chip_count_on_primary() -> Color {
    hex(0x555555, 1.0)
}

pub fn window_glyph_ink() -> Color {
    hex(0xcfcfcf, 1.0)
}

pub fn fg_on_art() -> Color {
    FG.alpha(0.72)
}

pub fn fg_on_art_faint() -> Color {
    FG.alpha(0.55)
}

pub fn raised() -> Color {
    hex(0x131313, 1.0)
}

pub fn control_fill() -> Color {
    hex(0x1e1e1e, 1.0)
}

pub fn control_fill_raised() -> Color {
    hex(0x222222, 1.0)
}

pub fn control_hover() -> Color {
    FG.alpha(8.0 / 225.0)
}

pub fn control_pressed() -> Color {
    FG.alpha(14.0 / 225.0)
}

pub fn segment_selected() -> Color {
    hex(0x3a3a3a, 1.0)
}

pub fn segment_selected_on_glass() -> Color {
    FG.alpha(0.21)
}

pub const ON_ART_BACKDROP: f32 = 0.36;
pub const ON_ART_VEIL: f32 = 0.08;
pub const ON_ART_SELECTED_BACKDROP: f32 = 0.19;
pub const ON_ART_SELECTED_VEIL: f32 = 0.31;
pub const SMOKE_BACKDROP: f32 = 0.18;
pub const HEADER_BACKDROP: f32 = 0.38;

pub fn on_art_veil() -> Color {
    FG.alpha(ON_ART_VEIL)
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
    FG.alpha(0.068)
}

pub fn on_art_pressed() -> Color {
    FG.alpha(0.09)
}

pub fn bar_fill() -> Color {
    FG.alpha(0.075)
}
pub fn bar_still() -> Color {
    hex(0x1a1a1a, 1.0)
}

pub fn smoke_tint() -> Color {
    srgb(30, 30, 30, 0.70)
}

pub fn smoke_still() -> Color {
    hex(0x151515, 0.97)
}

pub fn header_still() -> Color {
    hex(0x0c0c0c, 0.97)
}

pub fn on_art_still() -> Color {
    hex(0x2a2a2a, 1.0)
}

pub fn header_glass_tint() -> Color {
    srgb(10, 10, 10, 0.72)
}

pub fn panel_tint() -> Color {
    FG.alpha(0.07)
}

pub fn panel_still() -> Color {
    hex(0x1c1c1c, 0.94)
}

pub fn panel_highlight() -> Color {
    FG.alpha(0.10)
}

pub fn quiet_on_glass() -> Color {
    FG.alpha(0.10)
}

pub fn chip_on_glass() -> Color {
    FG.alpha(0.08)
}

pub fn hover_fill() -> Color {
    FG.alpha(0.08)
}

pub fn pressed_fill() -> Color {
    FG.alpha(0.12)
}

pub fn row_hover_on_art() -> Color {
    srgb(ROW_ART_LIMIT, ROW_ART_LIMIT, ROW_ART_LIMIT, 0.70)
}

pub fn row_press_on_art() -> Color {
    srgb(ROW_ART_LIMIT, ROW_ART_LIMIT, ROW_ART_LIMIT, 0.90)
}

pub fn row_hover_on_panel() -> Color {
    srgb(ROW_PANEL_LIMIT, ROW_PANEL_LIMIT, ROW_PANEL_LIMIT, 0.50)
}

pub fn row_press_on_panel() -> Color {
    srgb(ROW_PANEL_LIMIT, ROW_PANEL_LIMIT, ROW_PANEL_LIMIT, 0.80)
}

pub fn selected_fill() -> Color {
    FG.alpha(0.09)
}

pub fn selected_fill_raised() -> Color {
    FG.alpha(15.0 / 236.0)
}

pub fn placeholder_fill() -> Color {
    FG.alpha(0.06)
}

pub fn hairline() -> Color {
    FG.alpha(0.07)
}

pub fn hairline_strong() -> Color {
    FG.alpha(0.10)
}

pub fn track_fill() -> Color {
    FG.alpha(0.14)
}

pub fn tag_fill() -> Color {
    FG.alpha(0.14)
}

pub fn info_chip_fill() -> Color {
    FG.alpha(0.08)
}

pub fn pager_dot_fill() -> Color {
    FG.alpha(0.28)
}

pub fn fg_on_art_body() -> Color {
    FG.alpha(0.84)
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
    hex(0x2e2e2e, 1.0)
}

pub fn switch_off_knob() -> Color {
    fg_tertiary()
}

pub fn switch_on_knob() -> Color {
    raised()
}

pub fn scrim_fill() -> Color {
    srgb(4, 4, 4, 0.62)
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
    FG.alpha(0.06)
}

pub fn top_highlight() -> Color {
    FG.alpha(0.08)
}

pub fn scrollbar_thumb_fill() -> Color {
    FG.alpha(0.18)
}

pub fn scrollbar_thumb_hover_fill() -> Color {
    FG.alpha(0.34)
}

pub fn primary_hover_fill() -> Color {
    BG.alpha(0.10)
}

pub fn primary_press_fill() -> Color {
    BG.alpha(0.18)
}

pub fn good() -> Color {
    hex(0x3ddc97, 1.0)
}

pub fn warn() -> Color {
    hex(0xf5a524, 1.0)
}

pub fn bad() -> Color {
    hex(0xff5c5c, 1.0)
}

pub fn recording() -> Color {
    bad()
}

pub fn voice_speaking() -> Color {
    good()
}

pub fn status_offline() -> Color {
    hex(0x5a5a5a, 1.0)
}

pub fn palette_tile_fill() -> Color {
    FG.alpha(0.08)
}
pub fn danger_hover_fill() -> Color {
    bad().alpha(0.10)
}

pub fn focus_ring_color() -> Color {
    FG
}

pub fn focus_ring_contrast() -> Color {
    BG
}

pub fn art_ring() -> Color {
    FG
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
    FG
}

pub fn md_code_comment() -> Color {
    hex(0x808080, 1.0)
}

pub fn md_mention_bg() -> Color {
    FG.alpha(0.10)
}

pub fn md_mention_fg() -> Color {
    FG
}

pub fn md_link_fg() -> Color {
    FG
}

pub fn md_link_underline() -> Color {
    FG.alpha(0.30)
}

pub fn md_spoiler_hidden_bg() -> Color {
    hex(0x2a2a2a, 1.0)
}

pub fn md_quote_bar() -> Color {
    hex(0x3a3a3a, 1.0)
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
pub const RADIUS_FIELD: f32 = 12.0;
pub const RADIUS_MENU_ROW: f32 = 10.0;
pub const RADIUS_SMALL: f32 = 8.0;
pub const RADIUS_TAG: f32 = 6.0;

pub const TOP_BAR_H: f32 = 60.0;
pub const TOP_BAR_CAPSULE_H: f32 = 36.0;
pub const TOP_BAR_CAPSULE_Y: f32 = (TOP_BAR_H - TOP_BAR_CAPSULE_H) * 0.5;
pub const TOP_BAR_X: f32 = 14.0;
pub const PAGE_X: f32 = 40.0;
pub const PAGE_TOP: f32 = 88.0;
pub const PAGE_BOTTOM: f32 = 36.0;
pub const SECTION_GAP: f32 = 52.0;
pub const COLUMN_GAP: f32 = 56.0;
pub const CONTROL_GAP: f32 = 8.0;
pub const LABEL_VALUE_GAP: f32 = 10.0;
pub const SECTION_HEAD_PAD: f32 = 12.0;
pub const SECTION_HEAD_TO_ROWS: f32 = 4.0;
pub const SECTION_STATUS_GAP: f32 = 4.0;
pub const ROW_PAD_Y: f32 = 15.0;
pub const ROW_MIN_H: f32 = 58.0;
pub const ROW_GAP: f32 = 24.0;
pub const PASSIVE_VALUE_GAP: f32 = 14.0;
pub const LIST_ROW_PAD_X: f32 = 12.0;
pub const LIST_ROW_H: f32 = 40.0;
pub const STACK_GAP: f32 = 24.0;
pub const INSET_X: f32 = 20.0;
pub const INSET_Y: f32 = 16.0;
pub const INSET_GAP: f32 = 12.0;
pub const GAP: f32 = 10.0;
pub const CHIP_PAD_X: f32 = 15.0;
pub const CHIP_MIN_W: f32 = 48.0;
pub const SETTINGS_SHEET_W: f32 = 1000.0;
pub const SETTINGS_SHEET_H: f32 = 740.0;
pub const SETTINGS_SHEET_TOP: f32 = 76.0;
pub const SETTINGS_SHEET_BOTTOM: f32 = 36.0;
pub const SETTINGS_SHEET_SIDE: f32 = 60.0;
pub const SETTINGS_NAV_H: f32 = 40.0;
pub const SETTINGS_SEARCH_H: f32 = 38.0;
pub const SETTINGS_FIELD_W: f32 = 280.0;
pub const SETTINGS_FIELD_COMPACT_W: f32 = 180.0;
pub const SETTINGS_HOURS_FIELD_W: f32 = 120.0;
pub const ACCOUNT_SHEET_W: f32 = 480.0;
pub const QR_TILE: f32 = 160.0;
pub const CAPTURE_MENU_W: f32 = 264.0;
pub const NOTICE_W: f32 = 340.0;
pub const NOTICE_AVATAR: f32 = 32.0;
pub const SHEET_HEAD_X: f32 = 28.0;
pub const SHEET_HEAD_TOP: f32 = 24.0;
pub const SHEET_HEAD_BOTTOM: f32 = 12.0;
pub const SHEET_BODY_PAD_Y: f32 = 8.0;
pub const SHEET_SECTION_GAP: f32 = 30.0;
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
pub const SETTINGS_CONTENT_PAD_END: f32 = 36.0;
pub const SETTINGS_SIDEBAR_W: f32 = 252.0;
pub const SETTINGS_CONTENT_PAD_X: f32 = 30.0;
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
pub const PRIMARY_HERO_PAD_X: f32 = 44.0;
pub const PRIMARY_STORE_PAD_X: f32 = 36.0;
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

pub const ROW_PAD_Y_OPEN: f32 = 16.0;
pub const ROW_MIN_H_OPEN: f32 = 51.0;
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

pub const MENU_ROW_H: f32 = 34.0;
pub const MENU_ROW_PAD_X: f32 = 10.0;
pub const MENU_ROW_GAP: f32 = 11.0;
pub const MENU_PAD: f32 = 6.0;
pub const DISCORD_MENU_PAD: f32 = 9.0;
pub const DISCORD_MENU_SEPARATOR_H: f32 = 17.0;
pub const POPOVER_PAD: f32 = 8.0;
pub const TOOLS_W: f32 = 186.0;
pub const TOOLS_RECORDING_W: f32 = 250.0;
pub const VOLUME_POPOVER_W: f32 = 216.0;
pub const VOLUME_POPOVER_SLIDER_W: f32 = 124.0;
pub const TOOLTIP_H: f32 = 30.0;
pub const TOAST_H: f32 = 46.0;
pub const PENDING_BAR_H: f32 = 52.0;
pub const PALETTE_QUERY_H: f32 = 50.0;
pub const PALETTE_W: f32 = 560.0;
pub const PALETTE_DETAIL_SHARE: f32 = 0.4;
pub const CHIP_STRIP_FADE: f32 = 24.0;
pub const PALETTE_MAX_H: f32 = 560.0;
pub const PALETTE_TOP_GAP: f32 = 36.0;
pub const PALETTE_TILE: f32 = 24.0;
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

pub const DETAIL_TOP: f32 = 76.0;
pub const DETAIL_BAND_TOP: f32 = 22.0;
pub const DETAIL_BAND_GAP: f32 = 40.0;
pub const DETAIL_BAND_STACK_GAP: f32 = 18.0;
pub const DETAIL_BAND_PAD: f32 = 22.0;
pub const DETAIL_NAME_MIN_W: f32 = 320.0;
pub const DETAIL_TITLE_LINES: usize = 2;
pub const DETAIL_BOTTOM: f32 = 40.0;
pub const DETAIL_PENDING_CLEARANCE: f32 = 56.0;
pub const DETAIL_SECTIONS_TOP: f32 = 28.0;
pub const DETAIL_SECTION_GAP: f32 = 40.0;
pub const DETAIL_COLUMN_GAP: f32 = 56.0;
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
pub const COVER_LIFT: f32 = 12.0;
pub const COVER_LIFT_SCALE: f32 = 1.04;
pub const COVER_GRID_SCALE: f32 = 1.045;
pub const SHELF_GAP: f32 = 16.0;
pub const SHELF_MAX_COVER_H: f32 = 300.0;
pub const GRID_GAP_X: f32 = 18.0;
pub const GRID_GAP_Y: f32 = 24.0;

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
pub const BACK_PILL_TOP: f32 = 72.0;
pub const INFO_CHIP_H: f32 = 30.0;
pub const PAGER_DOT_W: f32 = 18.0;
pub const PAGER_DOT_ACTIVE_W: f32 = 28.0;
pub const PAGER_DOT_H: f32 = 3.0;
pub const PAGER_DOT_GAP: f32 = 5.0;
pub const HERO_COPY_MAX_W: f32 = 440.0;
pub const READ_MAX_W: f32 = 640.0;
pub const SHELF_ROOM_X: f32 = 14.0;
pub const SHELF_EDGE_FADE: f32 = 8.0;
pub const SHELF_PAGE_FADE: f32 = 36.0;
pub const SHELF_ROOM_TOP: f32 = 20.0;
pub const SHELF_ROOM_BOTTOM: f32 = 40.0;

pub const SCROLLBAR_W: f32 = 4.0;
pub const SCROLLBAR_HOVER_W: f32 = 6.0;
pub const SCROLLBAR_MIN_THUMB: f32 = 28.0;

pub const EXO_MAX_BACKDROP_BLURS: usize = 16;
pub const PRESS_SCALE: f32 = 0.97;
pub const ROW_PRESS_SCALE: f32 = 0.985;
pub const DISABLED_ALPHA: f32 = 0.4;

pub const MOTION_IN: Spring = Spring::new(0.16, 0.0);
pub const MOTION_OUT: Spring = Spring::new(0.10, 0.0);
pub const MOTION_PAIR: SpringPair = SpringPair::new(MOTION_IN, MOTION_OUT);
pub const MOTION_FLIGHT: Spring = Spring::new(0.30, 0.0);
pub const MOTION_ART_FADE: Spring = Spring::new(0.45, 0.0);
pub const MOTION_INTRO: Spring = Spring::new(0.25, 0.0);
pub const STAGGER_STEP: f32 = 0.03;
pub const ACTIVITY_PERIOD: f32 = 1.2;

pub const OT_UI: &str = "'calt' 1, 'tnum' 1";
pub const OT_MONO: &str = "'tnum' 1, 'zero' 1";

fn sans(size: f32, weight: f32) -> TextStyle {
    TextStyle::new(scaled(size), weight).features(OT_UI)
}

pub fn type_display() -> TextStyle {
    let s = sans(54.0, 700.0).letter_spacing(-0.035);
    s.lh(s.size * 1.05)
}

pub fn type_page_title() -> TextStyle {
    sans(30.0, 650.0).letter_spacing(-0.02)
}

pub fn type_page_title_compact() -> TextStyle {
    sans(22.0, 650.0).letter_spacing(-0.02)
}

pub fn type_title() -> TextStyle {
    sans(20.0, 650.0).letter_spacing(-0.015)
}

pub fn type_dialog_title() -> TextStyle {
    sans(17.0, 650.0).letter_spacing(-0.01)
}

pub fn type_metric() -> TextStyle {
    let s = sans(40.0, 600.0).letter_spacing(-0.035);
    s.lh(s.size)
}

pub fn type_metric_unit() -> TextStyle {
    sans(16.0, 500.0)
}

pub fn type_metric_compact() -> TextStyle {
    let s = sans(34.0, 600.0).letter_spacing(-0.03);
    s.lh(s.size)
}

pub fn type_metric_list() -> TextStyle {
    sans(34.0, 600.0)
        .letter_spacing(-0.035)
        .lh(scaled(DEVICE_FIGURE_LH))
}

pub fn type_metric_list_unit() -> TextStyle {
    sans(14.0, 500.0)
}

pub fn type_panel_title() -> TextStyle {
    sans(16.0, 650.0).letter_spacing(-0.01)
}

pub fn type_section() -> TextStyle {
    sans(13.0, 600.0)
}

pub fn type_row_title() -> TextStyle {
    sans(14.0, 600.0)
}

pub fn type_body() -> TextStyle {
    sans(14.0, 400.0)
}

pub fn type_body_on_art() -> TextStyle {
    sans(14.0, 500.0)
}

pub fn type_read() -> TextStyle {
    let s = sans(14.0, 400.0);
    s.lh(s.size * 1.6)
}

pub fn type_control() -> TextStyle {
    sans(13.0, 600.0)
}

pub fn type_pitch() -> TextStyle {
    let s = sans(16.0, 400.0);
    s.lh(s.size * 1.45)
}

pub fn type_hero_meta() -> TextStyle {
    sans(13.0, 400.0)
}

pub fn type_control_hero() -> TextStyle {
    sans(14.0, 650.0)
}

pub fn type_menu() -> TextStyle {
    sans(13.5, 500.0)
}

pub fn type_label() -> TextStyle {
    sans(12.5, 500.0)
}

pub fn type_detail() -> TextStyle {
    sans(12.5, 400.0)
}

pub fn type_tag() -> TextStyle {
    sans(12.5, 650.0)
}

pub fn type_count() -> TextStyle {
    sans(12.0, 700.0)
}

pub fn type_device_name() -> TextStyle {
    let s = sans(40.0, 650.0).letter_spacing(-0.03);
    s.lh(s.size * 1.1)
}

pub fn type_tooltip() -> TextStyle {
    sans(12.5, 600.0)
}

pub fn type_mono() -> TextStyle {
    TextStyle::new(scaled(12.5), 400.0).mono().features(OT_MONO)
}

pub fn type_tabular(style: TextStyle) -> TextStyle {
    style.features(OT_UI)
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

#[cfg(test)]
mod tests {
    use super::*;
    use rune::color::srgb_encode;

    #[test]
    fn embedded_fonts_resolve_regular_italic_weights_and_mono() {
        let _guard = rune::text::with_fonts(FONTS, FONT_FAMILIES);
        let (reg_adv, _, reg_mono) =
            rune::text::ascii_metrics(TextStyle::new(14.0, 400.0)).expect("Katagami Sans regular");
        assert!(!reg_mono);
        let narrow = reg_adv[(b'i' - 32) as usize];
        let wide = reg_adv[(b'W' - 32) as usize];
        assert!((wide - narrow).abs() > 1.0);
        let (mono_adv, _, is_mono) =
            rune::text::ascii_metrics(TextStyle::new(14.0, 400.0).mono()).expect("Katagami Mono");
        assert!(is_mono);
        assert!((mono_adv[(b'i' - 32) as usize] - mono_adv[(b'W' - 32) as usize]).abs() < 0.05);
        let bold = rune::text::primary_extents(TextStyle::new(14.0, 700.0)).expect("weight 700");
        assert!(bold.0 > 0.0);
    }

    #[test]
    fn colour_tokens_are_the_stage_values() {
        let enc = |c: Color| [c.r, c.g, c.b].map(|v| (srgb_encode(v) * 255.0).round() as u8);
        assert_eq!(enc(BG), [7, 7, 7]);
        assert_eq!(enc(raised()), [0x13; 3]);
        assert_eq!(enc(control_fill()), [0x1e; 3]);
        assert_eq!(enc(control_fill_raised()), [0x22; 3]);
        assert_eq!(enc(fg_secondary()), [0xa6; 3]);
        assert_eq!(enc(fg_tertiary()), [0x8a; 3]);
        assert_eq!(enc(good()), [0x3d, 0xdc, 0x97]);
        assert_eq!(enc(warn()), [0xf5, 0xa5, 0x24]);
        assert_eq!(enc(bad()), [0xff, 0x5c, 0x5c]);
        assert_eq!(hairline().a, 0.07);
        assert_eq!(hairline_strong().a, 0.10);
        assert_eq!(smoke_tint().a, 0.70);
        assert_eq!(enc(smoke_tint()), [30, 30, 30]);
        assert_eq!(bar_fill().a, 0.075);
        assert_eq!(PRIMARY_FG, Color::BLACK);
        assert_eq!(BG.a, 1.0);
        assert!(hover_fill().a < selected_fill().a);
        assert!(control_hover().a < control_pressed().a);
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
        let over = |fg: Color, a: f32, under: u8| {
            (a * srgb_encode(fg.r) * 255.0 + (1.0 - a) * f32::from(under)).round() as u8
        };
        assert_eq!(over(FG, control_hover().a, 0x1e), 0x26);
        assert_eq!(over(FG, control_pressed().a, 0x1e), 0x2c);
        assert_eq!(over(FG, control_hover().a, 0x22), 0x2a);
        let art = on_art_fill();
        let white_part = art.a * srgb_encode(art.r);
        assert!((white_part - ON_ART_VEIL).abs() < 1e-4);
        assert!((art.a - (1.0 - ON_ART_BACKDROP * (1.0 - ON_ART_VEIL))).abs() < 1e-6);
    }

    #[test]
    fn type_scale_matches_the_design() {
        let cases = [
            (type_display(), 54.0, 700.0),
            (type_page_title(), 30.0, 650.0),
            (type_page_title_compact(), 22.0, 650.0),
            (type_metric(), 40.0, 600.0),
            (type_metric_unit(), 16.0, 500.0),
            (type_section(), 13.0, 600.0),
            (type_row_title(), 14.0, 600.0),
            (type_body(), 14.0, 400.0),
            (type_detail(), 12.5, 400.0),
            (type_metric_list(), 34.0, 600.0),
            (type_metric_list_unit(), 14.0, 500.0),
            (type_device_name(), 40.0, 650.0),
            (type_control(), 13.0, 600.0),
            (type_metric_compact(), 34.0, 600.0),
            (type_panel_title(), 16.0, 650.0),
        ];
        for (style, size, weight) in cases {
            assert_eq!((style.size, style.weight), (size, weight));
            assert!(style.size >= 12.0, "nothing under 12 px");
        }
        assert!((type_display().tracking - 54.0 * -0.035).abs() < 1e-4);
        assert!((type_metric().tracking - 40.0 * -0.035).abs() < 1e-4);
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
    fn icon_stroke_is_a_kit_parameter() {
        assert_eq!(icon_stroke(16.0), 1.75);
        assert_eq!(icon_stroke(20.0), 2.0);
        set_icon_stroke(1.5);
        assert_eq!(icon_stroke(16.0), 1.5);
        set_icon_stroke(ICON_STROKE_AT_16);
        assert_eq!(icon_stroke(14.0), 1.75);
    }
}
