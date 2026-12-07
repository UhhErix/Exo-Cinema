use crate::icons::icon_chevron_left;
use crate::material::{Ground, Material, material};
use crate::tokens::{
    ACTIVITY_PERIOD, CHIP_STRIP_FADE, CONTROL_GAP, CONTROL_H, CONTROL_H_COMPACT, CONTROL_H_HERO,
    CONTROL_ICON_GAP, CONTROL_PAD_X, CONTROL_PAD_X_COMPACT, CONTROL_PAD_X_HERO, DISABLED_ALPHA, FG,
    FOCUS_RING_OFFSET, FOCUS_RING_WIDTH, MOTION_IN, MOTION_OUT, PRESS_SCALE, PRIMARY_FG,
    PRIMARY_HERO_PAD_X, RADIUS_PILL, RADIUS_TAG, TAG_H, TRANSPARENT, bad, chip_on_glass,
    danger_hover_fill, fg_on_art, fg_tertiary, hover_fill, pressed_fill, primary_hover_fill,
    primary_press_fill, tag_fill, type_control, type_control_hero, type_detail, type_tag,
};
use crate::tokens::{
    NAV_PILL_GAP, NAV_PILL_H, NAV_PILL_PAD_END, NAV_PILL_PAD_START, window_glyph_ink,
};
use rune::{Color, Cursor, El, LoopSpec, Shape, Tx, canvas, el, row, text};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BtnKind {
    Primary,
    Quiet,
    Plain,
    Destructive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BtnSize {
    Standard,
    Hero,
    Compact,
}

impl BtnSize {
    pub const fn height(self) -> f32 {
        match self {
            Self::Standard => CONTROL_H,
            Self::Hero => CONTROL_H_HERO,
            Self::Compact => CONTROL_H_COMPACT,
        }
    }

    pub const fn pad_x(self) -> f32 {
        match self {
            Self::Standard => CONTROL_PAD_X,
            Self::Hero => CONTROL_PAD_X_HERO,
            Self::Compact => CONTROL_PAD_X_COMPACT,
        }
    }

    pub const fn icon_size(self) -> f32 {
        match self {
            Self::Hero => 18.0,
            _ => 16.0,
        }
    }

    pub fn font(self) -> rune::TextStyle {
        match self {
            Self::Hero => type_control_hero(),
            _ => type_control(),
        }
    }
}

pub fn spinner(key: impl Into<String>, size: f32, color: Color) -> El {
    let w = (size * 0.12).clamp(1.5, 2.5);
    let ring = |from: f32, to: f32| -> Vec<[f32; 2]> {
        let steps = 24;
        (0..=steps)
            .map(|i| {
                let t = from + (to - from) * i as f32 / steps as f32;
                let r = 12.0 - w * 12.0 / size;
                [12.0 + r * t.cos(), 12.0 + r * t.sin()]
            })
            .collect()
    };
    let tau = std::f32::consts::TAU;
    let track = Shape::new().view_box(24.0, 24.0).stroke(
        ring(0.0, tau),
        w * 24.0 / size,
        color.alpha(0.22),
    );
    let arc = Shape::new().view_box(24.0, 24.0).stroke(
        ring(-tau * 0.25, tau * 0.05),
        w * 24.0 / size,
        color,
    );
    el().key(key)
        .size(size, size)
        .child(canvas(track).size(size, size).absolute(0.0, 0.0))
        .child(
            el().absolute(0.0, 0.0)
                .size(size, size)
                .looping(LoopSpec::rotation(f64::from(ACTIVITY_PERIOD)))
                .child(canvas(arc).size(size, size)),
        )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Drawn {
    Kind(BtnKind),
    Selected,
}

fn ink(drawn: Drawn) -> Color {
    match drawn {
        Drawn::Kind(BtnKind::Primary) => PRIMARY_FG,
        Drawn::Kind(BtnKind::Quiet | BtnKind::Plain) | Drawn::Selected => FG,
        Drawn::Kind(BtnKind::Destructive) => bad(),
    }
}

fn selected_surface(node: El, ground: Ground, interactive: bool) -> El {
    let styled = node.fill(ground.selected_fill());
    if !interactive {
        return styled;
    }
    styled
        .hover(ground.selected_hover())
        .press(ground.selected_pressed())
        .hover_motion(MOTION_IN, MOTION_OUT)
}

fn surface(node: El, drawn: Drawn, ground: Ground, interactive: bool) -> El {
    let Drawn::Kind(kind) = drawn else {
        return selected_surface(node, ground, interactive);
    };
    let danger_on_glass = kind == BtnKind::Destructive && ground == Ground::Glass;
    let styled = match kind {
        BtnKind::Primary => node.fill(FG),
        BtnKind::Destructive if danger_on_glass => node.fill(danger_hover_fill()),
        BtnKind::Quiet | BtnKind::Destructive => material(node, Material::Control, ground),
        BtnKind::Plain => node.fill(TRANSPARENT),
    };
    if !interactive {
        return styled;
    }
    let (hover, press) = match kind {
        BtnKind::Primary => (primary_hover_fill(), primary_press_fill()),
        BtnKind::Destructive if danger_on_glass => (primary_hover_fill(), primary_press_fill()),
        BtnKind::Quiet | BtnKind::Destructive => (ground.control_hover(), ground.control_pressed()),
        BtnKind::Plain => (hover_fill(), pressed_fill()),
    };
    let out = styled
        .hover(hover)
        .press(press)
        .hover_motion(MOTION_IN, MOTION_OUT);
    if kind == BtnKind::Plain {
        out.focus_fill(hover_fill())
    } else {
        out
    }
}

fn drawn_as(kind: BtnKind, checked: Option<bool>, broadcast: bool) -> Drawn {
    match (kind, checked) {
        (BtnKind::Quiet | BtnKind::Plain, Some(true)) if broadcast => Drawn::Kind(BtnKind::Primary),
        (BtnKind::Quiet | BtnKind::Plain, Some(true)) => Drawn::Selected,
        _ => Drawn::Kind(kind),
    }
}

fn state_icon(icon: El, checked_icon: Option<El>, checked: bool, on: bool, ink: Color) -> El {
    let icon = match checked_icon {
        Some(twin) if checked => twin,
        _ => icon,
    };
    if on { icon.color(ink) } else { icon }
}

fn interaction(node: El, interactive: bool, busy: bool, disabled: bool) -> El {
    let mut node = node
        .hit()
        .disabled(!interactive)
        .focusable(interactive)
        .cursor(if interactive {
            Cursor::Pointer
        } else {
            Cursor::NotAllowed
        })
        .motion(MOTION_OUT);
    if busy {
        node = node.busy(true);
    }
    if interactive {
        crate::focus::focus_rings(node.press_on_down().press_scale(PRESS_SCALE), RADIUS_PILL)
    } else if disabled && !busy {
        node.opacity(DISABLED_ALPHA)
    } else {
        node
    }
}

pub struct Btn {
    kind: BtnKind,
    size: BtnSize,
    key: String,
    label: String,
    aria_label: Option<String>,
    icon: Option<El>,
    checked_icon: Option<El>,
    broadcast: bool,
    trailing: Option<El>,
    ground: Ground,
    disabled: bool,
    busy: bool,
    checked: Option<bool>,
    expanded: Option<bool>,
    pad_x: Option<f32>,
}

impl Btn {
    pub fn new(kind: BtnKind, key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            kind,
            size: BtnSize::Standard,
            key: key.into(),
            label: label.into(),
            aria_label: None,
            icon: None,
            checked_icon: None,
            broadcast: false,
            trailing: None,
            ground: Ground::current(),
            disabled: false,
            busy: false,
            checked: None,
            expanded: None,
            pad_x: None,
        }
    }

    pub fn pad_x(mut self, pad: f32) -> Self {
        self.pad_x = Some(pad);
        self
    }

    pub fn primary(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self::new(BtnKind::Primary, key, label)
    }

    pub fn quiet(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self::new(BtnKind::Quiet, key, label)
    }

    pub fn plain(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self::new(BtnKind::Plain, key, label)
    }

    pub fn destructive(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self::new(BtnKind::Destructive, key, label)
    }

    pub fn size(mut self, size: BtnSize) -> Self {
        self.size = size;
        self
    }

    pub fn hero(self) -> Self {
        self.size(BtnSize::Hero)
    }

    pub fn compact(self) -> Self {
        self.size(BtnSize::Compact)
    }

    pub fn icon(mut self, icon: El) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn icon_opt(mut self, icon: Option<El>) -> Self {
        self.icon = icon;
        self
    }

    pub fn checked_icon(mut self, icon: El) -> Self {
        self.checked_icon = Some(icon);
        self
    }

    pub fn broadcast_look(mut self) -> Self {
        self.broadcast = true;
        self
    }

    pub fn trailing(mut self, trailing: El) -> Self {
        self.trailing = Some(trailing);
        self
    }

    pub fn ground(mut self, ground: Ground) -> Self {
        self.ground = ground;
        self
    }

    pub fn on_art(self, over_art: bool) -> Self {
        self.ground(Ground::from_media(over_art))
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }

    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = Some(expanded);
        self
    }

    pub fn aria_label(mut self, label: impl Into<String>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    fn interactive(&self) -> bool {
        !self.disabled && !self.busy
    }

    pub fn build(self) -> El {
        let interactive = self.interactive();
        let drawn = drawn_as(self.kind, self.checked, self.broadcast);
        let on = drawn != Drawn::Kind(self.kind);
        let checked = self.checked == Some(true);
        let ink = ink(drawn);
        let h = self.size.height();
        let pad = self.pad_x.unwrap_or(
            if self.kind == BtnKind::Primary && self.size == BtnSize::Hero {
                PRIMARY_HERO_PAD_X
            } else {
                self.size.pad_x()
            },
        );
        let lead = self.busy || self.icon.is_some();
        let mut node = row()
            .key(self.key.clone())
            .role("button")
            .label(self.aria_label.unwrap_or_else(|| self.label.clone()))
            .h(h)
            .pl(if lead { pad - 3.0 } else { pad })
            .pr(pad)
            .gap(CONTROL_ICON_GAP)
            .justify_center()
            .center_y()
            .radius(RADIUS_PILL);
        if let Some(on) = self.checked {
            node = node.checked(on);
        }
        if let Some(open) = self.expanded {
            node = node.expanded(open);
        }
        node = interaction(node, interactive, self.busy, self.disabled);
        node = surface(node, drawn, self.ground, interactive);
        if self.busy {
            node = node.child(spinner(format!("{}-spinner", self.key), 14.0, ink));
        } else if let Some(ic) = self.icon {
            node = node.child(state_icon(ic, self.checked_icon, checked, on, ink));
        }
        node.child(text(self.label).font(self.size.font()).color(ink))
            .children(self.trailing)
    }

    pub fn on_press<S: 'static>(self, f: impl Fn(&mut S) + 'static) -> El {
        let interactive = self.interactive();
        let node = self.build();
        if interactive { node.on_press(f) } else { node }
    }

    pub fn on_press_tx<S: 'static>(self, f: impl Fn(&mut S, &mut Tx) + 'static) -> El {
        let interactive = self.interactive();
        let node = self.build();
        if interactive {
            node.on_press_tx(f)
        } else {
            node
        }
    }
}

