use crate::state::AppState;
use exo_kit::{BG, FG, fg_muted, type_body, type_page};
use rune::{Cx, El, col, text};

pub fn view(state: &AppState, id: &str, _cx: &mut Cx<AppState>) -> El {
    let heading = state
        .library
        .detail
        .as_ref()
        .map(|d| d.name.as_str())
        .unwrap_or(id);
    col()
        .key("cinema-detail")
        .w_full()
        .h_full()
        .fill(BG)
        .px(24.0)
        .py(24.0)
        .gap(12.0)
        .child(text(heading).font(type_page()).color(FG))
        .child(
            text(
                state
                    .library
                    .detail
                    .as_ref()
                    .and_then(|d| d.description.as_deref())
                    .unwrap_or("Loading details..."),
            )
            .font(type_body())
            .color(fg_muted()),
        )
}
