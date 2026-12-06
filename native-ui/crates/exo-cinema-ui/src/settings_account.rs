use crate::state::AppState;
use exo_kit::{
    BG, BadgeTone, Btn, Chip, FG, FOCUS_RING_OFFSET, FOCUS_RING_WIDTH, IconBtn, ListRow,
    RADIUS_SMALL, amoled_card, bad, control_border, fg_faint, fg_muted, focus_ring_color, good,
    icon_copy, icon_eye, icon_eye_off, icon_key, icon_refresh, icon_shield, icon_trash, list_card,
    page_card, row_extra, status_badge, type_body, type_label, type_mono, type_small,
};
use rune::{Cursor, El, Key, Tx, col, row, text};
use serde_json::Value;
use std::cell::RefCell;
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuthScreen {
    SignIn,
    Create,
    Reset,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountDrawer {
    None,
    Password,
    Recovery,
    Devices,
    SignOut,
    Delete,
}

#[derive(Clone, Debug, Default)]
pub struct DeviceSession {
    pub device: String,
    pub this_pc: bool,
    pub label: String,
    pub created: String,
    pub last_used: String,
}

#[derive(Clone, Debug)]
struct AccountUiState {
    screen: AuthScreen,
    drawer: AccountDrawer,
    email: String,
    password: String,
    show_password: bool,
    code_input: String,
    confirm_code: String,
    current_password: String,
    new_password: String,
    confirm_password: String,
    recovery_code: Option<String>,
    copied_code: bool,
    busy: bool,
    error: Option<String>,
    note: Option<String>,
    devices_loaded: bool,
    devices: Vec<DeviceSession>,
}

impl Default for AccountUiState {
    fn default() -> Self {
        Self {
            screen: AuthScreen::SignIn,
            drawer: AccountDrawer::None,
            email: String::new(),
            password: String::new(),
            show_password: false,
            code_input: String::new(),
            confirm_code: String::new(),
            current_password: String::new(),
            new_password: String::new(),
            confirm_password: String::new(),
            recovery_code: None,
            copied_code: false,
            busy: false,
            error: None,
            note: None,
            devices_loaded: false,
            devices: Vec::new(),
        }
    }
}

enum AccountAsyncEvent {
    AuthDone {
        ok: bool,
        email: String,
        recovery_code: Option<String>,
        message: Option<String>,
    },
    SyncDone {
        status: Option<cinema_rpc::AccountSyncStatus>,
        note: String,
        is_err: bool,
    },
    DevicesDone(Vec<DeviceSession>),
    ActionNote {
        note: String,
        is_err: bool,
        signed_out: bool,
        recovery_code: Option<String>,
    },
}

static PENDING_EVENTS: LazyLock<Mutex<Vec<AccountAsyncEvent>>> =
    LazyLock::new(|| Mutex::new(Vec::new()));

thread_local! {
    static ACCOUNT_UI: RefCell<AccountUiState> = RefCell::new(AccountUiState::default());
}

pub fn normalize_recovery_code(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| match c.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            other => other,
        })
        .collect()
}

pub fn has_unconfirmed_recovery_code() -> bool {
    ACCOUNT_UI.with(|c| c.borrow().recovery_code.is_some())
}

fn push_event(ev: AccountAsyncEvent, waker: Option<rune::Waker>) {
    if let Ok(mut queue) = PENDING_EVENTS.lock() {
        queue.push(ev);
    }
    if let Some(w) = waker {
        w();
    }
}

fn drain_events_into_local() {
    let items: Vec<AccountAsyncEvent> = match PENDING_EVENTS.lock() {
        Ok(mut q) => q.drain(..).collect(),
        Err(_) => return,
    };
    if items.is_empty() {
        return;
    }
    ACCOUNT_UI.with(|cell| {
        let mut ui = cell.borrow_mut();
        for ev in items {
            match ev {
                AccountAsyncEvent::AuthDone {
                    ok,
                    email,
                    recovery_code,
                    message,
                } => {
                    ui.busy = false;
                    if ok {
                        ui.email = email;
                        ui.password.clear();
                        ui.code_input.clear();
                        ui.recovery_code = recovery_code;
                        ui.confirm_code.clear();
                        ui.error = None;
                        ui.note = Some("Signed in to Exo Account.".into());
                    } else {
                        ui.error = message.or_else(|| Some("Could not complete request.".into()));
                    }
                }
                AccountAsyncEvent::SyncDone { note, is_err, .. } => {
                    ui.busy = false;
                    if is_err {
                        ui.error = Some(note);
                    } else {
                        ui.error = None;
                        ui.note = Some(note);
                    }
                }
                AccountAsyncEvent::DevicesDone(list) => {
                    ui.busy = false;
                    ui.devices_loaded = true;
                    ui.devices = list;
                }
                AccountAsyncEvent::ActionNote {
                    note,
                    is_err,
                    signed_out,
                    recovery_code,
                } => {
                    ui.busy = false;
                    if is_err {
                        ui.error = Some(note);
                    } else {
                        ui.error = None;
                        ui.note = Some(note);
                        ui.drawer = AccountDrawer::None;
                        ui.current_password.clear();
                        ui.new_password.clear();
                        ui.confirm_password.clear();
                        if let Some(code) = recovery_code {
                            ui.recovery_code = Some(code);
                            ui.confirm_code.clear();
                        }
                        if signed_out {
                            ui.devices.clear();
                            ui.devices_loaded = false;
                        }
                    }
                }
            }
        }
    });
}

