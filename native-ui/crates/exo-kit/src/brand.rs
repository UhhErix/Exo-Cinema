use rune::{Color, El, Icon, icon};

pub const EXO_CINEMA_LOGO_PNG: &[u8] = include_bytes!("../assets/brand/logo.png");
pub const EXO_CINEMA_LOGO_SVG: &str = include_str!("../assets/brand/logo.svg");
pub const EXO_CINEMA_MARK_SVG: &str = include_str!("../assets/brand/mark.svg");

const ICON_EXO_CINEMA_TICKET: Icon = Icon {
    name: "exo-cinema-ticket",
    view: 64.0,
    body: r#"<path fill="currentColor" fill-rule="evenodd" d="M12.03 21.55 L12.13 21.14 L12.25 20.77 L12.41 20.44 L12.60 20.13 L12.81 19.87 L13.05 19.64 L13.33 19.44 L13.63 19.28 L13.96 19.16 L14.32 19.07 L14.71 19.02 L15.13 19.00 L53.93 19.00 L54.34 19.02 L54.71 19.07 L55.03 19.16 L55.32 19.28 L55.56 19.44 L55.75 19.64 L55.91 19.87 L56.02 20.13 L56.09 20.44 L56.11 20.77 L56.09 21.14 L56.03 21.55 L51.97 42.45 L51.87 42.86 L51.75 43.23 L51.59 43.56 L51.40 43.87 L51.19 44.13 L50.95 44.36 L50.67 44.56 L50.37 44.72 L50.04 44.84 L49.68 44.93 L49.29 44.98 L48.87 45.00 L10.07 45.00 L9.66 44.98 L9.29 44.93 L8.97 44.84 L8.68 44.72 L8.44 44.56 L8.25 44.36 L8.09 44.13 L7.98 43.87 L7.91 43.56 L7.89 43.23 L7.91 42.86 L7.97 42.45 Z M14.60 32.00 L14.49 32.45 L14.34 32.90 L14.14 33.34 L13.91 33.76 L13.64 34.17 L13.33 34.56 L12.99 34.92 L12.62 35.25 L12.23 35.56 L11.81 35.82 L11.38 36.06 L10.93 36.25 L10.48 36.40 L10.02 36.51 L9.56 36.58 L9.11 36.60 L8.66 36.58 L8.23 36.51 L7.81 36.40 L7.41 36.25 L7.04 36.06 L6.70 35.82 L6.39 35.56 L6.12 35.25 L5.88 34.92 L5.68 34.56 L5.52 34.17 L5.41 33.76 L5.34 33.34 L5.31 32.90 L5.33 32.45 L5.40 32.00 L5.51 31.55 L5.66 31.10 L5.86 30.66 L6.09 30.24 L6.36 29.83 L6.67 29.44 L7.01 29.08 L7.38 28.75 L7.77 28.44 L8.19 28.18 L8.62 27.94 L9.07 27.75 L9.52 27.60 L9.98 27.49 L10.44 27.42 L10.89 27.40 L11.34 27.42 L11.77 27.49 L12.19 27.60 L12.59 27.75 L12.96 27.94 L13.30 28.18 L13.61 28.44 L13.88 28.75 L14.12 29.08 L14.32 29.44 L14.48 29.83 L14.59 30.24 L14.66 30.66 L14.69 31.10 L14.67 31.55 Z M58.60 32.00 L58.49 32.45 L58.34 32.90 L58.14 33.34 L57.91 33.76 L57.64 34.17 L57.33 34.56 L56.99 34.92 L56.62 35.25 L56.23 35.56 L55.81 35.82 L55.38 36.06 L54.93 36.25 L54.48 36.40 L54.02 36.51 L53.56 36.58 L53.11 36.60 L52.66 36.58 L52.23 36.51 L51.81 36.40 L51.41 36.25 L51.04 36.06 L50.70 35.82 L50.39 35.56 L50.12 35.25 L49.88 34.92 L49.68 34.56 L49.52 34.17 L49.41 33.76 L49.34 33.34 L49.31 32.90 L49.33 32.45 L49.40 32.00 L49.51 31.55 L49.66 31.10 L49.86 30.66 L50.09 30.24 L50.36 29.83 L50.67 29.44 L51.01 29.08 L51.38 28.75 L51.77 28.44 L52.19 28.18 L52.62 27.94 L53.07 27.75 L53.52 27.60 L53.98 27.49 L54.44 27.42 L54.89 27.40 L55.34 27.42 L55.77 27.49 L56.19 27.60 L56.59 27.75 L56.96 27.94 L57.30 28.18 L57.61 28.44 L57.88 28.75 L58.12 29.08 L58.32 29.44 L58.48 29.83 L58.59 30.24 L58.66 30.66 L58.69 31.10 L58.67 31.55 Z M42.29 21.00 L43.99 21.00 L43.48 23.60 L41.78 23.60 Z M41.37 25.70 L43.07 25.70 L42.57 28.30 L40.87 28.30 Z M40.46 30.40 L42.16 30.40 L41.66 33.00 L39.96 33.00 Z M39.55 35.10 L41.25 35.10 L40.74 37.70 L39.04 37.70 Z M38.63 39.80 L40.33 39.80 L39.83 42.40 L38.13 42.40 Z"/>"#,
};

pub fn exo_cinema_mark(size: f32, color: Color) -> El {
    icon(&ICON_EXO_CINEMA_TICKET, size).color(color)
}

pub fn exo_cinema_app_icon(size: f32) -> El {
    let r = size * 0.3;
    let full = || rune::el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
    rune::el()
        .size(size, size)
        .radius(r)
        .continuous_corners()
        .clip_rounded(r)
        .linear_gradient(
            std::f32::consts::PI,
            [
                (0.0, crate::app_icon_top()),
                (0.45, crate::app_icon_mid()),
                (1.0, crate::app_icon_bottom()),
            ],
        )
        .border_gradient(1.0, Color::WHITE.alpha(0.47), Color::WHITE.alpha(0.16))
        .child(full().radial_gradient(
            [0.5, -0.1],
            size * 0.75,
            [(0.0, Color::WHITE.alpha(0.12)), (1.0, Color::TRANSPARENT)],
        ))
        .child(full().center().child(exo_cinema_mark(size, Color::WHITE)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cinema_brand_mark_and_app_icon_construct() {
        assert!(!EXO_CINEMA_LOGO_PNG.is_empty());
        assert!(EXO_CINEMA_LOGO_SVG.contains("<svg"));
        assert!(EXO_CINEMA_MARK_SVG.contains("<svg"));
        let _ = exo_cinema_mark(24.0, Color::WHITE);
        let _ = exo_cinema_app_icon(64.0);
    }
}
