use crate::button::{BtnKind, IconBtn};
use crate::icons::{icon_close, icon_search};
use crate::material::{Ground, Material, Shape, material};
use crate::tokens::{
    CONTROL_GAP, CONTROL_H, DISABLED_ALPHA, FG, FIELD_MIN_W, MOTION_IN, MOTION_OUT, PRESS_SCALE,
    RADIUS_FIELD, RADIUS_PILL, RADIUS_SMALL, SEGMENT_PAD, SWITCH_H, SWITCH_KNOB, SWITCH_W, TAB_GAP,
    TAB_H, chip_on_glass, fg_secondary, fg_tertiary, hairline_strong, hover_fill, on_art_fill,
    segment_selected, shadow_contact, switch_off_fill, switch_off_knob, switch_on_knob,
    type_control, type_detail, type_label, type_row_title,
};
use rune::{Color, Cursor, El, Shadow, TextEdit, Tx, el, row, text, text_input};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwitchSize {
    Standard,
    Compact,
}

impl SwitchSize {
    pub const fn track_size(self) -> (f32, f32) {
        match self {
            Self::Standard => (SWITCH_W, SWITCH_H),
            Self::Compact => (38.0, 22.0),
        }
    }

    pub const fn knob_size(self) -> f32 {
        match self {
            Self::Standard => SWITCH_KNOB,
            Self::Compact => 16.0,
        }
    }
}

pub struct Switch {
    key: String,
    label: String,
    on: bool,
    size: SwitchSize,
    disabled: bool,
    ground: Ground,
}

impl Switch {
    pub fn new(key: impl Into<String>, label: impl Into<String>, on: bool) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            on,
            size: SwitchSize::Standard,
            disabled: false,
            ground: Ground::current(),
        }
    }

    pub fn size(mut self, size: SwitchSize) -> Self {
        self.size = size;
        self
    }

    pub fn compact(self) -> Self {
        self.size(SwitchSize::Compact)
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn ground(mut self, ground: Ground) -> Self {
        self.ground = ground;
        self
    }

    pub fn build(self) -> El {
        let interactive = !self.disabled;
        let (w, h) = self.size.track_size();
        let k = self.size.knob_size();
        let inset = (h - k) * 0.5;
        let over_art = self.ground.is_art();
        let knob = el()
            .size(k, k)
            .radius(RADIUS_PILL)
            .fill(match (self.on, over_art) {
                (true, _) => switch_on_knob(),
                (false, true) => FG,
                (false, false) => switch_off_knob(),
            })
            .absolute(if self.on { w - k - inset } else { inset }, inset)
            .motion(MOTION_IN);
        let mut track = el()
            .size(w, h)
            .radius(RADIUS_PILL)
            .fill(match (self.on, self.ground) {
                (true, _) => FG,
                (false, Ground::Art) => on_art_fill(),
                (false, Ground::Glass) => chip_on_glass(),
                (false, _) => switch_off_fill(),
            })
            .motion(MOTION_IN)
            .child(knob);
        if over_art {
            track = track.box_shadow(knob_shadow());
        }
        if interactive {
            track = crate::focus::focus_rings(track, RADIUS_PILL);
        }
        let mut node = el()
            .key(self.key)
            .role("switch")
            .label(self.label)
            .checked(self.on)
            .size(w, h.max(24.0))
            .center_y()
            .hit()
            .disabled(self.disabled)
            .focusable(interactive)
            .cursor(if interactive {
                Cursor::Pointer
            } else {
                Cursor::NotAllowed
            })
            .child(track);
        if interactive {
            node = node.press_on_down().press_scale(PRESS_SCALE);
        } else {
            node = node.opacity(DISABLED_ALPHA);
        }
        node
    }

    pub fn on_press<S: 'static>(self, f: impl Fn(&mut S) + 'static) -> El {
        let interactive = !self.disabled;
        let node = self.build();
        if interactive { node.on_press(f) } else { node }
    }

    pub fn on_press_tx<S: 'static>(self, f: impl Fn(&mut S, &mut Tx) + 'static) -> El {
        let interactive = !self.disabled;
        let node = self.build();
        if interactive {
            node.on_press_tx(f)
        } else {
            node
        }
    }
}

