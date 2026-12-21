//! Signing in to Jellyfin from the form: the servers on this network, the address checked to be
//! Jellyfin, then a Quick Connect code approved on another screen, or a username and password.
//! Threads ask the host and leave their answers in the live store; the next tick drains them into
//! the form (`drain_signin_success`). Each step belongs to one attempt: going back or starting
//! again makes a new one, and answers for an old attempt are dropped.

use super::{live_store, snapshot};
use crate::state::{AppState, Route};
use cinema_rpc::{CinemaRpcClient, JellyfinAccount, QuickCheck, ServerProbe};
use rune::Waker;
use std::time::Duration;

/// How often the host is asked whether the code was approved.
const ASK_EVERY: Duration = Duration::from_secs(2);
/// Failed asks in a row before the wait gives up and says why.
const MOST_FAILED_ASKS: u32 = 3;

fn wake(waker: &Option<Waker>) {
    if let Some(w) = waker {
        w();
    }
}

fn spawn(_name: &str, work: impl FnOnce() + Send + 'static) {
    crate::rpc_pool::spawn(work);
}

/// A new attempt: whatever an earlier one still sends is dropped.
fn begin(busy: bool) -> u64 {
    let Ok(mut g) = live_store().lock() else {
        return 0;
    };
    g.signin_attempt = g.signin_attempt.wrapping_add(1);
    g.signin_connecting = busy;
    g.signin_error = None;
    g.signin_code = None;
    g.signin_code_ran_out = false;
    g.signin_attempt
}

/// Applies `f` when `attempt` is still the current one.
fn still(attempt: u64, f: impl FnOnce(&mut super::LiveStore)) -> bool {
    let Ok(mut g) = live_store().lock() else {
        return false;
    };
    if g.signin_attempt != attempt {
        return false;
    }
    f(&mut g);
    true
}

pub(crate) fn host_of(address: &str) -> String {
    address
        .trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .split('/')
        .next()
        .unwrap_or(address)
        .to_string()
}

/// Asks once a run which Jellyfin servers answer on this network (one broadcast, PRIVACY.md).
pub(crate) fn look_for_servers(state: &AppState) {
    let Some(rpc) = state.rpc.clone() else {
        return;
    };
    {
        let Ok(mut g) = live_store().lock() else {
            return;
        };
        if g.signin_looked {
            return;
        }
        g.signin_looked = true;
    }
    let waker = state.waker.clone();
    spawn("cinema-jf-discover", move || {
        let found = rpc.jf_discover(Duration::from_secs(5)).unwrap_or_default();
        if let Ok(mut g) = live_store().lock() {
            g.signin_found = Some(found);
        }
        wake(&waker);
    });
}

/// Continue: the address is checked to be Jellyfin before anything else is sent to it. A server
/// that takes Quick Connect shows its code straight away.
pub(crate) fn choose_server(state: &mut AppState, address: &str) {
    let address = address.trim().to_string();
    if address.is_empty() {
        state.signin.error = Some("Enter your Jellyfin server's address.".into());
        return;
    }
    state.signin.server.clone_from(&address);
    state.signin.error = None;
    state.signin.use_password = false;
    let Some(rpc) = state.rpc.clone() else {
        state.signin.chosen = Some(ServerProbe {
            name: host_of(&address),
            server: address,
            quick: false,
        });
        return;
    };
    let attempt = begin(true);
    let waker = state.waker.clone();
    spawn("cinema-jf-probe", move || {
        match rpc.jf_probe(&address, Duration::from_secs(20)) {
            Ok(probe) => {
                let quick = probe.quick.then(|| probe.server.clone());
                let kept = still(attempt, |g| {
                    g.signin_chosen = Some(probe);
                    g.signin_connecting = quick.is_some();
                });
                wake(&waker);
                if kept && let Some(server) = quick {
                    start_code(&rpc, &server, attempt, &waker);
                }
            }
            Err(err) => {
                still(attempt, |g| {
                    g.signin_connecting = false;
                    g.signin_error = Some(err.to_string());
                });
                wake(&waker);
            }
        }
    });
}

/// A new Quick Connect code for the chosen server (the last one ran out, or the person came back
/// from the password).
pub(crate) fn new_code(state: &mut AppState) {
    let (Some(rpc), Some(chosen)) = (state.rpc.clone(), state.signin.chosen.clone()) else {
        return;
    };
    state.signin.use_password = false;
    let attempt = begin(true);
    let waker = state.waker.clone();
    spawn("cinema-jf-quick", move || {
        start_code(&rpc, &chosen.server, attempt, &waker);
    });
}

