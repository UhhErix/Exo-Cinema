use crate::button::{Btn, BtnKind, Chip, IconBtn, ToolPill, chip_row};
use crate::controls::{Segmented, Switch, search_field};
use crate::gallery::{Gallery, GalleryGround, gallery_view};
use crate::icons::{
    icon_check, icon_heart, icon_heart_outline, icon_play, icon_refresh, icon_search, icon_trash,
};
use crate::layout::{
    EmptyTone, ListRow, LiveMetric, Metric, PendingBar, empty_state, list_section, metric_row,
    modal_host, page_frame, section_head,
};
use crate::material::{EXO_GLASS_POLICY, Ground, Material, material};
use crate::menu::{ContextMenuSpec, MenuAnchor, MenuEntry, MenuItem, context_menu_layers};
use crate::proof::{Proof, as_window, out_dir, settle};
use crate::select::{
    SelectMenuSpec, SelectOption, SelectTrigger, select_menu_layers, select_trigger,
};
use crate::tokens::*;
use rune::render::{KIND_LIQUID_GLASS, KIND_RECT};
use rune::{Align, Color, Cx, El, Key, KeyEvent, Mods, Runtime, TextEdit, col, el, row, text};
use std::rc::Rc;

fn runtime<S: 'static>(state: S, view: fn(&S, &mut Cx<S>) -> El, size: (f32, f32)) -> Runtime<S> {
    let mut rt = Proof::runtime(state, view, size, 1.0);
    rt.set_glass_policy(EXO_GLASS_POLICY);
    settle(&mut rt);
    rt
}

fn settle_at<S: 'static>(rt: &mut Runtime<S>, t: &mut f64) {
    *t += 1.0 / 60.0;
    rt.frame(*t);
    rt.settle_all();
    *t += 1.0 / 60.0;
    rt.frame(*t);
}

fn rect<S: 'static>(rt: &Runtime<S>, key: &str) -> [f32; 4] {
    rt.presented(key)
        .unwrap_or_else(|| panic!("missing presented key {key}"))
        .0
}

fn fill_of<S: 'static>(rt: &Runtime<S>, key: &str) -> Color {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing element {key}"))
        .fill
}

fn glass_draws<S: 'static>(rt: &Runtime<S>) -> usize {
    rt.instances
        .iter()
        .filter(|i| i.params[1] == KIND_LIQUID_GLASS)
        .count()
}

fn has_a11y<S: 'static>(rt: &Runtime<S>, name: &str, role: &str) -> bool {
    rt.accessibility_tree()
        .nodes
        .iter()
        .any(|(_, n)| n.label() == Some(name) && format!("{:?}", n.role()) == role)
}

#[derive(Default)]
struct BtnProbe {
    hits: Vec<&'static str>,
}

fn btn_view(_: &BtnProbe, cx: &mut Cx<BtnProbe>) -> El {
    cx.focus_ring(FOCUS_RING_WIDTH, FOCUS_RING_OFFSET, focus_ring_color());
    col()
        .w_full()
        .h_full()
        .fill(BG)
        .padding(24.0)
        .gap(12.0)
        .child(
            row()
                .gap(8.0)
                .child(
                    Btn::primary("b-primary", "Save")
                        .icon(icon_check(16.0, PRIMARY_FG))
                        .on_press(|s: &mut BtnProbe| s.hits.push("primary")),
                )
                .child(Btn::primary("b-hero", "Play").hero().build())
                .child(
                    Btn::quiet("b-quiet", "Rescan")
                        .on_press(|s: &mut BtnProbe| s.hits.push("quiet")),
                )
                .child(Btn::quiet("b-art", "Details").on_art(true).build())
                .child(Btn::destructive("b-destroy", "Reset Exo…").build())
                .child(Btn::plain("b-plain", "Cancel").build())
                .child(Btn::quiet("b-compact", "Retry").compact().build()),
        )
        .child(
            row()
                .gap(8.0)
                .child(
                    Btn::quiet("b-disabled", "Disabled")
                        .disabled(true)
                        .on_press(|s: &mut BtnProbe| s.hits.push("disabled")),
                )
                .child(
                    Btn::primary("b-busy", "Saving")
                        .busy(true)
                        .on_press(|s: &mut BtnProbe| s.hits.push("busy")),
                )
                .child(
                    IconBtn::quiet("i-refresh", "Refresh devices", icon_refresh(16.0, FG))
                        .on_press(|s: &mut BtnProbe| s.hits.push("icon")),
                )
                .child(
                    ToolPill::new("t-search", "Search", icon_search(16.0, FG))
                        .count("48")
                        .build(),
                ),
        )
}

#[test]
fn buttons_have_stage_sizes_fills_and_press_gating() {
    let mut rt = runtime(BtnProbe::default(), btn_view, (1000.0, 300.0));
    for k in [
        "b-primary",
        "b-quiet",
        "b-art",
        "b-destroy",
        "b-plain",
        "b-disabled",
        "b-busy",
    ] {
        assert_eq!(rect(&rt, k)[3], CONTROL_H, "{k} height");
    }
    assert_eq!(rect(&rt, "b-hero")[3], CONTROL_H_HERO);
    assert_eq!(rect(&rt, "b-compact")[3], CONTROL_H_COMPACT);
    assert_eq!(rect(&rt, "t-search")[3], CONTROL_H);
    let i = rect(&rt, "i-refresh");
    assert_eq!((i[2], i[3]), (CONTROL_H, CONTROL_H));

    assert_eq!(fill_of(&rt, "b-primary"), FG);
    assert_eq!(fill_of(&rt, "b-quiet"), control_fill());
    assert_eq!(
        fill_of(&rt, "b-destroy"),
        control_fill(),
        "destructive sits on the quiet fill, never a red fill"
    );
    assert_eq!(fill_of(&rt, "b-plain"), TRANSPARENT);
    assert_eq!(glass_draws(&rt), 1, "only the on-art button blurs");

    let (px, py) = rt.find("b-primary").expect("primary");
    rt.pointer_move(px, py);
    rt.pointer_down(px, py);
    rt.frame(1.0);
    assert!(rt.presented_pose("b-primary").expect("pose").scale() < 1.0);
    rt.pointer_up(px, py);
    rt.frame(1.1);
    for k in ["b-disabled", "b-busy"] {
        let r = rect(&rt, k);
        rt.pointer_down(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5);
        rt.pointer_up(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5);
        rt.frame(1.2);
    }
    assert_eq!(rt.state.hits, vec!["primary"]);
    assert!(has_a11y(&rt, "Save", "Button"));
    assert!(has_a11y(&rt, "Refresh devices", "Button"));
    assert!(has_a11y(&rt, "Search 48", "Button"));
    let tree = rt.accessibility_tree();
    let busy = &tree
        .nodes
        .iter()
        .find(|(_, n)| n.label() == Some("Saving"))
        .expect("busy")
        .1;
    assert!(busy.is_busy() && busy.is_disabled());
}

#[test]
fn icon_buttons_always_carry_their_name_as_a_tooltip() {
    let rt = runtime(BtnProbe::default(), btn_view, (1000.0, 300.0));
    let tree = rt.elements();
    let help = tree
        .iter()
        .find(|e| e.path.ends_with("i-refresh"))
        .and_then(|e| e.help.clone());
    assert_eq!(help.as_deref(), Some("Refresh devices"));
}

#[derive(Default)]
struct ToggleProbe {
    on: bool,
}

fn toggle_view(s: &ToggleProbe, cx: &mut Cx<ToggleProbe>) -> El {
    cx.focus_ring(FOCUS_RING_WIDTH, FOCUS_RING_OFFSET, focus_ring_color());
    row()
        .w_full()
        .h_full()
        .fill(BG)
        .padding(24.0)
        .gap(8.0)
        .child(
            IconBtn::quiet("tg-icon", "Mute", crate::icons::icon_mic(16.0, FG))
                .checked_icon(crate::icons::icon_mic_off(16.0, FG).key("tg-icon-twin"))
                .checked(s.on)
                .on_press(|st: &mut ToggleProbe| st.on = !st.on),
        )
        .child(
            IconBtn::plain(
                "tg-state-only",
                "Favorite",
                crate::icons::icon_star(16.0, warn()),
            )
            .checked(s.on)
            .build(),
        )
        .child(
            Btn::quiet("tg-quiet-state-only", "Saved")
                .icon(crate::icons::icon_check(16.0, good()).key("tg-saved-glyph"))
                .checked(s.on)
                .build(),
        )
        .child(
            Btn::quiet("tg-btn", "Pinned")
                .icon(crate::icons::icon_pin(16.0, FG))
                .checked(s.on)
                .build(),
        )
        .child(
            IconBtn::quiet("tg-broadcast", "Camera", crate::icons::icon_video(16.0, FG))
                .checked_icon(crate::icons::icon_video_filled(16.0, FG).key("tg-broadcast-twin"))
                .broadcast_look()
                .checked(s.on)
                .build(),
        )
        .child(
            IconBtn::destructive(
                "tg-danger",
                "Silenced",
                crate::icons::icon_mic_off(16.0, bad()).key("tg-danger-glyph"),
            )
            .checked(s.on)
            .build(),
        )
}

#[test]
fn a_checked_quiet_control_draws_selected_with_its_filled_twin() {
    let mut rt = runtime(ToggleProbe::default(), toggle_view, (600.0, 120.0));
    assert_eq!(
        fill_of(&rt, "tg-icon"),
        control_fill(),
        "off is the quiet fill"
    );
    assert_eq!(fill_of(&rt, "tg-btn"), control_fill());
    assert_eq!(fill_of(&rt, "tg-state-only"), TRANSPARENT);
    assert_eq!(fill_of(&rt, "tg-broadcast"), control_fill());
    assert!(
        rt.presented("tg-icon-twin").is_none(),
        "off draws the outline icon"
    );
    let ink_of = |rt: &Runtime<ToggleProbe>, key: &str| {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("{key}"))
            .text_color
    };
    assert_eq!(
        ink_of(&rt, "tg-saved-glyph"),
        Some(good()),
        "a caller's icon color is kept while off"
    );
    let (x, y) = rt.find("tg-icon").expect("toggle");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    let mut t = 1.0;
    settle_at(&mut rt, &mut t);
    assert!(rt.state.on);
    for key in ["tg-icon", "tg-btn", "tg-state-only", "tg-quiet-state-only"] {
        assert_eq!(
            fill_of(&rt, key),
            segment_selected(),
            "{key}: on is the grey selected fill, never white"
        );
    }
    assert_eq!(
        ink_of(&rt, "tg-saved-glyph"),
        Some(FG),
        "an on toggle draws its glyph in full ink"
    );
    assert_eq!(
        ink_of(&rt, "tg-icon-twin"),
        Some(FG),
        "on draws the twin in white on grey"
    );
    assert_eq!(
        fill_of(&rt, "tg-broadcast"),
        FG,
        "a broadcast toggle that is on is white"
    );
    assert_eq!(
        ink_of(&rt, "tg-broadcast-twin"),
        Some(PRIMARY_FG),
        "the glyph turns black on white"
    );
    assert_eq!(
        fill_of(&rt, "tg-danger"),
        control_fill(),
        "a destructive control keeps its own look"
    );
    assert_eq!(ink_of(&rt, "tg-danger-glyph"), Some(bad()));
    let label = rt
        .elements()
        .into_iter()
        .filter(|e| e.role == "text")
        .find(|e| e.text.as_deref() == Some("Pinned"))
        .expect("label");
    assert_eq!(label.text_color, Some(FG));
    let a11y = rt.a11y_json();
    assert!(
        a11y.contains(r##""p":"#0/tg-icon","pr":"true""##),
        "a checked toggle reports pressed: {a11y}"
    );
    rt.pointer_move(x, y);
    settle_at(&mut rt, &mut t);
    let hovered = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("tg-icon"))
        .expect("toggle");
    assert!(hovered.hover > 0.5, "an on control still answers hover");
    rt.pointer_move(590.0, 110.0);
    let focused_on = |rt: &Runtime<ToggleProbe>| {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("tg-icon"))
            .expect("toggle")
    };
    for _ in 0..8 {
        let now = focused_on(&rt);
        if now.focused && now.focus_visible {
            break;
        }
        rt.key(KeyEvent {
            key: Key::Tab,
            mods: Mods::default(),
        });
        settle_at(&mut rt, &mut t);
    }
    let focused = focused_on(&rt);
    assert!(
        focused.focused && focused.focus_visible,
        "keyboard focus shows its ring"
    );
    assert_eq!(
        focused.fill,
        segment_selected(),
        "focus keeps the selected fill"
    );
}

