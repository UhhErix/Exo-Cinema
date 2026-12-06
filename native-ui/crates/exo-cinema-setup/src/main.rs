#![windows_subsystem = "windows"]

use exo_cinema_setup::VERSION;
use exo_cinema_setup::host::{self, Paths};
use exo_cinema_setup::model::{Job, Setup, UNPACK_FAIL};
use exo_cinema_setup::protocol::{Flags, Mode, Plan, Trailer, plan, should_relaunch_uninstall};
use exo_cinema_setup::view::{WINDOW_H, WINDOW_W, view};
use rune::{App, AppSpec, CloseResponse, ColorScheme, Key, WindowOptions};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

static RUNTIME: OnceLock<Mutex<Runtime>> = OnceLock::new();

struct Runtime {
    paths: Paths,
    trailer: Option<Trailer>,
    fake: bool,
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let uninstall = has(&args, "--uninstall");
    let from_temp = has(&args, "--from-temp");
    let update = has(&args, "/UPDATE");
    let remove_data = has(&args, "/REMOVEDATA");
    let nolaunch = has(&args, "/NOLAUNCH");
    let silent =
        has(&args, "/S") || (!uninstall && std::env::var_os("EXO_CINEMA_SILENT_INSTALL").is_some());
    let fake = has(&args, "--fake");
    let force_fallback = has(&args, "--force-fallback")
        || std::env::var_os("EXO_CINEMA_SETUP_FORCE_FALLBACK").is_some();
    let desktop = option(&args, "/DESKTOP=");
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("ExoSetup.exe"));
    let trailer = host::read_joined(&exe);
    let test_root = test_root();
    let paths = live_paths(test_root, fake);

    if should_relaunch_uninstall(uninstall, from_temp)
        && host::relaunch_uninstall(&exe, silent, remove_data)
    {
        return;
    }

    match plan(Flags {
        uninstall,
        update,
        silent,
        has_engine: trailer.is_some(),
        force_fallback,
        from_temp,
        preview: fake,
    }) {
        Plan::Incomplete => {
            host::tell("This copy of Exo Cinema Setup is incomplete. Download it again.");
            std::process::exit(1);
        }
        Plan::Silent => {
            host::prepare_temp(&paths);
            let code = if uninstall {
                host::silent_uninstall(&paths, remove_data)
            } else {
                match trailer.as_ref() {
                    Some(trailer) => {
                        host::silent_install(&paths, trailer, nolaunch, desktop.as_deref())
                    }
                    None => 1,
                }
            };
            host::cleanup_temp(&paths);
            if uninstall && from_temp {
                host::schedule_self_delete(&exe);
            }
            std::process::exit(code);
        }
        Plan::Fallback => {
            host::prepare_temp(&paths);
            let code = host::fallback(&paths, trailer.as_ref(), update, uninstall);
            host::cleanup_temp(&paths);
            std::process::exit(code);
        }
        Plan::Window => {}
    }

    host::prepare_temp(&paths);
    let mode = if uninstall {
        Mode::Uninstall
    } else if update {
        Mode::Update
    } else {
        Mode::Install
    };
    let mut setup = Setup::ready(mode, VERSION);
    setup.app_bytes = trailer.as_ref().map(|item| item.app_bytes);
    setup.fake = fake;
    setup.updating = !fake && host::app_exists(&paths);
    setup.desktop = if setup.updating {
        paths.desktop_link.is_file()
    } else {
        true
    };
    if mode == Mode::Update {
        setup.begin();
    }
    let _ = RUNTIME.set(Mutex::new(Runtime {
        paths: paths.clone(),
        trailer,
        fake,
    }));
    let title: &'static str = match mode {
        Mode::Uninstall => "Uninstall Exo Cinema",
        Mode::Update => "Updating Exo Cinema",
        Mode::Install => "Exo Cinema Setup",
    };
    let mut spec = AppSpec::new(title, (WINDOW_W, WINDOW_H), placeholder, view);
    spec.fonts = exo_kit::FONTS;
    spec.families = exo_kit::FONT_FAMILIES;
    spec.setup = Some(install_waker);
    spec.poll = Some(poll);
    spec.on_key = Some(on_key);
    exo_kit::install_embedded_fonts();
    let options = WindowOptions {
        transparent: true,
        borderless: true,
        resizable: false,
        min_size: Some((WINDOW_W, WINDOW_H)),
        max_size: Some((WINDOW_W, WINDOW_H)),
        ..Default::default()
    };
    let app = App::new(spec)
        .args(Vec::<String>::new())
        .init(move || setup)
        .window_options(options)
        .color_scheme(ColorScheme::Dark)
        .on_close_request(close_request);
    let started = app.try_run();
    host::cleanup_temp(&paths);
    if uninstall && from_temp {
        host::schedule_self_delete(&exe);
    }
    if started.is_err() && !fake {
        let code = host::fallback(&paths, host::read_joined(&exe).as_ref(), update, uninstall);
        std::process::exit(code);
    }
}

