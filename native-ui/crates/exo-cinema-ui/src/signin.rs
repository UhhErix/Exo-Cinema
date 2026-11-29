use crate::state::AppState;
use exo_kit::{BG, FG, fg_muted, type_body, type_page};
use rune::{Cx, El, col, text};

pub fn view(state: &AppState, _cx: &mut Cx<AppState>) -> El {
    let status = state
        .signin
        .error
        .as_deref()
        .unwrap_or("Connect to your Jellyfin server");
    col()
        .key("cinema-signin")
        .w_full()
        .h_full()
        .fill(BG)
        .center()
        .gap(12.0)
        .child(text("Sign in to Jellyfin").font(type_page()).color(FG))
        .child(text(status).font(type_body()).color(fg_muted()))
}
