use crate::components::popover_transition_from;
use crate::icons::{icon_check, icon_chevron_down};
use crate::layout::compact_scroll_fade;
use crate::material::{Ground, Material, material};
use crate::scrollbar::ExoScrollBar;
use crate::tokens::{
    CONTROL_H, DISABLED_ALPHA, FG, FOCUS_RING_OFFSET, MENU_PAD, MENU_ROW_GAP, MENU_ROW_H,
    MENU_ROW_PAD_X, MOTION_IN, MOTION_OUT, PRESS_SCALE, RADIUS_MENU_ROW, RADIUS_PILL,
    ROW_PRESS_SCALE, TRANSPARENT, hover_fill, pressed_fill, scaled, type_control, type_menu,
};
use rune::{Align, Cursor, El, Key, ScrollSpec, Side, Tx, Vec2, col, el, row, text};
use std::rc::Rc;

pub struct SelectOption {
    pub value: String,
    pub label: String,
    pub icon: Option<El>,
    pub disabled: bool,
}

impl SelectOption {
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            icon: None,
            disabled: false,
        }
    }

    pub fn icon(mut self, ic: El) -> Self {
        self.icon = Some(ic);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

pub type SelectPickCb<S> = Rc<dyn Fn(&mut S, &str, &mut Tx)>;
pub type SelectDismissCb<S> = Rc<dyn Fn(&mut S, &mut Tx)>;

pub struct SelectTrigger {
    pub key: String,
    pub aria_label: String,
    pub display_label: String,
    pub leading_icon: Option<El>,
    pub open: bool,
    pub disabled: bool,
    pub gamepad_focus: bool,
    pub ground: Ground,
}

impl SelectTrigger {
    pub fn new(
        key: impl Into<String>,
        aria_label: impl Into<String>,
        display_label: impl Into<String>,
    ) -> Self {
        Self {
            key: key.into(),
            aria_label: aria_label.into(),
            display_label: display_label.into(),
            leading_icon: None,
            open: false,
            disabled: false,
            gamepad_focus: false,
            ground: Ground::current(),
        }
    }

    pub fn leading(mut self, ic: Option<El>) -> Self {
        self.leading_icon = ic;
        self
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn gamepad_focus(mut self, gamepad_focus: bool) -> Self {
        self.gamepad_focus = gamepad_focus;
        self
    }

    pub fn ground(mut self, ground: Ground) -> Self {
        self.ground = ground;
        self
    }

    pub fn on_art(self, over_art: bool) -> Self {
        self.ground(Ground::from_media(over_art))
    }
}

pub fn select_trigger<S: 'static>(
    spec: SelectTrigger,
    on_toggle: impl Fn(&mut S, &mut Tx) + Clone + 'static,
) -> El {
    let SelectTrigger {
        key,
        aria_label,
        display_label,
        leading_icon,
        open,
        disabled,
        gamepad_focus,
        ground,
    } = spec;
    let mut trigger = row()
        .key(key)
        .role("combobox")
        .label(aria_label)
        .expanded(open)
        .h(CONTROL_H)
        .pl(15.0)
        .pr(10.0)
        .gap(6.0)
        .center_y()
        .hit()
        .disabled(disabled)
        .focusable(!disabled)
        .cursor(if disabled {
            Cursor::NotAllowed
        } else {
            Cursor::Pointer
        })
        .motion(MOTION_OUT);
    trigger = material(trigger, Material::Control, ground);

    if !disabled {
        let toggle_press = on_toggle.clone();
        let toggle_key = on_toggle;
        trigger = trigger
            .press_on_down()
            .press_scale(PRESS_SCALE)
            .hover(if open {
                ground.control_pressed()
            } else {
                ground.control_hover()
            })
            .press(ground.control_pressed())
            .hover_motion(MOTION_IN, MOTION_OUT)
            .on_press_tx(move |s: &mut S, tx| toggle_press(s, tx))
            .on_key(move |s: &mut S, ev, tx| {
                let is_space = matches!(&ev.key, Key::Text(t) if t == " ");
                if matches!(ev.key, Key::Down | Key::Up | Key::Enter) || is_space {
                    toggle_key(s, tx);
                    return true;
                }
                false
            });
        trigger = crate::focus::focus_rings_at(
            trigger,
            RADIUS_PILL,
            if gamepad_focus {
                3.0
            } else {
                FOCUS_RING_OFFSET
            },
        );
    } else {
        trigger = trigger.opacity(DISABLED_ALPHA).on_hover(|_: &mut S| {});
    }

    if let Some(ic) = leading_icon {
        trigger = trigger.child(ic);
    }

    trigger
        .child(
            text(display_label)
                .font(type_control())
                .color(FG)
                .min_w(0.0)
                .truncate(),
        )
        .child(icon_chevron_down(16.0, ground.muted_ink()))
}

pub struct SelectMenuSpec<S: 'static> {
    pub id: String,
    pub trigger_key: String,
    pub selected: String,
    pub options: Vec<SelectOption>,
    pub width: f32,
    pub align: Align,
    pub gamepad_focus: bool,
    pub on_select: SelectPickCb<S>,
    pub on_dismiss: SelectDismissCb<S>,
}

