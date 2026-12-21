pub const EXO_CINEMA_LOGO_PNG: &[u8] = include_bytes!("../assets/brand/logo.png");
pub const EXO_CINEMA_LOGO_SVG: &str = include_str!("../assets/brand/logo.svg");
pub const EXO_CINEMA_MARK_SVG: &str = include_str!("../assets/brand/mark.svg");

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{exo_cinema_app_icon, exo_cinema_mark};
    use rune::Color;

    #[test]
    fn cinema_brand_mark_and_app_icon_construct() {
        assert!(!EXO_CINEMA_LOGO_PNG.is_empty());
        assert!(EXO_CINEMA_LOGO_SVG.contains("<svg"));
        assert!(EXO_CINEMA_MARK_SVG.contains("<svg"));
        let _ = exo_cinema_mark(24.0, Color::WHITE);
        let _ = exo_cinema_app_icon(64.0);
    }
}
