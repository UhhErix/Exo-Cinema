pub const MAGIC: &[u8; 8] = b"EXOSETUP";
pub const COPY_CAP: f64 = 0.88;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Install,
    Update,
    Uninstall,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Trailer {
    pub engine_offset: u64,
    pub engine_size: u64,
    pub app_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub index: u32,
    pub total: u32,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Note {
    Progress { fraction: f64, status: String },
    Done,
    Failed { message: String },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flags {
    pub uninstall: bool,
    pub update: bool,
    pub silent: bool,
    pub has_engine: bool,
    pub force_fallback: bool,
    pub from_temp: bool,
    pub preview: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plan {
    Incomplete,
    Silent,
    Fallback,
    Window,
}

pub fn plan(flags: Flags) -> Plan {
    if !flags.uninstall && !flags.has_engine && !flags.preview {
        return Plan::Incomplete;
    }
    if flags.silent {
        return Plan::Silent;
    }
    if flags.force_fallback {
        return Plan::Fallback;
    }
    Plan::Window
}

pub fn should_relaunch_uninstall(uninstall: bool, from_temp: bool) -> bool {
    uninstall && !from_temp
}

pub fn read_trailer(bytes: &[u8]) -> Option<Trailer> {
    let total = bytes.len() as u64;
    let start = bytes.len().checked_sub(24)?;
    read_trailer_tail(total, &bytes[start..])
}

pub fn read_trailer_tail(total: u64, tail: &[u8]) -> Option<Trailer> {
    if total < 24 || tail.len() < 24 {
        return None;
    }
    let tail = &tail[tail.len() - 24..];
    if &tail[16..24] != MAGIC.as_slice() {
        return None;
    }
    let engine_size = u64::from_le_bytes(tail[0..8].try_into().ok()?);
    let app_bytes = u64::from_le_bytes(tail[8..16].try_into().ok()?);
    if engine_size == 0 || engine_size > total - 24 {
        return None;
    }
    Some(Trailer {
        engine_offset: total - 24 - engine_size,
        engine_size,
        app_bytes,
    })
}

pub fn append_trailer(shell: &[u8], engine: &[u8], app_bytes: u64) -> Vec<u8> {
    let mut out = Vec::with_capacity(shell.len() + engine.len() + 24);
    out.extend_from_slice(shell);
    out.extend_from_slice(engine);
    out.extend_from_slice(&(engine.len() as u64).to_le_bytes());
    out.extend_from_slice(&app_bytes.to_le_bytes());
    out.extend_from_slice(MAGIC);
    out
}

pub fn last_line(text: &str) -> &str {
    let trimmed = text.trim_end_matches(['\r', '\n', ' ']);
    match trimmed.rfind('\n') {
        Some(at) => trimmed[at + 1..].trim_end_matches('\r').trim(),
        None => trimmed.trim(),
    }
}

pub fn copy_fraction(
    folder_bytes: u64,
    app_bytes: u64,
    incoming_exists: bool,
    copied_peak: f64,
) -> f64 {
    if incoming_exists {
        if app_bytes == 0 {
            0.5
        } else {
            (COPY_CAP * folder_bytes as f64 / app_bytes as f64).min(COPY_CAP)
        }
    } else if copied_peak > 0.0 {
        copied_peak.max(0.9)
    } else {
        copied_peak
    }
}

pub fn whole_percent(value: f64) -> Option<u32> {
    if !value.is_finite() {
        return None;
    }
    let share = value.clamp(0.0, 1.0);
    let pct = (share * 100.0 + 1e-9).floor() as u32;
    Some(pct.min(if share < 1.0 { 99 } else { 100 }))
}

pub fn should_publish(previous_status: &str, status: &str, previous: f64, next: f64) -> bool {
    status != previous_status || (next - previous) > 0.004
}

pub fn step_for(mode: Mode, status: &str) -> Step {
    if mode == Mode::Uninstall {
        let (index, label) = match status.trim() {
            "Removing files" => (2, "Removing Exo Cinema's files"),
            "Removing your sign-in and settings" => (2, "Removing your sign-in and settings"),
            "Closing Exo Cinema" => (1, "Closing Exo Cinema"),
            "" => (1, "Starting"),
            other => (1, other),
        };
        return Step {
            index,
            total: 2,
            label: label.to_string(),
        };
    }
    let (index, label) = match status.trim() {
        "Copying files" => (2, "Copying Exo Cinema's files"),
        "Checking files" => (3, "Checking Exo Cinema's files"),
        "Installing" | "Starting the new version" => (4, "Starting the new version"),
        "Finishing" | "Cleaning up" => (4, "Finishing"),
        "Closing Exo Cinema" => (1, "Closing Exo Cinema"),
        "" | "Starting" => (1, "Starting"),
        other => (1, other),
    };
    Step {
        index,
        total: 4,
        label: label.to_string(),
    }
}

pub fn seconds_left(elapsed_secs: f64, fraction: f64) -> Option<u32> {
    if !elapsed_secs.is_finite() || !fraction.is_finite() {
        return None;
    }
    if fraction <= 0.02 || fraction >= 0.995 || elapsed_secs < 1.5 {
        return None;
    }
    let total = elapsed_secs / fraction;
    let left = total - elapsed_secs;
    if !left.is_finite() || left < 1.0 || left > 30.0 * 60.0 {
        return None;
    }
    Some(left.round() as u32)
}

pub fn eta_words(secs: u32) -> String {
    if secs < 90 {
        let unit = if secs == 1 { "second" } else { "seconds" };
        format!("about {secs} {unit} left")
    } else {
        let mins = (secs + 30) / 60;
        let unit = if mins == 1 { "minute" } else { "minutes" };
        format!("about {mins} {unit} left")
    }
}

pub fn step_aside(step: &Step, eta: Option<u32>) -> String {
    let base = format!("Step {} of {}", step.index, step.total);
    match eta {
        Some(secs) => format!("{base} · {}", eta_words(secs)),
        None => base,
    }
}

pub fn disk_size(bytes: u64) -> (String, &'static str) {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        (one_place(b / GB), "GB")
    } else if b >= 10.0 * MB {
        (format!("{}", (b / MB).round() as u64), "MB")
    } else if b >= MB {
        (one_place(b / MB), "MB")
    } else if b >= 10.0 * KB {
        (format!("{}", (b / KB).round() as u64), "KB")
    } else {
        (format!("{bytes}"), "B")
    }
}

fn one_place(n: f64) -> String {
    let tenths = (n * 10.0).round() / 10.0;
    if (tenths - tenths.round()).abs() < 0.05 {
        format!("{}", tenths.round() as u64)
    } else {
        format!("{tenths:.1}")
    }
}

pub fn failure_title(mode: Mode, updating: bool) -> &'static str {
    match mode {
        Mode::Uninstall => "Not uninstalled",
        Mode::Update => "Not updated",
        Mode::Install if updating => "Not updated",
        Mode::Install => "Not installed",
    }
}

pub fn folder_bytes(path: &std::path::Path) -> u64 {
    let mut total = 0u64;
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            total += folder_bytes(&entry.path());
        } else {
            total += meta.len();
        }
    }
    total
}

