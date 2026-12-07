use crate::settings_state::ui;
use crate::state::AppState;
use exo_kit::{
    BG, CONTROL_GAP, Chip, ExoScrollBar, FG, MOTION_IN, MOTION_OUT, PRESS_SCALE, RADIUS_FIELD,
    SECTION_HEAD_PAD, SETTINGS_COLUMN_MAX_W, SETTINGS_CONTENT_PAD_END, SETTINGS_CONTENT_PAD_X,
    SETTINGS_NAV_H, SETTINGS_SEARCH_H, SETTINGS_SIDEBAR_W, TRANSPARENT, fg_quiet, fg_secondary,
    focus_rings, hover_fill, pressed_fill, scaled, section_head_keyed, selected_fill_raised,
    text_scale, type_menu, type_page_title, type_title,
};
use rune::{Color, Cursor, El, ScrollFade, ScrollSpec, col, el, row, text};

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

const SIDEBAR_PAD_LEFT: f32 = 18.0;
const SIDEBAR_PAD_RIGHT: f32 = 14.0;
const SIDEBAR_PAD_Y: f32 = 22.0;
const SIDEBAR_GAP: f32 = 14.0;
const NAV_ICON: f32 = 16.0;
const NAV_ITEM_RADIUS: f32 = RADIUS_FIELD;
const TITLE_H: f32 = 40.0;
const CONTENT_PT: f32 = SIDEBAR_PAD_Y;
const BODY_PT: f32 = 16.0;
const BODY_PB: f32 = 30.0;
const SECTION_SPACE: f32 = 30.0;
const FADE_TOP: f32 = 16.0;
const FADE_BOTTOM: f32 = 28.0;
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
                .child(section_head_keyed(
                    format!("set-sec-head-{title}"),
                    title,
                    action,
                ))
                .child(el().h(SECTION_HEAD_PAD))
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

pub fn stack(groups: Vec<Group>) -> El {
    col()
        .w_full()
        .gap(SECTION_SPACE)
        .children(groups.into_iter().map(|g| g.el))
}

pub fn toggle_row(
    key: &'static str,
    label: &'static str,
    on: bool,
    on_toggle: impl Fn(&mut AppState) + 'static,
) -> El {
    SetRow::new(label)
        .key(key)
        .control(exo_kit::Switch::new(key, label, on).on_press(on_toggle))
        .build()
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

pub fn choice_row(key: &'static str, label: &'static str, choices: Vec<Choice>) -> El {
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
                        Chip::new(key, label, active).on_press(move |s: &mut AppState| on_press(s))
                    })),
            )
            .build()
    }
}

pub fn nav_item(
    prefix: &'static str,
    key: &'static str,
    label: &'static str,
    icon: fn(f32, Color) -> El,
    active: bool,
    on_press: impl Fn(&mut AppState) + 'static,
) -> El {
    let ink = if active { FG } else { fg_quiet() };
    let icon_ink = if active { FG } else { fg_secondary() };
    let mut item = el()
        .key(key)
        .role("tab")
        .label(label)
        .checked(active)
        .focus_selected(active)
        .focusable(true)
        .hit()
        .cursor(Cursor::Pointer)
        .press_on_down()
        .press_scale(PRESS_SCALE)
        .w_full()
        .min_h(scaled(SETTINGS_NAV_H))
        .radius(NAV_ITEM_RADIUS)
        .fill(TRANSPARENT)
        .hover(if active { TRANSPARENT } else { hover_fill() })
        .press(if active { TRANSPARENT } else { pressed_fill() })
        .hover_motion(MOTION_IN, MOTION_OUT)
        .motion(MOTION_OUT)
        .on_press(on_press);
    if active {
        item = item.child(
            el().key(format!("{prefix}-nav-pill"))
                .matched(format!("{prefix}-nav-pill"))
                .motion(MOTION_IN)
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .radius(NAV_ITEM_RADIUS)
                .fill(selected_fill_raised())
                .inert(),
        );
    }
    let item = item.child(
        row()
            .key(format!("{key}-row"))
            .w_full()
            .min_h(scaled(SETTINGS_NAV_H))
            .px(12.0)
            .py(6.0)
            .gap(12.0)
            .center_y()
            .child(icon(NAV_ICON, icon_ink))
            .child(
                text(label)
                    .font(rune::TextStyle {
                        weight: 600.0,
                        ..type_menu()
                    })
                    .color(ink)
                    .grow(1.0)
                    .min_w(0.0)
                    .wrap(),
            ),
    );
    focus_rings(item, NAV_ITEM_RADIUS)
}

