#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod catalog;
mod cinema_proof;
mod detail;
mod form_field;
mod home;
mod image_cache;
mod notice;
mod onboarding;
mod palette;
mod player;
mod player_stats;
mod player_tracks;
mod settings;
mod settings_privacy;
mod settings_shell;
mod settings_state;
mod shell;
mod signin;
mod state;
mod updates;
mod video_sync;
mod watch;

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
    exo_kit::set_motion_reduced(s.prefs.reduced_motion);
    s.install_waker(waker);
}

pub(crate) fn heartbeat_due(last_heartbeat_at: f64, now: f64) -> bool {
    now - last_heartbeat_at >= 1.0
}

pub(crate) fn should_arm_heartbeat(has_rpc: bool) -> bool {
    has_rpc
}

fn poll_state(s: &mut AppState, now: f64, tx: &mut Tx) -> bool {
    s.last_now = now;
    let mut changed = false;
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
    if crate::shell::drain_update_check(s) {
        changed = true;
    }
    crate::shell::tick_top_bar(s, now, tx);
    if crate::notice::tick(now, tx) {
        changed = true;
    }
    if s.route == Route::Player && crate::player::hide_osd_if_idle(s, now) {
        changed = true;
    }
    if s.route == Route::Player {
        crate::player::rearm_osd_if_visible(s, tx, now);
    }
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
            s.host_notice = Some("Host disconnected. Playback controls are unavailable.".into());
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

fn on_key(s: &mut AppState, ev: &KeyEvent, _tx: &mut Tx) -> bool {
    if ev.mods.ctrl
        && !ev.mods.alt
        && matches!(&ev.key, Key::Text(t) if t.eq_ignore_ascii_case("k"))
    {
        s.search.open = !s.search.open;
        s.search.needs_focus = s.search.open;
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
            s.updates.whats_new_open = false;
            s.updates.sheet_open = false;
            return true;
        }
        if crate::notice::dismiss_newest() {
            return true;
        }
        if s.route == Route::Player {
            if let Some(ref rpc) = s.rpc {
                let client = rpc.clone();
                std::thread::spawn(move || {
                    let _ = client.jf_stop(Duration::from_secs(5));
                });
            }
            return s.go_back();
        }
        return s.go_back();
    }
    if s.route == Route::Player
        && !ev.mods.ctrl
        && !ev.mods.alt
        && matches!(&ev.key, Key::Text(t) if t == " ")
    {
        if let Some(ref rpc) = s.rpc {
            let _ = rpc.send_toggle_pause();
        }
        return true;
    }
    false
}

fn main() {
    let cli = parse_cli_args();
    let headless = cli.snap.is_some()
        || cli
            .passthrough
            .iter()
            .any(|a| a == "--snap" || a == "--tree" || a == "--script" || a == "--headless");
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

    let window_options = WindowOptions {
        transparent: true,
        borderless: false,
        min_size: Some((640.0, 400.0)),
        ..Default::default()
    };

    let mut app = App::new(spec)
        .args(cli.passthrough)
        .window_options(window_options)
        .titlebar(exo_titlebar());

    if let Some(screen) = cli.screen {
        app = app.init(move || AppState::demo_fixture(&screen));
    }

    let handle = app.handle();
    let win_handle = handle.clone();
    app = app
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
        .on_visibility(|s, visible, _| {
            s.window_visible = visible;
            crate::player::refresh_glass_rects(s);
        })
        .on_close(|s, _| {
            s.shutdown();
        })
        .on_quit(|s, _| {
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
                    connect_handle.update(move |s, _| {
                        s.set_rpc(client);
                        s.sync_video_viewport();
                    });
                }
            })
            .ok();
    }

    app.run();
}
