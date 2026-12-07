use exo_kit::{
    BG, ExoScrollBar, FG, PAGE_BOTTOM, PAGE_TOP, TOP_BAR_H, divider_strong, fg_tertiary,
    page_scroll_fade, type_label, type_page_title,
};
use rune::{El, ScrollSpec, col, row, text};

pub const MIN_WINDOW_W: f32 = 640.0;
pub const RAIL_GAP: f32 = 16.0;
pub const GRID_GAP_X: f32 = 16.0;
pub const GRID_GAP_Y: f32 = 28.0;
pub const SECTION_GAP: f32 = 44.0;
pub const SHELF_RISE: f32 = 26.0;
pub const SECTION_HEAD_GAP: f32 = 10.0;
pub const COPY_MAX: f32 = 660.0;
pub const READ_MAX: f32 = 620.0;
pub const HERO_COPY_MAX: f32 = 680.0;
pub const SHEET_MAX_W: f32 = 1080.0;
pub const SHEET_MAX_H: f32 = 720.0;
pub const HIT_MIN: f32 = 28.0;
pub const EPISODE_CARD_MAX: f32 = 360.0;
pub const DOCK_SIDE: f32 = 20.0;

pub fn gutter(w: f32) -> f32 {
    (w * 0.01875).clamp(24.0, 72.0)
}

pub fn content_w(w: f32) -> f32 {
    (w - gutter(w) * 2.0).max(1.0)
}

pub fn hero_h(w: f32, h: f32) -> f32 {
    let width_led = w * 0.34;
    let height_led = h * 0.52;
    let want = width_led.max(height_led).min(h * 0.62).min(940.0);
    want.clamp(240.0, (h - 120.0).max(240.0))
}

pub fn poster_w(w: f32) -> f32 {
    (w * 0.10).clamp(132.0, 240.0)
}

pub fn wide_w(w: f32) -> f32 {
    (w * 0.15).clamp(250.0, 300.0)
}

pub fn dock_w(w: f32) -> f32 {
    (w * 0.74).clamp(560.0, 1100.0)
}

pub fn dock_right(w: f32) -> f32 {
    DOCK_SIDE + ((w - DOCK_SIDE * 2.0 - dock_w(w)) * 0.5).max(0.0)
}

pub fn cast_w(w: f32) -> f32 {
    (w * 0.058).clamp(72.0, 116.0)
}

pub fn sheet_top(h: f32) -> f32 {
    (h * 0.095).clamp(TOP_BAR_H + 8.0, 96.0)
}

pub fn sheet_size(w: f32, h: f32, want_w: f32, want_h: f32) -> (f32, f32) {
    let side = (w * 0.09).clamp(20.0, 240.0);
    let width = (w - side * 2.0).clamp(MIN_WINDOW_W.min(w) * 0.5, want_w.min(SHEET_MAX_W));
    let top = sheet_top(h);
    let bottom = (h * 0.045).clamp(24.0, 56.0);
    let height = (h - top - bottom).clamp(240.0, want_h.min(SHEET_MAX_H));
    (
        width.min(w - 16.0).max(240.0),
        height.min(h - 24.0).max(200.0),
    )
}

pub fn columns(avail: f32, tile: f32, gap: f32) -> usize {
    if avail <= 0.0 || tile <= 0.0 {
        return 1;
    }
    (((avail + gap) / (tile + gap)).floor() as usize).max(1)
}

pub fn fitted_tile(avail: f32, min_w: f32, gap: f32, max_cols: usize) -> (usize, f32) {
    let count = columns(avail, min_w, gap).min(max_cols.max(1));
    let each = ((avail - (count - 1) as f32 * gap) / count as f32)
        .floor()
        .max(1.0);
    (count, each)
}
pub fn episode_cols(w: f32) -> usize {
    let avail = content_w(w);
    ((((avail + GRID_GAP_X) / (EPISODE_CARD_MAX + GRID_GAP_X)) - 1.0e-3).ceil() as usize)
        .clamp(1, 10)
}

pub fn episode_card_w(w: f32) -> f32 {
    let avail = content_w(w);
    let cols = episode_cols(w);
    ((avail - (cols - 1) as f32 * GRID_GAP_X) / cols as f32)
        .floor()
        .max(1.0)
}

