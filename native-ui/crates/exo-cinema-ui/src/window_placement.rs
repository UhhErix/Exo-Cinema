mod disk;
#[cfg(test)]
mod tests;

use disk::Saved;
use rune::WindowPlacement;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

const QUIET: Duration = Duration::from_millis(350);

#[derive(Default)]
struct Debounce {
    written: Option<Saved>,
    latest: Option<Saved>,
    deadline: Option<Instant>,
}

impl Debounce {
    fn change(&mut self, next: Saved, now: Instant) {
        if self.latest != Some(next) {
            self.latest = Some(next);
            self.deadline = (self.latest != self.written).then_some(now + QUIET);
        }
    }

    fn due(&mut self, now: Instant, flush: bool) -> Option<Saved> {
        if flush || self.deadline.is_some_and(|at| now >= at) {
            self.deadline = None;
            return self.latest.filter(|_| self.latest != self.written);
        }
        None
    }
}

enum Message {
    Changed(Saved),
    Flush(Option<rune::QuitCleanup>),
}

fn run(path: PathBuf, written: Option<Saved>, rx: mpsc::Receiver<Message>) {
    let mut pending = Debounce {
        written,
        latest: written,
        deadline: None,
    };
    loop {
        let message = match pending.deadline {
            Some(at) => rx.recv_timeout(at.saturating_duration_since(Instant::now())),
            None => rx.recv().map_err(Into::into),
        };
        if let Ok(Message::Changed(next)) = message {
            pending.change(next, Instant::now());
            continue;
        }
        let flush = !matches!(message, Err(mpsc::RecvTimeoutError::Timeout));
        if let Some(saved) = pending.due(Instant::now(), flush) {
            match disk::write(&path, saved) {
                Ok(()) => pending.written = Some(saved),
                Err(err) => eprintln!("Could not save {}: {err}", path.display()),
            }
        }
        match message {
            Ok(Message::Flush(Some(cleanup))) => {
                cleanup.finish();
                break;
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            _ => {}
        }
    }
}

pub(crate) fn data_dir() -> Option<PathBuf> {
    std::env::var_os("EXO_CINEMA_DATA")
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("LOCALAPPDATA")
                .filter(|p| !p.is_empty())
                .map(|p| PathBuf::from(p).join("ExoCinema"))
        })
}

#[derive(Default)]
pub(crate) struct Store(Option<mpsc::Sender<Message>>);

impl Store {
    pub(crate) fn open(headless: bool) -> (Self, Option<WindowPlacement>) {
        if cfg!(test)
            || headless
            || std::env::vars_os().any(|(key, _)| {
                let key = key.to_string_lossy();
                key.starts_with("EXO_BENCH_") || (key.starts_with("EXO_") && key.contains("PROOF"))
            })
        {
            return (Self::default(), None);
        }
        let Some(dir) = data_dir() else {
            return (Self::default(), None);
        };
        let path = dir.join("ui-window.json");
        let (written, initial) = disk::load(&path).unwrap_or_else(|err| {
            eprintln!("Ignoring {}: {err}", path.display());
            (None, None)
        });
        let (tx, rx) = mpsc::channel();
        let worker = std::thread::Builder::new()
            .name("window-placement".into())
            .spawn(move || run(path, written, rx));
        if let Err(err) = worker {
            eprintln!("Could not start window placement writer: {err}");
            return (Self::default(), initial);
        }
        (Self(Some(tx)), initial)
    }

    pub(crate) fn observe(&self, p: WindowPlacement, maximized: &mut bool) -> bool {
        let Some(next) = Saved::capture(p) else {
            return false;
        };
        if let Some(tx) = &self.0 {
            let _ = tx.send(Message::Changed(next));
        }
        std::mem::replace(maximized, p.maximized) != p.maximized
    }

    pub(crate) fn flush(&self, cleanup: Option<rune::QuitCleanup>) {
        if let Some(tx) = &self.0 {
            if let Err(mpsc::SendError(Message::Flush(Some(cleanup)))) =
                tx.send(Message::Flush(cleanup))
            {
                cleanup.finish();
            }
        } else if let Some(cleanup) = cleanup {
            cleanup.finish();
        }
    }
}
