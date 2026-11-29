use rune::color::srgb_decode;
use rune::{Color, Spring, TextStyle};
use std::cell::Cell;
use std::sync::LazyLock;

static SRGB_LUT: LazyLock<[f32; 256]> =
    LazyLock::new(|| std::array::from_fn(|i| srgb_decode(i as f32 / 255.0)));

pub const INTER_FONT: &[u8] = include_bytes!("../assets/fonts/InterVariable.ttf");
pub const INTER_ITALIC_FONT: &[u8] = include_bytes!("../assets/fonts/InterVariable-Italic.ttf");
pub const GEIST_FONT: &[u8] = include_bytes!("../assets/fonts/Geist-Variable.ttf");
pub const GEIST_ITALIC_FONT: &[u8] = include_bytes!("../assets/fonts/Geist-Italic-Variable.ttf");
pub const COMMIT_MONO_REGULAR_FONT: &[u8] =
    include_bytes!("../assets/fonts/CommitMono-400-Regular.ttf");
pub const COMMIT_MONO_ITALIC_FONT: &[u8] =
    include_bytes!("../assets/fonts/CommitMono-400-Italic.ttf");
pub const COMMIT_MONO_BOLD_FONT: &[u8] =
    include_bytes!("../assets/fonts/CommitMono-700-Regular.ttf");
pub const COMMIT_MONO_BOLD_ITALIC_FONT: &[u8] =
    include_bytes!("../assets/fonts/CommitMono-700-Italic.ttf");

pub const FONTS: &[&[u8]] = &[
    INTER_FONT,
    INTER_ITALIC_FONT,
    GEIST_FONT,
    GEIST_ITALIC_FONT,
    COMMIT_MONO_REGULAR_FONT,
    COMMIT_MONO_ITALIC_FONT,
    COMMIT_MONO_BOLD_FONT,
    COMMIT_MONO_BOLD_ITALIC_FONT,
];
pub const FONT_FAMILIES: (&str, &str) = ("Inter Variable", "CommitMono");

