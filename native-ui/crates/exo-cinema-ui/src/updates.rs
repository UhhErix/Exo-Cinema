use crate::state::AppState;
use exo_kit::{BG, FG, RADIUS_PANEL, border_elevated, fg_muted, scrim_fill, type_body, type_title};
use rune::{Cx, El, col, el, text};

pub fn view(state: &AppState, _cx: &mut Cx<AppState>) -> El {
    let latest = state
        .updates
        .releases
        .first()
        .map(|r| r.version.as_str())
        .unwrap_or("2.0.0");
    el().key("cinema-updates-sheet")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(scrim_fill())
        .center()
        .child(
            col()
                .w(540.0)
                .px(24.0)
                .py(24.0)
                .gap(12.0)
                .radius(RADIUS_PANEL)
                .fill(BG)
                .border(1.0, border_elevated())
                .child(
                    text(format!("What's New in {latest}"))
                        .font(type_title())
                        .color(FG),
                )
                .child(
                    text(format!(
                        "{} releases in changelog",
                        state.updates.releases.len()
                    ))
                    .font(type_body())
                    .color(fg_muted()),
                ),
        )
}
