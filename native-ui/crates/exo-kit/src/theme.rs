use std::cell::Cell;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    Black,
    Silver,
    Ember,
    Ice,
    Champagne,
    Acid,
    Ultraviolet,
    Mint,
    Rose,
    Amber,
    Teal,
}

pub struct ThemeSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub accent_top: u32,
    pub accent: u32,
    pub accent_bottom: u32,
    pub on_accent: u32,
    pub progress_from: u32,
    pub progress_to: u32,
    pub raised: u32,
    pub hairline: u32,
    pub hairline_strong: u32,
    pub control: u32,
    pub segment: u32,
    pub text: u32,
    pub quiet: u32,
    pub tertiary: u32,
    pub disabled: u32,
}

const SURFACE_RAISED: u32 = 0x101010;
const SURFACE_CONTROL: u32 = 0x191919;
const SURFACE_HAIRLINE: u32 = 0x202020;
const SURFACE_HAIRLINE_STRONG: u32 = 0x282828;
const SURFACE_SEGMENT: u32 = 0x3c3c3c;

pub static THEMES: &[ThemeSpec] = &[
    ThemeSpec {
        id: "black",
        name: "Black",
        accent_top: 0xffffff,
        accent: 0xffffff,
        accent_bottom: 0xffffff,
        on_accent: 0,
        progress_from: 0xffffff,
        progress_to: 0xffffff,
        raised: 0,
        control: 0,
        hairline: 0xffffff,
        hairline_strong: 0xffffff,
        segment: 0xffffff,
        text: 0xffffff,
        quiet: 0xffffff,
        tertiary: 0xffffff,
        disabled: 0xffffff,
    },
    ThemeSpec {
        id: "silver",
        name: "Silver",
        accent_top: 0xf4f5f7,
        accent: 0xc9cdd3,
        accent_bottom: 0xc9cdd3,
        on_accent: 0x0a0a0a,
        progress_from: 0xf4f5f7,
        progress_to: 0xc9cdd3,
        raised: SURFACE_RAISED,
        hairline: SURFACE_HAIRLINE,
        hairline_strong: SURFACE_HAIRLINE_STRONG,
        control: SURFACE_CONTROL,
        segment: SURFACE_SEGMENT,
        text: 0xedeff3,
        quiet: 0x8b9099,
        tertiary: 0x7e828c,
        disabled: 0x5a5e66,
    },
    ThemeSpec {
        id: "ember",
        name: "Ember",
        accent_top: 0xff5a1f,
        accent: 0xff5a1f,
        accent_bottom: 0xff5a1f,
        on_accent: 0x0a0a0a,
        progress_from: 0xc24a12,
        progress_to: 0xff7a45,
        raised: SURFACE_RAISED,
        hairline: SURFACE_HAIRLINE,
        hairline_strong: SURFACE_HAIRLINE_STRONG,
        control: SURFACE_CONTROL,
        segment: SURFACE_SEGMENT,
        text: 0xf3efea,
        quiet: 0x948e86,
        tertiary: 0x877f79,
        disabled: 0x635d55,
    },
    ThemeSpec {
        id: "ice",
        name: "Ice",
        accent_top: 0x7cd4ff,
        accent: 0x7cd4ff,
        accent_bottom: 0x7cd4ff,
        on_accent: 0x0a0a0a,
        progress_from: 0x3a9bd0,
        progress_to: 0xa8e4ff,
        raised: SURFACE_RAISED,
        hairline: SURFACE_HAIRLINE,
        hairline_strong: SURFACE_HAIRLINE_STRONG,
        control: SURFACE_CONTROL,
        segment: SURFACE_SEGMENT,
        text: 0xedeff3,
        quiet: 0x8b9099,
        tertiary: 0x7e828c,
        disabled: 0x5a5e66,
    },
    ThemeSpec {
        id: "champagne",
        name: "Champagne",
        accent_top: 0xe6c68a,
        accent: 0xe6c68a,
        accent_bottom: 0xe6c68a,
        on_accent: 0x0a0a0a,
        progress_from: 0xb08f52,
        progress_to: 0xf2ddb0,
        raised: SURFACE_RAISED,
        hairline: SURFACE_HAIRLINE,
        hairline_strong: SURFACE_HAIRLINE_STRONG,
        control: SURFACE_CONTROL,
        segment: SURFACE_SEGMENT,
        text: 0xf3efea,
        quiet: 0x948e86,
        tertiary: 0x877f79,
        disabled: 0x635d55,
    },
    ThemeSpec {
        id: "acid",
        name: "Acid",
        accent_top: 0xcdff3a,
        accent: 0xcdff3a,
        accent_bottom: 0xcdff3a,
        on_accent: 0x0a0a0a,
        progress_from: 0x8db51a,
        progress_to: 0xdeff7a,
        raised: SURFACE_RAISED,
        hairline: SURFACE_HAIRLINE,
        hairline_strong: SURFACE_HAIRLINE_STRONG,
        control: SURFACE_CONTROL,
        segment: SURFACE_SEGMENT,
        text: 0xf0f0f0,
        quiet: 0x8f8f8f,
        tertiary: 0x828282,
        disabled: 0x5e5e5e,
    },
    ThemeSpec {
        id: "ultraviolet",
        name: "Ultraviolet",
        accent_top: 0x9d7bff,
        accent: 0x9d7bff,
        accent_bottom: 0x9d7bff,
        on_accent: 0x0a0a0a,
        progress_from: 0x7a5ce6,
        progress_to: 0xbba3ff,
        raised: SURFACE_RAISED,
        hairline: SURFACE_HAIRLINE,
        hairline_strong: SURFACE_HAIRLINE_STRONG,
        control: SURFACE_CONTROL,
        segment: SURFACE_SEGMENT,
        text: 0xedeff3,
        quiet: 0x8b9099,
        tertiary: 0x7e828c,
        disabled: 0x5a5e66,
    },
    ThemeSpec {
        id: "mint",
        name: "Mint",
        accent_top: 0x3df5b0,
        accent: 0x3df5b0,
        accent_bottom: 0x3df5b0,
        on_accent: 0x0a0a0a,
        progress_from: 0x1fa874,
        progress_to: 0x8affd4,
        raised: SURFACE_RAISED,
        hairline: SURFACE_HAIRLINE,
        hairline_strong: SURFACE_HAIRLINE_STRONG,
        control: SURFACE_CONTROL,
        segment: SURFACE_SEGMENT,
        text: 0xf0f0f0,
        quiet: 0x8f8f8f,
        tertiary: 0x828282,
        disabled: 0x5e5e5e,
    },
    ThemeSpec {
        id: "rose",
        name: "Rose",
        accent_top: 0xff5fa2,
        accent: 0xff5fa2,
        accent_bottom: 0xff5fa2,
        on_accent: 0x0a0a0a,
        progress_from: 0xc2306e,
        progress_to: 0xff9cc6,
        raised: SURFACE_RAISED,
        hairline: SURFACE_HAIRLINE,
        hairline_strong: SURFACE_HAIRLINE_STRONG,
        control: SURFACE_CONTROL,
        segment: SURFACE_SEGMENT,
        text: 0xf3efea,
        quiet: 0x948e86,
        tertiary: 0x877f79,
        disabled: 0x635d55,
    },
    ThemeSpec {
        id: "amber",
        name: "Amber",
        accent_top: 0xffb020,
        accent: 0xffb020,
        accent_bottom: 0xffb020,
        on_accent: 0x0a0a0a,
        progress_from: 0xc27f0a,
        progress_to: 0xffcb66,
        raised: SURFACE_RAISED,
        hairline: SURFACE_HAIRLINE,
        hairline_strong: SURFACE_HAIRLINE_STRONG,
        control: SURFACE_CONTROL,
        segment: SURFACE_SEGMENT,
        text: 0xf3efea,
        quiet: 0x948e86,
        tertiary: 0x877f79,
        disabled: 0x635d55,
    },
    ThemeSpec {
        id: "teal",
        name: "Teal",
        accent_top: 0x2dd4bf,
        accent: 0x2dd4bf,
        accent_bottom: 0x2dd4bf,
        on_accent: 0x0a0a0a,
        progress_from: 0x12968a,
        progress_to: 0x7fe8da,
        raised: SURFACE_RAISED,
        hairline: SURFACE_HAIRLINE,
        hairline_strong: SURFACE_HAIRLINE_STRONG,
        control: SURFACE_CONTROL,
        segment: SURFACE_SEGMENT,
        text: 0xedeff3,
        quiet: 0x8b9099,
        tertiary: 0x7e828c,
        disabled: 0x5a5e66,
    },
];

