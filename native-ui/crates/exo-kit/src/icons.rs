use crate::tokens::icon_stroke;
use rune::{Color, El, Icon, Shape, canvas};
use std::cell::RefCell;
use std::collections::HashMap;

thread_local! {
    static WEIGHTED: RefCell<HashMap<(&'static str, u32), &'static Icon>> = RefCell::new(HashMap::new());
}

pub fn weighted(glyph: &'static Icon, size: f32) -> &'static Icon {
    const KEY: &str = "stroke-width=\"";
    let Some(at) = glyph.body.find(KEY) else {
        return glyph;
    };
    let start = at + KEY.len();
    let Some(len) = glyph.body[start..].find('"') else {
        return glyph;
    };
    let hundredths = (icon_stroke(size) * glyph.view / size.max(1.0) * 100.0).round() as u32;
    let drawn = glyph.body[start..start + len].parse::<f32>();
    if drawn.is_ok_and(|w| (w * 100.0).round() as u32 == hundredths) {
        return glyph;
    }
    WEIGHTED.with(|cell| {
        *cell
            .borrow_mut()
            .entry((glyph.name, hundredths))
            .or_insert_with(|| {
                let old = &glyph.body[start..start + len];
                let w = hundredths as f32 / 100.0;
                let body = glyph
                    .body
                    .replace(&format!("{KEY}{old}\""), &format!("{KEY}{w}\""));
                Box::leak(Box::new(Icon {
                    name: Box::leak(format!("{}@{hundredths}", glyph.name).into_boxed_str()),
                    view: glyph.view,
                    body: Box::leak(body.into_boxed_str()),
                }))
            })
    })
}

fn exo_mark_paths() -> [Vec<[f32; 2]>; 3] {
    let slant = 1.75;
    let bar = |x: f32, y: f32, w: f32, h: f32| -> Vec<[f32; 2]> {
        vec![
            [x + slant, y],
            [x + w + slant, y],
            [x + w, y + h],
            [x, y + h],
        ]
    };
    [
        bar(16.8, 13.0, 36.0, 9.0),
        bar(14.0, 27.5, 24.0, 9.0),
        bar(11.2, 42.0, 36.0, 9.0),
    ]
}

pub fn exo_mark(size: f32, color: Color) -> El {
    let shape = exo_mark_paths()
        .into_iter()
        .fold(Shape::new().view_box(64.0, 64.0), |shape, bar| {
            shape.fill(bar, color)
        });
    canvas(shape).size(size, size)
}

pub fn exo_mark_bars(size: f32, color: Color, style: impl Fn(usize, El) -> El) -> El {
    rune::el()
        .size(size, size)
        .children(exo_mark_paths().into_iter().enumerate().map(|(i, bar)| {
            let shape = Shape::new().view_box(64.0, 64.0).fill(bar, color);
            style(i, canvas(shape).size(size, size).absolute(0.0, 0.0))
        }))
}

pub fn exo_app_icon(size: f32) -> El {
    rune::el()
        .size(size, size)
        .radius(size * 0.3)
        .continuous_corners()
        .fill(crate::tokens::app_icon_fill())
        .center()
        .child(exo_mark(size, Color::WHITE))
}

macro_rules! glyph {
    ($name:ident, $glyph:expr, $view:expr, $body:expr) => {
        const $name: Icon = Icon {
            name: $glyph,
            view: $view,
            body: $body,
        };
    };
}

macro_rules! icon_fn {
    ($name:ident, $small:ident, $large:ident) => {
        pub fn $name(size: f32, color: Color) -> El {
            let glyph = if size <= 16.0 { &$small } else { &$large };
            icon(weighted(glyph, size), size).color(color)
        }
    };
}

#[rustfmt::skip]
mod generated;
#[cfg(test)]
#[rustfmt::skip]
mod sources;

pub use generated::*;

pub const PLAY_ICON_CENTER_NUDGE: f32 = 0.06;

pub fn round_play_icon(size: f32, color: Color) -> El {
    icon_play(size, color).ml(size * PLAY_ICON_CENTER_NUDGE)
}

pub use crate::brand::*;

pub fn icon_fullscreen_enter(size: f32, color: Color) -> El {
    icon_fullscreen(size, color)
}

pub fn icon_subtitles(size: f32, color: Color) -> El {
    icon_list(size, color)
}

pub fn icon_download_duotone(size: f32, color: Color) -> El {
    icon_download(size, color)
}

pub fn icon_gallery_duotone(size: f32, color: Color) -> El {
    icon_gallery(size, color)
}

pub fn icon_gamepad_duotone(size: f32, color: Color) -> El {
    icon_gamepad(size, color)
}

pub fn icon_hard_drive_duotone(size: f32, color: Color) -> El {
    icon_hard_drive(size, color)
}

pub fn icon_headphones_duotone(size: f32, color: Color) -> El {
    icon_headphones(size, color)
}

pub fn icon_keyboard_duotone(size: f32, color: Color) -> El {
    icon_keyboard(size, color)
}

pub fn icon_microphone_duotone(size: f32, color: Color) -> El {
    icon_microphone(size, color)
}

pub fn icon_mouse_duotone(size: f32, color: Color) -> El {
    icon_mouse(size, color)
}

pub fn icon_shield_duotone(size: f32, color: Color) -> El {
    icon_shield(size, color)
}

pub fn icon_sparkles_duotone(size: f32, color: Color) -> El {
    icon_sparkles(size, color)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fnv(text: &str) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for c in text.chars().filter(|c| *c != '\r') {
            h ^= c as u64;
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        h
    }

    const SOLID_NAMES: [&str; 15] = [
        "icon_bookmark_filled",
        "icon_chat_filled",
        "icon_grid_filled",
        "icon_heart",
        "icon_library_filled",
        "icon_more_horiz",
        "icon_mouse_filled",
        "icon_music_filled",
        "icon_play",
        "icon_record_dot",
        "icon_settings_filled",
        "icon_sparkles_filled",
        "icon_star_filled",
        "icon_stop",
        "icon_store_filled",
    ];

    struct Knockout {
        glyph: &'static str,
        holes: [&'static [[f32; 2]]; 2],
        outside: [[f32; 2]; 2],
    }

    const KNOCKOUTS: &[Knockout] = &[
        Knockout {
            glyph: "lock-fill",
            holes: [&[[8.0, 10.5]], &[[10.0, 13.0]]],
            outside: [[1.5, 10.5], [2.5, 13.0]],
        },
        Knockout {
            glyph: "keyboard-fill",
            holes: [
                &[[5.0, 6.5], [8.0, 6.5], [11.0, 6.5], [8.0, 9.5]],
                &[[6.0, 8.0], [10.0, 8.0], [14.0, 8.0], [10.0, 12.0]],
            ],
            outside: [[0.6, 8.0], [1.4, 10.0]],
        },
        Knockout {
            glyph: "info-fill",
            holes: [&[[8.0, 5.0], [8.0, 9.5]], &[[10.0, 6.5], [10.0, 12.0]]],
            outside: [[8.0, 0.6], [10.0, 0.9]],
        },
        Knockout {
            glyph: "zoom-in-fill",
            holes: [
                &[[7.0, 7.0], [7.0, 5.5], [5.5, 7.0]],
                &[[9.0, 9.0], [9.0, 7.5], [7.5, 9.0]],
            ],
            outside: [[7.0, 0.8], [9.0, 1.7]],
        },
        Knockout {
            glyph: "eye-fill",
            holes: [&[[8.0, 8.0]], &[[10.0, 10.0]]],
            outside: [[8.0, 2.6], [10.0, 4.0]],
        },
        Knockout {
            glyph: "settings-fill",
            holes: [&[[8.0, 8.0]], &[[10.0, 10.0]]],
            outside: [[8.0, 0.6], [10.0, 1.2]],
        },
        Knockout {
            glyph: "home-fill",
            holes: [&[[8.0, 12.5]], &[[10.0, 15.0]]],
            outside: [[1.1, 10.0], [2.5, 12.0]],
        },
        Knockout {
            glyph: "globe-fill",
            holes: [&[[8.0, 8.0], [5.0, 8.0]], &[[10.0, 10.0], [5.0, 10.0]]],
            outside: [[8.0, 0.6], [10.0, 1.0]],
        },
    ];

    fn glyph(name: &str, index: usize) -> &'static Icon {
        let (_, small, large) = generated::GLYPHS
            .iter()
            .find(|(n, _, _)| *n == name)
            .unwrap_or_else(|| panic!("no icon {name}"));
        [*small, *large][index]
    }

    fn bounds(icon: &Icon, px: u32) -> [usize; 4] {
        let cov = rune::text::icon_coverage(icon, px);
        let side = px as usize;
        let lit: Vec<(usize, usize)> = (0..side * side)
            .filter(|&i| cov[i] > 0)
            .map(|i| (i % side, i / side))
            .collect();
        [
            lit.iter().map(|p| p.0).min().unwrap(),
            lit.iter().map(|p| p.1).min().unwrap(),
            lit.iter().map(|p| p.0).max().unwrap(),
            lit.iter().map(|p| p.1).max().unwrap(),
        ]
    }

    #[test]
    fn knockouts_are_real_holes_and_nothing_paints_outside() {
        const ZOOM: u32 = 8;
        for knockout in KNOCKOUTS {
            for (index, view) in [(0, 16u32), (1, 20u32)] {
                let side = view * ZOOM;
                let cov = rune::text::icon_coverage(glyph(knockout.glyph, index), side);
                let at = |[x, y]: [f32; 2]| {
                    cov[(y * ZOOM as f32) as usize * side as usize + (x * ZOOM as f32) as usize]
                };
                for &hole in knockout.holes[index] {
                    assert_eq!(at(hole), 0, "{} {view}: hole {hole:?}", knockout.glyph);
                }
                let outside = knockout.outside[index];
                assert_eq!(
                    at(outside),
                    0,
                    "{} {view}: paint outside at {outside:?}",
                    knockout.glyph
                );
            }
        }
    }

    #[test]
    fn filled_twins_keep_their_outline_bounds() {
        for (name, _, _) in generated::GLYPHS {
            let Some(outline) = name.strip_suffix("-fill") else {
                continue;
            };
            for (index, px) in [(0, 16u32), (1, 20u32)] {
                let filled = bounds(glyph(name, index), px);
                let stroked = bounds(glyph(outline, index), px);
                assert!(
                    filled.iter().zip(stroked).all(|(a, b)| a.abs_diff(b) <= 1),
                    "{name} {px}: filled {filled:?} outline {stroked:?}"
                );
            }
        }
    }

    #[test]
    fn solid_names_draw_the_filled_twin_and_the_rest_stay_outline() {
        let mut solid = 0;
        for line in include_str!("icons/generated.rs").lines() {
            let Some(args) = line.strip_prefix("icon_fn!(") else {
                continue;
            };
            let args: Vec<&str> = args.trim_end_matches(");").split(", ").collect();
            let (name, glyphs) = (args[0], &args[1..]);
            let filled = glyphs.iter().all(|g| g.contains("_FILL_"));
            if SOLID_NAMES.contains(&name) {
                solid += 1;
                assert!(filled || name == "icon_more_horiz", "{name} must be solid");
            } else if !name.ends_with("_filled") {
                assert!(
                    glyphs.iter().all(|g| !g.contains("_FILL_")),
                    "{name} must stay an outline"
                );
            }
        }
        assert_eq!(solid, SOLID_NAMES.len());
        for index in [0, 1] {
            assert!(
                std::ptr::eq(glyph("more-fill", index), glyph("more", index)),
                "icon_more_horiz draws the dots, which are solid in both twins"
            );
        }
    }

    #[test]
    fn native_sizes_and_filled_glyphs_are_not_reweighted() {
        for (name, small, large) in generated::GLYPHS {
            assert!(std::ptr::eq(weighted(small, 16.0), *small), "{name} 16");
            assert!(std::ptr::eq(weighted(large, 20.0), *large), "{name} 20");
            if !small.body.contains("stroke-width=") {
                assert!(std::ptr::eq(weighted(small, 12.0), *small), "{name} 12");
            }
        }
    }

    #[test]
    fn every_svg_on_disk_is_part_of_the_generated_set() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/icons");
        for folder in ["", "16/"] {
            for entry in std::fs::read_dir(root.join(folder)).unwrap() {
                let file = entry.unwrap().file_name().into_string().unwrap();
                if !file.ends_with(".svg") {
                    continue;
                }
                let name = format!("{folder}{file}");
                assert!(
                    sources::SOURCES.iter().any(|(known, _, _)| *known == name),
                    "{name} is not generated; run tools/gen-icons.mjs"
                );
            }
        }
    }

    #[test]
    fn generated_rust_matches_the_svg_sources() {
        assert_eq!(
            fnv(include_str!("icons/generated.rs")),
            sources::GENERATED_FNV,
            "generated.rs was edited without running tools/gen-icons.mjs"
        );
        for (name, text, hash) in sources::SOURCES {
            assert_eq!(
                fnv(text),
                *hash,
                "source {name} changed; regenerate the icons"
            );
        }
    }

    #[test]
    fn every_icon_rasterises_at_16_and_20() {
        for (name, small, large) in generated::GLYPHS {
            for (glyph, px) in [(*small, 16u32), (*large, 20u32)] {
                let cov = rune::text::icon_coverage(glyph, px);
                let lit = cov.iter().filter(|&&a| a > 0).count();
                assert!(lit > 0, "icon {name} rendered empty coverage at {px}px");
            }
        }
    }

    #[test]
    fn every_icon_rasterises_at_the_scaled_sizes() {
        for (name, small, large) in generated::GLYPHS {
            for px in [13u32, 14, 15, 24] {
                let base = if px <= 16 { *small } else { *large };
                let cov = rune::text::icon_coverage(weighted(base, px as f32), px);
                let lit = cov.iter().filter(|&&a| a > 0).count();
                assert!(lit > 0, "icon {name} rendered empty coverage at {px}px");
            }
        }
    }
}
