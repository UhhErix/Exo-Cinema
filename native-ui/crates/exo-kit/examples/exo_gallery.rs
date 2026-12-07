#![forbid(unsafe_code)]

use exo_kit::gallery::{Gallery, GalleryGround, gallery_view};
use exo_kit::{EXO_GLASS_POLICY, EXO_MAX_BACKDROP_BLURS, FONT_FAMILIES, FONTS};
use rune::{App, AppSpec};

fn load(path: std::path::PathBuf) -> Option<rune::Pixels> {
    let bytes = std::fs::read(path).ok()?;
    let cache = rune::ImageCache::with_budget(std::sync::Arc::new(|| {}), 256 << 20);
    let img = cache.load(bytes);
    img.wait().ok()?;
    Some(img.pixels().clone())
}

fn init() -> Gallery {
    let over_art = std::env::args().any(|a| a == "--art");
    let mut g = Gallery::new(if over_art {
        GalleryGround::Art
    } else {
        GalleryGround::Void
    });
    g.height = 1440.0;
    if let Some(dir) = std::env::var_os("LOCALAPPDATA").map(|l| {
        std::path::PathBuf::from(l)
            .join("ExoLauncher")
            .join("covers")
    }) {
        g.art = load(dir.join("hero_steam_2215430.jpg"));
        g.covers = ["1245620", "1091500", "814380", "292030"]
            .iter()
            .map(|id| load(dir.join(format!("{id}_2x.jpg"))))
            .collect();
    }
    g
}

fn main() {
    let mut spec = AppSpec::new("Exo kit", (1920.0, 1440.0), init, gallery_view);
    spec.fonts = FONTS;
    spec.families = FONT_FAMILIES;
    App::new(spec)
        .glass(EXO_GLASS_POLICY)
        .max_backdrop_blurs(EXO_MAX_BACKDROP_BLURS)
        .run();
}