impl Theme {
    pub const ALL: [Theme; 11] = [
        Theme::Black,
        Theme::Silver,
        Theme::Ember,
        Theme::Ice,
        Theme::Champagne,
        Theme::Acid,
        Theme::Ultraviolet,
        Theme::Mint,
        Theme::Rose,
        Theme::Amber,
        Theme::Teal,
    ];

    pub fn spec(self) -> &'static ThemeSpec {
        &THEMES[self as usize]
    }

    pub fn id(self) -> &'static str {
        self.spec().id
    }

    pub fn name(self) -> &'static str {
        self.spec().name
    }

    pub fn from_id(raw: &str) -> Option<Theme> {
        let raw = raw.trim();
        Theme::ALL
            .iter()
            .copied()
            .find(|theme| theme.id().eq_ignore_ascii_case(raw))
    }
}

thread_local! {
    static THEME: Cell<Theme> = const { Cell::new(Theme::Black) };
    static THEME_GENERATION: Cell<u64> = const { Cell::new(0) };
}

pub fn theme() -> Theme {
    THEME.with(Cell::get)
}

pub fn set_theme(next: Theme) {
    THEME.with(|current| {
        if current.get() != next {
            current.set(next);
            THEME_GENERATION.with(|generation| generation.set(generation.get().wrapping_add(1)));
        }
    });
}