pub fn switch(key: impl Into<String>, label: impl Into<String>, on: bool) -> Switch {
    Switch::new(key, label, on)
}

pub fn switch_pill(key: &'static str, label: &'static str, on: bool) -> El {
    Switch::new(key, label, on).build()
}

pub fn switch_pill_keyed(key: impl Into<String>, label: impl Into<String>, on: bool) -> El {
    Switch::new(key, label, on).build()
}

pub trait IdlePlaceholder {
    fn placeholder_when_idle(self, edit: &TextEdit, words: impl Into<String>, ink: Color) -> El;
}

impl IdlePlaceholder for El {
    fn placeholder_when_idle(self, edit: &TextEdit, words: impl Into<String>, ink: Color) -> El {
        if edit.focused && edit.text.is_empty() {
            self
        } else {
            self.placeholder(words, ink)
        }
    }
}

pub fn text_field(input: El) -> El {
    text_field_on(input, Ground::current())
}

pub fn text_field_on(input: El, ground: Ground) -> El {
    let field = material(
        row()
            .min_h(CONTROL_H)
            .px(12.0)
            .center_y()
            .cursor(Cursor::Text)
            .child(input.grow(1.0).color(FG)),
        Material::Control.shaped(Shape::Radius(RADIUS_FIELD)),
        ground,
    );
    crate::focus::focus_within_rings(row().w_full(), field, RADIUS_FIELD)
}

pub fn value_field(value: impl Into<String>, unit: Option<&str>) -> El {
    value_field_on(value, unit, Ground::current())
}

pub fn value_field_on(value: impl Into<String>, unit: Option<&str>, ground: Ground) -> El {
    material(
        row()
            .h(CONTROL_H)
            .min_w(FIELD_MIN_W)
            .px(12.0)
            .gap(5.0)
            .justify_end()
            .center_y()
            .child(text(value.into()).font(type_control()).color(FG))
            .children(unit.map(|u| {
                text(u.to_string())
                    .font(type_label())
                    .color(ground.muted_ink())
            })),
        Material::Control.shaped(Shape::Radius(RADIUS_FIELD)),
        ground,
    )
}

pub struct SearchField<'a> {
    key: String,
    clear_key: Option<String>,
    edit: &'a TextEdit,
    label: String,
    placeholder: Option<String>,
    clear_label: String,
    width: Option<f32>,
    height: f32,
    ground: Ground,
    autofocus: bool,
}

impl<'a> SearchField<'a> {
    pub fn new(key: impl Into<String>, edit: &'a TextEdit, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            clear_key: None,
            edit,
            label: label.into(),
            placeholder: None,
            clear_label: "Clear search".into(),
            width: None,
            height: CONTROL_H,
            ground: Ground::current(),
            autofocus: false,
        }
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    pub fn autofocus(mut self) -> Self {
        self.autofocus = true;
        self
    }

    pub fn clear_key(mut self, key: impl Into<String>) -> Self {
        self.clear_key = Some(key.into());
        self
    }

