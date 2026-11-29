use crate::state::AppState;
use exo_kit::{ExoGlass, FG, RADIUS_PANEL, apply_glass, fg_muted, type_body, type_title};
use rune::{Cx, El, col, el, text};

pub fn view(state: &AppState, _cx: &mut Cx<AppState>) -> El {
    let panel = apply_glass(
        col()
            .key("player-tracks-panel")
            .w(320.0)
            .px(16.0)
            .py(16.0)
            .gap(8.0)
            .radius(RADIUS_PANEL)
            .child(text("Audio & Subtitles").font(type_title()).color(FG))
            .child(
                text(format!("{} tracks available", state.player.tracks.len()))
                    .font(type_body())
                    .color(fg_muted()),
            ),
        ExoGlass::Menu,
    );
    el().pin(Some(64.0), Some(24.0), None, None).child(panel)
}
