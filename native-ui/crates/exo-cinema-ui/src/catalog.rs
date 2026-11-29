use crate::state::AppState;
use exo_kit::{BG, FG, fg_muted, type_body, type_page};
use rune::{Cx, El, col, text};

pub fn movies_view(state: &AppState, _cx: &mut Cx<AppState>) -> El {
    catalog_stub("Movies", "library/movies", state)
}

pub fn shows_view(state: &AppState, _cx: &mut Cx<AppState>) -> El {
    catalog_stub("Shows", "library/shows", state)
}

fn catalog_stub(title: &str, catalog_id: &str, state: &AppState) -> El {
    let count = state.library.catalogs.get(catalog_id).map_or(0, Vec::len);
    col()
        .key(format!("cinema-catalog-{title}"))
        .w_full()
        .h_full()
        .fill(BG)
        .px(24.0)
        .py(24.0)
        .gap(12.0)
        .child(text(title).font(type_page()).color(FG))
        .child(
            text(format!("{count} titles"))
                .font(type_body())
                .color(fg_muted()),
        )
}