    pub fn clear_label(mut self, label: impl Into<String>) -> Self {
        self.clear_label = label.into();
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn ground(mut self, ground: Ground) -> Self {
        self.ground = ground;
        self
    }

    pub fn on_art(self, over_art: bool) -> Self {
        self.ground(Ground::from_media(over_art))
    }

    fn assemble(self, input: El, clear_btn: Option<El>) -> El {
        let has_clear = clear_btn.is_some();
        let mut bar = row()
            .h(self.height)
            .pl(14.0)
            .pr(if has_clear { 4.0 } else { 14.0 })
            .gap(9.0)
            .center_y()
            .hit()
            .cursor(Cursor::Text);
        bar = material(bar, Material::Control, self.ground);
        bar = bar
            .child(icon_search(16.0, self.ground.muted_ink()))
            .child(input);
        if let Some(btn) = clear_btn {
            bar = bar.child(btn);
        }
        let frame = match self.width {
            Some(w) => row().w(w),
            None => row().w_full(),
        };
        crate::focus::focus_within_rings(frame, bar, RADIUS_PILL)
    }

    fn base_input(&self) -> El {
        let placeholder = self
            .placeholder
            .clone()
            .unwrap_or_else(|| self.label.clone());
        let input = text_input(
            self.edit,
            rune::TextStyle {
                weight: 500.0,
                ..type_control()
            },
        )
        .key(self.key.clone())
        .label(self.label.clone())
        .grow(1.0)
        .min_w(0.0)
        .single_line()
        .color(FG)
        .placeholder_when_idle(self.edit, placeholder, self.ground.muted_ink());
        if self.autofocus {
            input.autofocus()
        } else {
            input
        }
    }

    fn clear_key_name(&self) -> String {
        self.clear_key
            .clone()
            .unwrap_or_else(|| format!("{}-clear", self.key))
    }

    fn clear_button(&self) -> Option<IconBtn> {
        (!self.edit.text.trim().is_empty()).then(|| {
            IconBtn::new(
                BtnKind::Plain,
                self.clear_key_name(),
                self.clear_label.clone(),
                icon_close(16.0, self.ground.muted_ink()),
            )
            .size_px(26.0)
        })
    }

    pub fn on_submit<S: 'static>(self, f: impl Fn(&mut S) + 'static) -> SearchFieldSubmit<'a, S> {
        self.on_submit_tx(move |s: &mut S, _| f(s))
    }

    pub fn on_submit_tx<S: 'static>(
        self,
        f: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> SearchFieldSubmit<'a, S> {
        SearchFieldSubmit {
            field: self,
            on_submit: Rc::new(f),
        }
    }

    pub fn build(self) -> El {
        let input = self.base_input();
        let clear = self.clear_button().map(IconBtn::build);
        self.assemble(input, clear)
    }

    pub fn on_edit<S: 'static, F>(self, access: F) -> El
    where
        F: for<'b> Fn(&'b mut S) -> &'b mut TextEdit + Copy + 'static,
    {
        self.on_edit_with_clear(access, move |s: &mut S| {
            let e = access(s);
            e.text.clear();
            e.sync_invariants();
        })
    }

    pub fn on_edit_with_clear<S: 'static, F, C>(self, access: F, on_clear: C) -> El
    where
        F: for<'b> Fn(&'b mut S) -> &'b mut TextEdit + Copy + 'static,
        C: Fn(&mut S) + 'static,
    {
        let input = self.base_input().on_edit(access);
        let clear = self.clear_button().map(|b| b.on_press(on_clear));
        self.assemble(input, clear)
    }

    pub fn on_edit_with_key<S: 'static, F, K>(self, access: F, on_key: K) -> El
    where
        F: for<'b> Fn(&'b mut S) -> &'b mut TextEdit + Copy + 'static,
        K: Fn(&mut S, &rune::KeyEvent, &mut Tx) -> bool + 'static,
    {
        let input = self.base_input().on_edit(access).on_input_key(on_key);
        let clear = self.clear_button().map(|b| {
            b.on_press(move |s: &mut S| {
                let e = access(s);
                e.text.clear();
                e.sync_invariants();
            })
        });
        self.assemble(input, clear)
    }
}

pub type SearchSubmitCb<S> = Rc<dyn Fn(&mut S, &mut Tx)>;

pub struct SearchFieldSubmit<'a, S: 'static> {
    field: SearchField<'a>,
    on_submit: SearchSubmitCb<S>,
}

