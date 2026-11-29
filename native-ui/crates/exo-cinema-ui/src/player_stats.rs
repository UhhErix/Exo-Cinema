use crate::state::AppState;
use exo_kit::{ExoGlass, FG, RADIUS_PANEL, apply_glass, fg_muted, type_mono, type_small};
use rune::{Cx, El, col, el, text};

pub fn view(state: &AppState, _cx: &mut Cx<AppState>) -> El {
    let stats = &state.player.stats;
    let panel = apply_glass(
        col()
            .key("player-stats-panel")
            .w(340.0)
            .px(14.0)
            .py(14.0)
            .gap(6.0)
            .radius(RADIUS_PANEL)
            .child(text("Playback Stats").font(type_small()).color(FG))
            .child(
                text(format!(
                    "{}x{} · {} · {}",
                    stats.width, stats.height, stats.video_codec, stats.hwdec
                ))
                .font(type_mono())
                .color(fg_muted()),
            ),
        ExoGlass::Panel,
    );
    el().pin(Some(64.0), None, None, Some(24.0)).child(panel)
}
