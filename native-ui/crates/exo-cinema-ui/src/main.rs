#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(test)]
mod answer_proof;
mod catalog;
#[cfg(test)]
mod cinema_proof;
#[cfg(all(test, windows))]
mod crash_note;
mod demo_data;
mod detail;
mod home;
mod image_cache;
mod intro;
#[cfg(test)]
mod layout_proof;
#[cfg(all(test, windows))]
mod library_proof;
mod onboarding;
mod palette;
mod player;
mod player_stats;
mod player_tracks;
mod rpc_pool;
mod settings;
mod settings_privacy;
mod settings_shell;
mod settings_state;
mod shared_art;
mod shared_hero;
mod shared_layout;
mod shared_shelf;
mod shell;
mod signin;
mod state;
mod updates;
mod video_sync;
mod watch;
mod window_placement;

use crate::state::{AppState, Route};
use exo_kit::{FONT_FAMILIES, FONTS, exo_titlebar};
use rune::{App, AppSpec, Key, KeyEvent, Tx, Waker, WindowOptions};
use std::sync::Arc;
use std::time::Duration;

struct CliArgs {
    pipe: Option<String>,
    screen: Option<String>,
    snap: Option<String>,
    passthrough: Vec<String>,
}

fn parse_cli_args() -> CliArgs {
    let mut pipe = None;
    let mut screen = None;
    let mut snap = None;
    let mut passthrough = Vec::new();
    let mut iter = std::env::args();
    let _exe = iter.next();
    while let Some(arg) = iter.next() {
        if arg == "--pipe" {
            pipe = iter.next();
        } else if let Some(val) = arg.strip_prefix("--pipe=") {
            pipe = Some(val.to_string());
        } else if arg == "--screen" {
            screen = iter.next();
        } else if let Some(val) = arg.strip_prefix("--screen=") {
            screen = Some(val.to_string());
        } else if arg == "--snap" {
            if let Some(path) = iter.next() {
                snap = Some(path.clone());
                passthrough.push("--snap".into());
                passthrough.push(path);
            }
        } else if let Some(path) = arg.strip_prefix("--snap=") {
            snap = Some(path.to_string());
            passthrough.push("--snap".into());
            passthrough.push(path.to_string());
        } else {
            passthrough.push(arg);
        }
    }
    CliArgs {
        pipe,
        screen,
        snap,
        passthrough,
    }
}

fn setup_state(s: &mut AppState, waker: Waker) {
    s.install_waker(waker);
    if s.intro.covers() {
        intro::warm();
    }
}

/// The app's id in the names of an update's events (exo-handover).
const APP: &str = "ExoCinema";

/// The screen an update's picture of the old window fades into: the app itself, past the intro
/// and the wait for the host, with the library on it.
pub(crate) fn shows_its_screen(s: &AppState, library_on_screen: impl FnOnce() -> bool) -> bool {
    s.host_connected && !s.intro.covers() && !s.waiting_for_local_library && library_on_screen()
}

pub(crate) fn heartbeat_due(last_heartbeat_at: f64, now: f64) -> bool {
    now - last_heartbeat_at >= 1.0
}

pub(crate) fn should_arm_heartbeat(has_rpc: bool) -> bool {
    has_rpc
}

fn poll_state(s: &mut AppState, now: f64, tx: &mut Tx) -> bool {
    let dt = (now - s.last_now).clamp(0.0, 2.0);
    s.last_now = now;
    let mut changed = s.settings_open && settings_state::pending();
    if s.search.open && s.search.needs_focus {
        s.search.needs_focus = false;
        tx.focus("palette-input", false);
        changed = true;
    }
    if crate::shell::execute_due_search(s, now) {
        changed = true;
    }
    if crate::shell::poll_unified_image_cache() {
        changed = true;
    }
    if s.rpc.is_some() {
        changed |= crate::shell::drain_live_store(s);
    }
    if crate::updates::drain(s, tx) {
        changed = true;
    }
    if crate::player::tick_playback(s, now, dt, tx) {
        changed = true;
    }
    if crate::shell::tick_top_bar(s, now, tx) {
        changed = true;
    }
    changed |= s.answers.tick(now, tx);
    changed |= crate::intro::tick(s, now, tx);
    if s.rpc.is_some() {
        if should_arm_heartbeat(true) {
            tx.wake_after(Duration::from_secs(1));
        }
        if heartbeat_due(s.last_heartbeat_at, now) {
            s.last_heartbeat_at = now;
            if let Some(ref rpc) = s.rpc {
                let _ = rpc.send_heartbeat();
            }
        }
        if let Some(ref rpc) = s.rpc
            && s.host_connected
            && !rpc.is_connected()
        {
            s.host_connected = false;
            s.host_problem = Some("Host disconnected. Playback controls are unavailable.".into());
            changed = true;
        }
    }
    if s.route == Route::Player
        && s.player.active
        && !s.player.paused
        && now - s.last_progress_at >= 10.0
    {
        s.last_progress_at = now;
        s.report_jellyfin_progress();
    }
    changed
}