pub fn fake_install_note(elapsed: f64) -> Note {
    if elapsed < 0.4 {
        progress(0.02, "Starting")
    } else if elapsed < 1.2 {
        progress(0.3, "Checking files")
    } else if elapsed < 4.0 {
        let t = ((elapsed - 1.2) / 2.8).clamp(0.0, 1.0);
        progress(0.08 + t * 0.70, "Copying files")
    } else if elapsed < 5.0 {
        progress(0.9, "Finishing")
    } else {
        Note::Done
    }
}

pub fn fake_uninstall_note(elapsed: f64) -> Note {
    if elapsed < 1.2 {
        progress(0.3, "Closing Exo Cinema")
    } else if elapsed < 2.4 {
        progress(0.8, "Removing files")
    } else {
        Note::Done
    }
}

fn progress(fraction: f64, status: &str) -> Note {
    Note::Progress {
        fraction,
        status: status.to_string(),
    }
}

pub fn install_engine_args(desktop: bool) -> Vec<String> {
    vec![
        "/S".to_string(),
        "/NOLAUNCH".to_string(),
        format!("/DESKTOP={}", if desktop { "1" } else { "0" }),
    ]
}

pub fn silent_engine_args(nolaunch: bool, desktop: Option<&str>) -> Vec<String> {
    let mut args = vec!["/S".to_string()];
    if nolaunch {
        args.push("/NOLAUNCH".to_string());
    }
    if let Some(value) = desktop
        && (value == "0" || value == "1")
    {
        args.push(format!("/DESKTOP={value}"));
    }
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_flags() -> Flags {
        Flags {
            has_engine: true,
            ..Flags::default()
        }
    }

    #[test]
    fn plan_follows_the_flags() {
        assert_eq!(
            plan(Flags {
                has_engine: false,
                ..Flags::default()
            }),
            Plan::Incomplete
        );
        assert_eq!(
            plan(Flags {
                has_engine: false,
                preview: true,
                ..Flags::default()
            }),
            Plan::Window
        );
        assert_eq!(
            plan(Flags {
                silent: true,
                ..base_flags()
            }),
            Plan::Silent
        );
        assert_eq!(
            plan(Flags {
                silent: true,
                uninstall: true,
                has_engine: false,
                ..Flags::default()
            }),
            Plan::Silent
        );
        assert_eq!(
            plan(Flags {
                force_fallback: true,
                ..base_flags()
            }),
            Plan::Fallback
        );
        assert_eq!(
            plan(Flags {
                update: true,
                ..base_flags()
            }),
            Plan::Window
        );
        assert_eq!(plan(base_flags()), Plan::Window);
        assert!(should_relaunch_uninstall(true, false));
        assert!(!should_relaunch_uninstall(true, true));
        assert!(!should_relaunch_uninstall(false, false));
    }

    #[test]
    fn trailer_roundtrip_and_tail_only_read() {
        let joined = append_trailer(b"shell", b"engine-bytes", 457 * 1024 * 1024);
        let trailer = read_trailer(&joined).unwrap();
        assert_eq!(trailer.engine_size, b"engine-bytes".len() as u64);
        assert_eq!(trailer.app_bytes, 457 * 1024 * 1024);
        assert_eq!(
            &joined[trailer.engine_offset as usize..][..trailer.engine_size as usize],
            b"engine-bytes"
        );
        let tail = &joined[joined.len() - 24..];
        assert_eq!(read_trailer_tail(joined.len() as u64, tail), Some(trailer));
        assert!(read_trailer(b"nope").is_none());
        assert!(read_trailer(&append_trailer(b"s", b"", 1)).is_none());
        let mut broken = joined.clone();
        let n = broken.len();
        broken[n - 8] = b'X';
        assert!(read_trailer(&broken).is_none());
    }

    #[test]
    fn status_lines_steps_and_copy() {
        assert_eq!(last_line("one\r\ntwo\r\n"), "two");
        assert_eq!(last_line("only"), "only");
        assert_eq!(last_line("\n\n"), "");
        assert_eq!(
            step_for(Mode::Install, "Copying files").label,
            "Copying Exo Cinema's files"
        );
        assert_eq!(step_for(Mode::Install, "Checking files").index, 3);
        assert_eq!(step_for(Mode::Install, "Finishing").label, "Finishing");
        assert_eq!(step_for(Mode::Uninstall, "Removing files").index, 2);
        assert_eq!(
            step_for(Mode::Uninstall, "Removing your sign-in and settings").index,
            2
        );
        assert_eq!(step_for(Mode::Install, "").label, "Starting");
        let app = 1_000_000u64;
        assert!((copy_fraction(app, app, true, 0.0) - COPY_CAP).abs() < 1e-9);
        assert!((copy_fraction(0, 0, true, 0.0) - 0.5).abs() < 1e-9);
        assert!((copy_fraction(0, app, false, 0.4) - 0.9).abs() < 1e-9);
        assert!((copy_fraction(0, app, false, -1.0) + 1.0).abs() < 1e-9);
        assert_eq!(whole_percent(0.62), Some(62));
        assert_eq!(whole_percent(1.0), Some(100));
        assert_eq!(whole_percent(f64::NAN), None);
        assert!(should_publish("a", "b", 0.1, 0.1));
        assert!(should_publish("a", "a", 0.10, 0.106));
        assert!(!should_publish("a", "a", 0.10, 0.103));
    }

    #[test]
    fn timing_size_and_engine_arguments() {
        assert_eq!(seconds_left(10.0, 0.40), Some(15));
        assert_eq!(seconds_left(0.2, 0.40), None);
        assert_eq!(seconds_left(10.0, 0.01), None);
        assert_eq!(eta_words(1), "about 1 second left");
        assert_eq!(eta_words(15), "about 15 seconds left");
        assert_eq!(eta_words(120), "about 2 minutes left");
        let step = step_for(Mode::Install, "Copying files");
        assert_eq!(
            step_aside(&step, Some(15)),
            "Step 2 of 4 · about 15 seconds left"
        );
        assert_eq!(step_aside(&step, None), "Step 2 of 4");
        assert_eq!(disk_size(457 * 1024 * 1024), ("457".to_string(), "MB"));
        assert_eq!(disk_size(1024), ("1024".to_string(), "B"));
        assert_eq!(
            install_engine_args(true),
            vec![
                "/S".to_string(),
                "/NOLAUNCH".to_string(),
                "/DESKTOP=1".to_string()
            ]
        );
        assert_eq!(install_engine_args(false)[2], "/DESKTOP=0");
        assert_eq!(silent_engine_args(false, None), vec!["/S".to_string()]);
        assert_eq!(
            silent_engine_args(true, Some("1")),
            vec![
                "/S".to_string(),
                "/NOLAUNCH".to_string(),
                "/DESKTOP=1".to_string()
            ]
        );
        assert_eq!(silent_engine_args(false, Some("2")), vec!["/S".to_string()]);
        assert_eq!(failure_title(Mode::Install, false), "Not installed");
        assert_eq!(failure_title(Mode::Install, true), "Not updated");
        assert_eq!(failure_title(Mode::Update, false), "Not updated");
        assert_eq!(failure_title(Mode::Uninstall, false), "Not uninstalled");
        assert_eq!(fake_install_note(5.1), Note::Done);
        assert_eq!(fake_uninstall_note(3.0), Note::Done);
        assert!(matches!(fake_install_note(2.0), Note::Progress { .. }));
        let dir =
            std::env::temp_dir().join(format!("exo-cinema-setup-bytes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("nested")).unwrap();
        std::fs::write(dir.join("nested").join("a.bin"), vec![7u8; 1000]).unwrap();
        std::fs::write(dir.join("b.bin"), vec![1u8; 24]).unwrap();
        assert_eq!(folder_bytes(&dir), 1024);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
