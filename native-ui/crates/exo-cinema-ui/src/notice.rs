use crate::shell::live_store;
use crate::state::AppState;
use exo_kit::{
    CONTROL_GAP, IconBtn, MOTION_IN, MOTION_OUT, NOTICE_W, Toast, bad, fg_secondary, fg_tertiary,
    good, icon_alert, icon_bell, icon_check, icon_close, scale_enter, toast_action,
};
use rune::{Cursor, El, SpringPair, Transition, Tx, Vec2, col};
use std::collections::{HashMap, VecDeque};

pub const MAX_NOTICES: usize = 3;
pub const NOTICE_SECS: f64 = 4.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NoticeTone {
    #[default]
    Neutral,
    Good,
    Bad,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeAction {
    OpenUpdates,
}

#[derive(Clone, Debug)]
pub struct Notice {
    pub id: u64,
    pub key: Option<String>,
    pub text: String,
    pub tone: NoticeTone,
    pub sticky: bool,
    pub action: Option<NoticeAction>,
    pub remaining: f64,
    pub hovered: bool,
}

#[derive(Clone, Debug, Default)]
pub struct NoticeQueue {
    pub items: VecDeque<Notice>,
    said: HashMap<String, String>,
    next_id: u64,
    last_tick: f64,
}

pub fn push(text: impl Into<String>, tone: NoticeTone) {
    push_keyed(None, text.into(), tone, false, None);
}

pub fn push_keyed(
    key: Option<String>,
    text: String,
    tone: NoticeTone,
    sticky: bool,
    action: Option<NoticeAction>,
) -> bool {
    let Ok(mut guard) = live_store().lock() else {
        return false;
    };
    let queue = &mut guard.notices;
    if let Some(ref k) = key
        && let Some(item) = queue
            .items
            .iter_mut()
            .find(|n| n.key.as_deref() == Some(k.as_str()))
    {
        let changed = item.text != text
            || item.tone != tone
            || item.action != action
            || item.sticky != sticky;
        item.text = text;
        item.tone = tone;
        item.action = action;
        item.sticky = sticky;
        item.remaining = if sticky { f64::INFINITY } else { NOTICE_SECS };
        queue.said.insert(k.clone(), item.text.clone());
        return changed;
    }
    if let Some(ref k) = key
        && queue.said.get(k) == Some(&text)
    {
        return false;
    }
    let id = queue.next_id;
    queue.next_id = queue.next_id.saturating_add(1);
    if let Some(ref k) = key {
        queue.said.insert(k.clone(), text.clone());
    }
    queue.items.push_back(Notice {
        id,
        key,
        text,
        tone,
        sticky,
        action,
        remaining: if sticky { f64::INFINITY } else { NOTICE_SECS },
        hovered: false,
    });
    while queue.items.len() > MAX_NOTICES {
        queue.items.pop_front();
    }
    true
}

pub fn dismiss(id: u64) -> bool {
    let Ok(mut guard) = live_store().lock() else {
        return false;
    };
    let queue = &mut guard.notices;
    if let Some(pos) = queue.items.iter().position(|n| n.id == id) {
        queue.items.remove(pos);
        true
    } else {
        false
    }
}

pub fn dismiss_key(key: &str) -> bool {
    let Ok(mut guard) = live_store().lock() else {
        return false;
    };
    let queue = &mut guard.notices;
    queue.said.remove(key);
    let before = queue.items.len();
    queue.items.retain(|n| n.key.as_deref() != Some(key));
    queue.items.len() != before
}

pub fn dismiss_newest() -> bool {
    let Ok(mut guard) = live_store().lock() else {
        return false;
    };
    let queue = &mut guard.notices;
    let Some(pos) = queue.items.iter().rposition(|n| !n.sticky) else {
        return false;
    };
    queue.items.remove(pos);
    true
}

pub fn set_hovered(id: u64, hovering: bool) {
    if let Ok(mut guard) = live_store().lock()
        && let Some(item) = guard.notices.items.iter_mut().find(|n| n.id == id)
    {
        item.hovered = hovering;
    }
}

pub fn tick(now: f64, tx: &mut Tx) -> bool {
    let Ok(mut guard) = live_store().lock() else {
        return false;
    };
    let queue = &mut guard.notices;
    let dt = (now - queue.last_tick).max(0.0);
    queue.last_tick = now;
    if queue.items.is_empty() {
        return false;
    }
    let before = queue.items.len();
    for item in queue.items.iter_mut() {
        if item.sticky || item.hovered {
            continue;
        }
        item.remaining -= dt;
    }
    queue
        .items
        .retain(|item| item.sticky || item.hovered || item.remaining > 0.0);
    let removed = queue.items.len() != before;
    if let Some(soonest) = queue
        .items
        .iter()
        .filter(|n| !n.sticky && !n.hovered)
        .map(|n| n.remaining)
        .fold(None, |acc: Option<f64>, r| {
            Some(acc.map_or(r, |a| a.min(r)))
        })
    {
        tx.wake_at(now + soonest.max(0.001));
    }
    removed
}

pub fn sync_derived(state: &AppState) {
    match state.host_notice {
        Some(ref message) => {
            push_keyed(
                Some("host".into()),
                message.clone(),
                NoticeTone::Bad,
                true,
                None,
            );
        }
        None => {
            dismiss_key("host");
        }
    }
    let latest = state.updates.state.as_ref().and_then(|u| u.latest.clone());
    match latest {
        Some(version) => {
            push_keyed(
                Some("update".into()),
                format!("Exo Cinema {version} is ready"),
                NoticeTone::Neutral,
                false,
                Some(NoticeAction::OpenUpdates),
            );
        }
        None => {
            dismiss_key("update");
        }
    }
}

pub fn view() -> Option<El> {
    let items: Vec<Notice> = live_store()
        .lock()
        .ok()?
        .notices
        .items
        .iter()
        .cloned()
        .collect();
    if items.is_empty() {
        return None;
    }
    Some(
        col()
            .key("notice-stack")
            .pin(None, None, Some(20.0), Some(20.0))
            .w(NOTICE_W)
            .gap(CONTROL_GAP)
            .motion(MOTION_IN)
            .children(items.iter().map(card)),
    )
}

fn card(item: &Notice) -> El {
    let id = item.id;
    let icon = match item.tone {
        NoticeTone::Good => icon_check(16.0, good()),
        NoticeTone::Bad => icon_alert(16.0, bad()),
        NoticeTone::Neutral => icon_bell(16.0, fg_tertiary()),
    };
    let mut toast = Toast::new(format!("notice-{id}"), item.text.clone())
        .wrapping()
        .icon(icon);
    if let Some(action) = item.action {
        let label = match action {
            NoticeAction::OpenUpdates => "View",
        };
        toast = toast.action(
            toast_action(format!("notice-act-{id}"), label, false).on_press(
                move |s: &mut AppState| {
                    run_action(s, action);
                },
            ),
        );
    }
    toast
        .trailing(
            IconBtn::plain(
                format!("notice-close-{id}"),
                "Dismiss notice",
                icon_close(16.0, fg_secondary()),
            )
            .compact()
            .on_press(move |_: &mut AppState| {
                dismiss(id);
            }),
        )
        .build()
        .w(NOTICE_W)
        .continuous_corners()
        .role(if item.tone == NoticeTone::Bad {
            "alert"
        } else {
            "status"
        })
        .label(item.text.clone())
        .cursor(Cursor::Default)
        .transition(toast_transition())
        .on_hover_change(move |_: &mut AppState, hovering, _| set_hovered(id, hovering))
}

fn toast_transition() -> Transition {
    let enter = Transition::offset(0.0, 10.0)
        .combined(scale_enter(0.96, Vec2::new(1.0, 1.0)))
        .combined(Transition::opacity());
    Transition::asymmetric(enter, Transition::opacity())
        .springs(SpringPair::new(MOTION_IN, MOTION_OUT))
}

fn run_action(state: &mut AppState, action: NoticeAction) {
    match action {
        NoticeAction::OpenUpdates => state.updates.sheet_open = true,
    }
}