fn apply_pending_to_app_state(state: &mut AppState) {
    let items: Vec<AccountAsyncEvent> = match PENDING_EVENTS.lock() {
        Ok(mut q) => q.drain(..).collect(),
        Err(_) => return,
    };
    if items.is_empty() {
        return;
    }
    ACCOUNT_UI.with(|cell| {
        let mut ui = cell.borrow_mut();
        for ev in items {
            match ev {
                AccountAsyncEvent::AuthDone {
                    ok,
                    email,
                    recovery_code,
                    message,
                } => {
                    ui.busy = false;
                    if ok {
                        state.exo_account.signed_in = true;
                        state.exo_account.email = Some(email.clone());
                        state.onboarding.recovery_code = recovery_code.clone();
                        ui.email = email;
                        ui.password.clear();
                        ui.code_input.clear();
                        ui.recovery_code = recovery_code;
                        ui.confirm_code.clear();
                        ui.error = None;
                        ui.note = Some("Signed in to Exo Account.".into());
                    } else {
                        ui.error = message.or_else(|| Some("Could not complete request.".into()));
                    }
                }
                AccountAsyncEvent::SyncDone {
                    status,
                    note,
                    is_err,
                } => {
                    ui.busy = false;
                    if let Some(st) = status {
                        state.account_sync = st;
                    }
                    if is_err {
                        ui.error = Some(note);
                    } else {
                        ui.error = None;
                        ui.note = Some(note);
                    }
                }
                AccountAsyncEvent::DevicesDone(list) => {
                    ui.busy = false;
                    ui.devices_loaded = true;
                    ui.devices = list;
                }
                AccountAsyncEvent::ActionNote {
                    note,
                    is_err,
                    signed_out,
                    recovery_code,
                } => {
                    ui.busy = false;
                    if is_err {
                        ui.error = Some(note);
                    } else {
                        ui.error = None;
                        ui.note = Some(note);
                        ui.drawer = AccountDrawer::None;
                        ui.current_password.clear();
                        ui.new_password.clear();
                        ui.confirm_password.clear();
                        if let Some(code) = recovery_code {
                            state.onboarding.recovery_code = Some(code.clone());
                            ui.recovery_code = Some(code);
                            ui.confirm_code.clear();
                        }
                        if signed_out {
                            state.exo_account.signed_in = false;
                            state.exo_account.email = None;
                            state.exo_account.account_id = None;
                            ui.devices.clear();
                            ui.devices_loaded = false;
                        }
                    }
                }
            }
        }
    });
}

fn parse_sessions_value(val: &Value) -> Vec<DeviceSession> {
    let arr = val
        .as_array()
        .or_else(|| val.get("sessions").and_then(Value::as_array))
        .or_else(|| val.get("devices").and_then(Value::as_array));
    let Some(items) = arr else {
        return Vec::new();
    };
    items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let device = item
                .get("device")
                .or_else(|| item.get("id"))
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| format!("device-{i}"));
            let this_pc = item
                .get("thisPc")
                .or_else(|| item.get("current"))
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let label = item
                .get("name")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| {
                    if this_pc {
                        "This PC".into()
                    } else {
                        format!("Signed-in PC #{}", i + 1)
                    }
                });
            let created = item
                .get("created")
                .and_then(Value::as_i64)
                .map(|ts| format!("Session #{ts}"))
                .unwrap_or_else(|| "Active session".into());
            let last_used = item
                .get("lastUsed")
                .and_then(Value::as_i64)
                .map(|_| "Recently active".into())
                .unwrap_or_else(|| "Active".into());
            DeviceSession {
                device,
                this_pc,
                label,
                created,
                last_used,
            }
        })
        .collect()
}

pub type ToggleRevealCb = Box<dyn Fn(&mut AppState) + 'static>;
pub type FieldSubmitCb = Box<dyn Fn(&mut AppState, &mut Tx) + 'static>;

pub struct FieldSpec<'a> {
    pub key: &'static str,
    pub label: &'static str,
    pub value: &'a str,
    pub placeholder: &'static str,
    pub masked: bool,
    pub revealed: bool,
    pub on_toggle_reveal: Option<ToggleRevealCb>,
    pub on_submit: Option<FieldSubmitCb>,
}

impl<'a> FieldSpec<'a> {
    pub fn plain(
        key: &'static str,
        label: &'static str,
        value: &'a str,
        placeholder: &'static str,
    ) -> Self {
        Self {
            key,
            label,
            value,
            placeholder,
            masked: false,
            revealed: true,
            on_toggle_reveal: None,
            on_submit: None,
        }
    }

    pub fn password(
        key: &'static str,
        label: &'static str,
        value: &'a str,
        placeholder: &'static str,
        revealed: bool,
    ) -> Self {
        Self {
            key,
            label,
            value,
            placeholder,
            masked: true,
            revealed,
            on_toggle_reveal: None,
            on_submit: None,
        }
    }

    pub fn toggle_reveal(mut self, f: impl Fn(&mut AppState) + 'static) -> Self {
        self.on_toggle_reveal = Some(Box::new(f));
        self
    }

    pub fn submit(mut self, f: impl Fn(&mut AppState, &mut Tx) + 'static) -> Self {
        self.on_submit = Some(Box::new(f));
        self
    }
}