pub fn back_pill<S: 'static>(
    key: impl Into<String>,
    label: impl Into<String>,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    let label = label.into();
    let node = row()
        .key(key.into())
        .role("button")
        .label(label.clone())
        .self_start()
        .h(NAV_PILL_H)
        .pl(NAV_PILL_PAD_START)
        .pr(NAV_PILL_PAD_END)
        .gap(NAV_PILL_GAP)
        .center_y()
        .radius(RADIUS_PILL);
    surface(
        interaction(node, true, false, false),
        Drawn::Kind(BtnKind::Quiet),
        Ground::current(),
        true,
    )
    .child(icon_chevron_left(16.0, window_glyph_ink()))
    .child(text(label).font(type_control()).color(FG))
    .on_press(on_press)
}

pub fn back_icon<S: 'static>(
    key: impl Into<String>,
    label: impl Into<String>,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    IconBtn::quiet(key, label, icon_chevron_left(16.0, FG))
        .keys("Esc")
        .on_press(on_press)
        .self_start()
}

pub struct IconBtn {
    kind: BtnKind,
    size: f32,
    key: String,
    label: String,
    icon: El,
    checked_icon: Option<El>,
    broadcast: bool,
    ground: Ground,
    disabled: bool,
    busy: bool,
    checked: Option<bool>,
    expanded: Option<bool>,
    tooltip: bool,
    keys: Option<&'static str>,
    tip: Option<String>,
}