impl<'a, S: 'static> SearchFieldSubmit<'a, S> {
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.field = self.field.placeholder(placeholder);
        self
    }

    pub fn clear_key(mut self, key: impl Into<String>) -> Self {
        self.field = self.field.clear_key(key);
        self
    }

    pub fn clear_label(mut self, label: impl Into<String>) -> Self {
        self.field = self.field.clear_label(label);
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.field = self.field.width(width);
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.field = self.field.height(height);
        self
    }

    pub fn ground(mut self, ground: Ground) -> Self {
        self.field = self.field.ground(ground);
        self
    }

    pub fn on_art(mut self, over_art: bool) -> Self {
        self.field = self.field.on_art(over_art);
        self
    }

    pub fn build(self) -> El {
        let submit = self.on_submit;
        let input = self
            .field
            .base_input()
            .on_submit(move |s: &mut S, tx| submit(s, tx));
        let clear = self.field.clear_button().map(IconBtn::build);
        self.field.assemble(input, clear)
    }

    pub fn on_edit<F>(self, access: F) -> El
    where
        F: for<'b> Fn(&'b mut S) -> &'b mut TextEdit + Copy + 'static,
    {
        self.on_edit_with_clear(access, move |s: &mut S| {
            let e = access(s);
            e.text.clear();
            e.sync_invariants();
        })
    }

    pub fn on_edit_with_clear<F, C>(self, access: F, on_clear: C) -> El
    where
        F: for<'b> Fn(&'b mut S) -> &'b mut TextEdit + Copy + 'static,
        C: Fn(&mut S) + 'static,
    {
        let submit = self.on_submit;
        let input = self
            .field
            .base_input()
            .on_edit(access)
            .on_submit(move |s: &mut S, tx| submit(s, tx));
        let clear = self.field.clear_button().map(|b| b.on_press(on_clear));
        self.field.assemble(input, clear)
    }
}

pub fn search_field<'a>(
    key: impl Into<String>,
    edit: &'a TextEdit,
    label: impl Into<String>,
) -> SearchField<'a> {
    SearchField::new(key, edit, label)
}

pub type PickCb<S> = Rc<dyn Fn(&mut S, &str, &mut Tx)>;

pub struct Segmented<S: 'static> {
    key: String,
    label: String,
    options: Vec<(String, String)>,
    names: Vec<(String, String)>,
    selected: String,
    ground: Ground,
    disabled: bool,
    on_pick: PickCb<S>,
}

impl<S: 'static> Segmented<S> {
    pub fn new(
        key: impl Into<String>,
        label: impl Into<String>,
        selected: impl Into<String>,
        on_pick: impl Fn(&mut S, &str, &mut Tx) + 'static,
    ) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            options: Vec::new(),
            names: Vec::new(),
            selected: selected.into(),
            ground: Ground::current(),
            disabled: false,
            on_pick: Rc::new(on_pick),
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn option(mut self, value: impl Into<String>, label: impl Into<String>) -> Self {
        self.options.push((value.into(), label.into()));
        self
    }

    pub fn ground(mut self, ground: Ground) -> Self {
        self.ground = ground;
        self
    }

    pub fn option_named(
        mut self,
        value: impl Into<String>,
        label: impl Into<String>,
        name: impl Into<String>,
    ) -> Self {
        let value = value.into();
        self.names.push((value.clone(), name.into()));
        self.options.push((value, label.into()));
        self
    }

    pub fn build(self) -> El {
        let key = self.key;
        let disabled = self.disabled;
        let names = self.names;
        let segments = self.options.into_iter().map(|(value, label)| {
            let on = value == self.selected;
            let pick = Rc::clone(&self.on_pick);
            let picked = value.clone();
            let mut seg = row()
                .key(format!("{key}-{value}"))
                .role("radio")
                .label(
                    names
                        .iter()
                        .find(|(v, _)| *v == value)
                        .map_or_else(|| label.clone(), |(_, name)| name.clone()),
                )
                .checked(on)
                .focus_selected(on)
                .h(CONTROL_H - 2.0 * SEGMENT_PAD)
                .px(13.0)
                .center_y()
                .radius(RADIUS_PILL)
                .hit()
                .disabled(disabled)
                .focusable(!disabled)
                .cursor(if disabled {
                    Cursor::NotAllowed
                } else {
                    Cursor::Pointer
                })
                .motion(MOTION_OUT);
            if !disabled {
                seg = seg
                    .press_on_down()
                    .on_press_tx(move |s: &mut S, tx| pick(s, &picked, tx));
                seg = crate::focus::focus_rings(seg, RADIUS_PILL);
            }
            seg = seg.child(text(label).font(type_control()).color(if on {
                FG
            } else {
                self.ground.muted_ink()
            }));
            if on {
                seg = seg.fill(segment_selected());
            } else if !disabled {
                seg = seg.hover(hover_fill()).hover_motion(MOTION_IN, MOTION_OUT);
            }
            seg
        });
        let group = material(
            row()
                .key(key.clone())
                .role("radiogroup")
                .label(self.label)
                .self_start()
                .focus_group()
                .h(CONTROL_H)
                .padding(SEGMENT_PAD)
                .center_y(),
            Material::Control,
            self.ground,
        )
        .children(segments);
        if disabled {
            group.opacity(DISABLED_ALPHA)
        } else {
            group
        }
    }
}

