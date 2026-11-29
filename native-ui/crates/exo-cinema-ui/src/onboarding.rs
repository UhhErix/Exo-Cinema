use crate::state::AppState;
use exo_kit::{BG, FG, exo_cinema_app_icon, fg_muted, type_body, type_page};
use rune::{Cx, El, col, text};

pub fn view(state: &AppState, _cx: &mut Cx<AppState>) -> El {
    col()
        .key("cinema-onboarding")
        .w_full()
        .h_full()
        .fill(BG)
        .center()
        .gap(16.0)
        .child(exo_cinema_app_icon(64.0))
        .child(text("Welcome to Exo Cinema").font(type_page()).color(FG))
        .child(
            text(format!("Step {:?}", state.onboarding.step))
                .font(type_body())
                .color(fg_muted()),
        )
}