fn start_code(rpc: &CinemaRpcClient, server: &str, attempt: u64, waker: &Option<Waker>) {
    match rpc.jf_quick_start(server, Duration::from_secs(20)) {
        Ok(code) => {
            let kept = still(attempt, |g| {
                g.signin_code = Some(code);
                g.signin_code_ran_out = false;
                g.signin_connecting = false;
            });
            wake(waker);
            if kept {
                wait_for_approval(rpc, attempt, waker);
            }
        }
        Err(_) => {
            // The server said it takes Quick Connect, then didn't start one: the password, then.
            still(attempt, |g| {
                g.signin_connecting = false;
                if let Some(chosen) = &mut g.signin_chosen {
                    chosen.quick = false;
                }
            });
            wake(waker);
        }
    }
}

fn wait_for_approval(rpc: &CinemaRpcClient, attempt: u64, waker: &Option<Waker>) {
    let mut failed = 0;
    loop {
        std::thread::sleep(ASK_EVERY);
        if !still(attempt, |_| {}) {
            return;
        }
        match rpc.jf_quick_check(Duration::from_secs(15)) {
            Ok(QuickCheck::Waiting) => {
                failed = 0;
                continue;
            }
            Ok(QuickCheck::Expired) => {
                still(attempt, |g| g.signin_code_ran_out = true);
            }
            // The host has signed in and kept the account by now, whichever attempt this was.
            Ok(QuickCheck::SignedIn { account }) => signed_in(account),
            Err(_) if failed + 1 < MOST_FAILED_ASKS => {
                failed += 1;
                continue;
            }
            Err(err) => {
                still(attempt, |g| {
                    g.signin_code_ran_out = true;
                    g.signin_error = Some(err.to_string());
                });
            }
        }
        wake(waker);
        return;
    }
}

/// Back to the address: the code out is dropped here and on the server.
pub(crate) fn change_server(state: &mut AppState) {
    stop(state);
    state.signin.chosen = None;
    state.signin.code = None;
    state.signin.code_ran_out = false;
    state.signin.use_password = false;
    state.signin.error = None;
}

/// Ends whatever the form was waiting for.
pub(crate) fn stop(state: &AppState) {
    begin(false);
    if let Ok(mut g) = live_store().lock() {
        g.signin_chosen = None;
    }
    if let Some(rpc) = state.rpc.clone() {
        spawn("cinema-jf-quick-cancel", move || {
            let _ = rpc.jf_quick_cancel(Duration::from_secs(8));
        });
    }
}

/// The host signed in and kept the account: the library starts again from it.
pub(crate) fn signed_in(account: JellyfinAccount) {
    if let Ok(mut g) = live_store().lock() {
        g.signin_attempt = g.signin_attempt.wrapping_add(1);
        g.signin_connecting = false;
        g.signin_error = None;
        g.signin_code = None;
        g.signin_code_ran_out = false;
        g.signin_chosen = None;
        g.signin_succeeded = true;
        g.reset_library(Some(account));
        drop(g);
        snapshot::forget();
    }
}

pub(crate) fn drain_locked(g: &mut super::LiveStore, state: &mut AppState) -> (bool, bool) {
    let connected = std::mem::take(&mut g.signin_succeeded);
    let mut changed = connected;
    if let Some(found) = g.signin_found.take() {
        state.signin.found = found;
        changed = true;
    }
    if state.signin.chosen != g.signin_chosen {
        state.signin.chosen.clone_from(&g.signin_chosen);
        changed = true;
    }
    if state.signin.code != g.signin_code {
        state.signin.code.clone_from(&g.signin_code);
        changed = true;
    }
    if state.signin.code_ran_out != g.signin_code_ran_out {
        state.signin.code_ran_out = g.signin_code_ran_out;
        changed = true;
    }
    (changed, connected)
}

pub(crate) fn finish_connected(state: &mut AppState) {
    state.signin.password.clear();
    state.signin.use_password = false;
    super::clear_text_edit_slot("signin-password");
    match state.route {
        Route::SignIn => state.navigate(Route::Home),
        Route::Onboarding => crate::onboarding::finish(state),
        _ => {}
    }
}