const GROUNDS: [Ground; 4] = [Ground::Void, Ground::Raised, Ground::Art, Ground::Glass];

struct GroundProbe {
    ground: Ground,
    under: Color,
}

fn ground_toggles(s: &GroundProbe, cx: &mut Cx<GroundProbe>) -> El {
    cx.focus_ring(FOCUS_RING_WIDTH, FOCUS_RING_OFFSET, focus_ring_color());
    let ground = s.ground;
    let icon = |kind: BtnKind, key: &str| {
        IconBtn::new(
            kind,
            key.to_string(),
            "Favorite",
            icon_heart_outline(16.0, FG),
        )
        .checked_icon(icon_heart(16.0, FG))
        .ground(ground)
    };
    let word = |kind: BtnKind, key: &str| {
        Btn::new(kind, key.to_string(), "Following")
            .icon(icon_heart_outline(16.0, FG))
            .checked_icon(icon_heart(16.0, FG))
            .ground(ground)
    };
    let (quiet, plain) = (BtnKind::Quiet, BtnKind::Plain);
    col()
        .w_full()
        .h_full()
        .fill(s.under)
        .padding(24.0)
        .gap(16.0)
        .child(
            row()
                .gap(12.0)
                .child(icon(quiet, "gt-quiet-icon-rest").build())
                .child(icon(quiet, "gt-quiet-icon-off").checked(false).build())
                .child(icon(quiet, "gt-quiet-icon-on").checked(true).build())
                .child(icon(plain, "gt-plain-icon-rest").build())
                .child(icon(plain, "gt-plain-icon-off").checked(false).build())
                .child(icon(plain, "gt-plain-icon-on").checked(true).build()),
        )
        .child(
            row()
                .gap(12.0)
                .child(word(quiet, "gt-quiet-word-rest").build())
                .child(word(quiet, "gt-quiet-word-off").checked(false).build())
                .child(word(quiet, "gt-quiet-word-on").checked(true).build())
                .child(word(plain, "gt-plain-word-rest").build())
                .child(word(plain, "gt-plain-word-off").checked(false).build())
                .child(word(plain, "gt-plain-word-on").checked(true).build()),
        )
        .child(
            row()
                .gap(12.0)
                .child(icon(quiet, "gt-busy-on").checked(true).busy(true).build())
                .child(
                    icon(quiet, "gt-disabled-on")
                        .checked(true)
                        .disabled(true)
                        .build(),
                )
                .child(
                    icon(quiet, "gt-broadcast-on")
                        .broadcast_look()
                        .checked(true)
                        .build(),
                ),
        )
}

fn element<S: 'static>(rt: &Runtime<S>, key: &str) -> rune::ElementInfo {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing element {key}"))
}

#[test]
fn a_checked_toggle_fills_grey_on_every_ground_and_an_unchecked_one_does_not() {
    for ground in GROUNDS {
        let probe = GroundProbe { ground, under: BG };
        let mut rt = runtime(probe, ground_toggles, (900.0, 220.0));
        let grey = ground.selected_fill();
        if matches!(ground, Ground::Void | Ground::Raised) {
            assert_eq!(grey, segment_selected(), "{ground:?}");
        }
        for face in ["icon", "word"] {
            for kind in ["quiet", "plain"] {
                let at = |state: &str| format!("gt-{kind}-{face}-{state}");
                let rest = element(&rt, &at("rest")).fill;
                let off = element(&rt, &at("off")).fill;
                let on = element(&rt, &at("on")).fill;
                assert_eq!(off, rest, "{ground:?} {kind} {face}: off looks like today");
                let today = match (kind, ground) {
                    ("plain", _) | (_, Ground::Art) => TRANSPARENT,
                    _ => ground.control_fill(),
                };
                assert_eq!(off, today, "{ground:?} {kind} {face}");
                assert_eq!(on, grey, "{ground:?} {kind} {face}: on is grey");
                assert_ne!(on, off, "{ground:?} {kind} {face}");
                assert_ne!(on, FG, "{ground:?} {kind} {face}: on is never white");
            }
        }
        assert_eq!(
            glass_draws(&rt),
            if ground.is_art() { 4 } else { 0 },
            "{ground:?}: only resting quiet controls over art blur"
        );
        assert_eq!(element(&rt, "gt-busy-on").fill, grey, "{ground:?} busy");
        let disabled = element(&rt, "gt-disabled-on");
        assert_eq!(disabled.fill, grey, "{ground:?} disabled");
        assert!(
            (disabled.opacity - DISABLED_ALPHA).abs() < 0.01,
            "{ground:?}: a disabled toggle dims"
        );
        assert_eq!(element(&rt, "gt-broadcast-on").fill, FG, "{ground:?}");
        let mut t = 1.0;
        let (x, y) = rt.find("gt-plain-icon-on").expect("toggle");
        rt.pointer_move(x, y);
        settle_at(&mut rt, &mut t);
        let hovered = element(&rt, "gt-plain-icon-on");
        assert!(hovered.hover > 0.5, "{ground:?}: on still answers hover");
        assert_eq!(
            hovered.fill, grey,
            "{ground:?}: hover is a layer on the grey"
        );
        rt.pointer_down(x, y);
        settle_at(&mut rt, &mut t);
        let pressed = element(&rt, "gt-plain-icon-on");
        assert!(pressed.press > 0.5, "{ground:?}: on still answers a press");
        assert_eq!(
            pressed.fill, grey,
            "{ground:?}: press is a layer on the grey"
        );
        rt.pointer_up(x, y);
        rt.update(|_, tx| tx.focus("gt-plain-icon-on", true));
        settle_at(&mut rt, &mut t);
        let focused = element(&rt, "gt-plain-icon-on");
        assert!(
            focused.focused && focused.focus_visible,
            "{ground:?}: the ring shows"
        );
        assert_eq!(focused.fill, grey, "{ground:?}: focus keeps the grey");
    }
}

#[derive(Clone, Copy, Debug)]
enum Beneath {
    Void,
    Raised,
    Art,
    Smoke,
    Bar,
}

const BENEATH: [(Beneath, Ground); 5] = [
    (Beneath::Void, Ground::Void),
    (Beneath::Raised, Ground::Raised),
    (Beneath::Art, Ground::Art),
    (Beneath::Smoke, Ground::Glass),
    (Beneath::Bar, Ground::Glass),
];

type Paint = Box<dyn Fn([f32; 3]) -> [f32; 3]>;