pub fn top_bar_fit(w: f32) -> TopBarFit {
    TopBarFit {
        search_w: if w >= 1360.0 {
            220.0
        } else if w >= 880.0 {
            (w * 0.145).clamp(128.0, 200.0)
        } else {
            36.0
        },
        search_words: w >= 880.0,
        show_profile: w >= 1040.0,
        show_updates: w >= 1180.0,
        compact_tabs: w < 980.0,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TopBarFit {
    pub search_w: f32,
    pub search_words: bool,
    pub show_profile: bool,
    pub show_updates: bool,
    pub compact_tabs: bool,
}

pub fn page_shell(key: &str, children: Vec<El>, w: f32, h: f32) -> El {
    let _ = h;
    col()
        .key(key.to_string())
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(BG)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .scroll_fade(page_scroll_fade())
        .child(
            col()
                .w_full()
                .px(gutter(w))
                .pt(PAGE_TOP)
                .pb(PAGE_BOTTOM)
                .gap(SECTION_GAP)
                .children(children),
        )
        .exo_page_scroll_bar()
}

pub fn page_head(key: &str, title: &str, count: Option<usize>, actions: Option<El>) -> El {
    let mut label = row().grow(1.0).min_w(0.0).gap(10.0).center_y().child(
        text(title.to_string())
            .key(format!("{key}-title"))
            .font(type_page_title())
            .color(FG)
            .min_w(0.0)
            .truncate()
            .help(title.to_string()),
    );
    if let Some(n) = count {
        label = label.child(
            text(n.to_string())
                .key(format!("{key}-count"))
                .font(type_label())
                .color(fg_tertiary()),
        );
    }
    let mut line = row().w_full().min_h(40.0).gap(16.0).center_y().child(label);
    if let Some(actions) = actions {
        line = line.child(actions);
    }
    col()
        .key(format!("{key}-head-block"))
        .w_full()
        .gap(SECTION_HEAD_GAP)
        .child(line)
        .child(divider_strong())
}

pub fn section_head(key: &str, title: &str, aside: Option<El>, action: Option<El>) -> El {
    let label = row()
        .grow(1.0)
        .min_w(0.0)
        .gap(8.0)
        .center_y()
        .child(
            text(title.to_string())
                .key(format!("{key}-title"))
                .font(exo_kit::type_title())
                .color(FG)
                .min_w(0.0)
                .truncate()
                .help(title.to_string()),
        )
        .children(aside);
    row()
        .key(format!("{key}-head"))
        .w_full()
        .min_h(24.0)
        .gap(12.0)
        .center_y()
        .justify_between()
        .child(label)
        .children(action)
}

pub fn rail(key: &str, tiles: Vec<El>, w: f32) -> El {
    let _ = w;
    row()
        .key(format!("{key}-rail"))
        .w_full()
        .gap(RAIL_GAP)
        .pb(6.0)
        .scroll_x()
        .scroll_edge_fade(12.0)
        .children(tiles)
        .exo_scroll_bar_horizontal()
}

pub fn wrap_grid(key: &str, tiles: Vec<El>, gap_y: f32) -> El {
    row()
        .key(format!("{key}-grid"))
        .w_full()
        .flex_wrap()
        .gaps(gap_y, GRID_GAP_X)
        .children(tiles)
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gutters_grow_with_the_window_and_never_exceed_a_twelfth() {
        let mut last = 0.0;
        for w in (MIN_WINDOW_W as u32..=3840).step_by(40) {
            let g = gutter(w as f32);
            assert!(g >= last, "gutter shrank at {w}");
            assert!((24.0..=72.0).contains(&g), "gutter {g} at {w}");
            last = g;
        }
        assert!((gutter(1280.0) - 24.0).abs() < 0.01);
        assert!((gutter(2560.0) - 48.0).abs() < 0.01);
    }

    #[test]
    fn a_wider_window_shows_more_posters_and_never_fewer() {
        let mut last = 0;
        for w in (MIN_WINDOW_W as u32..=3840).step_by(16) {
            let count = columns(content_w(w as f32), poster_w(w as f32), RAIL_GAP);
            assert!(
                count >= last,
                "posters dropped at {w}: {count} after {last}"
            );
            last = count;
        }
        assert!(columns(content_w(1920.0), poster_w(1920.0), RAIL_GAP) >= 6);
        assert!(columns(content_w(2560.0), poster_w(2560.0), RAIL_GAP) >= 8);
    }

    #[test]
    fn tiles_stay_a_readable_size_and_never_go_giant() {
        for w in [640.0, 900.0, 1280.0, 1920.0, 2560.0, 3440.0, 3840.0] {
            let p = poster_w(w);
            assert!((132.0..=240.0).contains(&p), "poster {p} at {w}");
            let wide = wide_w(w);
            assert!((250.0..=300.0).contains(&wide), "wide {wide} at {w}");
        }
    }

    #[test]
    fn the_hero_fills_the_width_and_leaves_room_for_a_shelf() {
        for (w, h) in [
            (640.0, 400.0),
            (1280.0, 720.0),
            (1920.0, 1080.0),
            (2560.0, 1440.0),
            (3840.0, 2160.0),
            (900.0, 1400.0),
        ] {
            let hero = hero_h(w, h);
            assert!(hero >= 240.0, "hero {hero} at {w}x{h}");
            assert!(hero <= h - 140.0 + 0.01, "hero {hero} crowds {h}");
        }
        assert!(hero_h(2560.0, 1440.0) > hero_h(1280.0, 720.0));
    }

    #[test]
    fn sheets_clamp_inside_the_window_at_every_size() {
        for (w, h) in [
            (640.0, 400.0),
            (1280.0, 720.0),
            (1920.0, 1080.0),
            (2560.0, 1440.0),
            (3440.0, 1440.0),
            (3840.0, 2160.0),
            (900.0, 1400.0),
        ] {
            let (sw, sh) = sheet_size(w, h, 1080.0, 720.0);
            assert!(sw <= w - 16.0, "sheet {sw} in {w}");
            assert!(sh <= h - 24.0, "sheet {sh} in {h}");
            assert!(sw >= 240.0);
            assert!(sh >= 200.0);
        }
        let (wide, tall) = sheet_size(2560.0, 1440.0, 1080.0, 720.0);
        assert!((wide - 1080.0).abs() < 0.01);
        assert!((tall - 720.0).abs() < 0.01);
    }

    #[test]
    fn the_bar_gives_up_decorations_before_it_gives_up_rooms() {
        let narrow = top_bar_fit(640.0);
        assert!(!narrow.search_words);
        assert!(!narrow.show_profile);
        assert!(!narrow.show_updates);
        assert!(narrow.compact_tabs);
        let wide = top_bar_fit(2560.0);
        assert!(wide.search_words);
        assert!(wide.show_profile);
        assert!(wide.show_updates);
        let mut last = 0.0;
        for w in (MIN_WINDOW_W as u32..=2560).step_by(20) {
            let fit = top_bar_fit(w as f32);
            assert!(fit.search_w >= last);
            last = fit.search_w;
        }
    }

    #[test]
    fn the_player_dock_follows_the_window_and_stops_at_its_bounds() {
        for w in [640.0, 900.0, 1280.0, 1920.0, 2560.0, 3440.0, 3840.0] {
            let dock = dock_w(w);
            assert!(
                (560.0..=1100.0).contains(&dock),
                "dock {dock} at {w} is outside its bounds"
            );
            assert!(
                dock <= w - DOCK_SIDE * 2.0 + 0.01,
                "dock {dock} overflowed a {w} window"
            );
            assert!(
                dock_right(w) >= DOCK_SIDE - 0.01,
                "dock right {} at {w} left the window",
                dock_right(w)
            );
            assert!(
                dock_right(w) + dock <= w - DOCK_SIDE + 0.01,
                "dock right {} plus {dock} at {w} runs past the dock row",
                dock_right(w)
            );
        }
        assert_eq!(dock_w(640.0), 560.0);
        assert!((dock_w(1280.0) - 947.2).abs() < 0.1);
        assert_eq!(dock_w(1920.0), 1100.0);
        assert_eq!(dock_w(3840.0), 1100.0);
        assert!(dock_right(1280.0) > 20.0);
        assert_eq!(dock_right(640.0), 40.0);
    }

    #[test]
    fn episode_columns_grow_with_the_window() {
        let mut last = 0;
        let mut w = MIN_WINDOW_W;
        while w <= 3840.0 {
            let cols = episode_cols(w);
            assert!(cols >= last, "episode columns shrank at {w}");
            last = cols;
            let each = episode_card_w(w);
            assert!(
                each <= EPISODE_CARD_MAX + 1.0,
                "episode card {each} wider than its max at {w}"
            );
            assert!(each >= 230.0, "episode card {each} too narrow at {w}");
            w += 40.0;
        }
        assert_eq!(episode_cols(MIN_WINDOW_W), 2);
        assert_eq!(episode_cols(1280.0), 4);
        assert_eq!(episode_cols(1920.0), 5);
        assert_eq!(episode_cols(2560.0), 7);
        assert_eq!(episode_cols(3840.0), 10);
    }
}
