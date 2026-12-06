use crate::protocol::{
    Mode, Note, Step, failure_title, fake_install_note, fake_uninstall_note, seconds_left,
    step_for, whole_percent,
};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const PRODUCT_SENTENCE: &str = "Your films and shows from your Jellyfin server, in Exo's look.";
pub const STAY_SENTENCE: &str = "Your sign-in and settings stay on this PC.";
pub const GO_SENTENCE: &str = "Your sign-in and settings go too.";
pub const QUIET_NOTE: &str = "Installs for you only, no administrator needed";
pub const READY_SENTENCE: &str = "Exo Cinema is ready.";
pub const UNPACK_FAIL: &str = "Setup couldn't unpack itself. Download it again and retry.";
pub const START_FAIL: &str = "Setup couldn't start its installer.";
pub const STOPPED: &str = "Setup stopped before it finished. Nothing installed was changed.";
pub const STILL_RUNNING: &str = "Exo Cinema is still running. Close it and try again.";
pub const MISSING_UNINSTALLER: &str =
    "Exo Cinema's uninstaller is missing. Install Exo Cinema again, then uninstall it.";
pub const UPDATE_FAIL: &str = "Exo Cinema will try again later.";
pub const DATA_BUSY: &str = "Exo Cinema was removed, but some of its data is still in use. Restart Windows, then delete the ExoCinema folder in %LOCALAPPDATA%.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Ready,
    Working,
    Done,
    Failed,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Job {
    Install { desktop: bool, update: bool },
    Uninstall { remove_data: bool },
    Launch,
    Close,
}

pub struct Bus {
    notes: Mutex<Vec<Note>>,
    waker: Mutex<Option<Waker>>,
}

impl Default for Bus {
    fn default() -> Self {
        Self {
            notes: Mutex::new(Vec::new()),
            waker: Mutex::new(None),
        }
    }
}

impl Bus {
    pub fn set_waker(&self, waker: Waker) {
        *self.waker.lock().unwrap_or_else(|e| e.into_inner()) = Some(waker);
    }

    pub fn push(&self, note: Note) {
        self.notes
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(note);
        if let Some(waker) = self.waker.lock().unwrap_or_else(|e| e.into_inner()).clone() {
            waker();
        }
    }

