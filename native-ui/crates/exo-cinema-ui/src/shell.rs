use crate::state::{AppState, Route};
use crate::{
    catalog, detail, home, onboarding, player, profile, search_palette, settings, signin, updates,
    watch,
};
use exo_kit::{
    BG, FG, TITLEBAR_HEIGHT, TRANSPARENT, exo_cinema_mark, fg_muted, icon_home, icon_search,
    icon_settings, type_control,
};
use rune::{Cx, El, col, el, row, text};

pub fn view(state: &AppState, cx: &mut Cx<AppState>) -> El {
    let is_player = state.route == Route::Player;
    let root_fill = if is_player { TRANSPARENT } else { BG };

    let content = match &state.route {
        Route::Home => home::view(state, cx),
        Route::Movies => catalog::movies_view(state, cx),
        Route::Shows => catalog::shows_view(state, cx),
        Route::Watch => watch::view(state, cx),
        Route::Detail(id) => detail::view(state, id, cx),
        Route::Player => player::view(state, cx),
        Route::Settings => settings::view(state, cx),
        Route::Profile => profile::view(state, cx),
        Route::SignIn => signin::view(state, cx),
        Route::Onboarding => onboarding::view(state, cx),
    };

    let mut root = el()
        .key("cinema-root")
        .w_full()
        .h_full()
        .fill(root_fill)
        .child(
            col()
                .w_full()
                .h_full()
                .children((!is_player).then(|| top_bar(state, cx)))
                .child(el().w_full().grow(1.0).min_h(0.0).child(content)),
        );

    if state.search.open {
        root = root.child(search_palette::view(state, cx));
    }
    if state.updates.whats_new_open || state.updates.sheet_open {
        root = root.child(updates::view(state, cx));
    }
    root
}

fn top_bar(state: &AppState, _cx: &mut Cx<AppState>) -> El {
    let active_home = state.route == Route::Home;
    row()
        .key("cinema-titlebar")
        .w_full()
        .h(TITLEBAR_HEIGHT)
        .px(16.0)
        .gap(12.0)
        .center_y()
        .window_drag()
        .child(exo_cinema_mark(20.0, FG))
        .child(text("Exo Cinema").font(type_control()).color(FG))
        .child(
            row()
                .key("nav-home")
                .gap(6.0)
                .px(10.0)
                .py(4.0)
                .center_y()
                .hit()
                .on_press(|s: &mut AppState| s.navigate(Route::Home))
                .child(icon_home(15.0, if active_home { FG } else { fg_muted() }))
                .child(text("Home").font(type_control()).color(if active_home {
                    FG
                } else {
                    fg_muted()
                })),
        )
        .child(el().grow(1.0))
        .child(
            el().key("nav-search")
                .px(6.0)
                .py(6.0)
                .hit()
                .on_press(|s: &mut AppState| {
                    s.search.open = !s.search.open;
                    s.search.needs_focus = s.search.open;
                })
                .child(icon_search(15.0, fg_muted())),
        )
        .child(
            el().key("nav-settings")
                .px(6.0)
                .py(6.0)
                .hit()
                .on_press(|s: &mut AppState| s.navigate(Route::Settings))
                .child(icon_settings(15.0, fg_muted())),
        )
}