struct ToggleStack {
    off: Paint,
    on: [(&'static str, Paint); 3],
}

fn toggle_stack(beneath: Beneath, ground: Ground) -> ToggleStack {
    let under = move || -> Box<dyn Fn([f32; 3]) -> [f32; 3]> {
        match beneath {
            Beneath::Void => Box::new(|_| encoded(BG)),
            Beneath::Raised => Box::new(|_| encoded(raised())),
            Beneath::Art => Box::new(|b| b),
            Beneath::Smoke => {
                let r = recipe(Material::Smoke, Ground::Void);
                Box::new(move |b| r.through(b))
            }
            Beneath::Bar => {
                let r = recipe(Material::Bar, Ground::Art);
                Box::new(move |b| r.through(b))
            }
        }
    };
    let off: Box<dyn Fn([f32; 3]) -> [f32; 3]> = match beneath {
        Beneath::Art => {
            let r = recipe(Material::Control, Ground::Art);
            Box::new(move |b| r.through(b))
        }
        _ => {
            let u = under();
            Box::new(move |b| over(ground.control_fill(), u(b)))
        }
    };
    let layered = |tops: Vec<Color>| -> Box<dyn Fn([f32; 3]) -> [f32; 3]> {
        let u = under();
        Box::new(move |b| {
            tops.iter()
                .fold(over(ground.selected_fill(), u(b)), |fill, &top| {
                    over(top, fill)
                })
        })
    };
    ToggleStack {
        off,
        on: [
            ("rest", layered(vec![])),
            ("hover", layered(vec![ground.selected_hover()])),
            (
                "pressed",
                layered(vec![ground.selected_hover(), ground.selected_pressed()]),
            ),
        ],
    }
}

#[test]
fn an_on_toggle_reads_on_every_ground_and_stands_apart_from_an_off_one() {
    let mut failures = Vec::new();
    for (beneath, ground) in BENEATH {
        let stack = toggle_stack(beneath, ground);
        let mut ink = [f32::MAX; 3];
        let mut apart = f32::MAX;
        for backdrop in worst_backdrops() {
            for (i, (state, floor)) in stack.on.iter().enumerate() {
                let c = contrast(encoded(FG), floor(backdrop));
                ink[i] = ink[i].min(c);
                if c < 4.5 {
                    failures.push(format!(
                        "{beneath:?} {state} over {backdrop:?}: words and icon at {c:.2}:1"
                    ));
                }
            }
            let (on, off) = (stack.on[0].1(backdrop), (stack.off)(backdrop));
            let c = contrast(on, off);
            apart = apart.min(c);
            if luminance(on) <= luminance(off) || c < 1.1 {
                failures.push(format!(
                    "{beneath:?} over {backdrop:?}: on {on:.0?} does not stand above off {off:.0?}"
                ));
            }
        }
        println!(
            "toggle on {beneath:?} ({ground:?}): ink rest {:.2} hover {:.2} pressed {:.2}, on:off at least {apart:.2}",
            ink[0], ink[1], ink[2]
        );
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

fn toggle_proof_view(s: &(Beneath, Color), cx: &mut Cx<(Beneath, Color)>) -> El {
    cx.focus_ring(FOCUS_RING_WIDTH, FOCUS_RING_OFFSET, focus_ring_color());
    let (beneath, under) = *s;
    let ground = BENEATH
        .iter()
        .find(|(b, _)| std::mem::discriminant(b) == std::mem::discriminant(&beneath))
        .expect("beneath")
        .1;
    let pair = row()
        .gap(12.0)
        .padding(12.0)
        .child(
            IconBtn::quiet("tp-icon", "Favorite", icon_heart_outline(16.0, FG))
                .checked_icon(icon_heart(16.0, FG).key("tp-glyph"))
                .ground(ground)
                .checked(true)
                .build(),
        )
        .child(
            Btn::quiet("tp-word", "Following")
                .ground(ground)
                .checked(true)
                .build(),
        );
    let pair = match beneath {
        Beneath::Void | Beneath::Art => pair,
        Beneath::Raised => pair.fill(raised()),
        Beneath::Smoke => material(pair, Material::Smoke, Ground::Void),
        Beneath::Bar => material(pair, Material::Bar, Ground::Art),
    };
    col()
        .w_full()
        .h_full()
        .fill(under)
        .padding(24.0)
        .items_start()
        .child(pair)
}

#[test]
fn rendered_toggles_that_are_on_keep_words_at_4_5_and_icons_at_3() {
    let mut proof = Proof::new();
    for (beneath, _) in BENEATH {
        let backdrops: &[Color] = match beneath {
            Beneath::Void => &[BG],
            Beneath::Raised => &[BG],
            _ => &[
                Color::WHITE,
                BG,
                srgb(128, 128, 128, 1.0),
                srgb(200, 80, 40, 1.0),
            ],
        };
        let mut worst = [f32::MAX; 2];
        for &under in backdrops {
            for state in ["rest", "hover", "pressed"] {
                let mut rt = runtime((beneath, under), toggle_proof_view, (320.0, 120.0));
                let mut t = 1.0;
                let mut marks = Vec::new();
                for key in ["tp-icon", "tp-word"] {
                    let (x, y) = rt.find(key).expect("toggle");
                    if state != "rest" {
                        rt.pointer_move(x, y);
                    }
                    if state == "pressed" {
                        rt.pointer_down(x, y);
                    }
                    settle_at(&mut rt, &mut t);
                    if key == "tp-icon" {
                        let glyph = rect(&rt, "tp-glyph");
                        marks.push(
                            proof
                                .mark_contrast(&mut rt, (320, 120), glyph, FG)
                                .expect("glyph pixels")
                                .0,
                        );
                    } else {
                        marks.extend(
                            proof
                                .text_contrasts(&mut rt, (320, 120), 0.0)
                                .iter()
                                .map(|c| c.ratio),
                        );
                    }
                    rt.pointer_up(x, y);
                    rt.pointer_move(-10.0, -10.0);
                    settle_at(&mut rt, &mut t);
                }
                let [icon, words] = marks[..] else {
                    panic!("{beneath:?} {state}: measured {marks:?}");
                };
                assert!(
                    icon >= 3.0,
                    "{beneath:?} {state} over {under:?}: icon {icon:.2}"
                );
                assert!(
                    words >= 4.5,
                    "{beneath:?} {state} over {under:?}: words {words:.2}"
                );
                worst = [worst[0].min(icon), worst[1].min(words)];
            }
        }
        println!(
            "rendered toggle on {beneath:?}: icon at least {:.2}, words at least {:.2}",
            worst[0], worst[1]
        );
    }
}

#[test]
fn gallery_shows_off_on_and_broadcast_toggles_on_both_grounds() {
    for (ground, kit) in [
        (GalleryGround::Void, Ground::Void),
        (GalleryGround::Art, Ground::Art),
    ] {
        let rt = gallery_runtime(ground, (1920, 1720));
        let off = element(&rt, "g-toggle-off").fill;
        for key in ["g-toggle-on", "g-toggle-word-on"] {
            assert_eq!(
                element(&rt, key).fill,
                kit.selected_fill(),
                "{ground:?} {key}"
            );
        }
        assert_eq!(off, element(&rt, "g-toggle-word-off").fill, "{ground:?}");
        assert_ne!(off, kit.selected_fill(), "{ground:?}");
        assert_eq!(element(&rt, "g-toggle-broadcast").fill, FG, "{ground:?}");
        let row = rect(&rt, "g-toggles");
        let at = |key: &str| rect(&rt, key);
        for key in ["g-toggle-off", "g-toggle-on", "g-toggle-broadcast"] {
            assert!(
                (at(key)[1] - at("g-toggle-off")[1]).abs() < 0.5,
                "{ground:?} {key} sits beside the others: {row:?}"
            );
        }
    }
}

#[derive(Default)]
struct ChipProbe {
    picked: usize,
}

fn chip_view(s: &ChipProbe, _: &mut Cx<ChipProbe>) -> El {
    col()
        .w_full()
        .h_full()
        .fill(BG)
        .padding(24.0)
        .child(chip_row([
            Chip::new("c-0", "All", s.picked == 0).on_press(|st: &mut ChipProbe| st.picked = 0),
            Chip::new("c-1", "Installed", s.picked == 1)
                .count("21")
                .on_press(|st: &mut ChipProbe| st.picked = 1),
            Chip::new("c-2", "Locked", false)
                .disabled(true)
                .on_press(|st: &mut ChipProbe| st.picked = 2),
        ]))
}

#[test]
fn active_chip_is_white_and_others_take_the_control_fill() {
    let mut rt = runtime(ChipProbe::default(), chip_view, (600.0, 120.0));
    assert_eq!(fill_of(&rt, "c-0"), FG);
    assert_eq!(fill_of(&rt, "c-1"), control_fill());
    assert_eq!(rect(&rt, "c-1")[3], CONTROL_H);
    let (x, y) = rt.find("c-1").expect("c-1");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0);
    assert_eq!(rt.state.picked, 1);
    assert!(has_a11y(&rt, "Installed 21", "Tab"));
    let (x, y) = rt.find("c-2").expect("c-2");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.1);
    assert_eq!(rt.state.picked, 1, "a disabled chip never fires");
}

fn rows_view(_: &(), _: &mut Cx<()>) -> El {
    let long = "Automatically synchronize spatial audio equalization profiles across every connected USB DAC and wireless headset";
    col().w_full().h_full().fill(BG).padding(24.0).child(
        el().w(460.0)
            .child(
                list_section(
                    Some("Audio devices"),
                    Some(Btn::quiet("rs-action", "Rescan").build()),
                    vec![
                        ListRow::new("Short row")
                            .key("row-short")
                            .control(Btn::quiet("ctrl-short", "Test").build())
                            .build(),
                        ListRow::new(long)
                            .key("row-long")
                            .detail(Some(
                                "Exo reapplies the profile without interrupting audio.",
                            ))
                            .control(Btn::primary("ctrl-apply", "Apply").build())
                            .build(),
                        ListRow::new("Polling rate")
                            .key("row-changed")
                            .changed(Some("Changed from 1000 Hz"))
                            .control(Switch::new("ctrl-sw", "Polling", true).build())
                            .build(),
                    ],
                )
                .key("rows-card"),
            )
            .child(row().child(Btn::primary("ref-apply", "Apply").build())),
    )
}

#[test]
fn rows_are_open_with_a_hairline_below_and_controls_keep_their_place() {
    let rt = runtime((), rows_view, (800.0, 600.0));
    let card = rect(&rt, "rows-card");
    let short = rect(&rt, "row-short");
    assert!(short[3] >= ROW_MIN_H - 0.5, "{short:?}");
    let ctrl = rect(&rt, "ctrl-short");
    assert!(((ctrl[0] + ctrl[2]) - (card[0] + card[2])).abs() <= 1.0);
    let long = rect(&rt, "row-long");
    assert!(long[3] > ROW_MIN_H + 16.0, "long title wraps: {long:?}");
    let label = rect(&rt, "row-long-label");
    let apply = rect(&rt, "ctrl-apply");
    assert!(label[0] + label[2] <= apply[0] - ROW_GAP + 1.0);
    let sub = rect(&rt, "row-long-sub");
    assert!(
        sub[0] + sub[2] <= apply[0] - ROW_GAP + 1.0,
        "the detail never runs under the control: {sub:?} {apply:?}"
    );
    let reference = rect(&rt, "ref-apply");
    assert!(
        (apply[2] - reference[2]).abs() <= 0.5,
        "a row's control keeps its natural width: {apply:?} vs {reference:?}"
    );
    assert!(((apply[0] + apply[2]) - (card[0] + card[2])).abs() <= 1.0);
    let hairline_below = rt.instances.iter().any(|i| {
        (i.rect[1] - (short[1] + short[3] - 1.0)).abs() <= 1.0
            && i.rect[3] <= 1.01
            && (i.fill[3] - hairline().a).abs() < 0.02
    });
    assert!(hairline_below, "row draws a 7% hairline below itself");
    assert!(rt.presented("row-changed-sub").is_some());
}

fn page_view(_: &(), _: &mut Cx<()>) -> El {
    page_frame("Storage")
        .key("pf")
        .title_key("pf-title")
        .action(Btn::quiet("pf-scan", "Scan").build())
        .action(Btn::primary("pf-clean", "Clean").build())
        .children((0..30).map(|i| {
            ListRow::new(format!("Drive {i}"))
                .key(format!("pf-row-{i}"))
                .build()
        }))
        .build()
}

#[test]
fn page_header_starts_at_88_and_turns_to_glass_when_content_scrolls_under() {
    let mut rt = runtime((), page_view, (1280.0, 800.0));
    let title = rect(&rt, "pf-title");
    assert!((title[0] - PAGE_X).abs() <= 0.5, "{title:?}");
    assert!(
        (title[1] - PAGE_TOP).abs() <= 3.0,
        "title top at 88: {title:?}"
    );
    let clean = rect(&rt, "pf-clean");
    assert!(((clean[0] + clean[2]) - (1280.0 - PAGE_X)).abs() <= 1.0);
    let glass_at_rest = rt.presented("pf-header-glass").map(|p| p.1).unwrap_or(0.0);
    assert!(glass_at_rest < 0.01, "no glass at rest: {glass_at_rest}");

    let mut t = 1.0;
    let (x, y) = (640.0, 500.0);
    rt.pointer_move(x, y);
    for _ in 0..20 {
        rt.wheel(x, y, -120.0);
        settle_at(&mut rt, &mut t);
    }
    rt.settle_all();
    settle_at(&mut rt, &mut t);
    let glass = rt.presented("pf-header-glass").expect("glass").1;
    assert!(glass > 0.95, "glass shows once rows scroll under: {glass}");
    let header = rect(&rt, "pf-header");
    assert!(
        (header[1] - TOP_BAR_H).abs() <= 1.0,
        "header holds under the top bar: {header:?}"
    );
    let compact = rect(&rt, "pf-title");
    let ratio = compact[3] / title[3];
    assert!(
        (ratio - 22.0 / 30.0).abs() < 0.05,
        "title is laid out at 22 once scrolled: {title:?} -> {compact:?}"
    );
    let scale = rt.presented_pose("pf-title").expect("title").scale();
    assert!(
        (scale - 1.0).abs() < 0.01,
        "the compact title is laid out, not scaled: {scale}"
    );
}

#[derive(Default)]
struct SwitchProbe {
    on: bool,
    disabled_hits: usize,
}

fn switch_view(s: &SwitchProbe, _: &mut Cx<SwitchProbe>) -> El {
    col()
        .w_full()
        .h_full()
        .fill(BG)
        .padding(24.0)
        .gap(12.0)
        .child(Switch::new("sw", "Standard", s.on).on_press(|st: &mut SwitchProbe| st.on = !st.on))
        .child(
            Switch::new("sw-dis", "Locked", true)
                .disabled(true)
                .on_press(|st: &mut SwitchProbe| st.disabled_hits += 1),
        )
        .child(
            Switch::new("sw-cmp", "Compact", false)
                .compact()
                .on_press(|st: &mut SwitchProbe| st.on = !st.on),
        )
}

#[test]
fn switch_is_44_by_26_and_disabled_never_fires() {
    let mut rt = runtime(SwitchProbe::default(), switch_view, (400.0, 200.0));
    let r = rect(&rt, "sw");
    assert_eq!((r[2], r[3]), (SWITCH_W, SWITCH_H));
    assert!(
        rect(&rt, "sw-cmp")[3] >= 24.0,
        "a compact switch keeps a 24 px hit"
    );
    let (x, y) = rt.find("sw").expect("sw");
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.frame(1.0);
    assert!(rt.presented_pose("sw").expect("pose").scale() < 1.0);
    rt.pointer_up(x, y);
    rt.frame(1.05);
    assert!(rt.state.on);
    let d = rect(&rt, "sw-dis");
    rt.pointer_move(d[0] + 4.0, d[1] + 4.0);
    rt.pointer_down(d[0] + 4.0, d[1] + 4.0);
    rt.frame(1.1);
    let scale = rt.presented_pose("sw-dis").expect("pose").scale();
    assert!(
        (scale - 1.0).abs() < 1e-4,
        "a disabled switch never scales: {scale}"
    );
    rt.pointer_up(d[0] + 4.0, d[1] + 4.0);
    rt.frame(1.15);
    assert_eq!(rt.state.disabled_hits, 0);
    let tree = rt.accessibility_tree();
    let node = |name: &str| {
        tree.nodes
            .iter()
            .find(|(_, n)| n.label() == Some(name) && format!("{:?}", n.role()) == "Switch")
            .map(|(_, n)| n.clone())
            .unwrap_or_else(|| panic!("switch {name}"))
    };
    assert_eq!(format!("{:?}", node("Standard").toggled()), "Some(True)");
    assert!(!node("Standard").is_disabled());
    assert!(node("Locked").is_disabled());
}

fn room_menu_entries(n: usize) -> Vec<MenuEntry<usize>> {
    let mut entries = vec![MenuEntry::item(
        MenuItem::new("rm-sub", "More").submenu(
            (0..n)
                .map(|i| MenuEntry::item(MenuItem::new(format!("rs-{i}"), format!("Sub {i}"))))
                .collect(),
        ),
    )];
    for i in 0..n {
        if i % 5 == 4 {
            entries.push(MenuEntry::Separator);
        }
        entries.push(MenuEntry::item(MenuItem::new(
            format!("rm-{i}"),
            format!("Item {i}"),
        )));
    }
    entries
}

fn room_menu_view(n: &usize, _: &mut Cx<usize>) -> El {
    let _room = crate::menu::MenuRoomScope::enter(48.0, 652.0);
    el().w_full()
        .h_full()
        .fill(BG)
        .key("room-row")
        .child(
            el().key("room-anchor")
                .absolute(600.0, 560.0)
                .size(10.0, 10.0),
        )
        .children(context_menu_layers(ContextMenuSpec {
            id: "room".into(),
            anchor: MenuAnchor::Point(600.0, 560.0),
            width: 220.0,
            open_submenu: Some(0),
            return_focus: None,
            gamepad_focus: false,
            entries: room_menu_entries(*n),
            on_dismiss: Rc::new(|_: &mut usize, _| {}),
            on_submenu: Rc::new(|_: &mut usize, _, _| {}),
        }))
}

#[test]
fn menu_height_is_exact_and_a_room_scope_keeps_menus_and_submenus_inside_it() {
    for n in [4usize, 9, 30] {
        let rt = runtime(n, room_menu_view, (1040.0, 660.0));
        let (menu, _) = rt.presented("room-menu").expect("menu");
        let entries = room_menu_entries(n);
        let want = crate::menu::menu_height(&entries);
        if want <= 652.0 - 48.0 {
            assert!(
                (menu[3] - want).abs() <= 0.5,
                "{n} entries: estimated {want}, laid out {}",
                menu[3]
            );
        }
        for key in ["room-menu", "room-submenu"] {
            let (r, _) = rt.presented(key).unwrap_or_else(|| panic!("{key}"));
            assert!(
                r[1] >= 48.0 - 0.5 && r[1] + r[3] <= 652.0 + 0.5,
                "{n} entries: {key} at {r:?} leaves the room 48..652"
            );
            assert!(r[0] >= 7.5 && r[0] + r[2] <= 1040.0 - 7.5, "{key} at {r:?}");
        }
    }
}

#[derive(Default)]
struct MenuProbe {
    menu_open: bool,
    select_open: bool,
    picked: String,
    trigger_hits: usize,
}

fn menu_view(s: &MenuProbe, cx: &mut Cx<MenuProbe>) -> El {
    cx.focus_ring(FOCUS_RING_WIDTH, FOCUS_RING_OFFSET, focus_ring_color());
    let mut root = col()
        .w_full()
        .h_full()
        .fill(BG)
        .padding(24.0)
        .child(select_trigger(
            SelectTrigger::new("sel", "Display mode", "Borderless").open(s.select_open),
            |st: &mut MenuProbe, _| st.select_open = !st.select_open,
        ))
        .child(select_trigger(
            SelectTrigger::new("sel-scale", "Sort", "Recent"),
            |st: &mut MenuProbe, _| st.trigger_hits += 1,
        ));
    if s.menu_open {
        root = root.children(context_menu_layers(ContextMenuSpec {
            id: "ctx".into(),
            anchor: MenuAnchor::Point(40.0, 120.0),
            width: 200.0,
            open_submenu: None,
            return_focus: None,
            gamepad_focus: false,
            entries: vec![
                MenuEntry::Section("Game".into()),
                MenuEntry::item(
                    MenuItem::new("mi-play", "Play")
                        .icon(icon_play(16.0, FG))
                        .hint("Enter")
                        .on_select(|st: &mut MenuProbe, _| st.picked = "play".into()),
                ),
                MenuEntry::item(MenuItem::new("mi-fav", "Favorite").checked(true)),
                MenuEntry::Separator,
                MenuEntry::item(
                    MenuItem::new("mi-del", "Uninstall")
                        .icon(icon_trash(16.0, bad()))
                        .danger(),
                ),
                MenuEntry::item(MenuItem::new("mi-off", "Unavailable").disabled(true)),
            ],
            on_dismiss: Rc::new(|st: &mut MenuProbe, _| st.menu_open = false),
            on_submenu: Rc::new(|_: &mut MenuProbe, _, _| {}),
        }));
    }
    if s.select_open {
        root = root.children(select_menu_layers(SelectMenuSpec {
            id: "sl".into(),
            trigger_key: "sel".into(),
            selected: "borderless".into(),
            options: vec![
                SelectOption::new("full", "Fullscreen"),
                SelectOption::new("borderless", "Borderless"),
            ],
            width: 184.0,
            align: Align::Start,
            gamepad_focus: false,
            on_select: Rc::new(|st: &mut MenuProbe, v, _| st.picked = v.into()),
            on_dismiss: Rc::new(|st: &mut MenuProbe, _| st.select_open = false),
        }));
    }
    root
}

#[test]
fn menus_are_smoke_with_34_rows_and_keep_their_keyboard_paths() {
    let mut rt = runtime(
        MenuProbe {
            menu_open: true,
            ..MenuProbe::default()
        },
        menu_view,
        (800.0, 500.0),
    );
    for k in ["mi-play", "mi-fav", "mi-del", "mi-off"] {
        assert_eq!(rect(&rt, k)[3], MENU_ROW_H, "{k}");
    }
    assert_eq!(glass_draws(&rt), 1, "the menu is one Smoke surface");
    let frame = rt.liquid_glass_frame();
    assert!((frame.shapes[0].tint[3] - smoke_tint().a).abs() < 1e-3);
    let tree = rt.accessibility_tree();
    let fav = &tree
        .nodes
        .iter()
        .find(|(_, n)| n.label() == Some("Favorite"))
        .expect("fav")
        .1;
    assert_eq!(format!("{:?}", fav.toggled()), "Some(True)");
    let mut t = 1.0;
    let off = rect(&rt, "mi-off");
    rt.pointer_down(off[0] + off[2] * 0.5, off[1] + off[3] * 0.5);
    rt.pointer_up(off[0] + off[2] * 0.5, off[1] + off[3] * 0.5);
    settle_at(&mut rt, &mut t);
    assert!(rt.state.picked.is_empty(), "a disabled row never fires");
    let before = rt.instances.len();
    rt.update(|_, tx| tx.focus("mi-play", true));
    settle_at(&mut rt, &mut t);
    assert!(
        rt.instances.len() > before,
        "keyboard focus draws a visible row fill"
    );
    rt.key(KeyEvent {
        key: Key::Enter,
        mods: Mods::default(),
    });
    settle_at(&mut rt, &mut t);
    assert_eq!(rt.state.picked, "play");
    assert!(!rt.state.menu_open);

    let (kx, ky) = rt.find("sel-scale").expect("sel-scale");
    rt.pointer_move(kx, ky);
    rt.pointer_down(kx, ky);
    t += 0.5;
    rt.frame(t);
    assert!(
        rt.presented_pose("sel-scale").expect("pose").scale() < 1.0,
        "the select trigger presses in"
    );
    rt.pointer_up(kx, ky);
    settle_at(&mut rt, &mut t);
    assert_eq!(rt.state.trigger_hits, 1);
    let (sx, sy) = rt.find("sel").expect("sel");
    rt.pointer_down(sx, sy);
    rt.pointer_up(sx, sy);
    settle_at(&mut rt, &mut t);
    assert!(rt.state.select_open);
    assert_eq!(rect(&rt, "sl-opt-full")[3], MENU_ROW_H);
    assert_eq!(rect(&rt, "sel")[3], CONTROL_H);
    let before = rt.instances.len();
    rt.update(|_, tx| tx.focus("sl-opt-full", true));
    settle_at(&mut rt, &mut t);
    assert!(
        rt.instances.len() > before,
        "keyboard focus on a select option draws a visible indicator"
    );
}

#[derive(Default)]
struct ModalProbe {
    open: bool,
    short: bool,
}

fn modal_view(s: &ModalProbe, cx: &mut Cx<ModalProbe>) -> El {
    cx.focus_ring(FOCUS_RING_WIDTH, FOCUS_RING_OFFSET, focus_ring_color());
    let mut root = el().w_full().h_full().fill(BG).child(
        row()
            .key("top-bar")
            .pin(Some(0.0), Some(0.0), Some(0.0), None)
            .h(TOP_BAR_H),
    );
    if s.open {
        root = root.child(
            modal_host("m", |st: &mut ModalProbe| st.open = false)
                .title("Long dialog")
                .width(560.0)
                .children((0..if s.short { 2 } else { 40 }).map(|i| {
                    el().key(format!("m-row-{i}"))
                        .w_full()
                        .h(44.0)
                        .child(text(format!("Item {i}")).font(type_body()).color(FG))
                }))
                .build(),
        );
    }
    root
}

#[test]
fn raised_sheet_clamps_inside_the_window_and_closes_on_escape() {
    let mut rt = runtime(ModalProbe::default(), modal_view, (1280.0, 800.0));
    rt.update(|s, _| s.open = true);
    settle(&mut rt);
    let card = rect(&rt, "m");
    assert!(
        card[1] >= TOP_BAR_H && card[1] + card[3] <= 800.0,
        "{card:?}"
    );
    assert_eq!(glass_draws(&rt), 0, "a raised sheet never blurs");
    assert_eq!(fill_of(&rt, "m"), raised());
    assert!(has_a11y(&rt, "Long dialog", "Dialog"));
    let elements = rt.elements();
    let mut up = elements.iter().position(|e| e.focused);
    let mut inside = false;
    while let Some(i) = up {
        inside |= elements[i].key.as_deref() == Some("m");
        up = elements[i].parent;
    }
    assert!(inside, "opening the sheet moves focus into it");
    rt.key(KeyEvent {
        key: Key::Escape,
        mods: Mods::default(),
    });
    settle(&mut rt);
    assert!(!rt.state.open);
    rt.update(|s, _| {
        s.open = true;
        s.short = true;
    });
    settle(&mut rt);
    let short = rect(&rt, "m");
    assert!(
        short[3] < 360.0,
        "a short sheet keeps its natural height: {short:?}"
    );
}

#[test]
fn modal_open_and_close_pass_the_motion_gate() {
    use rune::motion_gate::Run;
    for reduce in [false, true] {
        let mut rt = runtime(ModalProbe::default(), modal_view, (1280.0, 800.0));
        rt.set_system_reduced_motion(reduce);
        let mut run = Run::new(rt, 120.0);
        run.idle(0.5);
        run.step();
        run.act("open", |r| r.update(|s, _| s.open = true));
        run.play(0.5);
        run.act("close", |r| r.update(|s, _| s.open = false));
        run.play(0.5);
        let pops: Vec<_> = run
            .finish()
            .into_iter()
            .filter(|f| matches!(f.kind, "pop-in" | "pop-out"))
            .collect();
        assert!(pops.is_empty(), "reduce_motion={reduce}: {pops:?}");
    }
}

#[derive(Default)]
struct SearchProbe {
    query: TextEdit,
    submitted: Vec<String>,
}

fn search_view(s: &SearchProbe, _: &mut Cx<SearchProbe>) -> El {
    col()
        .w_full()
        .h_full()
        .fill(BG)
        .padding(24.0)
        .gap(12.0)
        .child(
            search_field("sf", &s.query, "Search your games")
                .width(260.0)
                .on_submit(|st: &mut SearchProbe| st.submitted.push(st.query.text.clone()))
                .on_edit(|st: &mut SearchProbe| &mut st.query)
                .key("sf-box"),
        )
        .child(empty_state(
            "No captures yet",
            Some("Record a clip to see it here."),
            None,
            EmptyTone::Neutral,
            vec![],
        ))
}

#[test]
fn search_pill_is_34_high_submits_and_clears() {
    let mut rt = runtime(
        SearchProbe {
            query: TextEdit::new("Hades"),
            submitted: Vec::new(),
        },
        search_view,
        (600.0, 400.0),
    );
    assert_eq!(rect(&rt, "sf-box")[3], CONTROL_H);
    rt.update(|_, tx| tx.focus("sf", true));
    settle(&mut rt);
    rt.key(KeyEvent {
        key: Key::Enter,
        mods: Mods::default(),
    });
    settle(&mut rt);
    assert_eq!(rt.state.submitted, vec!["Hades"]);
    let clear = rect(&rt, "sf-clear");
    rt.pointer_down(clear[0] + clear[2] * 0.5, clear[1] + clear[3] * 0.5);
    rt.pointer_up(clear[0] + clear[2] * 0.5, clear[1] + clear[3] * 0.5);
    settle(&mut rt);
    assert!(rt.state.query.text.is_empty());
}

#[test]
fn a_focused_empty_search_field_draws_no_placeholder_under_the_caret() {
    let size = (600u32, 400u32);
    let mut rt = runtime(
        SearchProbe {
            query: TextEdit::new(""),
            submitted: Vec::new(),
        },
        search_view,
        (600.0, 400.0),
    );
    let mut proof = Proof::new();
    let bx = rect(&rt, "sf-box");
    let ink = |px: &[u8]| -> usize {
        let x0 = (bx[0] + 50.0) as u32;
        let x1 = (bx[0] + bx[2] - 14.0) as u32;
        let y0 = (bx[1] + 9.0) as u32;
        let y1 = (bx[1] + bx[3] - 9.0) as u32;
        (y0..y1)
            .map(|y| {
                (x0..x1)
                    .filter(|&x| crate::proof::pixel(px, size.0, x, y)[1] > 70)
                    .count()
            })
            .sum()
    };
    let idle = proof.render(&mut rt, size);
    let idle_ink = ink(&idle);
    rt.update(|_, tx| tx.focus("sf", true));
    settle(&mut rt);
    let focused = proof.render(&mut rt, size);
    let focused_ink = ink(&focused);
    assert!(
        idle_ink > 30,
        "an idle field shows its placeholder: {idle_ink} ink pixels"
    );
    assert!(
        focused_ink < 12,
        "a focused empty field must not paint its placeholder under the caret: {focused_ink} ink pixels"
    );
}

fn luminance(c: [f32; 3]) -> f32 {
    let lin = |v: f32| {
        let s = v / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])
}

fn contrast(a: [f32; 3], b: [f32; 3]) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

fn encoded(c: Color) -> [f32; 3] {
    [c.r, c.g, c.b].map(|v| rune::color::srgb_encode(v) * 255.0)
}

fn over(c: Color, under: [f32; 3]) -> [f32; 3] {
    let fg = encoded(c);
    std::array::from_fn(|i| c.a * fg[i] + (1.0 - c.a) * under[i])
}

#[derive(Clone, Copy, Debug)]
struct GlassRecipe {
    tone: [f32; 4],
    tint: [f32; 4],
}

fn recipe_view(s: &(Material, Ground), _: &mut Cx<(Material, Ground)>) -> El {
    el().w_full()
        .h_full()
        .fill(BG)
        .child(material(el().size(120.0, 60.0), s.0, s.1))
}

fn recipe(m: Material, ground: Ground) -> GlassRecipe {
    let rt = runtime((m, ground), recipe_view, (200.0, 120.0));
    let sh = rt.liquid_glass_frame().shapes[0];
    GlassRecipe {
        tone: sh.tone,
        tint: sh.tint,
    }
}

impl GlassRecipe {
    fn through(self, backdrop: [f32; 3]) -> [f32; 3] {
        let [k, q, sat, _] = self.tone;
        let c = backdrop.map(|v| ((v / 255.0) * k - 0.5) * q + 0.5);
        let l = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        let c = c.map(|v| (l + (v - l) * sat).clamp(0.0, 1.0));
        std::array::from_fn(|i| (c[i] * (1.0 - self.tint[3]) + self.tint[i]) * 255.0)
    }
}

fn worst_backdrops() -> Vec<[f32; 3]> {
    let mut out = vec![[255.0; 3], encoded(BG), [0.0; 3]];
    let steps = [0.0, 64.0, 128.0, 191.0, 255.0];
    for r in steps {
        for g in steps {
            for b in steps {
                out.push([r, g, b]);
            }
        }
    }
    out
}

struct Surface {
    name: &'static str,
    floor: Box<dyn Fn([f32; 3]) -> [f32; 3]>,
    levels: Vec<(&'static str, Color)>,
}

fn text_levels() -> [(&'static str, Color); 6] {
    [
        ("primary", FG),
        ("secondary", fg_secondary()),
        ("tertiary", fg_tertiary()),
        ("good", good()),
        ("warn", warn()),
        ("bad", bad()),
    ]
}

fn stage_surfaces() -> Vec<Surface> {
    let smoke = recipe(Material::Smoke, Ground::Void);
    let dialog = recipe(Material::Dialog, Ground::Art);
    let header = recipe(Material::Header, Ground::Art);
    let control = recipe(Material::Control, Ground::Art);
    let bar = recipe(Material::Bar, Ground::Art);
    let all = text_levels().to_vec();
    let primary = vec![("primary", FG)];
    let on_glass = vec![("primary", FG), ("muted", Ground::Glass.muted_ink())];
    let on_bar = vec![
        ("primary", FG),
        ("quiet", fg_quiet()),
        ("glyph", window_glyph_ink()),
        ("detail", Ground::Art.detail_ink()),
    ];
    let on_hovered_bar = vec![("primary", FG), ("quiet", fg_quiet())];
    let on_rows = vec![("primary", FG), ("secondary", fg_secondary())];
    let solid = |c: Color| Box::new(move |_: [f32; 3]| encoded(c)) as Box<dyn Fn(_) -> _>;
    let on = |under: Box<dyn Fn([f32; 3]) -> [f32; 3]>, top: Color| {
        Box::new(move |b: [f32; 3]| over(top, under(b))) as Box<dyn Fn(_) -> _>
    };
    let glass = |r: GlassRecipe| Box::new(move |b: [f32; 3]| r.through(b)) as Box<dyn Fn(_) -> _>;
    vec![
        Surface {
            name: "Void",
            floor: solid(BG),
            levels: all.clone(),
        },
        Surface {
            name: "raised sheet",
            floor: solid(raised()),
            levels: all.clone(),
        },
        Surface {
            name: "control on Void",
            floor: solid(control_fill()),
            levels: vec![
                ("primary", FG),
                ("secondary", fg_secondary()),
                ("tertiary", fg_tertiary()),
            ],
        },
        Surface {
            name: "hovered control on Void",
            floor: on(solid(control_fill()), control_hover()),
            levels: vec![("primary", FG), ("muted", Ground::Void.muted_ink())],
        },
        Surface {
            name: "hovered control on raised",
            floor: on(solid(control_fill_raised()), control_hover()),
            levels: vec![("primary", FG), ("muted", Ground::Raised.muted_ink())],
        },
        Surface {
            name: "Smoke",
            floor: glass(smoke),
            levels: all.clone(),
        },
        Surface {
            name: "Smoke dialog over art",
            floor: glass(dialog),
            levels: all.clone(),
        },
        Surface {
            name: "hovered row in Smoke",
            floor: on(glass(smoke), hover_fill()),
            levels: on_rows.clone(),
        },
        Surface {
            name: "hovered danger row in Smoke",
            floor: on(glass(smoke), danger_hover_fill()),
            levels: vec![("bad", bad())],
        },
        Surface {
            name: "control on Smoke",
            floor: on(glass(smoke), Ground::Glass.control_fill()),
            levels: on_glass.clone(),
        },
        Surface {
            name: "hovered control on Smoke",
            floor: on(
                on(glass(smoke), Ground::Glass.control_fill()),
                Ground::Glass.control_hover(),
            ),
            levels: on_glass.clone(),
        },
        Surface {
            name: "destructive control on Smoke",
            floor: on(glass(smoke), danger_hover_fill()),
            levels: vec![("bad", bad())],
        },
        Surface {
            name: "hovered destructive control on Smoke",
            floor: on(on(glass(smoke), danger_hover_fill()), primary_hover_fill()),
            levels: vec![("bad", bad())],
        },
        Surface {
            name: "tooltip",
            floor: on(Box::new(|b| b), smoke_still()),
            levels: vec![("primary", FG), ("keycap", fg_tertiary())],
        },
        Surface {
            name: "scroll header glass",
            floor: glass(header),
            levels: vec![
                ("primary", FG),
                ("secondary", fg_secondary()),
                ("tertiary", fg_tertiary()),
            ],
        },
        Surface {
            name: "on-art control",
            floor: glass(control),
            levels: primary.clone(),
        },
        Surface {
            name: "hovered on-art control",
            floor: on(glass(control), on_art_hover()),
            levels: primary.clone(),
        },
        Surface {
            name: "pressed on-art control",
            floor: on(glass(control), on_art_pressed()),
            levels: primary.clone(),
        },
        Surface {
            name: "on-art fill without blur",
            floor: on(Box::new(|b| b), on_art_fill()),
            levels: primary.clone(),
        },
        Surface {
            name: "bar capsule over art",
            floor: glass(bar),
            levels: on_bar,
        },
        Surface {
            name: "hovered bar tab over art",
            floor: on(glass(bar), hover_fill()),
            levels: on_hovered_bar,
        },
    ]
}

#[test]
fn every_text_level_a_surface_carries_reads_at_4_5_over_white_art_and_void() {
    let mut failures = Vec::new();
    for surface in stage_surfaces() {
        for backdrop in worst_backdrops() {
            let floor = (surface.floor)(backdrop);
            for (level, ink) in &surface.levels {
                let c = contrast(encoded(*ink), floor);
                if c < 4.5 {
                    failures.push(format!(
                        "{level} on {} over {backdrop:?} (floor {floor:.0?}): {c:.2}:1",
                        surface.name
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    let white = [255.0; 3];
    for surface in stage_surfaces() {
        let floor = (surface.floor)(white);
        let steps: Vec<f32> = surface
            .levels
            .iter()
            .filter(|(l, _)| matches!(*l, "primary" | "secondary" | "tertiary"))
            .map(|(_, ink)| contrast(encoded(*ink), floor))
            .collect();
        assert!(
            steps.windows(2).all(|w| w[0] > w[1]),
            "levels step down on {}",
            surface.name
        );
    }
    assert!(contrast(encoded(PRIMARY_FG), encoded(FG)) >= 15.0);
    assert!(contrast(encoded(PRIMARY_FG), over(primary_hover_fill(), encoded(FG))) >= 12.0);
    assert!(contrast(encoded(PRIMARY_FG), over(primary_press_fill(), encoded(FG))) >= 10.0);
}

#[test]
fn markdown_and_status_tokens_read_on_their_surfaces() {
    let block = encoded(md_code_block_bg());
    let inline = over(md_code_bg(), encoded(BG));
    assert!(contrast(encoded(md_code_comment()), block) >= 4.5);
    assert!(contrast(encoded(md_code_fg()), block) >= 7.0);
    assert!(contrast(encoded(md_code_fg()), inline) >= 7.0);
    assert!(contrast(encoded(md_code_keyword()), block) >= 7.0);
    assert!(contrast(encoded(md_mention_fg()), over(md_mention_bg(), encoded(BG))) >= 4.5);
    assert!(contrast(encoded(md_link_fg()), encoded(BG)) >= 7.0);
    for (name, c) in [
        ("voice speaking", voice_speaking()),
        ("recording", recording()),
    ] {
        assert!(contrast(encoded(c), encoded(BG)) >= 4.5, "{name}");
    }
}

fn material_over_view(s: &(Material, Ground, Color), _: &mut Cx<(Material, Ground, Color)>) -> El {
    el().w_full().h_full().fill(s.2).child(material(
        el().key("probe").absolute(20.0, 20.0).size(200.0, 120.0),
        s.0,
        s.1,
    ))
}

#[test]
fn glass_recipes_render_their_modelled_colour_on_the_gpu() {
    let mut proof = Proof::new();
    for (m, g) in [
        (Material::Smoke, Ground::Void),
        (Material::Control, Ground::Art),
        (Material::Bar, Ground::Art),
        (Material::Header, Ground::Art),
    ] {
        let model = recipe(m, g);
        for under in [Color::WHITE, BG, srgb(200, 80, 40, 1.0)] {
            let mut rt = Proof::runtime((m, g, under), material_over_view, (240.0, 160.0), 1.0);
            rt.set_glass_policy(EXO_GLASS_POLICY);
            settle(&mut rt);
            let px = proof.render(&mut rt, (240, 160));
            let inside = crate::proof::pixel(&px, 240, 120, 80);
            let want = model.through(encoded(under));
            for c in 0..3 {
                assert!(
                    (f32::from(inside[c]) - want[c]).abs() <= 2.5,
                    "{m:?} over {:?} drew {inside:?}, the model says {want:.1?}",
                    encoded(under)
                );
            }
        }
    }
}

fn gallery_runtime(ground: GalleryGround, size: (u32, u32)) -> Runtime<Gallery> {
    let mut g = Gallery::new(ground);
    g.height = size.1 as f32;
    if ground == GalleryGround::Art {
        g.art = Some(synthetic_art(320, 180));
    }
    g.covers = (0..4).map(|i| Some(synthetic_cover(i))).collect();
    let mut rt = Proof::runtime(g, gallery_view, (size.0 as f32, size.1 as f32), 1.0);
    for i in 0..30 {
        rt.frame(f64::from(i) / 60.0);
        rt.settle_all();
    }
    rt
}

fn synthetic_art(w: u32, h: u32) -> rune::Pixels {
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let tx = x as f32 / w as f32;
            let ty = y as f32 / h as f32;
            let i = ((y * w + x) * 4) as usize;
            rgba[i] = (210.0 - 80.0 * ty + 30.0 * tx) as u8;
            rgba[i + 1] = (190.0 - 110.0 * ty) as u8;
            rgba[i + 2] = (150.0 - 120.0 * ty + 40.0 * (1.0 - tx)) as u8;
            rgba[i + 3] = 255;
        }
    }
    let px = rune::Pixels::new();
    px.set(w, h, rgba);
    px
}

fn synthetic_cover(seed: u32) -> rune::Pixels {
    let (w, h) = (60u32, 90u32);
    let base = [[64, 92, 158], [200, 180, 40], [150, 40, 50], [40, 90, 80]][seed as usize % 4];
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let k = 1.0 - y as f32 / h as f32 * 0.6;
            let i = ((y * w + x) * 4) as usize;
            for c in 0..3 {
                rgba[i + c] = (base[c] as f32 * k) as u8;
            }
            rgba[i + 3] = 255;
        }
    }
    let px = rune::Pixels::new();
    px.set(w, h, rgba);
    px
}

#[test]
fn gallery_glass_stays_inside_the_blur_budget_and_off_void_controls() {
    let mut proof = Proof::new();
    let floating = [
        "g-menu",
        "g-submenu",
        "g-palette",
        "g-toast-dl",
        "g-toast-ok",
        "g-toast-err",
        "g-toast-rich",
        "g-pending",
        "g-popover",
        "g-select-list",
        "g-header-scrolled-glass",
        "g-quick-bar",
    ];
    let near = |a: [f32; 4], b: [f32; 4]| (0..4).all(|i| (a[i] - b[i]).abs() <= 1.0);
    for ground in [GalleryGround::Void, GalleryGround::Art] {
        let mut rt = gallery_runtime(ground, (1920, 1440));
        proof.render(&mut rt, (1920, 1440));
        let stats = proof.glass_stats();
        assert!(
            stats.epochs <= EXO_MAX_BACKDROP_BLURS,
            "{ground:?} band captures: {stats:?}"
        );
        let shapes: Vec<[f32; 4]> = rt
            .liquid_glass_frame()
            .shapes
            .iter()
            .map(|s| s.rect)
            .collect();
        let floating_rects: Vec<[f32; 4]> = floating.iter().map(|k| rect(&rt, k)).collect();
        let controls: Vec<(String, [f32; 4])> = rt
            .elements()
            .into_iter()
            .filter(|e| {
                [
                    "button",
                    "switch",
                    "slider",
                    "radiogroup",
                    "combobox",
                    "tab",
                ]
                .contains(&e.role)
                    && e.key.as_deref().is_some_and(|k| k.starts_with("g-"))
            })
            .filter_map(|e| {
                let k = e.key.clone()?;
                Some((k.clone(), rect(&rt, &k)))
            })
            .collect();
        assert!(!controls.is_empty());
        for f in &floating_rects {
            assert!(
                shapes.iter().any(|s| near(*s, *f)),
                "{ground:?}: floating layer at {f:?} does not blur"
            );
        }
        let control_shapes: Vec<&String> = controls
            .iter()
            .filter(|(_, r)| shapes.iter().any(|s| near(*s, *r)))
            .map(|(k, _)| k)
            .collect();
        match ground {
            GalleryGround::Void => {
                assert!(
                    control_shapes.is_empty(),
                    "controls blur over Void: {control_shapes:?}"
                );
                assert_eq!(
                    shapes.len(),
                    floating.len(),
                    "over Void only the floating layers blur: {shapes:?}"
                );
            }
            GalleryGround::Art => {
                for k in ["g-hero-details", "g-sessions", "g-select", "g-dpi"] {
                    assert!(
                        control_shapes.iter().any(|c| c.as_str() == k),
                        "{k} has on-art glass over art"
                    );
                }
            }
        }
    }
}

fn ring_around(inner: [f32; 4], gap: f32, width: f32) -> [f32; 4] {
    let g = gap + width;
    [
        inner[0] - g,
        inner[1] - g,
        inner[2] + 2.0 * g,
        inner[3] + 2.0 * g,
    ]
}

#[test]
fn page_header_lays_out_the_compact_title_once_content_scrolls_under_it() {
    fn view(_: &(), _: &mut Cx<()>) -> El {
        page_frame("All games")
            .key("pf")
            .count(Some("48".into()))
            .status(el().key("pf-status").size(80.0, 30.0))
            .children((0..40).map(|i| el().key(format!("pf-row-{i}")).w_full().h(60.0)))
            .build()
    }
    let mut rt = runtime((), view, (1280.0, 800.0));
    let gap = |rt: &Runtime<()>, title: &str| {
        let t = rect(rt, title);
        (rect(rt, "pf-status")[0] - (t[0] + t[2]), t)
    };
    let (gap_rest, rest) = gap(&rt, "pf-header-title-full");
    rt.update(|_, tx| tx.scroll_to_instant("pf", 0.0, 400.0));
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
    rt.settle_all();
    rt.frame(1.0);
    let (gap_compact, compact) = gap(&rt, "pf-header-title-compact");
    assert!(
        compact[3] < rest[3] && compact[2] < rest[2],
        "compact title is laid out at the compact size: rest {rest:?} compact {compact:?}"
    );
    assert!(
        (gap_compact - gap_rest).abs() < 1.0,
        "what follows the title keeps its gap: {gap_rest} vs {gap_compact}"
    );
    assert!(
        rt.presented("pf-header-title-full").is_none(),
        "the full-size title has faded out and left the layout"
    );
    rt.update(|_, tx| tx.scroll_to_instant("pf", 0.0, 0.0));
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
    rt.settle_all();
    rt.frame(1.0);
    let (gap_back, back) = gap(&rt, "pf-header-title-full");
    assert!((back[3] - rest[3]).abs() < 0.5 && (gap_back - gap_rest).abs() < 1.0);
}

#[test]
fn gallery_emits_no_border_outside_rings_and_dividers() {
    for ground in [GalleryGround::Void, GalleryGround::Art] {
        let rt = gallery_runtime(ground, (1920, 1720));
        for key in [
            "g-open-warning",
            "g-live-metric",
            "g-trace",
            "g-seg-off",
            "g-pending-off-apply",
        ] {
            assert!(rt.presented(key).is_some(), "{ground:?}: missing {key}");
        }
        let rings: Vec<[f32; 4]> = ["g-cover-a-tile", "g-cover-b-tile", "g-cover-c-tile"]
            .iter()
            .map(|k| ring_around(rect(&rt, k), ART_RING_GAP, ART_RING_WIDTH))
            .collect();
        let mut offenders = Vec::new();
        for inst in &rt.instances {
            let width = inst.params[0];
            if inst.params[1] != KIND_RECT || width <= 0.0 || inst.border[3] <= 0.0 {
                continue;
            }
            let selection_ring = (width - ART_RING_WIDTH).abs() < 0.15
                && rings
                    .iter()
                    .any(|r| (0..4).all(|i| (inst.rect[i] - r[i]).abs() <= 1.5));
            if !selection_ring {
                offenders.push((inst.params[1], inst.rect, width, inst.border));
            }
        }
        assert!(
            offenders.is_empty(),
            "{ground:?}: elements drew borders: {offenders:?}"
        );
    }
}

#[test]
#[ignore = "writes the kit gallery GPU proofs to EXO_PROOF_DIR"]
fn render_kit_gallery() {
    let dir = out_dir("exo-proofs-stage");
    let mut proof = Proof::new();
    let art = std::env::var_os("EXO_PROOF_ART")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("LOCALAPPDATA").map(|l| {
                std::path::PathBuf::from(l)
                    .join("ExoLauncher")
                    .join("covers")
                    .join("hero_steam_2215430.jpg")
            })
        })
        .and_then(|p| std::fs::read(p).ok());
    let covers_dir = std::env::var_os("LOCALAPPDATA").map(|l| {
        std::path::PathBuf::from(l)
            .join("ExoLauncher")
            .join("covers")
    });
    let cache = rune::ImageCache::with_budget(std::sync::Arc::new(|| {}), 512 << 20);
    let decode = |bytes: Vec<u8>| -> Option<rune::Pixels> {
        let img = cache.load(bytes);
        img.wait().ok()?;
        Some(img.pixels().clone())
    };
    let art_px = art.and_then(&decode);
    let cover_px: Vec<Option<rune::Pixels>> = ["1245620", "1091500", "814380", "292030"]
        .iter()
        .map(|id| {
            covers_dir
                .as_ref()
                .and_then(|d| std::fs::read(d.join(format!("{id}_2x.jpg"))).ok())
                .and_then(&decode)
        })
        .collect();
    for (ground, name) in [
        (GalleryGround::Void, "kit-gallery-void"),
        (GalleryGround::Art, "kit-gallery-art"),
    ] {
        for size in [(1920u32, 1200u32), (1920, 1720)] {
            let mut g = Gallery::new(ground);
            g.height = size.1 as f32;
            g.art = if ground == GalleryGround::Art {
                art_px.clone().or_else(|| Some(synthetic_art(320, 180)))
            } else {
                None
            };
            g.covers = cover_px
                .iter()
                .enumerate()
                .map(|(i, c)| c.clone().or_else(|| Some(synthetic_cover(i as u32))))
                .collect();
            let mut rt = Proof::runtime(g, gallery_view, (size.0 as f32, size.1 as f32), 1.0);
            for i in 0..45 {
                rt.frame(f64::from(i) / 60.0);
                rt.settle_all();
            }
            as_window(&mut rt);
            let path = dir.join(format!("{name}-{}x{}.png", size.0, size.1));
            proof.save(&mut rt, size, &path);
        }
    }
}

#[test]
fn section_head_is_a_label_on_a_ten_percent_hairline() {
    fn view(_: &(), _: &mut Cx<()>) -> El {
        col().w_full().h_full().fill(BG).padding(24.0).child(
            section_head("Health", Some(Btn::quiet("sh-act", "Check again").build())).key("sh"),
        )
    }
    let rt = runtime((), view, (600.0, 200.0));
    let sh = rect(&rt, "sh");
    let line = rt.instances.iter().any(|i| {
        (i.rect[1] - (sh[1] + sh[3] - 1.0)).abs() <= 1.0
            && i.rect[3] <= 1.01
            && (i.fill[3] - hairline_strong().a).abs() < 0.02
    });
    assert!(line, "section header sits on a 10% hairline");
    let _ = Ground::Void;
}

fn progress_probe_view(_: &(), _: &mut Cx<()>) -> El {
    col()
        .w_full()
        .h_full()
        .fill(BG)
        .padding(24.0)
        .gap(16.0)
        .child(crate::components::progress_bar(200.0, 0.5).key("pb-fixed"))
        .child(
            el().w(300.0)
                .child(crate::components::progress_bar_fill(0.4).key("pb-frac-300")),
        )
        .child(
            el().w(500.0)
                .child(crate::components::activity_bar(Some(0.25)).key("pb-frac-500")),
        )
        .child(
            el().w(400.0)
                .child(crate::components::activity_bar(None).key("pb-indet")),
        )
}

#[test]
fn progress_bar_fraction_fills_parent_width_and_uses_track_fill() {
    let rt = runtime((), progress_probe_view, (600.0, 240.0));
    let fixed = rect(&rt, "pb-fixed");
    assert_eq!((fixed[2], fixed[3]), (200.0, PROGRESS_H));
    assert_eq!(fill_of(&rt, "pb-fixed"), track_fill());
    let fill_of_width = |r: [f32; 4], w: f32| {
        rt.instances.iter().any(|i| {
            (i.rect[0] - r[0]).abs() <= 0.75
                && (i.rect[1] - r[1]).abs() <= 0.75
                && (i.rect[3] - PROGRESS_H).abs() <= 0.75
                && (i.rect[2] - w).abs() <= 1.0
        })
    };
    let r300 = rect(&rt, "pb-frac-300");
    assert_eq!((r300[2], r300[3]), (300.0, PROGRESS_H));
    assert!(fill_of_width(r300, 120.0), "0.4 of 300 px draws 120 px");
    let r500 = rect(&rt, "pb-frac-500");
    assert!(fill_of_width(r500, 125.0), "0.25 of 500 px draws 125 px");
    assert_eq!(rect(&rt, "pb-indet")[2], 400.0);
    assert!(has_a11y(&rt, "Progress", "ProgressIndicator"));
}

#[test]
fn page_frame_non_scrollable_grows_full_height_children() {
    fn view(_: &(), _: &mut Cx<()>) -> El {
        page_frame("Devices")
            .key("pf-non-scroll")
            .scrollable(false)
            .child(el().key("pf-fill-body").w_full().grow(1.0).min_h(0.0))
            .build()
    }
    let rt = runtime((), view, (1280.0, 800.0));
    let body = rect(&rt, "pf-fill-body");
    assert!(body[3] > 500.0, "the child fills the page: {body:?}");
    assert!(
        (body[1] + body[3] - (800.0 - PAGE_BOTTOM)).abs() <= 1.5,
        "the child reaches the bottom gutter: {body:?}"
    );
}

#[derive(Default)]
struct SizeProbe {
    hits: usize,
}

fn icon_size_view(_: &SizeProbe, _: &mut Cx<SizeProbe>) -> El {
    row()
        .w_full()
        .h_full()
        .fill(BG)
        .padding(24.0)
        .gap(12.0)
        .child(
            IconBtn::primary("play-40", "Play", icon_play(18.0, PRIMARY_FG))
                .size_px(40.0)
                .on_press(|s: &mut SizeProbe| s.hits += 1),
        )
        .child(
            IconBtn::primary("play-44", "Play big", icon_play(20.0, PRIMARY_FG))
                .size_px(44.0)
                .disabled(true)
                .on_press(|s: &mut SizeProbe| s.hits += 10),
        )
}

#[test]
fn icon_btn_size_px_renders_custom_diameter_and_gates_disabled() {
    let mut rt = runtime(SizeProbe::default(), icon_size_view, (400.0, 160.0));
    let r40 = rect(&rt, "play-40");
    let r44 = rect(&rt, "play-44");
    assert_eq!((r40[2], r40[3]), (40.0, 40.0));
    assert_eq!((r44[2], r44[3]), (44.0, 44.0));
    for r in [r40, r44] {
        rt.pointer_down(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5);
        rt.pointer_up(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5);
        settle(&mut rt);
    }
    assert_eq!(rt.state.hits, 1);
}

#[test]
fn list_row_derives_text_keys_from_row_key_and_keeps_unkeyed_keys() {
    fn view(_: &(), _: &mut Cx<()>) -> El {
        col()
            .w_full()
            .h_full()
            .fill(BG)
            .padding(24.0)
            .child(list_section(
                Some("Audio"),
                None,
                vec![
                    ListRow::new("Volume")
                        .key("aud-output-vol")
                        .detail(Some("Speakers"))
                        .build(),
                    ListRow::new("Volume")
                        .key("aud-mic-vol")
                        .detail(Some("Microphone"))
                        .build(),
                    ListRow::new("Legacy row")
                        .detail(Some("Unkeyed subtitle"))
                        .build(),
                ],
            ))
    }
    let rt = runtime((), view, (800.0, 400.0));
    let out_l = rect(&rt, "aud-output-vol-label");
    let mic_l = rect(&rt, "aud-mic-vol-label");
    assert!(rt.presented("aud-output-vol-sub").is_some());
    assert!(rt.presented("aud-mic-vol-sub").is_some());
    assert!(mic_l[1] > out_l[1] + 20.0);
    assert!(rt.presented("set-label-Volume").is_none());
    assert!(rt.presented("set-label-Legacy row").is_some());
    assert!(rt.presented("set-sub-Legacy row").is_some());
}

#[derive(Default)]
struct CoverProbe {
    opened: usize,
    played: usize,
}

fn cover_view(_: &CoverProbe, cx: &mut Cx<CoverProbe>) -> El {
    cx.focus_ring(FOCUS_RING_WIDTH, FOCUS_RING_OFFSET, focus_ring_color());
    let art = || el().w_full().h_full().fill(placeholder_fill());
    row()
        .w_full()
        .h_full()
        .fill(BG)
        .padding(40.0)
        .gap(40.0)
        .child(el().key("before").focusable(true).size(10.0, 10.0))
        .child(
            crate::art::CoverTile::new("cover", "Elden Ring", art())
                .width(150.0)
                .selected(true)
                .play(
                    Btn::primary("cover-play", "Play").on_press(|s: &mut CoverProbe| s.played += 1),
                )
                .on_press(|s: &mut CoverProbe| s.opened += 1),
        )
}

#[test]
fn cover_tile_is_a_group_whose_art_and_play_are_sibling_controls() {
    let mut rt = runtime(CoverProbe::default(), cover_view, (600.0, 400.0));
    let tree = rt.accessibility_tree();
    let role = |name: &str| {
        tree.nodes
            .iter()
            .filter(|(_, n)| n.label() == Some(name))
            .map(|(id, n)| (*id, format!("{:?}", n.role())))
            .collect::<Vec<_>>()
    };
    let roles: Vec<String> = role("Elden Ring").into_iter().map(|(_, r)| r).collect();
    assert!(roles.contains(&"Group".to_string()), "{roles:?}");
    assert!(roles.contains(&"Button".to_string()), "{roles:?}");
    let surface = rt
        .elements()
        .into_iter()
        .position(|e| e.key.as_deref() == Some("cover"))
        .expect("cover surface");
    let play = rt
        .elements()
        .into_iter()
        .position(|e| e.key.as_deref() == Some("cover-play"))
        .expect("play");
    let elements = rt.elements();
    let mut up = elements[play].parent;
    while let Some(p) = up {
        assert_ne!(p, surface, "Play must not sit inside the cover's button");
        up = elements[p].parent;
    }
    rt.key(KeyEvent {
        key: Key::Tab,
        mods: Mods::default(),
    });
    rt.key(KeyEvent {
        key: Key::Tab,
        mods: Mods::default(),
    });
    settle(&mut rt);
    let focused: Vec<Option<String>> = rt
        .elements()
        .into_iter()
        .filter(|e| e.focused)
        .map(|e| e.key)
        .collect();
    assert_eq!(
        focused,
        vec![Some("cover".to_string())],
        "Tab reaches the cover"
    );
    rt.key(KeyEvent {
        key: Key::Text(" ".into()),
        mods: Mods::default(),
    });
    settle(&mut rt);
    assert_eq!(rt.state.opened, 1, "Space opens the focused cover");
    rt.key(KeyEvent {
        key: Key::Tab,
        mods: Mods::default(),
    });
    settle(&mut rt);
    let focused: Vec<Option<String>> = rt
        .elements()
        .into_iter()
        .filter(|e| e.focused)
        .map(|e| e.key)
        .collect();
    assert_eq!(
        focused,
        vec![Some("cover-play".to_string())],
        "Play is its own Tab stop after the cover"
    );
    rt.key(KeyEvent {
        key: Key::Text(" ".into()),
        mods: Mods::default(),
    });
    settle(&mut rt);
    assert_eq!((rt.state.opened, rt.state.played), (1, 1));
    rt.key(KeyEvent {
        key: Key::Tab,
        mods: Mods {
            shift: true,
            ..Mods::default()
        },
    });
    settle(&mut rt);
    let tile = rect(&rt, "cover-tile");
    let selection = ART_RING_GAP + ART_RING_WIDTH;
    let rings: Vec<[f32; 4]> = rt
        .instances
        .iter()
        .filter(|i| i.params[1] == KIND_RECT && i.params[0] > 0.0 && i.border[3] > 0.5)
        .map(|i| i.rect)
        .collect();
    let outside = |g: f32| {
        rings.iter().any(|r| {
            (r[0] - (tile[0] - g)).abs() <= 1.5 && (r[2] - (tile[2] + 2.0 * g)).abs() <= 3.0
        })
    };
    assert!(outside(selection), "the selection ring stays: {rings:?}");
    assert!(
        outside(selection + FOCUS_RING_OFFSET + FOCUS_RING_WIDTH),
        "the focus ring sits outside the selection ring: {rings:?}"
    );
}

struct FieldProbe {
    name: TextEdit,
    query: TextEdit,
}

fn field_view(s: &FieldProbe, _: &mut Cx<FieldProbe>) -> El {
    col()
        .w_full()
        .h_full()
        .fill(BG)
        .padding(24.0)
        .gap(12.0)
        .child(crate::controls::text_field(
            rune::text_input(&s.name, type_body())
                .key("tf")
                .label("Collection name")
                .single_line(),
        ))
        .child(search_field("sf", &s.query, "Search your games").build())
}

#[test]
fn text_fields_expose_one_named_textbox_each() {
    let rt = runtime(
        FieldProbe {
            name: TextEdit::new(""),
            query: TextEdit::new(""),
        },
        field_view,
        (500.0, 200.0),
    );
    let tree = rt.accessibility_tree();
    let boxes: Vec<Option<String>> = tree
        .nodes
        .iter()
        .filter(|(_, n)| {
            ["TextInput", "SearchInput", "MultilineTextInput"]
                .contains(&format!("{:?}", n.role()).as_str())
        })
        .map(|(_, n)| n.label().map(str::to_string))
        .collect();
    assert_eq!(
        boxes,
        vec![
            Some("Collection name".to_string()),
            Some("Search your games".to_string())
        ],
        "{boxes:?}"
    );
}

#[test]
fn reduced_motion_turns_kit_transitions_off() {
    set_motion_reduced(true);
    let off = [
        crate::components::popover_transition(),
        crate::components::modal_card_transition(),
        crate::components::scale_enter(0.97, rune::Vec2::new(0.5, 0.5)),
    ];
    set_motion_reduced(false);
    for t in off {
        assert_eq!(t.springs, rune::SpringPair::NONE);
    }
    assert_ne!(
        crate::components::popover_transition().springs,
        rune::SpringPair::NONE
    );
}

#[derive(Default)]
struct FocusProbe {
    on: bool,
}

fn focus_view(s: &FocusProbe, cx: &mut Cx<FocusProbe>) -> El {
    cx.focus_ring(FOCUS_RING_WIDTH, FOCUS_RING_OFFSET, focus_ring_color());
    row()
        .w_full()
        .h_full()
        .fill(BG)
        .padding(40.0)
        .gap(40.0)
        .child(el().key("before").focusable(true).size(10.0, 10.0))
        .child(Switch::new("sw", "Pill", s.on).on_press(|st: &mut FocusProbe| st.on = !st.on))
}

#[test]
fn focus_rings_follow_the_control_shape_with_a_dark_inner_ring() {
    let mut rt = runtime(FocusProbe::default(), focus_view, (400.0, 160.0));
    for _ in 0..2 {
        rt.key(KeyEvent {
            key: Key::Tab,
            mods: Mods::default(),
        });
    }
    settle(&mut rt);
    let sw = rect(&rt, "sw");
    let ring_at = |g: f32| {
        rt.instances.iter().find(|i| {
            i.params[1] == KIND_RECT
                && i.params[0] > 0.0
                && i.border[3] > 0.5
                && (i.rect[0] - (sw[0] - g)).abs() <= 1.0
                && (i.rect[2] - (sw[2] + 2.0 * g)).abs() <= 1.0
        })
    };
    let white = ring_at(FOCUS_RING_OFFSET + FOCUS_RING_WIDTH).expect("white focus ring");
    assert!(white.border[0] > 0.9, "white: {:?}", white.border);
    assert!(
        white.radii[0] >= white.rect[3] * 0.5 - 0.5,
        "a pill switch gets a pill ring: {:?} {:?}",
        white.radii,
        white.rect
    );
    let dark = ring_at(FOCUS_RING_WIDTH).expect("dark inner ring");
    assert!(dark.border[0] < 0.05, "dark: {:?}", dark.border);
}

fn dialog_view(g: &Ground, _: &mut Cx<Ground>) -> El {
    el().w_full().h_full().fill(BG).child(
        crate::layout::ConfirmDialog::new(
            "dlg",
            "Uninstall?",
            "Uninstall",
            |_: &mut Ground, _| {},
            |_: &mut Ground, _| {},
        )
        .ground(*g)
        .card(),
    )
}

#[test]
fn dialogs_blur_the_room_behind_them_and_never_plain_black() {
    let over_art = runtime(Ground::Art, dialog_view, (600.0, 300.0));
    assert!(glass_draws(&over_art) > 0);
    let over_void = runtime(Ground::Void, dialog_view, (600.0, 300.0));
    assert_eq!(glass_draws(&over_void), 0);
}

#[test]
fn controls_built_inside_a_raised_scope_take_the_raised_fill() {
    fn view(_: &(), _: &mut Cx<()>) -> El {
        let raised_btn = {
            let _ground = crate::material::GroundScope::enter(Ground::Raised);
            Btn::quiet("in-sheet", "Reset").build()
        };
        col()
            .w_full()
            .h_full()
            .fill(BG)
            .padding(24.0)
            .gap(12.0)
            .child(raised_btn)
            .child(Btn::quiet("on-page", "Reset").build())
    }
    let rt = runtime((), view, (400.0, 200.0));
    assert_eq!(fill_of(&rt, "in-sheet"), control_fill_raised());
    assert_eq!(fill_of(&rt, "on-page"), control_fill());
}

#[derive(Default)]
struct KeyProbe {
    hits: usize,
}

fn key_view(_: &KeyProbe, cx: &mut Cx<KeyProbe>) -> El {
    cx.focus_ring(FOCUS_RING_WIDTH, FOCUS_RING_OFFSET, focus_ring_color());
    col()
        .w_full()
        .h_full()
        .fill(BG)
        .padding(24.0)
        .gap(12.0)
        .child(Btn::primary("k-save", "Save").on_press(|s: &mut KeyProbe| s.hits += 1))
        .child(
            row()
                .gap(8.0)
                .child(Btn::primary("k-ref", "Save").build())
                .child(crate::components::primary_button("k-alias", "Save", None))
                .child(
                    IconBtn::quiet("k-icon-ref", "Refresh", icon_refresh(16.0, FG))
                        .size_px(28.0)
                        .build(),
                )
                .child(crate::components::quiet_icon_button(
                    "k-icon-alias",
                    "Refresh",
                    28.0,
                    icon_refresh(16.0, FG),
                    false,
                )),
        )
}

#[test]
fn focused_buttons_press_on_space_and_the_aliases_are_the_kit_button() {
    let mut rt = runtime(KeyProbe::default(), key_view, (600.0, 200.0));
    rt.key(KeyEvent {
        key: Key::Tab,
        mods: Mods::default(),
    });
    settle(&mut rt);
    rt.key(KeyEvent {
        key: Key::Text(" ".into()),
        mods: Mods::default(),
    });
    settle(&mut rt);
    assert_eq!(rt.state.hits, 1, "Space presses the focused button");
    for (alias, kit) in [("k-alias", "k-ref"), ("k-icon-alias", "k-icon-ref")] {
        let (a, k) = (rect(&rt, alias), rect(&rt, kit));
        assert_eq!((a[2], a[3]), (k[2], k[3]), "{alias} matches {kit}");
        assert_eq!(fill_of(&rt, alias), fill_of(&rt, kit), "{alias} fill");
    }
}

#[derive(Default)]
struct ClearProbe {
    query: TextEdit,
    cleared: usize,
    retries: usize,
}

fn clear_view(s: &ClearProbe, _: &mut Cx<ClearProbe>) -> El {
    col()
        .w_full()
        .h_full()
        .fill(BG)
        .padding(24.0)
        .gap(12.0)
        .child(
            search_field("cq", &s.query, "Search music")
                .placeholder("Search")
                .clear_key("cq-custom-clear")
                .width(260.0)
                .on_edit_with_clear(
                    |st: &mut ClearProbe| &mut st.query,
                    |st: &mut ClearProbe| {
                        st.query.text.clear();
                        st.query.sync_invariants();
                        st.cleared += 1;
                    },
                ),
        )
        .child(crate::layout::status_dot(crate::layout::Tone::Good, 10.0, None).key("dot"))
        .child(empty_state(
            "Couldn't load captures",
            Some("Exo couldn't read the captures folder."),
            None,
            EmptyTone::Error,
            vec![
                Btn::quiet("es-retry", "Try again").on_press(|st: &mut ClearProbe| st.retries += 1),
            ],
        ))
}

#[test]
fn search_takes_a_custom_clear_and_empty_states_keep_their_action() {
    let mut rt = runtime(
        ClearProbe {
            query: TextEdit::new("Daft Punk"),
            ..ClearProbe::default()
        },
        clear_view,
        (600.0, 500.0),
    );
    let clear = rect(&rt, "cq-custom-clear");
    assert!(clear[2] >= 24.0 && clear[3] >= 24.0, "{clear:?}");
    rt.pointer_down(clear[0] + clear[2] * 0.5, clear[1] + clear[3] * 0.5);
    rt.pointer_up(clear[0] + clear[2] * 0.5, clear[1] + clear[3] * 0.5);
    settle(&mut rt);
    assert!(rt.state.query.text.is_empty());
    assert_eq!(rt.state.cleared, 1);
    let dot = rect(&rt, "dot");
    assert_eq!((dot[2], dot[3]), (10.0, 10.0));
    let (x, y) = rt.find("es-retry").expect("retry");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(&mut rt);
    assert_eq!(rt.state.retries, 1);
}

fn hover_rows_view(_: &(), _: &mut Cx<()>) -> El {
    col().w_full().h_full().fill(BG).padding(40.0).child(
        el().w(500.0).child(list_section(
            Some("Library"),
            None,
            ["Show hidden games", "Group by store", "Compact covers"]
                .iter()
                .enumerate()
                .map(|(i, label)| {
                    ListRow::new(*label)
                        .key(format!("hr-{i}"))
                        .interactive(true)
                        .build()
                })
                .collect(),
        )),
    )
}

#[test]
fn row_hover_highlight_keeps_its_place_and_an_even_inset() {
    let mut rt = runtime((), hover_rows_view, (700.0, 400.0));
    let mut t = 1.0;
    for i in 0..3 {
        let key = format!("hr-{i}-surface");
        let outer = rect(&rt, &format!("hr-{i}"));
        let before = rect(&rt, &key);
        rt.pointer_move(before[0] + before[2] * 0.25, before[1] + before[3] * 0.5);
        settle_at(&mut rt, &mut t);
        let after = rect(&rt, &key);
        assert!(
            (0..4).all(|c| (after[c] - before[c]).abs() < 0.25),
            "hovering {key} moved its highlight: {before:?} -> {after:?}"
        );
        assert!(
            (outer[0] - after[0] - LIST_ROW_PAD_X).abs() < 0.5,
            "{outer:?} {after:?}"
        );
        assert!(
            ((after[0] + after[2]) - (outer[0] + outer[2]) - LIST_ROW_PAD_X).abs() < 0.5,
            "{outer:?} {after:?}"
        );
    }
}

struct StageProbe {
    live: LiveMetric,
    opened: u32,
    picked: u32,
    applied: u32,
    discarded: u32,
}

fn stage_view(s: &StageProbe, _: &mut Cx<StageProbe>) -> El {
    col()
        .w_full()
        .h_full()
        .fill(BG)
        .padding(24.0)
        .gap(16.0)
        .child(metric_row(vec![
            Metric::live("Graphics", &s.live)
                .key("sp-live")
                .pressable("Graphics, show details", false)
                .build()
                .on_press(|s: &mut StageProbe| s.opened += 1),
            Metric::new("Network", "12")
                .key("sp-selected")
                .pressable("Network, show details", true)
                .build(),
        ]))
        .child(
            ListRow::new("Graphics link")
                .open()
                .key("sp-row")
                .warning(Some("Running below its top speed"))
                .below(Some(el().key("sp-below").w_full().h(20.0)))
                .build(),
        )
        .child(
            Segmented::new("sp-seg", "Fan mode", "auto", |s: &mut StageProbe, _, _| {
                s.picked += 1
            })
            .option("auto", "Auto")
            .option("manual", "Manual")
            .disabled(true)
            .build(),
        )
        .child(
            PendingBar::new(
                "sp-pending",
                "1 change",
                |s: &mut StageProbe, _| s.discarded += 1,
                |s: &mut StageProbe, _| s.applied += 1,
            )
            .disabled(true)
            .bar(),
        )
}

fn stage_runtime() -> Runtime<StageProbe> {
    let live = LiveMetric::new("—");
    live.set("61", "°C", "142 W");
    let probe = StageProbe {
        live,
        opened: 0,
        picked: 0,
        applied: 0,
        discarded: 0,
    };
    runtime(probe, stage_view, (600.0, 420.0))
}

fn click(rt: &mut Runtime<StageProbe>, key: &str, at: f64) {
    let r = rect(rt, key);
    let (x, y) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(at);
}

#[test]
fn live_metric_is_a_named_button_and_its_unit_follows_the_value() {
    let mut rt = stage_runtime();
    assert!(has_a11y(&rt, "Graphics, show details", "Button"));
    click(&mut rt, "sp-live", 1.0);
    assert_eq!(rt.state.opened, 1);
    assert!((fill_of(&rt, "sp-selected").a - selected_fill().a).abs() < 0.005);
    assert!(fill_of(&rt, "sp-live").a < 0.005);

    let short = rt.state.live.unit_x();
    rt.state.live.set("1043", "°C", "142 W");
    assert!(rt.state.live.unit_x() > short + 10.0);
    let value = rect(&rt, "sp-live-value");
    assert!(value[3] >= type_metric().size);
}

#[test]
fn open_rows_say_the_warning_in_amber_with_the_extra_line_below() {
    let rt = stage_runtime();
    let row_rect = rect(&rt, "sp-row");
    assert!(row_rect[3] >= ROW_MIN_H_OPEN);
    let warning = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("sp-row-warning"))
        .expect("warning line");
    assert!(warning.rect[1] > rect(&rt, "sp-row-label")[1]);
    assert!(rect(&rt, "sp-below")[1] >= warning.rect[1] + warning.rect[3] - 0.5);
}

#[test]
fn disabled_segments_and_a_disabled_apply_never_fire() {
    let mut rt = stage_runtime();
    click(&mut rt, "sp-seg-manual", 1.0);
    click(&mut rt, "sp-pending-apply", 1.1);
    assert_eq!((rt.state.picked, rt.state.applied), (0, 0));
    click(&mut rt, "sp-pending-discard", 1.2);
    assert_eq!(rt.state.discarded, 1);
}

#[derive(Default)]
struct StoreProbe {
    back: usize,
    all: usize,
    picked: usize,
}

fn store_pieces_view(_: &StoreProbe, cx: &mut Cx<StoreProbe>) -> El {
    cx.focus_ring(FOCUS_RING_WIDTH, FOCUS_RING_OFFSET, focus_ring_color());
    let names: Vec<String> = ["Hades II", "Stray", "Balatro"]
        .iter()
        .map(|name| (*name).to_string())
        .collect();
    let strip = row().gap(GRID_GAP_X).children((0..4).map(|i| {
        el().key(format!("tile-{i}"))
            .size(120.0, 60.0)
            .fill(placeholder_fill())
    }));
    col()
        .w_full()
        .h_full()
        .fill(BG)
        .padding(40.0)
        .gap(20.0)
        .child(crate::button::back_icon(
            "back",
            "Back to the store",
            |s: &mut StoreProbe| s.back += 1,
        ))
        .child(crate::components::pager(
            "pager",
            "Games",
            &names,
            1,
            |s: &mut StoreProbe, i| s.picked = i,
        ))
        .child(section_head(
            "Deals",
            Some(crate::layout::head_link(
                "all",
                "See all",
                Some("124".into()),
                |s: &mut StoreProbe, _| s.all += 1,
            )),
        ))
        .child(crate::art::meta_spans(&[
            vec![("Team Cherry".into(), false)],
            vec![("97%".into(), true), (" positive".into(), false)],
        ]))
        .child(crate::layout::fact_row(
            "fact",
            "Storage",
            "10 GB",
            Some(("483 GB free".into(), fg_tertiary())),
            None,
        ))
        .child(
            el().w(396.0)
                .child(crate::art::track_room(row().key("room").scroll_x(), strip)),
        )
        .child(
            el().w(300.0).child(
                ListRow::new("A game with a name far too long for one line of a narrow column")
                    .key("long")
                    .truncate()
                    .value(el().key("long-value").size(60.0, 20.0))
                    .build(),
            ),
        )
}

#[test]
fn store_pieces_name_their_controls_keep_hit_sizes_and_leave_ring_room() {
    let mut rt = runtime(StoreProbe::default(), store_pieces_view, (600.0, 600.0));
    assert!(has_a11y(&rt, "Back to the store", "Button"));
    assert!(
        rt.elements().iter().any(|e| {
            e.key.as_deref() == Some("back") && e.help.as_deref() == Some("Back to the store Esc")
        }),
        "the back arrow names itself in a tooltip"
    );
    assert!(has_a11y(&rt, "See all 124", "Button"));
    assert!(has_a11y(&rt, "Show Stray", "Button"));
    let back = rect(&rt, "back");
    assert!((back[2] - CONTROL_H).abs() <= 0.5 && (back[3] - CONTROL_H).abs() <= 0.5);
    for i in 0..3 {
        let dot = rect(&rt, &format!("pager-dot-{i}"));
        assert!(dot[2] >= 24.0 && dot[3] >= 24.0, "{dot:?}");
    }
    assert!(rt.a11y_json().contains("2 of 3"));
    assert!(rt.a11y_json().contains("97%"));

    let room = rect(&rt, "room");
    let first = rect(&rt, "tile-0");
    assert!((first[0] - 40.0).abs() <= 0.5, "{first:?}");
    let ring = ART_RING_GAP + ART_RING_WIDTH + FOCUS_RING_OFFSET + FOCUS_RING_WIDTH;
    assert!(
        first[0] - room[0] >= ring && first[1] - room[1] >= ring,
        "room={room:?} first={first:?}"
    );

    let row = rect(&rt, "long");
    let value = rect(&rt, "long-value");
    assert!(row[3] < 70.0, "a truncated row stays one line: {row:?}");
    assert!((value[0] + value[2] - (row[0] + row[2])).abs() <= 0.5);

    let mut t = 1.0;
    for key in ["back", "all", "pager-dot-2"] {
        let (x, y) = rt.find(key).expect(key);
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        settle_at(&mut rt, &mut t);
    }
    assert_eq!((rt.state.back, rt.state.all, rt.state.picked), (1, 1, 2));
}

#[test]
fn fill_columns_ends_exactly_on_the_width() {
    for width in [400.0_f32, 762.0, 1200.0, 1840.0] {
        let (count, each) = crate::art::fill_columns(width, 150.0, GRID_GAP_X);
        assert!(count >= 1);
        assert!((count as f32 * each + (count - 1) as f32 * GRID_GAP_X - width).abs() < 0.01);
        assert!(count == 1 || each >= 150.0);
    }
    assert_eq!(crate::art::fill_columns(10.0, 150.0, GRID_GAP_X).0, 1);
}
