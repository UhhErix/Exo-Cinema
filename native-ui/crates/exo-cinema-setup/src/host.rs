use crate::model::{
    Bus, DATA_BUSY, MISSING_UNINSTALLER, START_FAIL, STILL_RUNNING, STOPPED, UNPACK_FAIL,
    UPDATE_FAIL,
};
use crate::protocol::{
    Note, Trailer, copy_fraction, folder_bytes, install_engine_args, last_line, read_trailer_tail,
    should_publish, silent_engine_args,
};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct Paths {
    pub root: PathBuf,
    pub app: PathBuf,
    pub temp: PathBuf,
    pub exe: PathBuf,
    pub desktop_link: PathBuf,
    pub test: bool,
}

pub fn paths(test_root: Option<PathBuf>) -> Paths {
    let test = test_root.is_some();
    let root = test_root.unwrap_or_else(|| {
        local_app_data()
            .unwrap_or_else(|| {
                std::env::var_os("LOCALAPPDATA")
                    .map(PathBuf::from)
                    .unwrap_or_else(std::env::temp_dir)
            })
            .join("ExoCinema")
    });
    let desktop = desktop_dir().unwrap_or_else(|| {
        std::env::var_os("USERPROFILE")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("Desktop")
    });
    let link = if test {
        "Exo Cinema (test).lnk"
    } else {
        "Exo Cinema.lnk"
    };
    Paths {
        app: root.join("app"),
        temp: std::env::temp_dir().join(format!("ExoCinemaSetup-{}", std::process::id())),
        exe: std::env::current_exe().unwrap_or_else(|_| PathBuf::from("ExoSetup.exe")),
        desktop_link: desktop.join(link),
        root,
        test,
    }
}

pub fn tell(text: &str) {
    #[cfg(windows)]
    message_box(text);
    #[cfg(not(windows))]
    eprintln!("{text}");
}

pub fn app_exists(paths: &Paths) -> bool {
    host_exe(paths).is_file()
}

fn host_exe(paths: &Paths) -> PathBuf {
    paths.app.join("ExoCinema.exe")
}

fn ui_exe(paths: &Paths) -> PathBuf {
    paths.app.join("exo-cinema-ui.exe")
}

pub fn read_joined(exe: &Path) -> Option<Trailer> {
    let mut file = std::fs::File::open(exe).ok()?;
    let total = file.metadata().ok()?.len();
    if total < 24 {
        return None;
    }
    file.seek(SeekFrom::Start(total - 24)).ok()?;
    let mut tail = [0u8; 24];
    file.read_exact(&mut tail).ok()?;
    read_trailer_tail(total, &tail)
}

pub fn prepare_temp(paths: &Paths) {
    let _ = std::fs::create_dir_all(&paths.temp);
}

pub fn cleanup_temp(paths: &Paths) {
    let _ = std::fs::remove_dir_all(&paths.temp);
}

pub fn silent_uninstall(paths: &Paths, remove_data: bool) -> i32 {
    let bus = Arc::new(Bus::default());
    uninstall_steps(&bus, paths, remove_data)
}

pub fn silent_install(
    paths: &Paths,
    trailer: &Trailer,
    nolaunch: bool,
    desktop: Option<&str>,
) -> i32 {
    let Some(engine) = extract_engine(paths, trailer) else {
        return 1;
    };
    run_wait(&engine, &silent_engine_args(nolaunch, desktop), &paths.temp)
}

pub fn fallback(paths: &Paths, trailer: Option<&Trailer>, update: bool, uninstall: bool) -> i32 {
    if uninstall {
        let bus = Arc::new(Bus::default());
        return uninstall_steps(&bus, paths, false);
    }
    let Some(trailer) = trailer else {
        return 1;
    };
    match extract_engine(paths, trailer) {
        Some(engine) if update => run_wait(&engine, &["/S".to_string()], &paths.temp),
        Some(engine) => run_wait(&engine, &[], &paths.temp),
        None => 1,
    }
}

pub fn relaunch_uninstall(exe: &Path, silent: bool, remove_data: bool) -> bool {
    let copy = std::env::temp_dir().join(format!(
        "ExoCinemaSetup-uninstall-{}.exe",
        std::process::id()
    ));
    if std::fs::copy(exe, &copy).is_err() {
        return false;
    }
    let mut command = Command::new(&copy);
    command.arg("--uninstall").arg("--from-temp");
    if silent {
        command.arg("/S");
    }
    if remove_data {
        command.arg("/REMOVEDATA");
    }
    command.current_dir(std::env::temp_dir()).spawn().is_ok()
}

