use crate::glass::{ExoGlass, apply_glass};
use crate::tokens::{
    ACTIVITY_PERIOD, BTN_GAP, BTN_H, BTN_H_COMPACT, BTN_PAD_X, BTN_PAD_X_COMPACT, CHIP_GAP, CHIP_H,
    CHIP_PAD_X, DISABLED_ALPHA, FG, FOCUS_RING_OFFSET, FOCUS_RING_WIDTH, ICON_BTN_SIZE,
    ICON_BTN_SIZE_COMPACT, PRESS_SCALE, PRIMARY_FG, RADIUS_PILL, SPRING_BASE, SPRING_QUICK,
    TRANSPARENT, bad, control_border, danger_armed_hover_fill, danger_armed_press_fill,
    danger_hover_fill, danger_press_fill, focus_ring_color, glass_still_control_fill, hover_fill,
    pressed_fill, primary_hover_fill, primary_press_fill, type_control,
};
use rune::{Color, Cursor, El, LoopSpec, Tx, el, row, text};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BtnKind {
    Primary,
    Secondary,
    Danger,
    Quiet,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BtnSize {
    Standard,
    Compact,
}

impl BtnSize {
    pub const fn height(self) -> f32 {
        match self {
            Self::Standard => BTN_H,
            Self::Compact => BTN_H_COMPACT,
        }
    }

    pub const fn pad_x(self) -> f32 {
        match self {
            Self::Standard => BTN_PAD_X,
            Self::Compact => BTN_PAD_X_COMPACT,
        }
    }

    pub const fn icon_size(self) -> f32 {
        match self {
            Self::Standard => ICON_BTN_SIZE,
            Self::Compact => ICON_BTN_SIZE_COMPACT,
        }
    }

    pub const fn spinner_size(self) -> f32 {
        match self {
            Self::Standard => 14.0,
            Self::Compact => 12.0,
        }
    }
}

pub fn spinner(key: impl Into<String>, size: f32, color: Color) -> El {
    let dot = (size * 0.22).clamp(2.5, 3.5);
    el().key(key)
        .size(size, size)
        .child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .radius(size * 0.5)
                .border(1.5, color.alpha(0.24)),
        )
        .child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .looping(LoopSpec::rotation(f64::from(ACTIVITY_PERIOD)))
                .child(
                    el().pin(Some((size - dot) * 0.5), Some(0.0), None, None)
                        .size(dot, dot)
                        .radius(dot * 0.5)
                        .fill(color),
                ),
        )
}

fn button_ink(kind: BtnKind, armed: bool) -> Color {
    match kind {
        BtnKind::Primary => PRIMARY_FG,
        BtnKind::Secondary | BtnKind::Quiet => FG,
        BtnKind::Danger if armed => PRIMARY_FG,
        BtnKind::Danger => bad(),
    }
}

fn apply_button_surface(
    node: El,
    kind: BtnKind,
    glass: bool,
    armed: bool,
    interactive: bool,
) -> El {
    let styled = match kind {
        BtnKind::Primary => node.fill(FG),
        BtnKind::Secondary if glass => apply_glass(node, ExoGlass::Control),
        BtnKind::Secondary => node
            .fill(glass_still_control_fill())
            .border(1.0, control_border()),
        BtnKind::Danger if armed => node.fill(bad()),
        BtnKind::Danger if glass => apply_glass(node, ExoGlass::Control),
        BtnKind::Danger => node
            .fill(glass_still_control_fill())
            .border(1.0, control_border()),
        BtnKind::Quiet => node.fill(TRANSPARENT),
    };
    if !interactive {
        return styled;
    }
    let (hover, press) = match kind {
        BtnKind::Primary => (primary_hover_fill(), primary_press_fill()),
        BtnKind::Secondary | BtnKind::Quiet => (hover_fill(), pressed_fill()),
        BtnKind::Danger if armed => (danger_armed_hover_fill(), danger_armed_press_fill()),
        BtnKind::Danger => (danger_hover_fill(), danger_press_fill()),
    };
    let mut out = styled
        .hover(hover)
        .press(press)
        .hover_motion(SPRING_QUICK, SPRING_BASE);
    if kind == BtnKind::Quiet {
        out = out.focus_fill(hover_fill());
    }
    out
}

