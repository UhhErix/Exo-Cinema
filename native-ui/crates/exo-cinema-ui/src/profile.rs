use crate::state::AppState;
use exo_kit::{BG, FG, fg_muted, type_body, type_page};
use rune::{Cx, El, col, text};

pub fn view(state: &AppState, _cx: &mut Cx<AppState>) -> El {
    let name = state.profile.display_name.as_deref().unwrap_or("Profile");
    col()
        .key("cinema-profile")
        .w_full()
        .h_full()
        .fill(BG)
        .px(24.0)
        .py(24.0)
        .gap(12.0)
        .child(text(name).font(type_page()).color(FG))
        .child(
            text(state.profile.bio.as_deref().unwrap_or("Exo Cinema profile"))
                .font(type_body())
                .color(fg_muted()),
        )
}