fn on_key(s: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if matches!(
        s.intro,
        exo_kit::intro::IntroPhase::Playing { .. } | exo_kit::intro::IntroPhase::Holding { .. }
    ) {
        s.intro_skip = true;
        return true;
    }
    if ev.is_command('k') && !ev.mods.alt && !ev.mods.shift {
        s.settings_open = false;
        s.search.open = !s.search.open;
        s.search.needs_focus = s.search.open;
        return true;
    }
    if ev.is_command(',') && !ev.mods.alt && !ev.mods.shift {
        s.toggle_settings();
        return true;
    }
    if ev.key == Key::Escape {
        if s.settings_open {
            s.close_settings();
            return true;
        }
        if s.search.open {
            s.search.open = false;
            return true;
        }
        if s.updates.whats_new_open || s.updates.sheet_open {
            let busy = s
                .updates
                .progress
                .as_ref()
                .is_some_and(|p| p.state == "downloading" || p.state == "installing");
            if !busy {
                s.updates.whats_new_open = false;
                s.updates.sheet_open = false;
            }
            return true;
        }
        if s.library.versions_sheet_open {
            s.library.versions_sheet_open = false;
            return true;
        }
        return s.go_back();
    }
    if s.route == Route::Player
        && !s.search.open
        && !s.settings_open
        && !s.updates.whats_new_open
        && !s.updates.sheet_open
    {
        return crate::player::handle_key(s, ev, tx);
    }
    false
}

#[cfg(test)]
use {libmimalloc_sys as _, mimalloc as _};

#[cfg(not(test))]
#[global_allocator]
static GLOBAL_ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[cfg(not(test))]
fn configure_mimalloc() {
    const MI_OPTION_ARENA_EAGER_COMMIT: libmimalloc_sys::mi_option_t = 4;
    const MI_OPTION_PURGE_DECOMMITS: libmimalloc_sys::mi_option_t = 5;
    const MI_OPTION_PURGE_DELAY: libmimalloc_sys::mi_option_t = 15;
    const MI_OPTION_ARENA_PURGE_MULT: libmimalloc_sys::mi_option_t = 24;
    const MI_OPTION_PAGE_COMMIT_ON_DEMAND: libmimalloc_sys::mi_option_t = 40;
    unsafe {
        libmimalloc_sys::mi_option_set(MI_OPTION_ARENA_EAGER_COMMIT, 0);
        libmimalloc_sys::mi_option_set(MI_OPTION_PURGE_DECOMMITS, 1);
        libmimalloc_sys::mi_option_set(MI_OPTION_PURGE_DELAY, 0);
        libmimalloc_sys::mi_option_set(MI_OPTION_ARENA_PURGE_MULT, 1);
        libmimalloc_sys::mi_option_set(MI_OPTION_PAGE_COMMIT_ON_DEMAND, 1);
    }
}