fn placeholder() -> Setup {
    Setup::ready(Mode::Install, VERSION)
}

fn install_waker(setup: &mut Setup, waker: rune::Waker) {
    setup.bus.set_waker(waker);
}

fn close_request(setup: &mut Setup, _tx: &mut rune::Tx) -> CloseResponse {
    if setup.can_close() {
        CloseResponse::Close
    } else {
        CloseResponse::Defer
    }
}

fn poll(setup: &mut Setup, now: f64, tx: &mut rune::Tx) -> bool {
    let changed = setup.drain(now);
    if setup.take_reopen()
        && let Some(runtime) = RUNTIME.get().and_then(|cell| cell.lock().ok())
        && !runtime.fake
    {
        host::launch(&runtime.paths);
    }
    if setup.due_to_close(now) {
        tx.quit();
        return true;
    }
    let Some(job) = setup.job.take() else {
        return changed;
    };
    match job {
        Job::Close => tx.quit(),
        Job::Launch => {
            if let Some(runtime) = RUNTIME.get().and_then(|cell| cell.lock().ok())
                && !runtime.fake
            {
                host::launch(&runtime.paths);
            }
            tx.quit();
        }
        Job::Install { desktop, update } => {
            if setup.is_fake() {
                return true;
            }
            let Some(runtime) = RUNTIME.get().and_then(|cell| cell.lock().ok()) else {
                return true;
            };
            let Some(trailer) = runtime.trailer.clone() else {
                drop(runtime);
                setup.apply(
                    exo_cinema_setup::protocol::Note::Failed {
                        message: UNPACK_FAIL.into(),
                    },
                    now,
                );
                return true;
            };
            host::spawn_install(
                setup.bus.clone(),
                runtime.paths.clone(),
                trailer,
                desktop,
                update,
            );
        }
        Job::Uninstall { remove_data } => {
            if setup.is_fake() {
                return true;
            }
            if let Some(runtime) = RUNTIME.get().and_then(|cell| cell.lock().ok()) {
                host::spawn_uninstall(setup.bus.clone(), runtime.paths.clone(), remove_data);
            }
        }
    }
    true
}

fn on_key(setup: &mut Setup, event: &rune::KeyEvent, _tx: &mut rune::Tx) -> bool {
    match event.key {
        Key::Enter => {
            setup.activate_primary();
            true
        }
        Key::Escape => {
            setup.request_close();
            true
        }
        _ => false,
    }
}

fn live_paths(test_root: Option<PathBuf>, fake: bool) -> Paths {
    if fake {
        let root =
            std::env::temp_dir().join(format!("exo-cinema-setup-fake-{}", std::process::id()));
        let _ = std::fs::create_dir_all(root.join("app"));
        return host::paths(Some(root));
    }
    host::paths(test_root)
}

fn test_root() -> Option<PathBuf> {
    std::env::var_os("EXO_CINEMA_SETUP_TEST_ROOT")
        .map(PathBuf::from)
        .or_else(|| option_env!("EXO_SETUP_TEST_ROOT").map(PathBuf::from))
}

fn has(args: &[String], flag: &str) -> bool {
    args.iter().any(|arg| arg.eq_ignore_ascii_case(flag))
}

fn option(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .find(|arg| arg.len() >= name.len() && arg[..name.len()].eq_ignore_ascii_case(name))
        .map(|arg| arg[name.len()..].to_string())
}
