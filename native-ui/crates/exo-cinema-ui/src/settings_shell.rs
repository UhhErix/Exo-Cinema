use crate::settings_state::ui;
use crate::state::AppState;
use exo_kit::{
    CONTROL_GAP, Chip, SECTION_GAP_COMPACT, SECTION_HEAD_TO_ROWS, SETTINGS_SEARCH_H,
    section_head_keyed, text_scale,
};
use rune::{El, col, el, row};
use std::rc::Rc;

pub use exo_kit::{SetRow, controls, rows_of, slider_control, value_text};

pub fn keyed_row(
    key: &'static str,
    title: &str,
    detail: Option<&str>,
    error: Option<&str>,
    control: El,
) -> El {
    SetRow::new(title)
        .key(key)
        .detail(detail)
        .error(error)
        .control(control)
        .build()
}

const SECTION_SPACE: f32 = SECTION_GAP_COMPACT;
const CHOICE_INLINE_MAX_W: f32 = 340.0;
const CHAR_W: f32 = 7.2;
const REVEAL_AT: f32 = 16.0;

pub struct Group {
    el: El,
}

impl Group {
    pub fn card(title: &str, action: Option<El>, card: El) -> Self {
        Self {
            el: col()
                .w_full()
                .gap(SECTION_HEAD_TO_ROWS)
                .child(section_head_keyed(
                    format!("set-sec-head-{title}"),
                    title,
                    action,
                ))
                .child(card),
        }
    }

    pub fn into_el(self) -> El {
        self.el
    }
}

pub fn group(title: &str, rows: Vec<El>) -> Group {
    Group::card(title, None, rows_of(rows))
}

pub fn untitled(rows: Vec<El>) -> Group {
    Group { el: rows_of(rows) }
}

pub fn stack(groups: Vec<Group>) -> El {
    col()
        .w_full()
        .gap(SECTION_SPACE)
        .children(groups.into_iter().map(|g| g.el))
}

pub fn toggle_row(
    state: &AppState,
    key: &'static str,
    label: &'static str,
    on: bool,
    on_toggle: impl Fn(&mut AppState) + 'static,
) -> El {
    SetRow::new(label)
        .key(key)
        .control(toggle_control(state, key, label, on, on_toggle))
        .build()
}

pub(crate) fn toggle_control(
    state: &AppState,
    key: &'static str,
    label: &'static str,
    on: bool,
    on_toggle: impl Fn(&mut AppState) + 'static,
) -> El {
    if let Some(answer) = state.answers.get(key) {
        exo_kit::Btn::plain(key, label)
            .answer(Some(answer))
            .on_press(on_toggle)
    } else {
        exo_kit::Switch::new(key, label, on).on_press(on_toggle)
    }
}

pub struct Choice {
    key: String,
    label: String,
    active: bool,
    on_press: Box<dyn Fn(&mut AppState) + 'static>,
}

impl Choice {
    pub fn new(
        key: impl Into<String>,
        label: impl Into<String>,
        active: bool,
        on_press: impl Fn(&mut AppState) + 'static,
    ) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            active,
            on_press: Box::new(on_press),
        }
    }

    fn width(&self) -> f32 {
        (self.label.chars().count() as f32 * CHAR_W * text_scale()
            + 2.0 * exo_kit::CHIP_PAD_X
            + 2.0)
            .max(exo_kit::CHIP_MIN_W)
    }

    pub fn el(self) -> El {
        let on_press = self.on_press;
        Chip::new(self.key, self.label, self.active).on_press(move |s: &mut AppState| on_press(s))
    }
}

pub fn chips(choices: Vec<Choice>) -> El {
    row()
        .gap(CONTROL_GAP)
        .flex_wrap()
        .children(choices.into_iter().map(Choice::el))
}

pub fn choice_row(
    state: &AppState,
    key: &'static str,
    label: &'static str,
    choices: Vec<Choice>,
) -> El {
    let wide = choices.iter().map(Choice::width).sum::<f32>()
        + CONTROL_GAP * choices.len().saturating_sub(1) as f32
        > CHOICE_INLINE_MAX_W;
    let row_el = SetRow::new(label).key(key);
    if wide {
        row_el.build_stacked(chips(choices))
    } else {
        row_el
            .control(
                row()
                    .gap(CONTROL_GAP)
                    .center_y()
                    .children(choices.into_iter().map(|c| {
                        let on_press = c.on_press;
                        let key = c.key.clone();
                        let label = c.label.clone();
                        let active = c.active;
                        if let Some(answer) = state.answers.get(&key) {
                            exo_kit::Btn::plain(key, label)
                                .answer(Some(answer))
                                .on_press(move |s: &mut AppState| on_press(s))
                        } else {
                            Chip::new(key, label, active)
                                .on_press(move |s: &mut AppState| on_press(s))
                        }
                    })),
            )
            .build()
    }
}

pub fn sidebar_head(title: &'static str) -> El {
    exo_kit::settings_sidebar_head("settings-sidebar-title", title)
}

pub fn sheet(
    state: &AppState,
    head: El,
    search: El,
    nav: El,
    foot: Option<El>,
    page: exo_kit::SettingsPage,
    close: El,
) -> El {
    exo_kit::settings_sheet(exo_kit::SettingsSheet {
        prefix: "settings",
        key: "cinema-settings".to_string(),
        label: "Settings",
        size: exo_kit::settings_sheet_size(state.window_width, state.window_height),
        head,
        search,
        nav,
        foot,
        page,
        close,
        pad: exo_kit::SettingsSheetPad::default(),
        reduce_motion: exo_kit::motion_reduced(),
        on_scrim: Rc::new(|s: &mut AppState| s.close_settings()),
        on_escape: Rc::new(|s: &mut AppState| s.close_settings()),
    })
}

pub fn search_field(state: &AppState) -> El {
    exo_kit::search_field("settings-search", &state.settings_query, "Search settings")
        .ground(exo_kit::Ground::Glass)
        .clear_key("settings-search-clear")
        .clear_label("Clear settings search")
        .height(SETTINGS_SEARCH_H)
        .hint_while_focused()
        .on_edit(|s: &mut AppState| &mut s.settings_query)
}

pub fn reveal_marker(target: String) -> El {
    el().key(format!("settings-reveal-{target}"))
        .size(0.0, 0.0)
        .on_layout_tx(move |_s: &mut AppState, _, tx| {
            ui(|u| u.reveal = None);
            tx.scroll_key_to(target.clone(), REVEAL_AT);
        })
}
