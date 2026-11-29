use crate::state::AppState;
use exo_kit::{BG, FG, RADIUS_PANEL, border_elevated, fg_muted, scrim_fill, type_body, type_title};
use rune::{Cx, El, col, el, text};

pub fn view(state: &AppState, _cx: &mut Cx<AppState>) -> El {
    el().key("cinema-search-palette")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(scrim_fill())
        .center()
        .child(
            col()
                .w(560.0)
                .px(20.0)
                .py(20.0)
                .gap(10.0)
                .radius(RADIUS_PANEL)
                .fill(BG)
                .border(1.0, border_elevated())
                .child(text("Search library").font(type_title()).color(FG))
                .child(
                    text(if state.search.query.is_empty() {
                        "Type to search movies and shows".to_string()
                    } else {
                        format!(
                            "\"{}\" · {} results",
                            state.search.query,
                            state.search.results.len()
                        )
                    })
                    .font(type_body())
                    .color(fg_muted()),
                ),
        )
}