pub struct Btn {
    kind: BtnKind,
    size: BtnSize,
    key: String,
    label: String,
    aria_label: Option<String>,
    icon: Option<El>,
    glass: bool,
    armed: bool,
    disabled: bool,
    busy: bool,
    checked: Option<bool>,
    expanded: Option<bool>,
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
            glass: false,
            armed: false,
            disabled: false,
            busy: false,
            checked: None,
            expanded: None,
        }
    }

    pub fn primary(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self::new(BtnKind::Primary, key, label)
    }

    pub fn secondary(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self::new(BtnKind::Secondary, key, label)
    }

    pub fn danger(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self::new(BtnKind::Danger, key, label)
    }

    pub fn quiet(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self::new(BtnKind::Quiet, key, label)
    }

    pub fn size(mut self, size: BtnSize) -> Self {
        self.size = size;
        self
    }

    pub fn compact(mut self) -> Self {
        self.size = BtnSize::Compact;
        self
    }

    pub fn icon(mut self, icon: El) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn icon_opt(mut self, icon: Option<El>) -> Self {
        self.icon = icon;
        self
    }

    pub fn glass(mut self, glass: bool) -> Self {
        self.glass = glass;
        self
    }

    pub fn armed(mut self, armed: bool) -> Self {
        self.armed = armed;
        self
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

    pub fn build(self) -> El {
        let interactive = !self.disabled && !self.busy;
        let ink = button_ink(self.kind, self.armed);
        let aria = self.aria_label.unwrap_or_else(|| self.label.clone());
        let mut node = row()
            .key(self.key.clone())
            .role("button")
            .label(aria)
            .h(self.size.height())
            .px(self.size.pad_x())
            .gap(BTN_GAP)
            .justify_center()
            .center_y()
            .radius(RADIUS_PILL)
            .hit()
            .disabled(!interactive)
            .focusable(interactive)
            .cursor(if interactive {
                Cursor::Pointer
            } else {
                Cursor::NotAllowed
            })
            .motion(SPRING_QUICK);

        if self.busy {
            node = node.busy(true);
        }
        if let Some(on) = self.checked {
            node = node.checked(on);
        }
        if let Some(open) = self.expanded {
            node = node.expanded(open);
        }
        if interactive {
            node = node.press_on_down().press_scale(PRESS_SCALE).focus_ring(
                FOCUS_RING_WIDTH,
                FOCUS_RING_OFFSET,
                focus_ring_color(),
            );
        } else if self.disabled && !self.busy {
            node = node.opacity(DISABLED_ALPHA);
        }

        node = apply_button_surface(node, self.kind, self.glass, self.armed, interactive);

        if self.busy {
            node = node.child(spinner(
                format!("{}-spinner", self.key),
                self.size.spinner_size(),
                ink,
            ));
        } else if let Some(ic) = self.icon {
            node = node.child(ic);
        }

        node.child(text(self.label).font(type_control()).color(ink))
    }

    pub fn on_press<S: 'static>(self, f: impl Fn(&mut S) + 'static) -> El {
        let interactive = !self.disabled && !self.busy;
        let node = self.build();
        if interactive { node.on_press(f) } else { node }
    }

    pub fn on_press_tx<S: 'static>(self, f: impl Fn(&mut S, &mut Tx) + 'static) -> El {
        let interactive = !self.disabled && !self.busy;
        let node = self.build();
        if interactive {
            node.on_press_tx(f)
        } else {
            node
        }
    }
}

pub fn btn(kind: BtnKind, key: impl Into<String>, label: impl Into<String>) -> Btn {
    Btn::new(kind, key, label)
}

pub struct IconBtn {
    kind: BtnKind,
    size: BtnSize,
    custom_size: Option<f32>,
    key: String,
    label: String,
    icon: El,
    glass: bool,
    armed: bool,
    disabled: bool,
    busy: bool,
    checked: Option<bool>,
    expanded: Option<bool>,
}

impl IconBtn {
    pub fn new(kind: BtnKind, key: impl Into<String>, label: impl Into<String>, icon: El) -> Self {
        Self {
            kind,
            size: BtnSize::Standard,
            custom_size: None,
            key: key.into(),
            label: label.into(),
            icon,
            glass: false,
            armed: false,
            disabled: false,
            busy: false,
            checked: None,
            expanded: None,
        }
    }

    pub fn primary(key: impl Into<String>, label: impl Into<String>, icon: El) -> Self {
        Self::new(BtnKind::Primary, key, label, icon)
    }

    pub fn secondary(key: impl Into<String>, label: impl Into<String>, icon: El) -> Self {
        Self::new(BtnKind::Secondary, key, label, icon)
    }

    pub fn danger(key: impl Into<String>, label: impl Into<String>, icon: El) -> Self {
        Self::new(BtnKind::Danger, key, label, icon)
    }

    pub fn quiet(key: impl Into<String>, label: impl Into<String>, icon: El) -> Self {
        Self::new(BtnKind::Quiet, key, label, icon)
    }

    pub fn size(mut self, size: BtnSize) -> Self {
        self.size = size;
        self
    }

    pub fn compact(mut self) -> Self {
        self.size = BtnSize::Compact;
        self
    }

    pub fn size_px(mut self, size: f32) -> Self {
        self.custom_size = Some(size);
        self
    }

    pub(crate) fn custom_size(self, size: f32) -> Self {
        self.size_px(size)
    }

    pub fn glass(mut self, glass: bool) -> Self {
        self.glass = glass;
        self
    }

