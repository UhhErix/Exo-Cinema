use crate::settings_account;
use crate::state::{AppState, SettingsTab};
use exo_kit::{BG, FG, fg_muted, type_body, type_page};
use rune::{Cx, El, col, text};

pub fn view(state: &AppState, cx: &mut Cx<AppState>) -> El {
    let body = match state.settings_tab {
        SettingsTab::Account => settings_account::view(state, cx),
        _ => col().gap(8.0).child(
            text(format!("Exo Cinema {}", state.app_info.version))
                .font(type_body())
                .color(fg_muted()),
        ),
    };
    col()
        .key("cinema-settings")
        .w_full()
        .h_full()
        .fill(BG)
        .px(24.0)
        .py(24.0)
        .gap(16.0)
        .child(text("Settings").font(type_page()).color(FG))
        .child(body)
}
