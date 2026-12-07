use crate::model::{GO_SENTENCE, PRODUCT_SENTENCE, QUIET_NOTE, STAY_SENTENCE, Screen, Setup};
use crate::protocol::{Mode, disk_size, step_aside};
use exo_kit::{
    BG, Btn, CONTROL_H_HERO, DETAIL_SECTION_GAP, FG, GAP, IconBtn, ListRow, PAGE_BOTTOM, PAGE_X,
    RADIUS_FLOAT, SHEET_SECTION_GAP, Switch, exo_cinema_app_icon, exo_cinema_mark, fg_secondary,
    fg_tertiary, icon_close, icon_minimize, progress_bar_fill, type_detail, type_device_name,
    type_display, type_label, type_metric_unit, type_panel_title, type_pitch, type_row_title,
    type_section, type_tabular, window_glyph_ink,
};
use rune::{Cx, El, col, el, row, text};

pub const WINDOW_W: f32 = 520.0;
pub const WINDOW_H: f32 = 600.0;

pub fn view(state: &Setup, _cx: &mut Cx<Setup>) -> El {
    col()
        .w_full()
        .h_full()
        .fill(BG)
        .child(title_row(state))
        .child(body(state).grow(1.0).w_full())
}

fn title_row(state: &Setup) -> El {
    let mark = row()
        .gap(GAP)
        .center_y()
        .window_drag()
        .child(exo_cinema_mark(18.0, FG))
        .child(text("Exo").font(type_panel_title()).color(FG))
        .child(text("Setup").font(type_pitch()).color(fg_secondary()));
    let mut controls = row().gap(4.0).center_y().child(
        IconBtn::quiet(
            "minimize",
            "Minimize",
            icon_minimize(16.0, window_glyph_ink()),
        )
        .compact()
        .on_press_tx(|_: &mut Setup, tx: &mut rune::Tx| tx.minimize()),
    );
    if state.show_close() {
        controls = controls.child(
            IconBtn::quiet("close", "Close", icon_close(16.0, window_glyph_ink()))
                .compact()
                .on_press_tx(|state: &mut Setup, _| state.request_close()),
        );
    }
    row()
        .w_full()
        .h(CONTROL_H_HERO)
        .px(PAGE_X)
        .center_y()
        .justify_between()
        .child(mark.grow(1.0))
        .child(controls)
}

fn body(state: &Setup) -> El {
    let content = match state.screen {
        Screen::Ready if state.mode == Mode::Uninstall => confirm(state),
        Screen::Ready => ready(state),
        Screen::Working => working(state),
        Screen::Done => finished(state),
        Screen::Failed => failed(state),
    };
    let mut column = col().w_full().px(PAGE_X).pb(PAGE_BOTTOM).child(content);
    if state.screen == Screen::Working {
        column = column.justify_end();
    } else {
        column = column.pt(DETAIL_SECTION_GAP);
    }
    column
}

fn heading(words: &str) -> El {
    text(words)
        .key("title")
        .font(type_device_name())
        .color(FG)
        .w_full()
        .wrap()
}

fn copy(words: &str) -> El {
    text(words)
        .font(type_pitch())
        .color(fg_secondary())
        .w_full()
        .wrap()
}

fn stat_chip(label: &'static str, value: String) -> El {
    col()
        .px(14.0)
        .py(10.0)
        .gap(2.0)
        .radius(RADIUS_FLOAT)
        .continuous_corners()
        .child(text(label).font(type_label()).color(fg_tertiary()))
        .child(text(value).font(type_tabular(type_section())).color(FG))
}

fn head_row(words: &str) -> El {
    row()
        .w_full()
        .gap(12.0)
        .center_y()
        .child(exo_cinema_app_icon(44.0))
        .child(col().grow(1.0).min_w(0.0).child(heading(words)))
}

fn ready(state: &Setup) -> El {
    let mut facts = row()
        .gap(8.0)
        .child(stat_chip("Version", state.version.clone()));
    if let Some(bytes) = state.app_bytes {
        let (value, unit) = disk_size(bytes);
        facts = facts.child(stat_chip("Size on disk", format!("{value} {unit}")));
    }
    col()
        .w_full()
        .h_full()
        .child(head_row(&state.title()))
        .child(copy(PRODUCT_SENTENCE).mt(GAP))
        .child(facts.mt(DETAIL_SECTION_GAP))
        .child(options(state).mt(DETAIL_SECTION_GAP))
        .child(el().grow(1.0))
        .child(footer(
            Some(QUIET_NOTE),
            el(),
            Some(primary(state, state.primary_label(), true)),
        ))
}