    pub fn armed(mut self, armed: bool) -> Self {
        self.armed = armed;
        self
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

    pub fn build(self) -> El {
        let interactive = !self.disabled && !self.busy;
        let dim = self.custom_size.unwrap_or_else(|| self.size.icon_size());
        let ink = button_ink(self.kind, self.armed);
        let mut node = el()
            .key(self.key.clone())
            .role("button")
            .label(self.label)
            .size(dim, dim)
            .center()
            .radius(RADIUS_PILL)
            .hit()
            .disabled(!interactive)
            .focusable(interactive)
            .cursor(if interactive {
                Cursor::Pointer
            } else {
                Cursor::NotAllowed
            })
            .motion(SPRING_QUICK);

        if self.busy {
            node = node.busy(true);
        }
        if let Some(on) = self.checked {
            node = node.checked(on);
        }
        if let Some(open) = self.expanded {
            node = node.expanded(open);
        }
        if interactive {
            node = node.press_on_down().press_scale(PRESS_SCALE).focus_ring(
                FOCUS_RING_WIDTH,
                FOCUS_RING_OFFSET,
                focus_ring_color(),
            );
        } else if self.disabled && !self.busy {
            node = node.opacity(DISABLED_ALPHA);
        }

        node = apply_button_surface(node, self.kind, self.glass, self.armed, interactive);

        if self.busy {
            node.child(spinner(
                format!("{}-spinner", self.key),
                self.size.spinner_size(),
                ink,
            ))
        } else {
            node.child(self.icon)
        }
    }

    pub fn on_press<S: 'static>(self, f: impl Fn(&mut S) + 'static) -> El {
        let interactive = !self.disabled && !self.busy;
        let node = self.build();
        if interactive { node.on_press(f) } else { node }
    }

    pub fn on_press_tx<S: 'static>(self, f: impl Fn(&mut S, &mut Tx) + 'static) -> El {
        let interactive = !self.disabled && !self.busy;
        let node = self.build();
        if interactive {
            node.on_press_tx(f)
        } else {
            node
        }
    }
}

pub fn icon_btn(
    kind: BtnKind,
    key: impl Into<String>,
    label: impl Into<String>,
    icon: El,
) -> IconBtn {
    IconBtn::new(kind, key, label, icon)
}

pub struct Chip {
    key: String,
    label: String,
    aria_label: Option<String>,
    active: bool,
    role: &'static str,
    icon: Option<El>,
    min_w: Option<f32>,
    glass: bool,
    disabled: bool,
}

impl Chip {
    pub fn new(key: impl Into<String>, label: impl Into<String>, active: bool) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            aria_label: None,
            active,
            role: "tab",
            icon: None,
            min_w: None,
            glass: false,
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

    pub fn glass(mut self, glass: bool) -> Self {
        self.glass = glass;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn build(self) -> El {
        let interactive = !self.disabled;
        let aria = self.aria_label.unwrap_or_else(|| self.label.clone());
        let mut node = row()
            .key(self.key)
            .role(self.role)
            .label(aria)
            .checked(self.active)
            .focus_selected(self.active)
            .h(CHIP_H)
            .px(CHIP_PAD_X)
            .gap(BTN_GAP)
            .justify_center()
            .center_y()
            .radius(RADIUS_PILL)
            .hit()
            .disabled(self.disabled)
            .focusable(interactive)
            .cursor(if interactive {
                Cursor::Pointer
            } else {
                Cursor::NotAllowed
            })
            .motion(SPRING_QUICK);

        if let Some(mw) = self.min_w {
            node = node.min_w(mw);
        }

        if interactive {
            node = node.press_on_down().press_scale(PRESS_SCALE).focus_ring(
                FOCUS_RING_WIDTH,
                FOCUS_RING_OFFSET,
                focus_ring_color(),
            );
        } else {
            node = node.opacity(DISABLED_ALPHA);
        }

        let ink = if self.active { PRIMARY_FG } else { FG };
        node = if self.active {
            let styled = node.fill(FG);
            if interactive {
                styled
                    .hover(primary_hover_fill())
                    .press(primary_press_fill())
                    .hover_motion(SPRING_QUICK, SPRING_BASE)
            } else {
                styled
            }
        } else {
            let styled = if self.glass {
                apply_glass(node, ExoGlass::Control)
            } else {
                node.fill(glass_still_control_fill())
                    .border(1.0, control_border())
            };
            if interactive {
                styled
                    .hover(hover_fill())
                    .press(pressed_fill())
                    .hover_motion(SPRING_QUICK, SPRING_BASE)
            } else {
                styled
            }
        };

        if let Some(ic) = self.icon {
            node = node.child(ic);
        }

        node.child(text(self.label).font(type_control()).color(ink))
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
        .gap(CHIP_GAP)
        .center_y()
        .flex_wrap()
        .children(chips)
}