impl IconBtn {
    pub fn new(kind: BtnKind, key: impl Into<String>, label: impl Into<String>, icon: El) -> Self {
        Self {
            kind,
            size: CONTROL_H,
            key: key.into(),
            label: label.into(),
            icon,
            checked_icon: None,
            broadcast: false,
            ground: Ground::current(),
            disabled: false,
            busy: false,
            checked: None,
            expanded: None,
            tooltip: true,
            keys: None,
            tip: None,
        }
    }

    pub fn primary(key: impl Into<String>, label: impl Into<String>, icon: El) -> Self {
        Self::new(BtnKind::Primary, key, label, icon)
    }

    pub fn quiet(key: impl Into<String>, label: impl Into<String>, icon: El) -> Self {
        Self::new(BtnKind::Quiet, key, label, icon)
    }

    pub fn plain(key: impl Into<String>, label: impl Into<String>, icon: El) -> Self {
        Self::new(BtnKind::Plain, key, label, icon)
    }

    pub fn destructive(key: impl Into<String>, label: impl Into<String>, icon: El) -> Self {
        Self::new(BtnKind::Destructive, key, label, icon)
    }

    pub fn size(mut self, size: BtnSize) -> Self {
        self.size = size.height();
        self
    }

    pub fn compact(self) -> Self {
        self.size(BtnSize::Compact)
    }

