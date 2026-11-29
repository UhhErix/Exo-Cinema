use crate::state::AppState;
use exo_kit::{BG, FG, fg_muted, type_body, type_page};
use rune::{Cx, El, col, text};

pub fn view(state: &AppState, _cx: &mut Cx<AppState>) -> El {
    col()
        .key("cinema-watch")
        .w_full()
        .h_full()
        .fill(BG)
        .px(24.0)
        .py(24.0)
        .gap(12.0)
        .child(text("Watch").font(type_page()).color(FG))
        .child(
            text(format!(
                "{} continue · {} watchlist · {} history",
                state.library.watch.continue_watching.len(),
                state.library.watch.watchlist.len(),
                state.library.watch.history.len()
            ))
            .font(type_body())
            .color(fg_muted()),
        )
}