pub fn schedule_self_delete(exe: &Path) {
    let Some(cmd) = std::env::var_os("ComSpec") else {
        return;
    };
    let _ = Command::new(cmd)
        .arg("/d")
        .arg("/c")
        .arg(format!(
            "ping -n 3 127.0.0.1 >nul & del /f /q \"{}\"",
            exe.display()
        ))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

pub fn spawn_install(bus: Arc<Bus>, paths: Paths, trailer: Trailer, desktop: bool, update: bool) {
    std::thread::spawn(move || install_thread(bus, paths, trailer, desktop, update));
}

pub fn spawn_uninstall(bus: Arc<Bus>, paths: Paths, remove_data: bool) {
    std::thread::spawn(move || {
        uninstall_steps(&bus, &paths, remove_data);
    });
}

pub fn launch(paths: &Paths) {
    let exe = host_exe(paths);
    let _ = Command::new(&exe).current_dir(&paths.app).spawn();
}

fn install_thread(bus: Arc<Bus>, paths: Paths, trailer: Trailer, desktop: bool, update: bool) {
    let Some(engine) = extract_engine(&paths, &trailer) else {
        bus.push(Note::Failed {
            message: UNPACK_FAIL.into(),
        });
        return;
    };
    let status = paths.temp.join("status.txt");
    let _ = std::fs::remove_file(&status);
    let _ = std::fs::remove_file(paths.root.join("update-error.log"));
    let mut args = install_engine_args(desktop);
    args.push(format!("/STATUSFILE={}", status.display()));
    let mut child = match Command::new(&engine)
        .args(&args)
        .current_dir(&paths.temp)
        .stdin(Stdio::null())
        .spawn()
    {
        Ok(child) => child,
        Err(_) => {
            bus.push(Note::Failed {
                message: START_FAIL.into(),
            });
            return;
        }
    };
    let incoming = paths.root.join(format!("app.incoming-{}", child.id()));
    let mut shown = String::new();
    let mut last = -2.0;
    let mut copied = -1.0;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {
                let value = if incoming.is_dir() {
                    copied =
                        copy_fraction(folder_bytes(&incoming), trailer.app_bytes, true, copied);
                    copied
                } else {
                    copy_fraction(0, trailer.app_bytes, false, copied)
                };
                let step = std::fs::read_to_string(&status)
                    .map(|text| last_line(&text).to_string())
                    .unwrap_or_default();
                if should_publish(&shown, &step, last, value) {
                    shown = step.clone();
                    last = value;
                    bus.push(Note::Progress {
                        fraction: value,
                        status: step,
                    });
                }
                std::thread::sleep(Duration::from_millis(120));
            }
            Err(_) => break,
        }
    }
    let code = child
        .wait()
        .map(|status| status.code().unwrap_or(1))
        .unwrap_or(1);
    if code == 0 && host_exe(&paths).is_file() && ui_exe(&paths).is_file() {
        bus.push(Note::Done);
    } else {
        let why = std::fs::read_to_string(paths.root.join("update-error.log"))
            .map(|text| last_line(&text).to_string())
            .unwrap_or_default();
        let message = if why.is_empty() {
            if update {
                UPDATE_FAIL.to_string()
            } else {
                STOPPED.to_string()
            }
        } else {
            why
        };
        bus.push(Note::Failed { message });
    }
}

fn uninstall_steps(bus: &Bus, paths: &Paths, remove_data: bool) -> i32 {
    bus.push(Note::Progress {
        fraction: 0.3,
        status: "Closing Exo Cinema".into(),
    });
    let engine = paths.app.join("Uninstall.exe");
    if !engine.is_file() && host_exe(paths).is_file() {
        bus.push(Note::Failed {
            message: MISSING_UNINSTALLER.into(),
        });
        return 1;
    }
    let code = if engine.is_file() {
        run_wait(
            &engine,
            &["/S".to_string(), format!("_?={}", paths.app.display())],
            &paths.app,
        )
    } else {
        0
    };
    if code != 0 {
        bus.push(Note::Failed {
            message: STILL_RUNNING.into(),
        });
        return 1;
    }
    bus.push(Note::Progress {
        fraction: 0.8,
        status: "Removing files".into(),
    });
    finish_removed(paths);
    if remove_data && may_remove_data(paths) {
        bus.push(Note::Progress {
            fraction: 0.9,
            status: "Removing your sign-in and settings".into(),
        });
        for _ in 0..50 {
            let _ = std::fs::remove_dir_all(&paths.root);
            if !paths.root.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        if paths.root.exists() {
            bus.push(Note::Failed {
                message: DATA_BUSY.into(),
            });
            return 1;
        }
    }
    bus.push(Note::Done);
    0
}

pub fn finish_removed(paths: &Paths) {
    let app = &paths.app;
    let _ = std::fs::remove_file(app.join("Uninstall.exe"));
    let _ = std::fs::remove_file(app.join("ExoSetup.exe"));
    if !app.join("ExoCinema.exe").exists() {
        let _ = std::fs::remove_dir_all(app);
    }
    let _ = std::fs::remove_file(&paths.desktop_link);
}

fn may_remove_data(paths: &Paths) -> bool {
    if !paths.test {
        return true;
    }
    let name = paths
        .root
        .file_name()
        .map(|name| name.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    name.contains("test") && paths.root.parent().is_some()
}

fn extract_engine(paths: &Paths, trailer: &Trailer) -> Option<PathBuf> {
    let _ = std::fs::create_dir_all(&paths.temp);
    let dest = paths.temp.join("engine.exe");
    let file = std::fs::File::open(&paths.exe).ok()?;
    let mut reader = std::io::BufReader::new(file);
    reader.seek(SeekFrom::Start(trailer.engine_offset)).ok()?;
    let mut out = std::fs::File::create(&dest).ok()?;
    let mut left = trailer.engine_size;
    let mut buf = vec![0u8; 1024 * 1024];
    while left > 0 {
        let chunk = std::cmp::min(left as usize, buf.len());
        reader.read_exact(&mut buf[..chunk]).ok()?;
        out.write_all(&buf[..chunk]).ok()?;
        left -= chunk as u64;
    }
    Some(dest)
}

fn run_wait(exe: &Path, args: &[String], dir: &Path) -> i32 {
    let Ok(mut child) = Command::new(exe)
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .spawn()
    else {
        return 1;
    };
    child
        .wait()
        .ok()
        .and_then(|status| status.code())
        .unwrap_or(1)
}

fn local_app_data() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        known_folder(windows::Win32::UI::Shell::FOLDERID_LocalAppData)
    }
    #[cfg(not(windows))]
    {
        None
    }
}