fn confirm(state: &Setup) -> El {
    let line = if state.remove_data {
        GO_SENTENCE
    } else {
        STAY_SENTENCE
    };
    col()
        .w_full()
        .h_full()
        .child(head_row(&state.title()))
        .child(copy(line).mt(GAP))
        .child(data_option(state).mt(DETAIL_SECTION_GAP))
        .child(el().grow(1.0))
        .child(footer(
            None,
            quiet_button("cancel", "Cancel", true, |state| state.request_close()),
            Some(danger_button("uninstall", "Uninstall", |state| {
                state.begin()
            })),
        ))
}

fn working(state: &Setup) -> El {
    let step = state.step();
    let aside = step_aside(&step, state.eta);
    let mut block = col().w_full().gap(GAP).child(
        text(state.working_line())
            .font(type_detail())
            .color(fg_secondary()),
    );
    if let Some(pct) = state.percent() {
        block = block.child(percent_figure(pct));
    }
    block = block
        .child(
            row()
                .w_full()
                .justify_between()
                .items_end()
                .child(text(step.label.clone()).font(type_row_title()).color(FG))
                .child(text(aside).font(type_detail()).color(fg_secondary())),
        )
        .child(progress_bar_fill(state.fraction as f32).label(&step.label))
        .child(
            text(STAY_SENTENCE)
                .role("status")
                .font(type_detail())
                .color(fg_tertiary())
                .w_full()
                .wrap(),
        );
    block
}

fn finished(state: &Setup) -> El {
    let label = state.primary_label();
    let uninstall = state.mode == Mode::Uninstall;
    let left = if uninstall {
        el()
    } else {
        quiet_button("close-done", "Close", false, |state| state.request_close())
    };
    col()
        .w_full()
        .h_full()
        .child(heading(&state.title()))
        .child(copy(&state.sentence()).mt(GAP))
        .child(el().grow(1.0))
        .child(footer(None, left, Some(primary(state, label, true))))
}

fn failed(state: &Setup) -> El {
    col()
        .w_full()
        .h_full()
        .child(heading(&state.title()))
        .child(copy(&state.sentence()).mt(GAP))
        .child(el().grow(1.0))
        .child(footer(None, el(), Some(primary(state, "Close", true))))
}

fn options(state: &Setup) -> El {
    let toggle = Switch::new("desktop", "Desktop shortcut", state.desktop)
        .on_press(|state: &mut Setup| state.desktop = !state.desktop);
    col().w_full().child(
        ListRow::new("Desktop shortcut")
            .key("desktop-row")
            .detail(Some("Put Exo on your desktop"))
            .control(toggle)
            .build(),
    )
}

fn data_option(state: &Setup) -> El {
    let toggle = Switch::new(
        "remove-data",
        "Also remove my sign-in and settings",
        state.remove_data,
    )
    .on_press(|state: &mut Setup| state.remove_data = !state.remove_data);
    ListRow::new("Also remove my sign-in and settings")
        .key("remove-data-row")
        .detail(Some("Sign-in, settings and caches go too"))
        .control(toggle)
        .build()
}

fn percent_figure(pct: u32) -> El {
    let big = type_display();
    let unit = type_metric_unit();
    let lift = (big.size - unit.size) * 0.55;
    row()
        .items_end()
        .gap(exo_kit::METRIC_UNIT_GAP)
        .child(text(pct.to_string()).key("percent").font(big).color(FG))
        .child(text("%").font(unit).color(fg_secondary()).mb(lift))
}

fn footer(note: Option<&str>, left: El, right: Option<El>) -> El {
    let mut line = row().w_full().center_y().justify_between();
    if let Some(words) = note {
        line = line
            .child(text(words).font(type_detail()).color(fg_tertiary()))
            .child(left);
    } else {
        line = line.child(left);
    }
    if let Some(right) = right {
        line = line.child(right);
    }
    line.mt(SHEET_SECTION_GAP)
}

fn primary(state: &Setup, label: &str, focus: bool) -> El {
    let press: fn(&mut Setup) = |setup| setup.activate_primary();
    let mut button = if state.mode == Mode::Uninstall && state.screen == Screen::Done {
        Btn::quiet("primary", label).on_press(press)
    } else {
        Btn::primary("primary", label).on_press(press)
    };
    if focus {
        button = button.autofocus();
    }
    button
}

fn quiet_button(key: &str, label: &str, focus: bool, press: fn(&mut Setup)) -> El {
    let mut button = Btn::quiet(key, label).on_press(press);
    if focus {
        button = button.autofocus();
    }
    button
}