pub fn select_menu_layers<S: 'static>(spec: SelectMenuSpec<S>) -> Vec<El> {
    let SelectMenuSpec {
        id,
        trigger_key,
        selected,
        options,
        width,
        align,
        gamepad_focus,
        on_select,
        on_dismiss,
    } = spec;

    let has_icon_col = options.iter().any(|o| o.icon.is_some());
    let origin = match align {
        Align::End => Vec2::new(1.0, 0.0),
        Align::Center => Vec2::new(0.5, 0.0),
        Align::Start => Vec2::new(0.0, 0.0),
    };

    let rows: Vec<El> = options
        .into_iter()
        .map(|opt| {
            let is_selected = opt.value == selected;
            let opt_key = format!("{id}-opt-{}", opt.value);
            let value = opt.value;
            let mut item = row()
                .key(opt_key)
                .role("option")
                .label(opt.label.clone())
                .checked(is_selected)
                .focus_selected(is_selected)
                .w_full()
                .min_h(MENU_ROW_H)
                .px(MENU_ROW_PAD_X)
                .gap(MENU_ROW_GAP)
                .center_y()
                .radius(RADIUS_MENU_ROW)
                .hit()
                .disabled(opt.disabled)
                .focusable(!opt.disabled)
                .cursor(if opt.disabled {
                    Cursor::NotAllowed
                } else {
                    Cursor::Pointer
                })
                .fill(TRANSPARENT)
                .motion(MOTION_OUT);

            if !opt.disabled {
                let select_cb = Rc::clone(&on_select);
                let dismiss_cb = Rc::clone(&on_dismiss);
                item = item
                    .press_on_down()
                    .press_scale(ROW_PRESS_SCALE)
                    .hover(hover_fill())
                    .press(pressed_fill())
                    .hover_motion(MOTION_IN, MOTION_OUT)
                    .focus_fill(hover_fill())
                    .on_press_tx(move |s: &mut S, tx| {
                        select_cb(s, &value, tx);
                        dismiss_cb(s, tx);
                    });
                item = crate::focus::focus_rings_at(
                    item,
                    RADIUS_MENU_ROW,
                    if gamepad_focus {
                        3.0
                    } else {
                        FOCUS_RING_OFFSET
                    },
                );
            } else {
                item = item.opacity(DISABLED_ALPHA).on_hover(|_: &mut S| {});
            }

            if has_icon_col {
                let mut slot = el().size(18.0, 18.0).center();
                if let Some(ic) = opt.icon {
                    slot = slot.child(ic);
                }
                item = item.child(slot);
            }

            item = item.child(
                text(opt.label)
                    .font(type_menu())
                    .color(FG)
                    .grow(1.0)
                    .min_w(0.0)
                    .truncate(),
            );

            if is_selected {
                item = item.child(icon_check(16.0, FG));
            }
            item
        })
        .collect();

    let dismiss_modal = Rc::clone(&on_dismiss);
    let scroll_list = col()
        .key(format!("{id}-scroll"))
        .w_full()
        .max_h(scaled(380.0))
        .padding(MENU_PAD)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .scroll_fade(compact_scroll_fade())
        .children(rows)
        .exo_scroll_bar();
    let panel = material(
        col()
            .key(format!("{id}-menu"))
            .role("listbox")
            .focus_group()
            .min_w(width)
            .hit()
            .cursor(Cursor::Default)
            .anchored_fit(trigger_key.clone(), Side::Bottom, align, 4.0)
            .transition(popover_transition_from(origin))
            .modal_tx(true, move |s: &mut S, tx| dismiss_modal(s, tx))
            .modal_live(["top-bar", trigger_key.as_str()])
            .focus_return(trigger_key)
            .child(scroll_list),
        Material::Smoke,
        Ground::Void,
    )
    .raise();

    vec![panel]
}
