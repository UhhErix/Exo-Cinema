use crate::state::AppState;
use crate::{player_stats, player_tracks};
use exo_kit::{
    ExoGlass, FG, RADIUS_PANEL, TRANSPARENT, apply_glass, fg_muted, type_small, type_title,
};
use rune::{Cx, El, col, el, row, text};

pub fn view(state: &AppState, cx: &mut Cx<AppState>) -> El {
    let mut root = el()
        .key("cinema-player")
        .w_full()
        .h_full()
        .fill(TRANSPARENT);

    if state.player.osd_visible {
        let bar = apply_glass(
            row()
                .key("player-osd-bar")
                .w(680.0)
                .px(20.0)
                .py(12.0)
                .gap(16.0)
                .radius(RADIUS_PANEL)
                .center_y()
                .child(
                    col()
                        .grow(1.0)
                        .gap(2.0)
                        .child(
                            text(state.player.title.clone())
                                .font(type_title())
                                .color(FG),
                        )
                        .child(
                            text(state.player.stats.picture_text.clone())
                                .font(type_small())
                                .color(fg_muted()),
                        ),
                ),
            ExoGlass::Bar,
        );
        root = root.child(
            el().pin(None, Some(24.0), Some(28.0), Some(24.0))
                .center()
                .child(bar),
        );
    }

    if state.player.tracks_menu_open {
        root = root.child(player_tracks::view(state, cx));
    }
    if state.player.stats_open {
        root = root.child(player_stats::view(state, cx));
    }
    root
}