fn main() {
    #[cfg(not(test))]
    configure_mimalloc();
    let cli = parse_cli_args();
    let headless = cli.snap.is_some()
        || cli.passthrough.iter().any(|a| {
            matches!(
                a.split('=').next(),
                Some("--snap" | "--tree" | "--script" | "--headless")
            )
        });
    #[cfg(windows)]
    if !headless {
        rune::set_app_icon_resource(1);
    }
    let (placement, saved) = window_placement::Store::open(headless);
    let mut spec = AppSpec::new(
        "Exo Cinema",
        (1280.0, 800.0),
        AppState::default,
        shell::view,
    );
    spec.fonts = FONTS;
    spec.families = FONT_FAMILIES;
    spec.setup = Some(setup_state);
    spec.poll = Some(poll_state);
    spec.on_key = Some(on_key);

    let mut window_options = WindowOptions::default();
    window_options.transparent = true;
    window_options.borderless = false;
    window_options.min_size = Some((640.0, 400.0));

    let mut app = App::new(spec)
        .args(cli.passthrough)
        .window_options(window_options)
        .titlebar(exo_titlebar());

    let with_host = !headless && cli.pipe.is_some();
    app = app.init(move || {
        let mut s = match cli.screen {
            Some(screen) => AppState::demo_fixture(&screen),
            None if headless => AppState::default(),
            // An update's start opens straight on the app, as the picture of the old one fades.
            None if exo_handover::after_update(APP) => AppState::default(),
            None => AppState::with_intro(),
        };
        s.waiting_for_local_library = with_host;
        s.placement = placement;
        s.window_maximized = saved.is_some_and(|p| p.maximized);
        s
    });
    if let Some(saved) = saved {
        app = app.window_placement(saved);
    }

    let handle = app.handle();
    let win_handle = handle.clone();
    app = app
        .on_placement(|s, p, _| s.placement.observe(p, &mut s.window_maximized))
        .on_quit_cleanup(Duration::from_secs(3), |s, cleanup, _| {
            s.placement.flush(Some(cleanup));
        })
        .on_window(move |w| {
            let hwnd = w
                .with_raw_handle(|raw| match raw.as_raw() {
                    rune::raw_window_handle::RawWindowHandle::Win32(h) => h.hwnd.get() as u64,
                    _ => 0,
                })
                .unwrap_or(0);
            if hwnd != 0 {
                win_handle.update_if(move |s, _| {
                    s.set_owner_hwnd(hwnd);
                    false
                });
            }
        })
        .on_focus(|s, focused, _| {
            s.window_focused = focused;
            crate::player::refresh_glass_rects(s);
        })
        .on_frame_drawn({
            let pictured = std::sync::atomic::AtomicBool::new(exo_handover::after_update(APP));
            move |rt| {
                use std::sync::atomic::Ordering::Relaxed;
                if pictured.load(Relaxed)
                    && shows_its_screen(&rt.state, crate::shell::library_on_screen)
                {
                    pictured.store(false, Relaxed);
                    exo_handover::ready(APP);
                }
            }
        })
        .on_visibility(|s, visible, _| {
            s.window_visible = visible;
            crate::player::refresh_glass_rects(s);
        })
        .on_close(|s, _| {
            s.placement.flush(None);
            s.shutdown();
        })
        .on_quit(|s, _| {
            s.placement.flush(None);
            s.shutdown();
        });

    #[cfg(windows)]
    if !headless && let Some(pipe_name) = cli.pipe {
        let connect_handle = handle.clone();
        std::thread::Builder::new()
            .name("cinema-rpc-connect".into())
            .spawn(move || {
                let event_handle = connect_handle.clone();
                let on_event = Arc::new(move |msg: cinema_rpc::HostMessage| {
                    event_handle.update(move |s, _| {
                        s.apply_host_message(msg);
                    });
                });
                if let Ok(client) = cinema_rpc::CinemaRpcClient::connect(
                    &pipe_name,
                    Duration::from_secs(15),
                    on_event,
                ) {
                    shell::snapshot::restore(&client);
                    connect_handle.update(move |s, _| {
                        s.set_rpc(client);
                        s.sync_video_viewport();
                    });
                } else {
                    connect_handle.update(|s, _| s.waiting_for_local_library = false);
                }
            })
            .ok();
    }

    app.run();
}

#[cfg(test)]
mod shortcut_tests {
    use super::*;
    use rune::Mods;

    #[test]
    fn ctrl_k_and_ctrl_comma_command_keys_toggle_search_and_settings() {
        let mut s = AppState::demo_fixture("home");
        s.intro = exo_kit::intro::IntroPhase::Done;
        let mut tx = Tx::default();
        let ctrl = Mods {
            ctrl: true,
            ..Mods::default()
        };
        assert!(on_key(
            &mut s,
            &KeyEvent {
                key: Key::Command('k'),
                mods: ctrl,
            },
            &mut tx
        ));
        assert!(s.search.open);
        assert!(on_key(
            &mut s,
            &KeyEvent {
                key: Key::Command(','),
                mods: ctrl,
            },
            &mut tx
        ));
        assert!(s.settings_open);
        assert!(!s.search.open);
        assert!(on_key(
            &mut s,
            &KeyEvent {
                key: Key::Command(','),
                mods: ctrl,
            },
            &mut tx
        ));
        assert!(!s.settings_open);
    }
}