    pub fn size_px(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    pub fn ground(mut self, ground: Ground) -> Self {
        self.ground = ground;
        self
    }

    pub fn on_art(self, over_art: bool) -> Self {
        self.ground(Ground::from_media(over_art))
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }

    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = Some(expanded);
        self
    }

    pub fn keys(mut self, keys: &'static str) -> Self {
        self.keys = Some(keys);
        self
    }

    pub fn tooltip(mut self, show: bool) -> Self {
        self.tooltip = show;
        self
    }

    pub fn checked_icon(mut self, icon: El) -> Self {
        self.checked_icon = Some(icon);
        self
    }

    pub fn broadcast_look(mut self) -> Self {
        self.broadcast = true;
        self
    }

    pub fn tip(mut self, words: impl Into<String>) -> Self {
        self.tip = Some(words.into());
        self
    }

    fn interactive(&self) -> bool {
        !self.disabled && !self.busy
    }

    pub fn build(self) -> El {
        let interactive = self.interactive();
        let drawn = drawn_as(self.kind, self.checked, self.broadcast);
        let on = drawn != Drawn::Kind(self.kind);
        let checked = self.checked == Some(true);
        let ink = ink(drawn);
        let mut node = el()
            .key(self.key.clone())
            .role("button")
            .label(self.label.clone())
            .size(self.size, self.size)
            .center()
            .radius(RADIUS_PILL);
        if self.tooltip {
            node = node.help(self.tip.clone().unwrap_or(self.label.clone()));
            if let Some(keys) = self.keys {
                node = node.help_keys([keys]).shortcut_hint(keys);
            }
        }
        if let Some(on) = self.checked {
            node = node.checked(on);
        }
        if let Some(open) = self.expanded {
            node = node.expanded(open);
        }
        node = interaction(node, interactive, self.busy, self.disabled);
        node = surface(node, drawn, self.ground, interactive);
        if self.busy {
            node.child(spinner(format!("{}-spinner", self.key), 14.0, ink))
        } else {
            node.child(state_icon(self.icon, self.checked_icon, checked, on, ink))
        }
    }

    pub fn on_press<S: 'static>(self, f: impl Fn(&mut S) + 'static) -> El {
        let interactive = self.interactive();
        let node = self.build();
        if interactive { node.on_press(f) } else { node }
    }

    pub fn on_press_tx<S: 'static>(self, f: impl Fn(&mut S, &mut Tx) + 'static) -> El {
        let interactive = self.interactive();
        let node = self.build();
        if interactive {
            node.on_press_tx(f)
        } else {
            node
        }
    }
}

pub fn back_icon_tx<S: 'static>(
    key: impl Into<String>,
    label: impl Into<String>,
    on_press: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    IconBtn::quiet(key, label, icon_chevron_left(16.0, FG))
        .keys("Esc")
        .on_press_tx(on_press)
        .self_start()
}

pub struct ToolPill {
    key: String,
    label: String,
    aria_label: Option<String>,
    icon: El,
    count: Option<String>,
    ground: Ground,
    expanded: Option<bool>,
    disabled: bool,
}