pub fn theme_from_id(raw: &str) -> Theme {
    Theme::from_id(raw).unwrap_or(Theme::Black)
}

pub fn set_theme_id(raw: &str) {
    set_theme(theme_from_id(raw));
}

pub fn theme_generation() -> u64 {
    THEME_GENERATION.with(Cell::get)
}

pub fn swatch(theme: Theme) -> rune::Color {
    crate::tokens::hex(theme.spec().accent, 1.0)
}

fn channel_linear(value: u32) -> f32 {
    let srgb = value as f32 / 255.0;
    if srgb <= 0.040_45 {
        srgb / 12.92
    } else {
        ((srgb + 0.055) / 1.055).powf(2.4)
    }
}

pub fn relative_luminance(rgb: u32) -> f32 {
    0.2126 * channel_linear((rgb >> 16) & 0xff)
        + 0.7152 * channel_linear((rgb >> 8) & 0xff)
        + 0.0722 * channel_linear(rgb & 0xff)
}

pub fn contrast_ratio(a: u32, b: u32) -> f32 {
    let (la, lb) = (relative_luminance(a), relative_luminance(b));
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

pub fn on_black(rgb: u32) -> f32 {
    contrast_ratio(rgb, 0x000000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picker_order_is_the_owner_list_with_black_first() {
        let ids: Vec<&str> = THEMES.iter().map(|t| t.id).collect();
        assert_eq!(
            ids,
            [
                "black",
                "silver",
                "ember",
                "ice",
                "champagne",
                "acid",
                "ultraviolet",
                "mint",
                "rose",
                "amber",
                "teal",
            ]
        );
        assert_eq!(Theme::ALL.len(), THEMES.len());
        for (i, theme) in Theme::ALL.iter().enumerate() {
            assert!(std::ptr::eq(theme.spec(), &THEMES[i]));
            assert_eq!(Theme::from_id(theme.id()), Some(*theme));
            assert_eq!(Theme::from_id(&theme.id().to_uppercase()), Some(*theme));
            assert_eq!(theme.name(), THEMES[i].name);
        }
        assert_eq!(theme_from_id("nonsense"), Theme::Black);
        assert_eq!(theme_from_id(" EMBER "), Theme::Ember);
    }

    #[test]
    fn the_table_holds_the_approved_values() {
        type Row = (
            &'static str,
            u32,
            u32,
            u32,
            u32,
            u32,
            u32,
            u32,
            u32,
            u32,
            u32,
            u32,
        );
        let approved: [Row; 11] = [
            (
                "black", 0xffffff, 0xffffff, 0xffffff, 0, 0xffffff, 0xffffff, 0, 0xffffff,
                0xffffff, 0, 0xffffff,
            ),
            (
                "silver", 0xf4f5f7, 0xc9cdd3, 0xc9cdd3, 0x0a0a0a, 0xf4f5f7, 0xc9cdd3, 0x101010,
                0x202020, 0x8b9099, 0x191919, 0xedeff3,
            ),
            (
                "ember", 0xff5a1f, 0xff5a1f, 0xff5a1f, 0x0a0a0a, 0xc24a12, 0xff7a45, 0x101010,
                0x202020, 0x948e86, 0x191919, 0xf3efea,
            ),
            (
                "ice", 0x7cd4ff, 0x7cd4ff, 0x7cd4ff, 0x0a0a0a, 0x3a9bd0, 0xa8e4ff, 0x101010,
                0x202020, 0x8b9099, 0x191919, 0xedeff3,
            ),
            (
                "champagne",
                0xe6c68a,
                0xe6c68a,
                0xe6c68a,
                0x0a0a0a,
                0xb08f52,
                0xf2ddb0,
                0x101010,
                0x202020,
                0x948e86,
                0x191919,
                0xf3efea,
            ),
            (
                "acid", 0xcdff3a, 0xcdff3a, 0xcdff3a, 0x0a0a0a, 0x8db51a, 0xdeff7a, 0x101010,
                0x202020, 0x8f8f8f, 0x191919, 0xf0f0f0,
            ),
            (
                "ultraviolet",
                0x9d7bff,
                0x9d7bff,
                0x9d7bff,
                0x0a0a0a,
                0x7a5ce6,
                0xbba3ff,
                0x101010,
                0x202020,
                0x8b9099,
                0x191919,
                0xedeff3,
            ),
            (
                "mint", 0x3df5b0, 0x3df5b0, 0x3df5b0, 0x0a0a0a, 0x1fa874, 0x8affd4, 0x101010,
                0x202020, 0x8f8f8f, 0x191919, 0xf0f0f0,
            ),
            (
                "rose", 0xff5fa2, 0xff5fa2, 0xff5fa2, 0x0a0a0a, 0xc2306e, 0xff9cc6, 0x101010,
                0x202020, 0x948e86, 0x191919, 0xf3efea,
            ),
            (
                "amber", 0xffb020, 0xffb020, 0xffb020, 0x0a0a0a, 0xc27f0a, 0xffcb66, 0x101010,
                0x202020, 0x948e86, 0x191919, 0xf3efea,
            ),
            (
                "teal", 0x2dd4bf, 0x2dd4bf, 0x2dd4bf, 0x0a0a0a, 0x12968a, 0x7fe8da, 0x101010,
                0x202020, 0x8b9099, 0x191919, 0xedeff3,
            ),
        ];
        for (spec, row) in THEMES.iter().zip(approved) {
            let (id, top, accent, bottom, on, from, to, raised, hairline, quiet, control, text) =
                row;
            assert_eq!(
                (
                    spec.id,
                    spec.accent_top,
                    spec.accent,
                    spec.accent_bottom,
                    spec.on_accent,
                    spec.progress_from,
                    spec.progress_to,
                    spec.raised,
                    spec.hairline,
                    spec.quiet,
                    spec.control,
                    spec.text,
                ),
                (
                    id, top, accent, bottom, on, from, to, raised, hairline, quiet, control, text
                ),
                "{id}"
            );
        }
    }

    #[test]
    fn destructive_stays_clear_of_every_accent() {
        for spec in THEMES {
            for fill in [spec.raised, spec.control] {
                for accent in [spec.accent, spec.accent_top, spec.accent_bottom] {
                    let distance = (0..3)
                        .map(|shift| {
                            let a = ((fill >> (shift * 8)) & 0xff) as f32;
                            let b = ((accent >> (shift * 8)) & 0xff) as f32;
                            (a - b) * (a - b)
                        })
                        .sum::<f32>();
                    assert!(
                        distance > 48.0 * 48.0,
                        "{}: a destructive {fill:#08x} is too close to {accent:#08x}",
                        spec.id
                    );
                }
            }
        }
    }

    #[test]
    fn black_is_the_default_and_switching_bumps_the_generation() {
        assert_eq!(theme(), Theme::Black);
        let before = theme_generation();
        set_theme(Theme::Black);
        assert_eq!(theme_generation(), before);
        set_theme(Theme::Ember);
        assert_eq!(theme(), Theme::Ember);
        assert_eq!(theme_generation(), before + 1);
        set_theme_id("ember");
        assert_eq!(theme_generation(), before + 1);
        set_theme_id("silver");
        assert_eq!(theme(), Theme::Silver);
        assert_eq!(theme_generation(), before + 2);
    }

    fn luminance(color: rune::Color) -> f32 {
        0.2126 * color.r + 0.7152 * color.g + 0.0722 * color.b
    }

    fn ratio(a: rune::Color, b: rune::Color) -> f32 {
        let (la, lb) = (luminance(a), luminance(b));
        let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
        (hi + 0.05) / (lo + 0.05)
    }

    fn painted(overlay: rune::Color, under: rune::Color) -> rune::Color {
        let a = overlay.a;
        rune::Color {
            r: overlay.r * a + under.r * (1.0 - a),
            g: overlay.g * a + under.g * (1.0 - a),
            b: overlay.b * a + under.b * (1.0 - a),
            a: 1.0,
        }
    }

    fn over_srgb(overlay: rune::Color, under: u32) -> u32 {
        let top = [overlay.r, overlay.g, overlay.b]
            .map(|v| (rune::color::srgb_encode(v) * 255.0).round());
        let channel = |shift: u32| {
            let u = ((under >> shift) & 0xff) as f32;
            let t = top[(2 - shift / 8) as usize];
            (t * overlay.a + u * (1.0 - overlay.a)).round() as u32
        };
        (channel(16) << 16) | (channel(8) << 8) | channel(0)
    }

    #[test]
    fn room_text_and_accent_controls_meet_aa_in_every_theme() {
        use crate::tokens::*;
        for theme in Theme::ALL {
            crate::set_theme(theme);
            for (role, ink, surface) in [
                ("text on page", fg(), BG),
                ("text on raised", fg(), raised()),
                ("muted on page", fg_quiet(), BG),
                ("offline detail on page", fg_tertiary(), BG),
                ("checked mark on accent", on_accent(), accent()),
            ] {
                let contrast = ratio(ink, surface);
                assert!(contrast >= 4.5, "{}: {role} {contrast:.2}:1", theme.id());
            }
        }
    }

    #[test]
    fn every_theme_keeps_every_painted_pair_legible() {
        use crate::tokens::*;
        use rune::Color;
        let ground = Color::BLACK;
        for theme in Theme::ALL {
            crate::set_theme(theme);
            let id = theme.id();

            for stop in [
                theme.spec().accent_top,
                theme.spec().accent,
                theme.spec().accent_bottom,
            ] {
                let hovered = over_srgb(primary_hover_fill(), stop);
                let pressed = over_srgb(primary_press_fill(), hovered);
                for state in [
                    stop,
                    hovered,
                    over_srgb(primary_press_fill(), stop),
                    pressed,
                ] {
                    let value = contrast_ratio(theme.spec().on_accent, state);
                    assert!(
                        value >= 4.5,
                        "{id}: the primary label is {value:.2}:1 on {state:#08x}"
                    );
                }
            }

            for (role, fill) in [
                ("progress start", progress_from()),
                ("progress end", progress_to()),
            ] {
                let value = ratio(fill, painted(track_fill(), ground));
                assert!(value >= 3.0, "{id}: {role} is {value:.2}:1 on its track");
                let on_ground = ratio(fill, ground);
                assert!(
                    on_ground >= 3.0,
                    "{id}: {role} is {on_ground:.2}:1 on black"
                );
            }

            let ring = ratio(focus_ring_color(), ground);
            assert!(ring >= 3.0, "{id}: the focus ring is {ring:.2}:1 on black");
            let checked = ratio(accent(), raised());
            assert!(
                checked >= 3.0,
                "{id}: a checked mark is {checked:.2}:1 on a raised surface"
            );

            for (role, surface) in [("raised", raised()), ("control", control_fill())] {
                let quiet = ratio(fg_quiet(), surface);
                assert!(quiet >= 4.5, "{id}: quiet text is {quiet:.2}:1 on {role}");
                let tertiary = ratio(fg_tertiary(), surface);
                assert!(
                    tertiary >= 4.5,
                    "{id}: tertiary text is {tertiary:.2}:1 on {role}"
                );
                for state in [
                    painted(control_hover(), surface),
                    painted(control_pressed(), surface),
                ] {
                    let quiet = ratio(fg_quiet(), state);
                    assert!(
                        quiet >= 4.5,
                        "{id}: quiet text is {quiet:.2}:1 in a hovered {role}"
                    );
                }
            }
            let text = ratio(fg(), raised());
            assert!(text >= 4.5, "{id}: text is {text:.2}:1 on raised");
            let switch = ratio(switch_on_fill(), switch_on_knob());
            assert!(
                switch >= 3.0,
                "{id}: the switch knob is {switch:.2}:1 on its on track"
            );
        }
        crate::set_theme(Theme::Silver);
    }
}