thread_local! {
    static TEXT_SCALE: Cell<f32> = const { Cell::new(1.0) };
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

pub const BG_VOID: u32 = 0x000000;
pub const BG: Color = Color::BLACK;
pub const FG_PURE: Color = Color::WHITE;
pub const FG: Color = Color {
    r: 0.8879231,
    g: 0.8962694,
    b: 0.9130987,
    a: 1.0,
};
pub const PRIMARY_FG: Color = Color::BLACK;
pub const TRANSPARENT: Color = Color::TRANSPARENT;

pub fn fg_secondary() -> Color {
    hex(0xd0d2d9, 1.0)
}

pub fn fg_muted() -> Color {
    hex(0xb0b3bc, 1.0)
}

pub fn fg_faint() -> Color {
    hex(0x858892, 1.0)
}

pub fn accent() -> Color {
    hex(0x60baff, 1.0)
}

pub fn accent_hover() -> Color {
    hex(0x82caff, 1.0)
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

pub fn status_offline() -> Color {
    fg_faint()
}

pub fn md_code_bg() -> Color {
    FG_PURE.alpha(0.08)
}

pub fn md_code_block_bg() -> Color {
    surface_recessed()
}

pub fn md_code_fg() -> Color {
    hex(0xe6e8ee, 1.0)
}

pub fn md_mention_bg() -> Color {
    hex(0x0e2436, 0.90)
}

pub fn md_mention_fg() -> Color {
    hex(0x94d3ff, 1.0)
}

pub fn md_link_fg() -> Color {
    accent()
}

pub fn md_spoiler_hidden_bg() -> Color {
    hex(0x1e2026, 1.0)
}

pub fn md_quote_bar() -> Color {
    fg_faint()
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
    BG
}

pub fn glass_still_panel_fill() -> Color {
    BG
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
    FG_PURE.alpha(0.24)
}

pub fn hairline() -> Color {
    FG_PURE.alpha(0.08)
}

pub fn float_line() -> Color {
    FG_PURE.alpha(0.06)
}

pub fn hover_fill() -> Color {
    FG_PURE.alpha(0.065)
}

pub fn pressed_fill() -> Color {
    FG_PURE.alpha(0.105)
}

pub fn selected_fill() -> Color {
    FG_PURE.alpha(0.12)
}

pub fn track_fill() -> Color {
    FG_PURE.alpha(0.15)
}

pub fn scrim_fill() -> Color {
    BG.alpha(0.80)
}

pub fn surface_recessed() -> Color {
    BG
}

pub fn surface_card() -> Color {
    BG
}

pub fn surface_elevated() -> Color {
    BG
}

pub fn surface_elevated_hi() -> Color {
    BG
}

pub fn surface_control() -> Color {
    BG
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

pub fn scrollbar_thumb_fill() -> Color {
    FG_PURE.alpha(0.18)
}

pub fn scrollbar_thumb_hover_fill() -> Color {
    accent().alpha(0.85)
}

pub fn primary_hover_fill() -> Color {
    BG.alpha(0.10)
}

pub fn primary_press_fill() -> Color {
    BG.alpha(0.18)
}

pub fn danger_fill() -> Color {
    bad().alpha(0.14)
}

pub fn danger_hover_fill() -> Color {
    bad().alpha(0.24)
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

pub fn focus_ring_color() -> Color {
    FG
}

pub const FOCUS_RING_WIDTH: f32 = 2.0;
pub const FOCUS_RING_OFFSET: f32 = 2.0;

pub const BTN_H: f32 = 32.0;
pub const BTN_H_COMPACT: f32 = 28.0;
pub const BTN_PAD_X: f32 = 14.0;
pub const BTN_PAD_X_COMPACT: f32 = 12.0;
pub const BTN_GAP: f32 = 6.0;
pub const ICON_BTN_SIZE: f32 = 32.0;
pub const ICON_BTN_SIZE_COMPACT: f32 = 28.0;

pub const SEARCH_FIELD_H: f32 = 34.0;
pub const SWITCH_W: f32 = 40.0;
pub const SWITCH_H: f32 = 24.0;
pub const SWITCH_KNOB: f32 = 20.0;
pub const SWITCH_COMPACT_W: f32 = 38.0;
pub const SWITCH_COMPACT_H: f32 = 22.0;
pub const SWITCH_COMPACT_HIT_H: f32 = 24.0;
pub const SWITCH_COMPACT_KNOB: f32 = 18.0;
pub const PROGRESS_H: f32 = 4.0;
pub const PROGRESS_RADIUS: f32 = 2.0;
pub const MODAL_DEFAULT_MAX_W: f32 = 520.0;

pub const CHIP_H: f32 = 28.0;
pub const CHIP_PAD_X: f32 = 12.0;
pub const CHIP_GAP: f32 = 6.0;
pub const CHIP_MIN_W: f32 = 48.0;

pub const CARD_PAD_X: f32 = 20.0;
pub const CARD_PAD_Y: f32 = 16.0;
pub const CARD_GAP: f32 = 12.0;
pub const SECTION_HEAD_MIN_H: f32 = 24.0;
pub const SECTION_HEAD_GAP: f32 = 6.0;

pub const ROW_MIN_H: f32 = 56.0;
pub const ROW_INNER_MIN_H: f32 = 36.0;
pub const ROW_PAD_X: f32 = 18.0;
pub const ROW_PAD_Y: f32 = 10.0;
pub const ROW_GAP: f32 = 16.0;
pub const ROW_CONTROL_GAP: f32 = 8.0;
pub const ROW_PRESS_SCALE: f32 = 0.985;

pub const PAGE_TOP: f32 = TITLEBAR_HEIGHT + 12.0;
pub const PAGE_BOTTOM: f32 = PAGE_GUTTER;
pub const PAGE_GAP: f32 = 16.0;
pub const PAGE_TITLE_GAP: f32 = 12.0;
pub const PAGE_SCROLL_FADE_TOP: f32 = 16.0;
pub const PAGE_SCROLL_FADE_BOTTOM: f32 = 28.0;
pub const PANEL_GUTTER: f32 = 10.0;

pub const MENU_ROW_MIN_H: f32 = 34.0;
pub const MENU_ROW_PAD_X: f32 = 10.0;
pub const MENU_ROW_GAP: f32 = 10.0;
pub const MENU_SURFACE_PAD: f32 = 6.0;
pub const MENU_SURFACE_GAP: f32 = 2.0;

pub const RADIUS_SMALL: f32 = 8.0;
pub const RADIUS_CARD: f32 = 14.0;
pub const RADIUS_PANEL: f32 = 18.0;
pub const RADIUS_SHEET: f32 = 24.0;
pub const RADIUS_PILL: f32 = 999.0;
pub const GAP: f32 = 10.0;
pub const PAGE_GUTTER: f32 = 24.0;
pub const TITLEBAR_HEIGHT: f32 = 52.0;

pub const SETTINGS_SIDEBAR_W: f32 = 240.0;
pub const SETTINGS_ROW_MIN_H: f32 = 36.0;
pub const SETTINGS_ROW_PAD_X: f32 = 18.0;
pub const SETTINGS_ROW_PAD_Y: f32 = 10.0;
pub const SETTINGS_CONTENT_PAD_X: f32 = 24.0;
pub const SETTINGS_COLUMN_MAX_W: f32 = 912.0;
pub const SETTINGS_SHEET_W: f32 = 1200.0;
pub const SETTINGS_SHEET_H: f32 = 820.0;
pub const SETTINGS_SLIDER_W: f32 = 176.0;

pub const SCROLLBAR_W: f32 = 4.0;
pub const SCROLLBAR_HOVER_W: f32 = 6.0;
pub const SCROLLBAR_MIN_THUMB: f32 = 28.0;

pub const GLASS_CONTAINER_SPACING: f32 = 0.0;
pub const EXO_MAX_BACKDROP_BLURS: usize = 16;
pub const PRESS_SCALE: f32 = 0.97;
pub const DISABLED_ALPHA: f32 = 0.4;

pub const SLIDER_TRACK: f32 = 6.0;
pub const SLIDER_THUMB: f32 = 14.0;
pub const SLIDER_HIT: f32 = 24.0;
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
pub const STAGGER_STEP: f32 = 0.03;
pub const ACTIVITY_PERIOD: f32 = 1.2;

pub fn art_ring() -> Color {
    Color::WHITE.alpha(0.55)
}

pub fn app_icon_top() -> Color {
    hex(0x222226, 1.0)
}

pub fn app_icon_mid() -> Color {
    hex(0x0c0c0e, 1.0)
}

pub fn app_icon_bottom() -> Color {
    hex(0x040405, 1.0)
}

pub const OT_UI: &str = "'cv05' 1, 'cv11' 1, 'calt' 1";
pub const OT_UI_NUM: &str = "'cv05' 1, 'cv11' 1, 'calt' 1, 'tnum' 1";
pub const OT_MONO: &str = "'tnum' 1, 'zero' 1";

pub fn type_tabular(style: TextStyle) -> TextStyle {
    style.features(OT_UI_NUM)
}

pub fn type_label() -> TextStyle {
    TextStyle::new(scaled(11.0), 500.0).features(OT_UI_NUM)
}

pub fn type_small() -> TextStyle {
    TextStyle::new(scaled(12.0), 450.0).features(OT_UI_NUM)
}

pub fn type_body() -> TextStyle {
    TextStyle::new(scaled(13.0), 400.0).features(OT_UI)
}

pub fn type_control() -> TextStyle {
    TextStyle::new(scaled(13.0), 500.0).features(OT_UI_NUM)
}

pub fn type_section() -> TextStyle {
    TextStyle::new(scaled(13.0), 600.0).features(OT_UI)
}

pub fn type_read() -> TextStyle {
    let size = scaled(14.5);
    TextStyle::new(size, 400.0).lh(size * 1.45).features(OT_UI)
}

pub fn type_title() -> TextStyle {
    TextStyle::new(scaled(19.0), 600.0).features(OT_UI)
}

pub fn type_page() -> TextStyle {
    TextStyle::new(scaled(26.0), 640.0).features(OT_UI)
}

pub fn type_first_run() -> TextStyle {
    TextStyle::new(scaled(32.0), 680.0).features(OT_UI)
}

pub fn type_mono() -> TextStyle {
    TextStyle::new(scaled(12.5), 450.0).mono().features(OT_MONO)
}

pub fn type_telemetry() -> TextStyle {
    TextStyle::new(scaled(12.0), 500.0).mono().features(OT_MONO)
}

pub fn type_stat_num() -> TextStyle {
    TextStyle::new(scaled(20.0), 600.0).features(OT_UI_NUM)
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

    #[test]
    fn embedded_fonts_resolve_regular_italic_weights_and_mono() {
        let _guard = rune::text::with_fonts(FONTS, FONT_FAMILIES);
        let (reg_adv, _, reg_mono) =
            rune::text::ascii_metrics(TextStyle::new(14.0, 400.0)).expect("Inter Variable regular");
        assert!(!reg_mono);
        let narrow = reg_adv[(b'i' - 32) as usize];
        let wide = reg_adv[(b'W' - 32) as usize];
        assert!(
            (wide - narrow).abs() > 1.0,
            "regular font should be proportional: i={narrow}, W={wide}"
        );

        let (italic_adv, _, italic_mono) =
            rune::text::ascii_metrics(TextStyle::new(14.0, 400.0).italic())
                .expect("Inter Variable Italic");
        assert!(!italic_mono);
        assert!(italic_adv[(b'a' - 32) as usize] > 0.0);

        let (mono_adv, _, is_mono) =
            rune::text::ascii_metrics(TextStyle::new(14.0, 400.0).mono()).expect("CommitMono");
        assert!(is_mono);
        let mono_i = mono_adv[(b'i' - 32) as usize];
        let mono_w = mono_adv[(b'W' - 32) as usize];
        assert!(
            (mono_i - mono_w).abs() < 0.05,
            "mono font should be fixed-pitch: i={mono_i}, W={mono_w}"
        );

        let (mono_italic_adv, _, is_mono_italic) =
            rune::text::ascii_metrics(TextStyle::new(14.0, 400.0).mono().italic())
                .expect("CommitMono Italic");
        assert!(is_mono_italic);
        assert!(mono_italic_adv[(b'a' - 32) as usize] > 0.0);

        let light = rune::text::primary_extents(TextStyle::new(14.0, 300.0)).expect("weight 300");
        let bold = rune::text::primary_extents(TextStyle::new(14.0, 700.0)).expect("weight 700");
        assert!(light.0 > 0.0 && bold.0 > 0.0);
        assert_eq!(
            type_read(),
            TextStyle::new(scaled(14.5), 400.0)
                .lh(scaled(14.5) * 1.45)
                .features(OT_UI)
        );
    }

    #[test]
    fn srgb_lut_matches_srgb_decode_bit_for_bit() {
        for v in 0u8..=255 {
            let c = srgb(v, v, v, 0.5);
            let expected = srgb_decode(v as f32 / 255.0);
            assert_eq!(c.r.to_bits(), expected.to_bits(), "channel mismatch at {v}");
            assert_eq!(c.g.to_bits(), expected.to_bits());
            assert_eq!(c.b.to_bits(), expected.to_bits());
            assert_eq!(c.a.to_bits(), 0.5_f32.to_bits());
        }
        assert_eq!(fg_secondary(), hex(0xd0d2d9, 1.0));
        assert_eq!(fg_muted(), hex(0xb0b3bc, 1.0));
        assert_eq!(fg_faint(), hex(0x858892, 1.0));
        assert_eq!(accent(), hex(0x60baff, 1.0));
        assert_eq!(good(), hex(0x3ad992, 1.0));
        assert_eq!(voice_speaking(), hex(0x2ee88d, 1.0));
        assert_eq!(warn(), hex(0xfbc24e, 1.0));
        assert_eq!(bad(), hex(0xff7575, 1.0));
        assert_eq!(recording(), hex(0xff5c77, 1.0));
        assert_eq!(streaming(), hex(0xb89eff, 1.0));
    }

    #[test]
    fn discord_markdown_status_and_avatar_tokens_match_expected_values() {
        assert_eq!(md_code_bg(), FG_PURE.alpha(0.08));
        assert_eq!(md_code_block_bg(), BG);
        assert_eq!(md_code_fg(), hex(0xe6e8ee, 1.0));
        assert_eq!(md_mention_bg(), hex(0x0e2436, 0.90));
        assert_eq!(md_mention_fg(), hex(0x94d3ff, 1.0));
        assert_eq!(md_link_fg(), hex(0x60baff, 1.0));
        assert_eq!(md_spoiler_hidden_bg(), hex(0x1e2026, 1.0));
        assert_eq!(md_quote_bar(), fg_faint());
        assert_eq!(status_offline(), fg_faint());
        assert_eq!(
            AVATAR_PALETTE_IDS,
            ["blue", "pink", "green", "orange", "red", "teal"]
        );
        let fill = avatar_palette_fill("Ada");
        assert!(
            AVATAR_PALETTE_IDS
                .iter()
                .any(|id| folder_color_mix_black(id, 0.22) == fill)
        );
        assert_eq!(fill, avatar_palette_fill("Ada"));
    }

    #[test]
    fn primary_hover_and_press_tokens_visibly_darken_solid_white() {
        let h = primary_hover_fill();
        let p = primary_press_fill();
        let hover_lum = FG.r * (1.0 - h.a) + h.r * h.a;
        let press_lum = FG.r * (1.0 - p.a) + p.r * p.a;
        assert!(
            h.a > 0.05 && hover_lum < 0.95,
            "hover must darken FG: {h:?}"
        );
        assert!(
            p.a > h.a && press_lum < hover_lum,
            "press must darken further than hover: hover={h:?} press={p:?}"
        );
        assert!(
            press_lum > 0.70,
            "darkened primary fill must keep strong contrast with black ink: {press_lum}"
        );
    }

    #[test]
    fn true_amoled_black_surfaces_border_hierarchy_and_wcag_contrast() {
        let luma = |c: Color| 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b;
        let contrast = |a: Color, b: Color| {
            let (hi, lo) = (luma(a).max(luma(b)), luma(a).min(luma(b)));
            (hi + 0.05) / (lo + 0.05)
        };

        assert_eq!(BG_VOID, 0x000000);
        assert_eq!(hex(BG_VOID, 1.0), Color::BLACK);
        for surface in [
            BG,
            surface_recessed(),
            surface_card(),
            surface_elevated(),
            surface_elevated_hi(),
            surface_control(),
            surface_sidebar(),
            glass_still_control_fill(),
            glass_still_panel_fill(),
            art_surface_fill(),
        ] {
            assert_eq!(
                surface,
                Color::BLACK,
                "every resting surface must be pure #000000 AMOLED black: {surface:?}"
            );
        }

        let borders = [
            float_line(),
            hairline(),
            card_border(),
            control_border(),
            border_elevated(),
            border_strong(),
        ];
        for pair in borders.windows(2) {
            assert!(
                pair[0].a < pair[1].a,
                "architectural border ladder must increase monotonically: {:?} -> {:?}",
                pair[0],
                pair[1]
            );
        }
        assert!(hover_fill().a < pressed_fill().a);
        assert!(pressed_fill().a < selected_fill().a);

        assert!(
            luma(FG) < luma(FG_PURE),
            "FG must reduce OLED halation below pure white"
        );
        assert!(contrast(FG, BG) >= 18.0, "FG on BG must remain AAA");
        assert!(contrast(fg_secondary(), surface_card()) >= 12.0);
        assert!(contrast(fg_muted(), surface_card()) >= 9.0);
        assert!(contrast(fg_faint(), surface_card()) >= 5.0);
        assert!(contrast(accent(), surface_card()) >= 9.0);
        assert!(contrast(good(), surface_card()) >= 10.0);
        assert!(contrast(voice_speaking(), surface_card()) >= 12.0);
        assert!(contrast(warn(), surface_card()) >= 11.5);
        assert!(contrast(bad(), surface_card()) >= 7.0);
        assert!(contrast(recording(), surface_card()) >= 6.5);
        assert!(contrast(streaming(), surface_card()) >= 8.5);
        assert_eq!(GLASS_CONTAINER_SPACING, 0.0);
    }
}
