use crate::image_cache::ArtRoom;
use crate::shell::resolve_art;
use crate::state::AppState;
use exo_kit::{BG, art_image, art_placeholder, hex, placeholder_fill};
use rune::{El, el};

const GROUNDS: [u32; 10] = [
    0x16303a, 0x2a1d33, 0x3a2320, 0x1d2a20, 0x241f2e, 0x14323c, 0x33261a, 0x1b2430, 0x30202c,
    0x20262e,
];
const LIGHTS: [u32; 10] = [
    0x4f8fa8, 0xa8749c, 0xc4785a, 0x6f9c74, 0x8d7bb5, 0x5aa6b8, 0xc0975c, 0x6f8db5, 0xa9698f,
    0x7c8f9c,
];

fn digest(url: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in url.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

pub fn palette_for(url: &str) -> (u32, u32) {
    let h = digest(url);
    let i = (h % GROUNDS.len() as u64) as usize;
    let j = ((h >> 8) % LIGHTS.len() as u64) as usize;
    (GROUNDS[i], LIGHTS[(i + j) % LIGHTS.len()])
}

pub fn synthetic(key: &str, radius: f32, w: f32, h: f32) -> El {
    let (ground, light) = palette_for(key);
    let d = digest(key);
    let light_x = 0.10 + ((d >> 24) % 62) as f32 / 100.0;
    let light_y = 0.08 + ((d >> 32) % 48) as f32 / 100.0;
    let blob = (w * 0.66).max(48.0);
    let bx = w * light_x - blob * 0.5;
    let by = h * light_y - blob * 0.5;
    let angle = 90.0 + ((d >> 16) % 70) as f32;
    let horizon = (h * (0.42 + ((d >> 40) % 30) as f32 / 100.0)).max(8.0);

    let mut layer = el()
        .key(format!("art-{key}"))
        .w_full()
        .h_full()
        .radius(radius)
        .clip_rounded(radius)
        .fill(hex(ground, 1.0))
        .child(
            el()
                .absolute(bx, by)
                .size(blob, blob * 0.92)
                .radius(blob * 0.46)
                .blur(blob * 0.16)
                .fill(hex(light, 0.62)),
        )
        .child(
            el()
                .pin(Some(0.0), None, Some(0.0), Some(0.0))
                .h(horizon)
                .pt(horizon * 0.9)
                .linear_gradient(
                    angle,
                    [
                        (0.0, hex(light, 0.0)),
                        (0.62, hex(light, 0.22)),
                        (1.0, BG.alpha(0.46)),
                    ],
                ),
        );
    layer = layer.child(
        el()
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .linear_gradient(
                180.0,
                [
                    (0.0, BG.alpha(0.0)),
                    (0.72, BG.alpha(0.10)),
                    (1.0, BG.alpha(0.55)),
                ],
            ),
    );
    layer
}

pub fn art_layer(
    state: &AppState,
    url: Option<&str>,
    room: ArtRoom,
    max_dim: f32,
    scale: f32,
    radius: f32,
    w: f32,
    h: f32,
) -> El {
    let Some(url) = url.map(str::trim).filter(|u| !u.is_empty()) else {
        return el().w_full().h_full().child(art_placeholder());
    };
    if state.demo_art {
        return synthetic(url, radius, w, h);
    }
    match resolve_art(state, Some(url), room, max_dim, scale) {
        Some(image) => art_image(Some(image.pixels()), radius),
        None => el().w_full().h_full().child(art_placeholder()),
    }
}

pub fn framed(layer: El, radius: f32) -> El {
    el()
        .w_full()
        .h_full()
        .radius(radius)
        .continuous_corners()
        .clip_rounded(radius)
        .child(layer)
}

pub fn cover(state: &AppState, url: Option<&str>, radius: f32, w: f32, h: f32) -> El {
    let layer = art_layer(
        state,
        url,
        ArtRoom::Browse,
        (h * 1.25).max(w),
        1.0,
        radius,
        w,
        h,
    );
    framed(layer, radius)
}

pub fn backdrop(state: &AppState, url: Option<&str>, w: f32, h: f32, scale: f32) -> El {
    let px = (w * scale).ceil().clamp(1440.0, 3840.0);
    let layer = art_layer(state, url, ArtRoom::Detail, px, scale, 0.0, w, h);
    el()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .child(layer.w_full().h_full())
}

pub fn still_placeholder() -> El {
    el().w_full().h_full().fill(placeholder_fill())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_title_gets_a_stable_colour_that_differs_from_its_neighbours() {
        let a = palette_for("jf:movie-1");
        assert_eq!(a, palette_for("jf:movie-1"));
        let mut seen = std::collections::BTreeSet::new();
        for i in 0..40 {
            seen.insert(palette_for(&format!("jf:item-{i}")));
        }
        assert!(seen.len() >= 8, "only {} palettes over 40 titles", seen.len());
    }
}
