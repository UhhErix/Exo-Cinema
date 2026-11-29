use crate::state::AppState;
use exo_kit::{BG, FG, fg_muted, type_body, type_page};
use rune::{Cx, El, col, text};

pub fn view(state: &AppState, _cx: &mut Cx<AppState>) -> El {
    col()
        .key("cinema-home")
        .w_full()
        .h_full()
        .fill(BG)
        .px(24.0)
        .py(24.0)
        .gap(12.0)
        .child(text("Home").font(type_page()).color(FG))
        .child(
            text(format!("{} library rows ready", state.library.rows.len()))
                .font(type_body())
                .color(fg_muted()),
        )
}