pub struct Tabs<S: 'static> {
    key: String,
    label: String,
    items: Vec<(String, String, Option<String>)>,
    attention: Vec<String>,
    selected: String,
    hairline: bool,
    height: f32,
    on_pick: PickCb<S>,
}

impl<S: 'static> Tabs<S> {
    pub fn new(
        key: impl Into<String>,
        label: impl Into<String>,
        selected: impl Into<String>,
        on_pick: impl Fn(&mut S, &str, &mut Tx) + 'static,
    ) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            items: Vec::new(),
            attention: Vec::new(),
            selected: selected.into(),
            hairline: true,
            height: TAB_H,
            on_pick: Rc::new(on_pick),
        }
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    pub fn tab(mut self, value: impl Into<String>, label: impl Into<String>) -> Self {
        self.items.push((value.into(), label.into(), None));
        self
    }

    pub fn tab_count(
        mut self,
        value: impl Into<String>,
        label: impl Into<String>,
        count: impl Into<String>,
    ) -> Self {
        self.items
            .push((value.into(), label.into(), Some(count.into())));
        self
    }

    pub fn tab_attention(
        mut self,
        value: impl Into<String>,
        label: impl Into<String>,
        count: i64,
    ) -> Self {
        let value = value.into();
        if count > 0 {
            self.attention.push(value.clone());
            self.items
                .push((value, label.into(), Some(crate::badge::count_text(count))));
        } else {
            self.items.push((value, label.into(), None));
        }
        self
    }

    pub fn hairline(mut self, on: bool) -> Self {
        self.hairline = on;
        self
    }

    pub fn build(self) -> El {
        let key = self.key;
        let attention = self.attention;
        let height = self.height;
        let tabs = self.items.into_iter().map(|(value, label, count)| {
            let on = value == self.selected;
            let pick = Rc::clone(&self.on_pick);
            let urgent = attention.contains(&value);
            let picked = value.clone();
            let tab = row()
                .key(format!("{key}-{value}"))
                .role("tab")
                .label(label.clone())
                .checked(on)
                .focus_selected(on)
                .h(height)
                .gap(7.0)
                .center_y()
                .hit()
                .focusable(true)
                .cursor(Cursor::Pointer)
                .press_on_down()
                .radius(RADIUS_SMALL)
                .on_press_tx(move |s: &mut S, tx| pick(s, &picked, tx));
            crate::focus::focus_rings(tab, RADIUS_SMALL)
                .child(text(label).font(type_row_title()).color(if on {
                    FG
                } else {
                    fg_secondary()
                }))
                .children(count.map(|c| {
                    if urgent {
                        crate::badge::count_pill_words(c)
                    } else {
                        text(c)
                            .font(rune::TextStyle {
                                weight: 500.0,
                                ..type_row_title()
                            })
                            .color(fg_tertiary())
                    }
                }))
                .children(on.then(|| {
                    el().pin(Some(0.0), None, Some(0.0), Some(0.0))
                        .h(2.0)
                        .radius(1.0)
                        .fill(FG)
                        .matched(format!("{key}-underline"))
                        .motion(MOTION_IN)
                }))
        });
        let mut strip = row()
            .key(key.clone())
            .role("tablist")
            .label(self.label)
            .focus_group()
            .gap(TAB_GAP)
            .center_y();
        if self.hairline {
            strip = strip.w_full().child(
                el().pin(Some(0.0), None, Some(0.0), Some(0.0))
                    .h(1.0)
                    .fill(hairline_strong())
                    .a11y_hidden(),
            );
        }
        strip.children(tabs)
    }
}