pub fn interactive_field(
    spec: FieldSpec<'_>,
    on_change: impl Fn(&mut AppState, FieldEdit) + 'static,
) -> El {
    let FieldSpec {
        key,
        label,
        value,
        placeholder,
        masked,
        revealed,
        on_toggle_reveal,
        on_submit,
    } = spec;
    let display = if value.is_empty() {
        placeholder.to_string()
    } else if masked && !revealed {
        "•".repeat(value.chars().count().clamp(1, 28))
    } else {
        value.to_string()
    };
    let text_color = if value.is_empty() { fg_faint() } else { FG };

    let on_change = std::rc::Rc::new(on_change);
    let on_key_change = std::rc::Rc::clone(&on_change);
    let on_paste_change = std::rc::Rc::clone(&on_change);

    let mut box_row = row()
        .key(key)
        .role("textbox")
        .label(label)
        .w_full()
        .min_h(36.0)
        .px(12.0)
        .gap(8.0)
        .center_y()
        .radius(RADIUS_SMALL)
        .continuous_corners()
        .fill(BG)
        .border(1.0, control_border())
        .hit()
        .focusable(true)
        .cursor(Cursor::Text)
        .focus_ring(FOCUS_RING_WIDTH, FOCUS_RING_OFFSET, focus_ring_color())
        .on_press_tx(move |_: &mut AppState, tx| {
            tx.focus(key, false);
        })
        .on_key(move |s: &mut AppState, ev, tx| {
            if ev.mods.ctrl || ev.mods.alt {
                return false;
            }
            match &ev.key {
                Key::Backspace => {
                    on_key_change(s, FieldEdit::Backspace);
                    true
                }
                Key::Enter => {
                    if let Some(ref submit) = on_submit {
                        submit(s, tx);
                    }
                    true
                }
                Key::Text(ch) if !ch.is_empty() && !ch.chars().all(char::is_control) => {
                    on_key_change(s, FieldEdit::Append(ch.clone()));
                    true
                }
                _ => false,
            }
        })
        .on_paste(move |s: &mut AppState, clip, _| {
            let clean: String = clip.chars().filter(|c| !c.is_control()).collect();
            if !clean.is_empty() {
                on_paste_change(s, FieldEdit::Append(clean));
            }
        })
        .child(
            text(display)
                .font(if masked && !revealed {
                    type_mono()
                } else {
                    type_body()
                })
                .color(text_color)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        );

    if masked && let Some(toggle) = on_toggle_reveal {
        box_row = box_row.child(
            IconBtn::quiet(
                format!("{key}-reveal"),
                if revealed {
                    "Hide password"
                } else {
                    "Show password"
                },
                if revealed {
                    icon_eye_off(14.0, fg_muted())
                } else {
                    icon_eye(14.0, fg_muted())
                },
            )
            .compact()
            .on_press(move |s: &mut AppState| toggle(s)),
        );
    }

    col()
        .w_full()
        .gap(5.0)
        .child(text(label).font(type_label()).color(fg_muted()))
        .child(box_row)
}

pub enum FieldEdit {
    Append(String),
    Backspace,
}

pub fn apply_field_edit(target: &mut String, edit: FieldEdit) {
    match edit {
        FieldEdit::Append(s) => target.push_str(&s),
        FieldEdit::Backspace => {
            target.pop();
        }
    }
}

fn submit_auth(state: &mut AppState) {
    apply_pending_to_app_state(state);
    let (screen, email, password, code) = ACCOUNT_UI.with(|c| {
        let l = c.borrow();
        (
            l.screen,
            l.email.trim().to_string(),
            l.password.clone(),
            l.code_input.trim().to_string(),
        )
    });

    if !email.contains('@') {
        ACCOUNT_UI.with(|c| {
            c.borrow_mut().error = Some("Enter a valid email address.".into());
        });
        return;
    }
    if matches!(screen, AuthScreen::Create | AuthScreen::Reset) && password.len() < 12 {
        ACCOUNT_UI.with(|c| {
            c.borrow_mut().error = Some("Password must be at least 12 characters.".into());
        });
        return;
    }
    if screen == AuthScreen::Reset && normalize_recovery_code(&code).is_empty() {
        ACCOUNT_UI.with(|c| {
            c.borrow_mut().error = Some("Enter your recovery code.".into());
        });
        return;
    }

    ACCOUNT_UI.with(|c| {
        let mut l = c.borrow_mut();
        l.busy = true;
        l.error = None;
        l.note = None;
    });

    let Some(client) = state.rpc.clone() else {
        ACCOUNT_UI.with(|c| {
            let mut l = c.borrow_mut();
            l.busy = false;
            l.password.clear();
            if screen == AuthScreen::Create {
                let demo_code = "EXO2-9K4M-7P2Q-R8V3".to_string();
                l.recovery_code = Some(demo_code.clone());
                state.onboarding.recovery_code = Some(demo_code);
            }
            l.note = Some("Signed in (local preview).".into());
        });
        state.exo_account.signed_in = true;
        state.exo_account.email = Some(email);
        return;
    };

    let waker = state.waker.clone();
    std::thread::spawn(move || {
        let timeout = Duration::from_secs(12);
        let res = match screen {
            AuthScreen::SignIn => client.app_account_signin(&email, &password, timeout),
            AuthScreen::Create => client.app_account_create(&email, &password, timeout),
            AuthScreen::Reset => client.app_account_reset(&email, &code, &password, timeout),
        };
        match res {
            Ok(out) => push_event(
                AccountAsyncEvent::AuthDone {
                    ok: out.ok,
                    email,
                    recovery_code: out.recovery_code,
                    message: out.message.or(out.error),
                },
                waker,
            ),
            Err(err) => push_event(
                AccountAsyncEvent::AuthDone {
                    ok: false,
                    email,
                    recovery_code: None,
                    message: Some(err.to_string()),
                },
                waker,
            ),
        }
    });
}