fn desktop_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        known_folder(windows::Win32::UI::Shell::FOLDERID_Desktop)
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[cfg(windows)]
fn known_folder(id: windows::core::GUID) -> Option<PathBuf> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::SHGetKnownFolderPath;
    unsafe {
        let pw = SHGetKnownFolderPath(&id, Default::default(), None).ok()?;
        let path = pw.to_string().ok()?;
        CoTaskMemFree(Some(pw.as_ptr() as *const _));
        Some(PathBuf::from(path))
    }
}

#[cfg(windows)]
fn message_box(text: &str) {
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONSTOP, MB_OK, MessageBoxW};
    use windows::core::PCWSTR;
    let body = wide(text);
    let title = wide("Exo Cinema Setup");
    unsafe {
        MessageBoxW(
            None,
            PCWSTR(body.as_ptr()),
            PCWSTR(title.as_ptr()),
            MB_OK | MB_ICONSTOP,
        );
    }
}

#[cfg(windows)]
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_paths(name: &str, test: bool) -> Paths {
        let root =
            std::env::temp_dir().join(format!("exo-cinema-setup-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        Paths {
            app: root.join("app"),
            temp: root.join("tmp"),
            exe: root.join("ExoSetup.exe"),
            desktop_link: root.join("Exo Cinema.lnk"),
            root,
            test,
        }
    }

    #[test]
    fn removed_tree_stays_inside_its_folder() {
        let paths = temp_paths("remove", false);
        std::fs::create_dir_all(&paths.app).unwrap();
        std::fs::write(paths.app.join("Uninstall.exe"), b"u").unwrap();
        std::fs::write(paths.app.join("ExoSetup.exe"), b"s").unwrap();
        std::fs::write(paths.app.join("keep.txt"), b"settings-live-elsewhere").unwrap();
        std::fs::write(&paths.desktop_link, b"link").unwrap();
        finish_removed(&paths);
        assert!(!paths.app.exists());
        assert!(!paths.desktop_link.exists());
        let _ = std::fs::remove_dir_all(&paths.root);
    }

    #[test]
    fn a_running_app_is_left_in_place() {
        let paths = temp_paths("keep", false);
        std::fs::create_dir_all(&paths.app).unwrap();
        std::fs::write(paths.app.join("ExoCinema.exe"), b"exe").unwrap();
        std::fs::write(paths.app.join("ExoSetup.exe"), b"s").unwrap();
        std::fs::write(&paths.desktop_link, b"l").unwrap();
        finish_removed(&paths);
        assert!(paths.app.join("ExoCinema.exe").is_file());
        assert!(!paths.app.join("ExoSetup.exe").exists());
        assert!(!paths.desktop_link.exists());
        let _ = std::fs::remove_dir_all(&paths.root);
    }

    #[test]
    fn test_roots_only_lose_data_when_named_test() {
        let named = temp_paths("test-walk", true);
        assert!(may_remove_data(&named));
        let plain = temp_paths("walk", true);
        assert!(!may_remove_data(&plain));
        let real = temp_paths("real", false);
        assert!(may_remove_data(&real));
    }

    #[test]
    fn a_trailer_is_read_from_the_file_tail_alone() {
        let paths = temp_paths("trailer", false);
        std::fs::create_dir_all(&paths.root).unwrap();
        let joined = crate::protocol::append_trailer(b"shell-bytes", b"engine", 42);
        std::fs::write(&paths.exe, &joined).unwrap();
        let trailer = read_joined(&paths.exe).unwrap();
        assert_eq!(trailer.engine_size, 6);
        assert_eq!(trailer.app_bytes, 42);
        let _ = std::fs::remove_dir_all(&paths.root);
    }
}
