//! Exo Cinema Setup: Exo's setup window (crate `exo-setup`, shared with Exo Launcher and Exo Browser)
//! told about Exo Cinema.
#![windows_subsystem = "windows"]

use exo_setup::Product;

static EXO_CINEMA: Product = Product {
    name: "Exo Cinema",
    id: "ExoCinema",
    env: "EXO_CINEMA",
    version: env!("EXO_LABEL"),
    sentence: "Your films and shows from Jellyfin.",
    data: "Your sign-in and settings",
    exe: "ExoCinema.exe",
    required: &["ExoCinema.exe", "exo-cinema-ui.exe"],
    parts: None,
    root_arg: false,
    test_root: option_env!("EXO_SETUP_TEST_ROOT"),
    min_windows: None,
    mark: exo_kit::exo_cinema_mark,
    app_icon: exo_kit::exo_cinema_app_icon,
};

fn main() {
    exo_setup::run(&EXO_CINEMA);
}