fn trigger_sync_now(state: &mut AppState) {
    apply_pending_to_app_state(state);
    ACCOUNT_UI.with(|c| {
        let mut l = c.borrow_mut();
        l.busy = true;
        l.error = None;
        l.note = Some("Syncing account...".into());
    });
    let Some(client) = state.rpc.clone() else {
        ACCOUNT_UI.with(|c| {
            let mut l = c.borrow_mut();
            l.busy = false;
            l.note = Some("Up to date.".into());
        });
        state.account_sync.state = Some("synced".into());
        return;
    };
    let waker = state.waker.clone();
    std::thread::spawn(
        move || match client.app_account_sync_now(Duration::from_secs(12)) {
            Ok(status) => push_event(
                AccountAsyncEvent::SyncDone {
                    status: Some(status),
                    note: "Account synced.".into(),
                    is_err: false,
                },
                waker,
            ),
            Err(err) => push_event(
                AccountAsyncEvent::SyncDone {
                    status: None,
                    note: err.to_string(),
                    is_err: true,
                },
                waker,
            ),
        },
    );
}

fn fetch_devices(state: &mut AppState) {
    apply_pending_to_app_state(state);
    ACCOUNT_UI.with(|c| {
        let mut l = c.borrow_mut();
        l.busy = true;
        l.error = None;
    });
    let Some(client) = state.rpc.clone() else {
        ACCOUNT_UI.with(|c| {
            let mut l = c.borrow_mut();
            l.busy = false;
            l.devices_loaded = true;
            l.devices = vec![
                DeviceSession {
                    device: "local-pc".into(),
                    this_pc: true,
                    label: "This PC (Windows 11)".into(),
                    created: "Current session".into(),
                    last_used: "Active now".into(),
                },
                DeviceSession {
                    device: "living-room-htpc".into(),
                    this_pc: false,
                    label: "Living Room HTPC".into(),
                    created: "Connected 4 days ago".into(),
                    last_used: "Active yesterday".into(),
                },
            ];
        });
        return;
    };
    let waker = state.waker.clone();
    std::thread::spawn(
        move || match client.app_account_sessions(Duration::from_secs(10)) {
            Ok(val) => push_event(
                AccountAsyncEvent::DevicesDone(parse_sessions_value(&val)),
                waker,
            ),
            Err(err) => push_event(
                AccountAsyncEvent::ActionNote {
                    note: err.to_string(),
                    is_err: true,
                    signed_out: false,
                    recovery_code: None,
                },
                waker,
            ),
        },
    );
}

fn revoke_device(state: &mut AppState, device_id: String) {
    apply_pending_to_app_state(state);
    ACCOUNT_UI.with(|c| {
        let mut l = c.borrow_mut();
        l.busy = true;
        l.error = None;
        l.devices.retain(|d| d.device != device_id);
    });
    let Some(client) = state.rpc.clone() else {
        ACCOUNT_UI.with(|c| {
            let mut l = c.borrow_mut();
            l.busy = false;
            l.note = Some("Device revoked.".into());
        });
        return;
    };
    let waker = state.waker.clone();
    std::thread::spawn(move || {
        match client.app_account_revoke(&device_id, Duration::from_secs(10)) {
            Ok(out) => push_event(
                AccountAsyncEvent::ActionNote {
                    note: out
                        .message
                        .or(out.error)
                        .unwrap_or_else(|| "Device removed.".into()),
                    is_err: !out.ok,
                    signed_out: false,
                    recovery_code: None,
                },
                waker,
            ),
            Err(err) => push_event(
                AccountAsyncEvent::ActionNote {
                    note: err.to_string(),
                    is_err: true,
                    signed_out: false,
                    recovery_code: None,
                },
                waker,
            ),
        }
    });
}

fn submit_change_password(state: &mut AppState) {
    let (current, next) = ACCOUNT_UI.with(|c| {
        let l = c.borrow();
        (l.current_password.clone(), l.new_password.clone())
    });
    if current.is_empty() || next.len() < 12 {
        ACCOUNT_UI.with(|c| {
            c.borrow_mut().error =
                Some("Enter your current password and a new password (12+ chars).".into());
        });
        return;
    }
    ACCOUNT_UI.with(|c| {
        let mut l = c.borrow_mut();
        l.busy = true;
        l.error = None;
    });
    let Some(client) = state.rpc.clone() else {
        ACCOUNT_UI.with(|c| {
            let mut l = c.borrow_mut();
            l.busy = false;
            l.drawer = AccountDrawer::None;
            l.current_password.clear();
            l.new_password.clear();
            l.note = Some("Password updated.".into());
        });
        return;
    };
    let waker = state.waker.clone();
    std::thread::spawn(move || {
        match client.app_account_password(&current, &next, Duration::from_secs(12)) {
            Ok(out) => push_event(
                AccountAsyncEvent::ActionNote {
                    note: out
                        .message
                        .or(out.error)
                        .unwrap_or_else(|| "Password changed. Other PCs were signed out.".into()),
                    is_err: !out.ok,
                    signed_out: false,
                    recovery_code: None,
                },
                waker,
            ),
            Err(err) => push_event(
                AccountAsyncEvent::ActionNote {
                    note: err.to_string(),
                    is_err: true,
                    signed_out: false,
                    recovery_code: None,
                },
                waker,
            ),
        }
    });
}