pub fn slider_with_value(track: El, value: El) -> El {
    row().gap(14.0).center_y().child(track).child(value)
}

pub fn value_text(value: impl Into<String>) -> El {
    text(value.into())
        .font(type_control())
        .color(fg_secondary())
}

pub fn controls(items: Vec<El>) -> El {
    row().gap(CONTROL_GAP).center_y().children(items)
}

pub fn knob_shadow() -> Shadow {
    Shadow {
        y: 2.0,
        blur: 8.0,
        color: shadow_contact(),
        ..Shadow::default()
    }
}

pub fn detail_text(words: impl Into<String>) -> El {
    text(words.into()).font(type_detail()).color(fg_tertiary())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::button::Btn;
    use crate::button::back_pill;
    use crate::layout::{
        ListRow, LiveMetric, Metric, PendingBar, metric_hug_width, metric_row_hug, open_row,
    };
    use crate::tokens::{CHANGED_INLINE_GAP, METRIC_PAD_X, NAV_PILL_H};
    use rune::{Cx, Env, Runtime, col};

    #[derive(Default)]
    struct Probe {
        picked: String,
        presses: u32,
        off: bool,
    }

    fn view(s: &Probe, _: &mut Cx<Probe>) -> El {
        col()
            .w_full()
            .padding(40.0)
            .gap(16.0)
            .child(
                Segmented::new("seg", "Strength", "full", |s: &mut Probe, v, _| {
                    s.picked = v.into();
                })
                .option("full", "Full")
                .option_named("off", "Off", "Off, vibration")
                .disabled(s.off)
                .build(),
            )
            .child(back_pill("back", "Devices", |s: &mut Probe| {
                s.presses += 10
            }))
            .child(
                ListRow::new("Back side button")
                    .key("inline")
                    .detail(Some("Goes back a page"))
                    .changed_inline(Some("Changed"))
                    .build(),
            )
            .child(
                PendingBar::new("pending", "1 change", |_: &mut Probe, _| {}, |_, _| {})
                    .apply_label("Save to mouse")
                    .bar(),
            )
    }

    fn runtime(off: bool) -> Runtime<Probe> {
        let probe = Probe {
            off,
            ..Probe::default()
        };
        let mut rt = Runtime::new(probe, view, (600.0, 500.0), Env::new(true, 1.0));
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(1.0 / 60.0);
        rt
    }

    fn press(rt: &mut Runtime<Probe>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0);
    }

    #[test]
    fn new_controls_press_name_themselves_and_stay_quiet_when_disabled() {
        let mut rt = runtime(false);
        press(&mut rt, "seg-off");
        press(&mut rt, "back");
        assert_eq!(rt.state.picked, "off");
        assert_eq!(rt.state.presses, 10);
        let names = rt.a11y_json();
        for name in ["Off, vibration", "Save to mouse"] {
            assert!(names.contains(name), "{name}");
        }
        assert_eq!(rt.presented("back").expect("back").0[3], NAV_PILL_H);

        let mut rt = runtime(true);
        press(&mut rt, "seg-off");
        assert_eq!(rt.state.picked, "");
        assert_eq!(rt.state.presses, 0);
    }

    #[test]
    fn hugged_metrics_sit_side_by_side_at_their_own_width() {
        fn figures(_: &(), _: &mut Cx<()>) -> El {
            let cell = |key: &'static str, value: &'static str| {
                Metric::new("Scan rate", value).unit("Hz").key(key).build()
            };
            el().child(
                metric_row_hug(vec![
                    cell("one", "4"),
                    cell("two", "8,000"),
                    cell("three", "8,000"),
                ])
                .key("figures"),
            )
        }
        let mut rt = Runtime::new((), figures, (900.0, 300.0), Env::new(true, 1.0));
        rt.frame(0.0);
        let rect = |key: &str| rt.presented(key).unwrap_or_else(|| panic!("{key}")).0;
        let (one, two, three) = (rect("one"), rect("two"), rect("three"));
        assert!(one[2] <= two[2] && two[0] >= one[0] + one[2] + 2.0 * METRIC_PAD_X);
        assert!(three[0] >= two[0] + two[2] + 2.0 * METRIC_PAD_X);
        let measured = metric_hug_width(&[
            Metric::new("Scan rate", "4").unit("Hz"),
            Metric::new("Scan rate", "8,000").unit("Hz"),
            Metric::new("Scan rate", "8,000").unit("Hz"),
        ]);
        let row = rect("figures");
        assert!((row[2] - measured).abs() < 4.0, "{row:?} {measured}");
    }

    #[test]
    fn a_live_metric_changes_its_figure_without_a_new_view() {
        fn figure(live: &LiveMetric, _: &mut Cx<LiveMetric>) -> El {
            Metric::live("", live).key("figure").build()
        }
        let live = LiveMetric::compact("0");
        let mut rt = Runtime::new(live.clone(), figure, (300.0, 120.0), Env::new(true, 1.0));
        rt.frame(0.0);
        live.set("8,000", "Hz", "Scan rate");
        rt.frame(1.0 / 60.0);
        let shown = |rt: &Runtime<LiveMetric>, key: &str| {
            rt.elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some(key))
                .and_then(|e| e.text)
        };
        assert_eq!(shown(&rt, "figure-value").as_deref(), Some("8,000"));
        assert_eq!(shown(&rt, "figure-detail").as_deref(), Some("Scan rate"));
    }

    #[test]
    fn an_open_row_opens_from_anywhere_but_its_own_buttons() {
        #[derive(Default)]
        struct Row {
            opened: u32,
            acted: u32,
        }
        fn view(_: &Row, _: &mut Cx<Row>) -> El {
            let content = row()
                .py(20.0)
                .justify_between()
                .child(text("Starlight X").font(type_control()).key("name"))
                .child(Btn::quiet("act", "Customize").on_press(|s: &mut Row| s.acted += 1));
            el().padding(40.0).w_full().child(open_row(
                "open",
                "Mouse, Starlight X",
                content,
                |s: &mut Row| s.opened += 1,
            ))
        }
        let mut rt = Runtime::new(Row::default(), view, (600.0, 200.0), Env::new(true, 1.0));
        rt.frame(0.0);
        for (key, opened, acted) in [("name", 1, 0), ("act", 1, 1), ("open", 2, 1)] {
            let (x, y) = rt.find(key).unwrap_or_else(|| panic!("{key}"));
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
            rt.frame(1.0);
            assert_eq!((rt.state.opened, rt.state.acted), (opened, acted), "{key}");
        }
        let hovered = |rt: &mut Runtime<Row>, key: &str| {
            let (x, y) = rt.find(key).expect("target");
            rt.pointer_move(x, y);
            rt.frame(2.0);
            rt.settle_all();
            rt.frame(3.0);
            rt.elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some("open-row"))
                .expect("row")
                .hover
        };
        assert!(hovered(&mut rt, "name") > 0.99);
        assert!(hovered(&mut rt, "act") > 0.99);
    }

    #[test]
    fn an_inline_change_sits_on_the_title_line_and_keeps_the_detail() {
        let rt = runtime(false);
        let title = rt.presented("inline-label").expect("title").0;
        let mark = rt.presented("inline-changed").expect("mark").0;
        assert!(mark[0] >= title[0] + title[2] + CHANGED_INLINE_GAP);
        assert!((mark[1] + mark[3] * 0.5 - title[1] - title[3] * 0.5).abs() < 3.0);
        let detail = rt.presented("inline-sub").expect("detail").0;
        assert!(detail[1] >= title[1] + title[3]);
    }
}