fn danger_button(key: &str, label: &str, press: fn(&mut Setup)) -> El {
    Btn::destructive(key, label).on_press(press)
}

#[cfg(test)]
mod tests {
    use super::*;
    use exo_kit::{FONT_FAMILIES, FONTS};
    use rune::{Env, Runtime, text::TextSystem};

    fn render(state: Setup) -> Runtime<Setup> {
        let text = TextSystem::for_window(FONTS, FONT_FAMILIES);
        let mut rt =
            Runtime::with_text(state, view, (WINDOW_W, WINDOW_H), Env::new(true, 1.0), text);
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(1.0 / 60.0);
        rt
    }

    fn words(state: Setup) -> String {
        render(state)
            .elements()
            .into_iter()
            .flat_map(|element| [element.text, element.label].into_iter().flatten())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn ready_and_working_say_what_the_window_says() {
        let mut ready = Setup::ready(Mode::Install, "2.0.0");
        ready.app_bytes = Some(457 * 1024 * 1024);
        let text = words(ready);
        for needle in [
            "Exo",
            "Setup",
            "Exo Cinema",
            PRODUCT_SENTENCE,
            "Version",
            "2.0.0",
            "Size on disk",
            "457",
            "Desktop shortcut",
            "Put Exo on your desktop",
            QUIET_NOTE,
            "Install",
            "Minimize",
            "Close",
        ] {
            assert!(text.contains(needle), "missing {needle}");
        }
        let mut late = Setup::ready(Mode::Install, "2.0.0");
        late.work_from = Some(0.0);
        late.apply(
            crate::protocol::Note::Progress {
                fraction: 0.62,
                status: "Copying files".into(),
            },
            24.5,
        );
        let text = words(late);
        for needle in [
            "Installing Exo Cinema 2.0.0",
            "62",
            "Copying Exo Cinema's files",
            "Step 2 of 4 · about 15 seconds left",
            STAY_SENTENCE,
        ] {
            assert!(text.contains(needle), "missing {needle}");
        }
        assert!(!text.contains("Close"));
    }

    #[test]
    fn uninstall_done_and_failure_screens_keep_cinema_words() {
        let mut ask = Setup::ready(Mode::Uninstall, "2.0.0");
        ask.remove_data = true;
        let text = words(ask);
        for needle in [
            "Uninstall Exo Cinema?",
            GO_SENTENCE,
            "Also remove my sign-in and settings",
            "Sign-in, settings and caches go too",
            "Cancel",
            "Uninstall",
        ] {
            assert!(text.contains(needle), "missing {needle}");
        }
        let mut done = Setup::ready(Mode::Install, "2.0.0");
        done.apply(crate::protocol::Note::Done, 1.0);
        let text = words(done);
        for needle in [
            "Installed",
            crate::model::READY_SENTENCE,
            "Open Exo Cinema",
            "Close",
        ] {
            assert!(text.contains(needle), "missing {needle}");
        }
        let mut removed = Setup::ready(Mode::Uninstall, "2.0.0");
        removed.apply(crate::protocol::Note::Done, 1.0);
        assert!(words(removed).contains("Exo Cinema was removed"));
        let mut failed = Setup::ready(Mode::Install, "2.0.0");
        failed.apply(
            crate::protocol::Note::Failed {
                message: crate::model::UNPACK_FAIL.into(),
            },
            1.0,
        );
        let text = words(failed);
        assert!(text.contains("Not installed"));
        assert!(text.contains(crate::model::UNPACK_FAIL));
        assert!(text.contains("Close"));
    }

    #[test]
    fn every_screen_renders_at_one_two_and_three_hundred_percent() {
        let mut states = vec![Setup::ready(Mode::Install, "2.0.0")];
        let mut working = Setup::ready(Mode::Install, "2.0.0");
        working.begin();
        working.apply(
            crate::protocol::Note::Progress {
                fraction: 0.4,
                status: "Copying files".into(),
            },
            2.0,
        );
        states.push(working);
        states.push(Setup::ready(Mode::Uninstall, "2.0.0"));
        for state in states {
            for scale in [1.0, 2.0, 3.0] {
                let text = TextSystem::for_window(FONTS, FONT_FAMILIES);
                let mut rt = Runtime::with_text(
                    state.clone(),
                    view,
                    (WINDOW_W, WINDOW_H),
                    Env::new(true, scale),
                    text,
                );
                rt.frame(0.0);
                rt.settle_all();
                assert!(!rt.elements().is_empty());
            }
        }
    }
}