fn submit_new_recovery_code(state: &mut AppState) {
    let pw = ACCOUNT_UI.with(|c| c.borrow().confirm_password.clone());
    if pw.is_empty() {
        ACCOUNT_UI.with(|c| {
            c.borrow_mut().error = Some("Enter your password to generate a new code.".into());
        });
        return;
    }
    ACCOUNT_UI.with(|c| {
        let mut l = c.borrow_mut();
        l.busy = true;
        l.error = None;
    });
    let Some(client) = state.rpc.clone() else {
        let code = "EXO2-4M9T-6K8R-W2N5".to_string();
        state.onboarding.recovery_code = Some(code.clone());
        ACCOUNT_UI.with(|c| {
            let mut l = c.borrow_mut();
            l.busy = false;
            l.drawer = AccountDrawer::None;
            l.confirm_password.clear();
            l.recovery_code = Some(code);
            l.confirm_code.clear();
        });
        return;
    };
    let waker = state.waker.clone();
    std::thread::spawn(
        move || match client.app_account_recovery(&pw, Duration::from_secs(12)) {
            Ok(out) => push_event(
                AccountAsyncEvent::ActionNote {
                    note: out
                        .message
                        .or(out.error)
                        .unwrap_or_else(|| "New recovery code generated.".into()),
                    is_err: !out.ok,
                    signed_out: false,
                    recovery_code: out.recovery_code,
                },
                waker,
            ),
            Err(err) => push_event(
                AccountAsyncEvent::ActionNote {
                    note: err.to_string(),
                    is_err: true,
                    signed_out: false,
                    recovery_code: None,
                },
                waker,
            ),
        },
    );
}

fn trigger_export(state: &mut AppState) {
    ACCOUNT_UI.with(|c| {
        let mut l = c.borrow_mut();
        l.busy = true;
        l.error = None;
    });
    let Some(client) = state.rpc.clone() else {
        ACCOUNT_UI.with(|c| {
            let mut l = c.borrow_mut();
            l.busy = false;
            l.note = Some("Account data export ready.".into());
        });
        return;
    };
    let waker = state.waker.clone();
    std::thread::spawn(
        move || match client.app_account_export(Duration::from_secs(20)) {
            Ok(res) => {
                let note = if res.cancelled {
                    "Export cancelled.".into()
                } else {
                    res.message
                        .unwrap_or_else(|| "Account data exported.".into())
                };
                push_event(
                    AccountAsyncEvent::ActionNote {
                        note,
                        is_err: !res.ok && !res.cancelled,
                        signed_out: false,
                        recovery_code: None,
                    },
                    waker,
                );
            }
            Err(err) => push_event(
                AccountAsyncEvent::ActionNote {
                    note: err.to_string(),
                    is_err: true,
                    signed_out: false,
                    recovery_code: None,
                },
                waker,
            ),
        },
    );
}

fn trigger_signout(state: &mut AppState) {
    ACCOUNT_UI.with(|c| {
        let mut l = c.borrow_mut();
        l.busy = true;
        l.error = None;
    });
    let Some(client) = state.rpc.clone() else {
        state.exo_account.signed_in = false;
        state.exo_account.email = None;
        state.exo_account.account_id = None;
        ACCOUNT_UI.with(|c| {
            let mut l = c.borrow_mut();
            l.busy = false;
            l.drawer = AccountDrawer::None;
            l.note = Some("Signed out.".into());
        });
        return;
    };
    let waker = state.waker.clone();
    std::thread::spawn(
        move || match client.app_account_signout(Duration::from_secs(10)) {
            Ok(_) => push_event(
                AccountAsyncEvent::ActionNote {
                    note: "Signed out of Exo Account.".into(),
                    is_err: false,
                    signed_out: true,
                    recovery_code: None,
                },
                waker,
            ),
            Err(err) => push_event(
                AccountAsyncEvent::ActionNote {
                    note: err.to_string(),
                    is_err: true,
                    signed_out: false,
                    recovery_code: None,
                },
                waker,
            ),
        },
    );
}

fn submit_delete_account(state: &mut AppState) {
    let pw = ACCOUNT_UI.with(|c| c.borrow().confirm_password.clone());
    if pw.is_empty() {
        ACCOUNT_UI.with(|c| {
            c.borrow_mut().error = Some("Enter your password to delete your account.".into());
        });
        return;
    }
    ACCOUNT_UI.with(|c| {
        let mut l = c.borrow_mut();
        l.busy = true;
        l.error = None;
    });
    let Some(client) = state.rpc.clone() else {
        state.exo_account.signed_in = false;
        state.exo_account.email = None;
        state.exo_account.account_id = None;
        ACCOUNT_UI.with(|c| {
            let mut l = c.borrow_mut();
            l.busy = false;
            l.drawer = AccountDrawer::None;
            l.confirm_password.clear();
            l.note = Some("Account deleted.".into());
        });
        return;
    };
    let waker = state.waker.clone();
    std::thread::spawn(
        move || match client.app_account_delete(&pw, Duration::from_secs(12)) {
            Ok(out) => push_event(
                AccountAsyncEvent::ActionNote {
                    note: out
                        .message
                        .or(out.error)
                        .unwrap_or_else(|| "Account deleted.".into()),
                    is_err: !out.ok,
                    signed_out: out.ok,
                    recovery_code: None,
                },
                waker,
            ),
            Err(err) => push_event(
                AccountAsyncEvent::ActionNote {
                    note: err.to_string(),
                    is_err: true,
                    signed_out: false,
                    recovery_code: None,
                },
                waker,
            ),
        },
    );
}