    fn drain(&self) -> Vec<Note> {
        std::mem::take(&mut *self.notes.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

pub type Waker = Arc<dyn Fn() + Send + Sync>;

#[derive(Clone)]
pub struct Setup {
    pub mode: Mode,
    pub updating: bool,
    pub version: String,
    pub app_bytes: Option<u64>,
    pub desktop: bool,
    pub remove_data: bool,
    pub screen: Screen,
    pub status: String,
    pub fraction: f64,
    pub eta: Option<u32>,
    pub problem: String,
    pub job: Option<Job>,
    pub close_after: Option<Duration>,
    pub close_at: Option<f64>,
    pub reopen: bool,
    pub fake: bool,
    pub fake_from: Option<f64>,
    pub started: bool,
    pub work_from: Option<f64>,
    pub bus: Arc<Bus>,
}

impl Setup {
    pub fn ready(mode: Mode, version: impl Into<String>) -> Self {
        Self {
            mode,
            updating: false,
            version: version.into(),
            app_bytes: None,
            desktop: true,
            remove_data: false,
            screen: Screen::Ready,
            status: String::new(),
            fraction: 0.0,
            eta: None,
            problem: String::new(),
            job: None,
            close_after: None,
            close_at: None,
            reopen: false,
            fake: false,
            fake_from: None,
            started: false,
            work_from: None,
            bus: Arc::new(Bus::default()),
        }
    }

    pub fn can_close(&self) -> bool {
        self.screen != Screen::Working
    }

    pub fn show_close(&self) -> bool {
        self.can_close()
    }

    pub fn percent(&self) -> Option<u32> {
        whole_percent(self.fraction)
    }

    pub fn step(&self) -> Step {
        step_for(self.mode, &self.status)
    }

    pub fn working_line(&self) -> String {
        match self.mode {
            Mode::Uninstall => "Uninstalling Exo Cinema".to_string(),
            Mode::Update => format!("Updating to {}", self.version),
            Mode::Install if self.updating => format!("Updating to {}", self.version),
            Mode::Install => format!("Installing Exo Cinema {}", self.version),
        }
    }

    pub fn primary_label(&self) -> &'static str {
        match self.screen {
            Screen::Ready if self.mode == Mode::Uninstall => "Cancel",
            Screen::Ready if self.updating => "Update",
            Screen::Ready => "Install",
            Screen::Done if self.mode == Mode::Uninstall => "Close",
            Screen::Done => "Open Exo Cinema",
            Screen::Failed => "Close",
            Screen::Working => "Install",
        }
    }

    pub fn begin(&mut self) {
        if self.started {
            return;
        }
        self.started = true;
        self.problem.clear();
        self.screen = Screen::Working;
        self.fraction = 0.0;
        self.status.clear();
        self.work_from = None;
        self.job = Some(match self.mode {
            Mode::Uninstall => Job::Uninstall {
                remove_data: self.remove_data,
            },
            Mode::Update => Job::Install {
                desktop: false,
                update: true,
            },
            Mode::Install => Job::Install {
                desktop: self.desktop,
                update: false,
            },
        });
    }

    pub fn activate_primary(&mut self) {
        match self.screen {
            Screen::Ready if self.mode == Mode::Uninstall => self.job = Some(Job::Close),
            Screen::Ready => self.begin(),
            Screen::Done if self.mode == Mode::Install || self.mode == Mode::Update => {
                self.job = Some(Job::Launch)
            }
            Screen::Done | Screen::Failed => self.job = Some(Job::Close),
            Screen::Working => {}
        }
    }

    pub fn request_close(&mut self) {
        if self.can_close() {
            self.job = Some(Job::Close);
        }
    }

    pub fn apply(&mut self, note: Note, now: f64) {
        if self.work_from.is_none() {
            self.work_from = Some(now);
        }
        match note {
            Note::Progress { fraction, status } => {
                if self.screen == Screen::Done || self.screen == Screen::Failed {
                    return;
                }
                self.screen = Screen::Working;
                self.fraction = fraction.clamp(0.0, 1.0);
                self.status = status;
                let elapsed = now - self.work_from.unwrap_or(now);
                self.eta = seconds_left(elapsed, self.fraction);
            }
            Note::Done => {
                self.screen = Screen::Done;
                self.fraction = 1.0;
                self.eta = None;
                if self.mode == Mode::Update {
                    self.reopen = true;
                    self.close_after = Some(Duration::from_millis(1500));
                }
            }
            Note::Failed { message } => {
                self.screen = Screen::Failed;
                self.problem = message;
                self.eta = None;
            }
        }
    }

    pub fn is_fake(&self) -> bool {
        self.fake
    }

    pub fn drain(&mut self, now: f64) -> bool {
        if self.fake && self.screen == Screen::Working {
            let origin = *self.fake_from.get_or_insert(now);
            let note = match self.mode {
                Mode::Uninstall => fake_uninstall_note(now - origin),
                _ => fake_install_note(now - origin),
            };
            self.apply(note, now);
        }
        let notes = self.bus.drain();
        let changed = !notes.is_empty();
        for note in notes {
            self.apply(note, now);
        }
        if self.close_at.is_none()
            && let Some(after) = self.close_after
        {
            self.close_at = Some(now + after.as_secs_f64());
        }
        changed
    }

    pub fn due_to_close(&self, now: f64) -> bool {
        self.close_at.is_some_and(|at| now >= at)
    }

    pub fn take_reopen(&mut self) -> bool {
        let reopen = self.reopen;
        self.reopen = false;
        reopen
    }

    pub fn title(&self) -> String {
        match (self.screen, self.mode, self.updating) {
            (Screen::Ready, Mode::Uninstall, _) => "Uninstall Exo Cinema?".to_string(),
            (Screen::Ready, _, true) => format!("Update to {}", self.version),
            (Screen::Ready, _, false) => "Exo Cinema".to_string(),
            (Screen::Working, _, _) => self.working_line(),
            (Screen::Done, Mode::Uninstall, _) => "Exo Cinema was removed".to_string(),
            (Screen::Done, _, true) => format!("Updated to {}", self.version),
            (Screen::Done, Mode::Update, _) => format!("Updated to {}", self.version),
            (Screen::Done, _, false) => "Installed".to_string(),
            (Screen::Failed, mode, updating) => failure_title(mode, updating).to_string(),
        }
    }

    pub fn sentence(&self) -> String {
        match self.screen {
            Screen::Ready if self.mode == Mode::Uninstall => STAY_SENTENCE.to_string(),
            Screen::Ready => PRODUCT_SENTENCE.to_string(),
            Screen::Working => STAY_SENTENCE.to_string(),
            Screen::Done if self.mode == Mode::Uninstall && self.remove_data => {
                GO_SENTENCE.to_string()
            }
            Screen::Done if self.mode == Mode::Uninstall => STAY_SENTENCE.to_string(),
            Screen::Done => READY_SENTENCE.to_string(),
            Screen::Failed => {
                if self.problem.is_empty() {
                    STOPPED.to_string()
                } else {
                    self.problem.clone()
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_update_and_uninstall_transitions() {
        let mut install = Setup::ready(Mode::Install, "2.0.0");
        assert!(install.can_close());
        install.activate_primary();
        assert_eq!(install.screen, Screen::Working);
        assert!(matches!(
            install.job,
            Some(Job::Install {
                desktop: true,
                update: false
            })
        ));
        install.job = None;
        install.request_close();
        assert!(install.job.is_none());
        install.apply(
            Note::Progress {
                fraction: 0.62,
                status: "Copying files".into(),
            },
            10.0,
        );
        assert_eq!(install.percent(), Some(62));
        assert_eq!(install.step().label, "Copying Exo Cinema's files");
        assert_eq!(install.working_line(), "Installing Exo Cinema 2.0.0");
        install.apply(Note::Done, 20.0);
        assert_eq!(install.screen, Screen::Done);
        assert_eq!(install.title(), "Installed");
        install.activate_primary();
        assert_eq!(install.job, Some(Job::Launch));

        let mut updating = Setup::ready(Mode::Install, "2.0.0");
        updating.updating = true;
        updating.desktop = false;
        assert_eq!(updating.title(), "Update to 2.0.0");
        assert_eq!(updating.primary_label(), "Update");
        updating.begin();
        assert!(matches!(
            updating.job,
            Some(Job::Install { desktop: false, .. })
        ));
        updating.apply(Note::Done, 3.0);
        assert_eq!(updating.title(), "Updated to 2.0.0");

        let mut remove = Setup::ready(Mode::Uninstall, "2.0.0");
        assert_eq!(remove.primary_label(), "Cancel");
        remove.activate_primary();
        assert_eq!(remove.job, Some(Job::Close));
        remove.job = None;
        remove.begin();
        assert_eq!(remove.job, Some(Job::Uninstall { remove_data: false }));
        remove.apply(
            Note::Progress {
                fraction: 0.8,
                status: "Removing files".into(),
            },
            2.0,
        );
        assert_eq!(remove.percent(), Some(80));
        remove.apply(
            Note::Failed {
                message: STILL_RUNNING.into(),
            },
            3.0,
        );
        assert_eq!(remove.title(), "Not uninstalled");
        assert_eq!(remove.sentence(), STILL_RUNNING);
        remove.apply(Note::Done, 4.0);
        assert_eq!(remove.title(), "Exo Cinema was removed");
        assert_eq!(remove.sentence(), STAY_SENTENCE);

        let mut wipe = Setup::ready(Mode::Uninstall, "2.0.0");
        wipe.remove_data = true;
        wipe.begin();
        assert_eq!(wipe.job, Some(Job::Uninstall { remove_data: true }));
        wipe.apply(Note::Done, 1.0);
        assert_eq!(wipe.sentence(), GO_SENTENCE);
    }

    #[test]
    fn work_is_never_interrupted_and_notes_after_the_end_are_ignored() {
        let mut setup = Setup::ready(Mode::Install, "2.0.0");
        setup.begin();
        assert!(!setup.can_close());
        setup.job = None;
        setup.request_close();
        assert!(setup.job.is_none());
        setup.apply(Note::Done, 1.0);
        setup.apply(
            Note::Progress {
                fraction: 0.2,
                status: "Copying files".into(),
            },
            2.0,
        );
        assert_eq!(setup.screen, Screen::Done);
        assert_eq!(setup.fraction, 1.0);
    }

    #[test]
    fn update_mode_reopens_and_closes_by_itself() {
        let mut setup = Setup::ready(Mode::Update, "2.0.0");
        setup.begin();
        setup.apply(Note::Done, 1.0);
        assert_eq!(setup.close_after, Some(Duration::from_millis(1500)));
        assert!(!setup.due_to_close(1.0));
        assert!(!setup.drain(3.0));
        assert!(!setup.due_to_close(3.0));
        setup.drain(5.0);
        assert!(setup.due_to_close(5.0));
    }

    #[test]
    fn a_bus_note_wakes_and_reaches_the_state() {
        let mut setup = Setup::ready(Mode::Install, "2.0.0");
        setup.begin();
        let bus = setup.bus.clone();
        bus.push(Note::Progress {
            fraction: 0.25,
            status: "Copying files".into(),
        });
        assert!(setup.drain(1.0));
        assert_eq!(setup.status, "Copying files");
        assert_eq!(setup.percent(), Some(25));
    }
}
