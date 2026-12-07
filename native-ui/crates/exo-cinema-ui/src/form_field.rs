use crate::state::AppState;
use exo_kit::{
    BG, FG, FOCUS_RING_OFFSET, FOCUS_RING_WIDTH, IconBtn, RADIUS_SMALL, control_border, fg_faint,
    fg_muted, focus_ring_color, icon_eye, icon_eye_off, type_body, type_label, type_mono,
};
use rune::{Cursor, El, Key, Tx, col, row, text};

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
        "\u{2022}".repeat(value.chars().count().clamp(1, 28))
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