fn recovery_code_card(ui: &AccountUiState) -> El {
    let code = ui.recovery_code.clone().unwrap_or_default();
    let matches = !normalize_recovery_code(&code).is_empty()
        && normalize_recovery_code(&ui.confirm_code) == normalize_recovery_code(&code);
    let copy_code = code.clone();

    page_card(Some("Save your one-time recovery code"), None)
        .child(
            text("This is the only way back into your Exo account if you forget your password. Exo never stores it and will not show it again.")
                .font(type_body())
                .color(fg_muted())
                .wrap(),
        )
        .child(
            row()
                .w_full()
                .px(14.0)
                .py(12.0)
                .gap(12.0)
                .justify_between()
                .center_y()
                .radius(RADIUS_SMALL)
                .fill(BG)
                .border(1.0, control_border())
                .child(
                    text(code)
                        .font(type_mono())
                        .color(FG)
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(
                    Btn::secondary(
                        "acct-copy-code",
                        if ui.copied_code { "Copied" } else { "Copy" },
                    )
                    .compact()
                    .icon(icon_copy(13.0, FG))
                    .on_press_tx(move |_: &mut AppState, tx| {
                        tx.copy(copy_code.clone());
                        ACCOUNT_UI.with(|c| c.borrow_mut().copied_code = true);
                    }),
                ),
        )
        .child(interactive_field(
            FieldSpec::plain(
                "acct-confirm-code-input",
                "Type the code to confirm",
                &ui.confirm_code,
                "XXXX-XXXX-XXXX-XXXX",
            ),
            |_, edit| {
                ACCOUNT_UI.with(|c| apply_field_edit(&mut c.borrow_mut().confirm_code, edit));
            },
        ))
        .child(
            row().justify_end().child(
                Btn::primary("acct-confirm-code-btn", "I saved my recovery code")
                    .disabled(!matches)
                    .on_press(|s: &mut AppState| {
                        s.onboarding.recovery_code = None;
                        ACCOUNT_UI.with(|c| {
                            let mut l = c.borrow_mut();
                            l.recovery_code = None;
                            l.confirm_code.clear();
                            l.copied_code = false;
                            l.note = Some("Recovery code confirmed.".into());
                        });
                    }),
            ),
        )
}

fn signed_out_card(ui: &AccountUiState) -> El {
    let heading = match ui.screen {
        AuthScreen::SignIn => "Sign in to Exo Account",
        AuthScreen::Create => "Create an Exo Account",
        AuthScreen::Reset => "Recover with recovery code",
    };
    let submit_label = match ui.screen {
        AuthScreen::SignIn => "Sign in",
        AuthScreen::Create => "Create account",
        AuthScreen::Reset => "Reset password",
    };

    let mode_chips = row()
        .gap(8.0)
        .flex_wrap()
        .child(
            Chip::new(
                "acct-mode-signin",
                "Sign in",
                ui.screen == AuthScreen::SignIn,
            )
            .on_press(|_: &mut AppState| {
                ACCOUNT_UI.with(|c| {
                    let mut l = c.borrow_mut();
                    l.screen = AuthScreen::SignIn;
                    l.error = None;
                });
            }),
        )
        .child(
            Chip::new(
                "acct-mode-create",
                "Create account",
                ui.screen == AuthScreen::Create,
            )
            .on_press(|_: &mut AppState| {
                ACCOUNT_UI.with(|c| {
                    let mut l = c.borrow_mut();
                    l.screen = AuthScreen::Create;
                    l.error = None;
                });
            }),
        )
        .child(
            Chip::new(
                "acct-mode-reset",
                "Recover password",
                ui.screen == AuthScreen::Reset,
            )
            .on_press(|_: &mut AppState| {
                ACCOUNT_UI.with(|c| {
                    let mut l = c.borrow_mut();
                    l.screen = AuthScreen::Reset;
                    l.error = None;
                });
            }),
        );

    let mut card = page_card(Some(heading), None)
        .child(
            text("Sync your playback preferences, watch history, watchlist, and Exo profile across every PC.")
                .font(type_small())
                .color(fg_muted())
                .wrap(),
        )
        .child(mode_chips)
        .child(interactive_field(
            FieldSpec::plain("acct-email-input", "Email", &ui.email, "name@example.com")
                .submit(|s, _| submit_auth(s)),
            |_, edit| {
                ACCOUNT_UI.with(|c| apply_field_edit(&mut c.borrow_mut().email, edit));
            },
        ));

    if ui.screen == AuthScreen::Reset {
        card = card.child(interactive_field(
            FieldSpec::plain(
                "acct-code-input",
                "Recovery code",
                &ui.code_input,
                "XXXX-XXXX-XXXX-XXXX",
            )
            .submit(|s, _| submit_auth(s)),
            |_, edit| {
                ACCOUNT_UI.with(|c| apply_field_edit(&mut c.borrow_mut().code_input, edit));
            },
        ));
    }

    card = card.child(interactive_field(
        FieldSpec::password(
            "acct-password-input",
            if ui.screen == AuthScreen::Reset {
                "New password (at least 12 characters)"
            } else {
                "Password"
            },
            &ui.password,
            if ui.screen == AuthScreen::SignIn {
                "Enter password"
            } else {
                "At least 12 characters"
            },
            ui.show_password,
        )
        .toggle_reveal(|_| {
            ACCOUNT_UI.with(|c| {
                let mut l = c.borrow_mut();
                l.show_password = !l.show_password;
            });
        })
        .submit(|s, _| submit_auth(s)),
        |_, edit| {
            ACCOUNT_UI.with(|c| apply_field_edit(&mut c.borrow_mut().password, edit));
        },
    ));

    if let Some(ref err) = ui.error {
        card = card.child(text(err.clone()).font(type_small()).color(bad()).wrap());
    }
    if let Some(ref note) = ui.note {
        card = card.child(text(note.clone()).font(type_small()).color(good()).wrap());
    }

    card.child(
        row().justify_end().child(
            Btn::primary("acct-submit-btn", submit_label)
                .busy(ui.busy)
                .on_press(submit_auth),
        ),
    )
}

fn signed_in_sections(state: &AppState, ui: &AccountUiState) -> El {
    let email = state.exo_account.email.as_deref().unwrap_or("Signed in");
    let sync_state = state.account_sync.state.as_deref().unwrap_or("Synced");
    let sync_tone = if state.account_sync.error.is_some() {
        BadgeTone::Bad
    } else {
        BadgeTone::Good
    };

    let identity_card = list_card(
        Some("Exo Account"),
        Some(status_badge(sync_state.to_string(), sync_tone)),
        vec![
            ListRow::new("Signed in as")
                .detail(state.exo_account.account_id.clone())
                .control(text(email.to_string()).font(type_mono()).color(FG))
                .build(),
            ListRow::new("Account sync")
                .detail(Some("Preferences, watchlist, and Exo profile"))
                .error(state.account_sync.error.clone())
                .control(
                    Btn::secondary("acct-sync-now", "Sync now")
                        .compact()
                        .icon(icon_refresh(13.0, FG))
                        .busy(ui.busy)
                        .on_press(trigger_sync_now),
                )
                .build(),
        ],
    );

    let mut security_rows = vec![
        ListRow::new("Change password")
            .detail(Some("Other signed-in PCs will be signed out"))
            .icon(icon_key(16.0, fg_muted()))
            .control(
                Btn::secondary(
                    "acct-toggle-pw",
                    if ui.drawer == AccountDrawer::Password {
                        "Cancel"
                    } else {
                        "Change"
                    },
                )
                .compact()
                .on_press(|_: &mut AppState| {
                    ACCOUNT_UI.with(|c| {
                        let mut l = c.borrow_mut();
                        l.drawer = if l.drawer == AccountDrawer::Password {
                            AccountDrawer::None
                        } else {
                            AccountDrawer::Password
                        };
                        l.error = None;
                    });
                }),
            )
            .build(),
    ];

    if ui.drawer == AccountDrawer::Password {
        security_rows.push(row_extra(
            col()
                .w_full()
                .gap(10.0)
                .child(interactive_field(
                    FieldSpec::password(
                        "acct-cur-pw",
                        "Current password",
                        &ui.current_password,
                        "Current password",
                        false,
                    ),
                    |_, edit| {
                        ACCOUNT_UI
                            .with(|c| apply_field_edit(&mut c.borrow_mut().current_password, edit));
                    },
                ))
                .child(interactive_field(
                    FieldSpec::password(
                        "acct-new-pw",
                        "New password",
                        &ui.new_password,
                        "At least 12 characters",
                        false,
                    )
                    .submit(|s, _| submit_change_password(s)),
                    |_, edit| {
                        ACCOUNT_UI
                            .with(|c| apply_field_edit(&mut c.borrow_mut().new_password, edit));
                    },
                ))
                .child(
                    row().justify_end().child(
                        Btn::primary("acct-pw-save", "Update password")
                            .compact()
                            .busy(ui.busy)
                            .on_press(submit_change_password),
                    ),
                ),
        ));
    }

    security_rows.push(
        ListRow::new("New recovery code")
            .detail(Some("Replaces your previous recovery code immediately"))
            .icon(icon_shield(16.0, fg_muted()))
            .control(
                Btn::secondary(
                    "acct-toggle-recovery",
                    if ui.drawer == AccountDrawer::Recovery {
                        "Cancel"
                    } else {
                        "New code"
                    },
                )
                .compact()
                .on_press(|_: &mut AppState| {
                    ACCOUNT_UI.with(|c| {
                        let mut l = c.borrow_mut();
                        l.drawer = if l.drawer == AccountDrawer::Recovery {
                            AccountDrawer::None
                        } else {
                            AccountDrawer::Recovery
                        };
                        l.error = None;
                    });
                }),
            )
            .build(),
    );

    if ui.drawer == AccountDrawer::Recovery {
        security_rows.push(row_extra(
            col()
                .w_full()
                .gap(10.0)
                .child(interactive_field(
                    FieldSpec::password(
                        "acct-recovery-pw",
                        "Confirm password",
                        &ui.confirm_password,
                        "Enter current password",
                        false,
                    )
                    .submit(|s, _| submit_new_recovery_code(s)),
                    |_, edit| {
                        ACCOUNT_UI
                            .with(|c| apply_field_edit(&mut c.borrow_mut().confirm_password, edit));
                    },
                ))
                .child(
                    row().justify_end().child(
                        Btn::primary("acct-recovery-gen", "Generate code")
                            .compact()
                            .busy(ui.busy)
                            .on_press(submit_new_recovery_code),
                    ),
                ),
        ));
    }

    let security_card = list_card(Some("Security"), None, security_rows);

    let mut device_rows = vec![
        ListRow::new("Active devices")
            .detail(Some("Review and revoke signed-in PCs"))
            .control(
                Btn::secondary(
                    "acct-toggle-devices",
                    if ui.drawer == AccountDrawer::Devices {
                        "Hide"
                    } else {
                        "Manage devices"
                    },
                )
                .compact()
                .on_press(|s: &mut AppState| {
                    let open = ACCOUNT_UI.with(|c| {
                        let mut l = c.borrow_mut();
                        if l.drawer == AccountDrawer::Devices {
                            l.drawer = AccountDrawer::None;
                            false
                        } else {
                            l.drawer = AccountDrawer::Devices;
                            true
                        }
                    });
                    if open {
                        fetch_devices(s);
                    }
                }),
            )
            .build(),
    ];

    if ui.drawer == AccountDrawer::Devices {
        if !ui.devices_loaded {
            device_rows.push(row_extra(
                text("Loading active devices...")
                    .font(type_small())
                    .color(fg_muted()),
            ));
        } else if ui.devices.is_empty() {
            device_rows.push(row_extra(
                text("No other devices are signed in.")
                    .font(type_small())
                    .color(fg_muted()),
            ));
        } else {
            for dev in &ui.devices {
                let dev_id = dev.device.clone();
                let ctrl = if dev.this_pc {
                    status_badge("This PC".into(), BadgeTone::Good)
                } else {
                    Btn::danger(format!("acct-revoke-{}", dev.device), "Revoke")
                        .compact()
                        .on_press(move |s: &mut AppState| revoke_device(s, dev_id.clone()))
                };
                device_rows.push(
                    ListRow::new(dev.label.clone())
                        .detail(Some(format!("{} · {}", dev.created, dev.last_used)))
                        .compact()
                        .control(ctrl)
                        .build(),
                );
            }
        }
    }

    let devices_card = list_card(Some("Sessions"), None, device_rows);

    let signout_ctrl = if ui.drawer == AccountDrawer::SignOut {
        row()
            .gap(8.0)
            .child(
                Btn::secondary("acct-signout-keep", "Cancel")
                    .compact()
                    .on_press(|_: &mut AppState| {
                        ACCOUNT_UI.with(|c| c.borrow_mut().drawer = AccountDrawer::None);
                    }),
            )
            .child(
                Btn::primary("acct-signout-confirm", "Confirm sign out")
                    .compact()
                    .busy(ui.busy)
                    .on_press(trigger_signout),
            )
    } else {
        Btn::secondary("acct-signout-open", "Sign out")
            .compact()
            .on_press(|_: &mut AppState| {
                ACCOUNT_UI.with(|c| c.borrow_mut().drawer = AccountDrawer::SignOut);
            })
    };

    let mut data_rows = vec![
        ListRow::new("Export account data")
            .detail(Some("Save a JSON copy of your synced account data"))
            .control(
                Btn::secondary("acct-export", "Export")
                    .compact()
                    .busy(ui.busy)
                    .on_press(trigger_export),
            )
            .build(),
        ListRow::new("Sign out")
            .detail(Some("Local settings remain on this PC"))
            .control(signout_ctrl)
            .build(),
        ListRow::new("Delete account")
            .detail(Some(
                "Permanently remove your Exo account and cloud sync data",
            ))
            .icon(icon_trash(16.0, bad()))
            .control(
                Btn::danger(
                    "acct-delete-open",
                    if ui.drawer == AccountDrawer::Delete {
                        "Cancel"
                    } else {
                        "Delete"
                    },
                )
                .compact()
                .on_press(|_: &mut AppState| {
                    ACCOUNT_UI.with(|c| {
                        let mut l = c.borrow_mut();
                        l.drawer = if l.drawer == AccountDrawer::Delete {
                            AccountDrawer::None
                        } else {
                            AccountDrawer::Delete
                        };
                        l.error = None;
                    });
                }),
            )
            .build(),
    ];

    if ui.drawer == AccountDrawer::Delete {
        data_rows.push(row_extra(
            col()
                .w_full()
                .gap(10.0)
                .child(interactive_field(
                    FieldSpec::password(
                        "acct-delete-pw",
                        "Confirm password to permanently delete account",
                        &ui.confirm_password,
                        "Enter password",
                        false,
                    )
                    .submit(|s, _| submit_delete_account(s)),
                    |_, edit| {
                        ACCOUNT_UI
                            .with(|c| apply_field_edit(&mut c.borrow_mut().confirm_password, edit));
                    },
                ))
                .child(
                    row().justify_end().child(
                        Btn::danger("acct-delete-confirm", "Delete my account")
                            .armed(true)
                            .compact()
                            .busy(ui.busy)
                            .on_press(submit_delete_account),
                    ),
                ),
        ));
    }

    let data_card = list_card(Some("Your Data"), None, data_rows);

    let mut stack = col()
        .w_full()
        .gap(16.0)
        .child(identity_card)
        .child(security_card)
        .child(devices_card)
        .child(data_card);

    if let Some(ref err) = ui.error {
        stack = stack.child(
            amoled_card(RADIUS_SMALL)
                .px(14.0)
                .py(10.0)
                .child(text(err.clone()).font(type_small()).color(bad()).wrap()),
        );
    }
    if let Some(ref note) = ui.note {
        stack = stack.child(
            amoled_card(RADIUS_SMALL)
                .px(14.0)
                .py(10.0)
                .child(text(note.clone()).font(type_small()).color(good()).wrap()),
        );
    }

    stack
}

pub fn onboarding_account_view(state: &AppState) -> El {
    drain_events_into_local();
    let ui = ACCOUNT_UI.with(|c| c.borrow().clone());
    if ui.recovery_code.is_some() || state.onboarding.recovery_code.is_some() {
        let mut merged = ui;
        if merged.recovery_code.is_none() {
            merged.recovery_code = state.onboarding.recovery_code.clone();
        }
        return recovery_code_card(&merged);
    }
    if state.exo_account.signed_in {
        let email = state.exo_account.email.as_deref().unwrap_or("Signed in");
        return list_card(
            Some("Exo Account Connected"),
            Some(status_badge("Signed in".into(), BadgeTone::Good)),
            vec![
                ListRow::new("Account")
                    .detail(Some("Preferences and watch progress will stay in sync"))
                    .control(text(email.to_string()).font(type_mono()).color(FG))
                    .build(),
            ],
        );
    }
    signed_out_card(&ui)
}

pub fn view(state: &AppState, _cx: &mut rune::Cx<AppState>) -> El {
    drain_events_into_local();
    let mut ui = ACCOUNT_UI.with(|c| c.borrow().clone());
    if ui.recovery_code.is_none() && state.onboarding.recovery_code.is_some() {
        ui.recovery_code = state.onboarding.recovery_code.clone();
    }

    let body = if ui.recovery_code.is_some() {
        recovery_code_card(&ui)
    } else if state.exo_account.signed_in {
        signed_in_sections(state, &ui)
    } else {
        signed_out_card(&ui)
    };

    col()
        .key("cinema-settings-account")
        .w_full()
        .gap(16.0)
        .child(body)
}
