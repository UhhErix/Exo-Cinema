use crate::state::AppState;
use exo_kit::{FG, fg_muted, type_body, type_title};
use rune::{Cx, El, col, text};

pub fn view(state: &AppState, _cx: &mut Cx<AppState>) -> El {
    let subtitle = state
        .exo_account
        .email
        .as_deref()
        .unwrap_or("Not signed in to an Exo account");
    col()
        .key("cinema-settings-account")
        .gap(8.0)
        .child(text("Exo Account").font(type_title()).color(FG))
        .child(text(subtitle).font(type_body()).color(fg_muted()))
}