pub fn nav_list(items: Vec<El>) -> El {
    col()
        .key("settings-nav")
        .role("tablist")
        .label("Sections")
        .focus_group()
        .w_full()
        .gap(2.0)
        .children(items)
}

pub fn search_field(state: &AppState) -> El {
    exo_kit::search_field("settings-search", &state.settings_query, "Search settings")
        .clear_key("settings-search-clear")
        .clear_label("Clear settings search")
        .height(SETTINGS_SEARCH_H)
        .on_edit(|s: &mut AppState| &mut s.settings_query)
}

pub fn sidebar(title: &'static str, search: El, nav: El, footer: Option<El>) -> El {
    col()
        .key("settings-sidebar")
        .w(scaled(SETTINGS_SIDEBAR_W))
        .h_full()
        .min_h(0.0)
        .pt(SIDEBAR_PAD_Y)
        .pb(SIDEBAR_PAD_Y)
        .pl(SIDEBAR_PAD_LEFT)
        .pr(SIDEBAR_PAD_RIGHT)
        .gap(SIDEBAR_GAP)
        .child(
            row().w_full().h(scaled(TITLE_H)).px(12.0).center_y().child(
                text(title)
                    .key("settings-sidebar-title")
                    .font(type_title())
                    .color(FG)
                    .truncate(),
            ),
        )
        .child(search)
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .justify_between()
                .child(nav)
                .children(footer),
        )
}

pub fn reveal_marker(target: String) -> El {
    el().key(format!("settings-reveal-{target}"))
        .size(0.0, 0.0)
        .on_layout_tx(move |_s: &mut AppState, _, tx| {
            ui(|u| u.reveal = None);
            tx.scroll_key_to(target.clone(), REVEAL_AT);
        })
}

pub fn pane(title: String, close: El, body: El) -> El {
    let reveal = ui(|u| u.reveal.clone());
    let header = row()
        .key("settings-page-title")
        .w_full()
        .h(scaled(TITLE_H))
        .pl(SETTINGS_CONTENT_PAD_X)
        .pr(SETTINGS_CONTENT_PAD_END)
        .gap(12.0)
        .center_y()
        .child(
            el().key("settings-page-title-slot")
                .grow(1.0)
                .min_w(0.0)
                .child(
                    text(title)
                        .key("settings-page-title-text")
                        .font(type_page_title())
                        .color(FG)
                        .truncate(),
                ),
        )
        .child(close);
    let scroll = col()
        .key("settings-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .scroll_fade(ScrollFade::strength(FADE_TOP).with_end(ScrollFade::strength(FADE_BOTTOM)))
        .child(
            col()
                .w_full()
                .pl(SETTINGS_CONTENT_PAD_X)
                .pr(SETTINGS_CONTENT_PAD_END)
                .pt(BODY_PT)
                .pb(BODY_PB)
                .child(
                    col()
                        .key("settings-column")
                        .w_full()
                        .max_w(scaled(SETTINGS_COLUMN_MAX_W))
                        .children(reveal.map(reveal_marker))
                        .child(body),
                ),
        )
        .exo_scroll_bar();
    col()
        .key("settings-pane")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .child(el().w_full().pt(CONTENT_PT).child(header))
        .child(scroll)
}

pub fn sheet_body(sidebar: El, pane: El) -> El {
    el().key("cinema-settings")
        .w_full()
        .h_full()
        .fill(BG)
        .child(row().w_full().h_full().fill(BG).child(sidebar).child(pane))
}