impl ToolPill {
    pub fn new(key: impl Into<String>, label: impl Into<String>, icon: El) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            aria_label: None,
            icon,
            count: None,
            ground: Ground::current(),
            expanded: None,
            disabled: false,
        }
    }

    pub fn aria_label(mut self, label: impl Into<String>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    pub fn count(mut self, count: impl Into<String>) -> Self {
        self.count = Some(count.into());
        self
    }

    pub fn ground(mut self, ground: Ground) -> Self {
        self.ground = ground;
        self
    }

    pub fn expanded(mut self, open: bool) -> Self {
        self.expanded = Some(open);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn build(self) -> El {
        let interactive = !self.disabled;
        let aria = self.aria_label.unwrap_or_else(|| match &self.count {
            Some(c) => format!("{} {c}", self.label),
            None => self.label.clone(),
        });
        let count_ink = self.ground.muted_ink();
        let mut node = row()
            .key(self.key)
            .role("button")
            .label(aria)
            .h(CONTROL_H)
            .pl(12.0)
            .pr(15.0)
            .gap(7.0)
            .center_y()
            .radius(RADIUS_PILL);
        if let Some(open) = self.expanded {
            node = node.expanded(open);
        }
        node = interaction(node, interactive, false, self.disabled);
        node = surface(node, Drawn::Kind(BtnKind::Quiet), self.ground, interactive);
        node.child(self.icon)
            .child(text(self.label).font(type_control()).color(FG))
            .children(self.count.map(|c| {
                text(c)
                    .font(rune::TextStyle {
                        weight: 500.0,
                        ..type_control()
                    })
                    .color(count_ink)
            }))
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

pub struct Chip {
    key: String,
    label: String,
    aria_label: Option<String>,
    count: Option<String>,
    active: bool,
    role: &'static str,
    icon: Option<El>,
    min_w: Option<f32>,
    ground: Ground,
    disabled: bool,
}

impl Chip {
    pub fn new(key: impl Into<String>, label: impl Into<String>, active: bool) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            aria_label: None,
            count: None,
            active,
            role: "tab",
            icon: None,
            min_w: None,
            ground: Ground::current(),
            disabled: false,
        }
    }

    pub fn icon(mut self, icon: El) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn icon_opt(mut self, icon: Option<El>) -> Self {
        self.icon = icon;
        self
    }

    pub fn count(mut self, count: impl Into<String>) -> Self {
        self.count = Some(count.into());
        self
    }

    pub fn role(mut self, role: &'static str) -> Self {
        self.role = role;
        self
    }

    pub fn aria_label(mut self, label: impl Into<String>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    pub fn min_w(mut self, width: f32) -> Self {
        self.min_w = Some(width);
        self
    }

    pub fn ground(mut self, ground: Ground) -> Self {
        self.ground = ground;
        self
    }

    pub fn on_art(self, over_art: bool) -> Self {
        self.ground(Ground::from_media(over_art))
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn build(self) -> El {
        let interactive = !self.disabled;
        let aria = self.aria_label.unwrap_or_else(|| match &self.count {
            Some(c) => format!("{} {c}", self.label),
            None => self.label.clone(),
        });
        let mut node = row()
            .key(self.key)
            .role(self.role)
            .label(aria)
            .checked(self.active)
            .focus_selected(self.active)
            .h(CONTROL_H)
            .px(15.0)
            .gap(7.0)
            .justify_center()
            .center_y()
            .radius(RADIUS_PILL);
        if let Some(mw) = self.min_w {
            node = node.min_w(mw);
        }
        node = interaction(node, interactive, false, self.disabled);
        let (ink, count_ink) = if self.active {
            (PRIMARY_FG, crate::tokens::chip_count_on_primary())
        } else {
            (
                if self.ground.is_art() {
                    FG
                } else {
                    crate::tokens::chip_ink()
                },
                self.ground.muted_ink(),
            )
        };
        node = if self.active {
            surface(
                node,
                Drawn::Kind(BtnKind::Primary),
                self.ground,
                interactive,
            )
        } else if self.ground == Ground::Glass {
            let styled = node.fill(chip_on_glass());
            if interactive {
                styled
                    .hover(self.ground.control_hover())
                    .press(self.ground.control_pressed())
                    .hover_motion(MOTION_IN, MOTION_OUT)
            } else {
                styled
            }
        } else {
            surface(node, Drawn::Kind(BtnKind::Quiet), self.ground, interactive)
        };
        if let Some(ic) = self.icon {
            node = node.child(ic);
        }
        node.child(text(self.label).font(type_control()).color(ink))
            .children(self.count.map(|c| {
                text(c)
                    .font(rune::TextStyle {
                        weight: 500.0,
                        ..type_control()
                    })
                    .color(count_ink)
            }))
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

pub fn chip(key: impl Into<String>, label: impl Into<String>, active: bool) -> El {
    Chip::new(key, label, active).build()
}

pub fn chip_row(chips: impl IntoIterator<Item = El>) -> El {
    row()
        .role("tablist")
        .focus_group()
        .gap(CONTROL_GAP)
        .center_y()
        .flex_wrap()
        .children(chips)
}

pub fn chip_strip(key: impl Into<String>, chips: impl IntoIterator<Item = El>) -> El {
    el().key(key)
        .min_w(0.0)
        .scroll_x()
        .scroll_edge_fade(CHIP_STRIP_FADE)
        .scroll_margin(CHIP_STRIP_FADE)
        .child(
            row()
                .role("tablist")
                .focus_group()
                .gap(CONTROL_GAP)
                .padding(FOCUS_RING_WIDTH + FOCUS_RING_OFFSET)
                .center_y()
                .children(chips),
        )
}

pub fn discount_tag(percent: i32) -> El {
    el().h(TAG_H)
        .px(7.0)
        .radius(RADIUS_TAG)
        .center()
        .fill(tag_fill())
        .label(format!("{percent}% off"))
        .child(
            text(format!("\u{2212}{}%", percent.abs()))
                .font(type_tag())
                .color(FG),
        )
}

pub fn was_price(price: impl Into<String>) -> El {
    struck(price, fg_tertiary())
}

pub fn was_price_on_art(price: impl Into<String>) -> El {
    struck(price, fg_on_art())
}

fn struck(price: impl Into<String>, ink: Color) -> El {
    let price = price.into();
    let len = price.len();
    text(price)
        .font(type_detail())
        .color(ink)
        .strike(0, len, Some(ink))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Runtime, col};

    const STRIP_W: f32 = 400.0;

    fn view(picked: &usize, _: &mut Cx<usize>) -> El {
        let chips = (0..24).map(|i| {
            Chip::new(
                format!("chip-{i}"),
                format!("A rather long game {i}"),
                *picked == i,
            )
            .on_press(move |picked: &mut usize| *picked = i)
        });
        col().w(STRIP_W).child(chip_strip("strip", chips))
    }

    #[test]
    fn chip_strip_stays_one_row_scrolls_to_focus_and_leaves_room_for_rings() {
        let mut rt = Runtime::new(0, view, (STRIP_W, 300.0), Env::new(true, 1.0));
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(0.1);
        let rect = |rt: &Runtime<usize>, key: &str| rt.presented(key).expect("shown").0;
        let strip = rect(&rt, "strip");
        let first = rect(&rt, "chip-0");
        let last = rect(&rt, "chip-23");
        assert!(
            (first[1] - last[1]).abs() < 0.5,
            "chips wrapped: {first:?} {last:?}"
        );
        assert!(strip[3] <= first[3] + 2.0 * (FOCUS_RING_WIDTH + FOCUS_RING_OFFSET) + 0.5);
        assert!(
            last[0] > strip[0] + strip[2],
            "the row should overflow: {last:?}"
        );
        assert!(
            first[0] - strip[0] >= FOCUS_RING_WIDTH + FOCUS_RING_OFFSET - 0.5
                && first[1] - strip[1] >= FOCUS_RING_WIDTH + FOCUS_RING_OFFSET - 0.5,
            "no room for the ring: {first:?} in {strip:?}"
        );
        rt.update(|_, tx| tx.focus("chip-0", true));
        let mut at = 0.2;
        for _ in 0..23 {
            rt.key(rune::KeyEvent {
                key: rune::Key::Right,
                mods: rune::Mods::default(),
            });
            at += 1.0 / 60.0;
            rt.frame(at);
        }
        rt.settle_all();
        rt.frame(at + 1.0);
        let last = rect(&rt, "chip-23");
        assert!(
            last[0] >= strip[0] && last[0] + last[2] <= strip[0] + strip[2] + 0.5,
            "focus did not bring the chip into view: {last:?} in {strip:?}"
        );
    }
}
