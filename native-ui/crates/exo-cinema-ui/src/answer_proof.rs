use crate::{shell, state::AppState};
use exo_kit::{
    Answer, BG, Btn, FG, IconBtn, icon_copy,
    proof::{Proof, out_dir, settle},
};
use rune::{Cx, El, col, row};

fn view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let shell = shell::view(s, cx);
    let mut controls = col().w_full().center().gap(exo_kit::SPACE_24);
    for (name, key) in [("Copy", "done"), ("Save edit", "failed")] {
        let answer = s.answers.get(key);
        controls = controls.child(
            row()
                .center_y()
                .gap(exo_kit::SPACE_24)
                .child(
                    Btn::primary(format!("primary-{key}"), name)
                        .icon(icon_copy(16.0, FG))
                        .answer(answer)
                        .build(),
                )
                .child(
                    Btn::plain(format!("plain-{key}"), name)
                        .icon(icon_copy(16.0, FG))
                        .answer(answer)
                        .build(),
                )
                .child(
                    IconBtn::plain(format!("icon-{key}"), name, icon_copy(16.0, FG))
                        .answer(answer)
                        .build(),
                ),
        );
    }
    let (width, height) = cx.window_size();
    shell.child(
        controls
            .absolute(0.0, height * 0.22)
            .size(width, height * 0.56)
            .fill(BG),
    )
}

#[test]
#[ignore = "writes answers PNGs to EXO_PROOF_DIR"]
fn render_answer_controls() {
    let dir = out_dir("answers");
    #[cfg(windows)]
    crate::crash_note::arm(&dir);
    let mut proof = Proof::new();
    for (w, h) in [(1280, 720), (2560, 1440)] {
        for scene in ["rest", "mid", "reduced", "health"] {
            #[cfg(windows)]
            crate::crash_note::drawing(&dir, &format!("answers {scene} {w}x{h}"));
            let mut state = AppState::demo_fixture("home");
            state.updates.state = state.app_info.update.clone();
            state.updates.state.as_mut().unwrap().latest = Some("0.2.0".into());
            if scene == "health" {
                state.host_problem = Some("Host disconnected".into());
            }
            let mut rt = Proof::runtime(state, view, (w as f32, h as f32), 1.0);
            rt.set_system_reduced_motion(scene == "reduced");
            settle(&mut rt);
            rt.update(|s, tx| {
                s.answers
                    .set("done", Answer::done("Copied"), tx.clock(), tx);
                s.answers.set(
                    "failed",
                    Answer::failed("Couldn't save", "No space left"),
                    tx.clock(),
                    tx,
                );
            });
            rt.frame(0.10);
            if scene != "mid" {
                rt.settle_all();
            }
            rt.frame(if scene == "mid" { 0.135 } else { 0.55 });
            for key in [
                "primary-done-check",
                "plain-failed-warning",
                "icon-done-check",
                "icon-failed-failed",
                "plain-done-check",
                "primary-failed-warning",
                "nav-settings-dot",
            ] {
                assert!(rt.presented(key).is_some(), "{key} at {w}");
            }
            let path = dir.join(format!("cinema-answers-{scene}-{w}x{h}.png"));
            proof.save(&mut rt, (w, h), &path);
            println!("{}", path.display());
        }
    }
    #[cfg(windows)]
    crate::crash_note::drawing(&dir, "answers done");
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::SettingsTab;
    use rune::LiveRegion;

    #[test]
    fn answer_check_and_host_health_in_cinema() {
        let mut state = AppState::demo_fixture("settings");
        state.settings_tab = SettingsTab::About;
        let mut rt = Proof::runtime(state, shell::view, (1600.0, 900.0), 1.0);
        settle(&mut rt);
        rt.try_click("about-check-update").unwrap();
        rt.update_if(|s, tx| {
            let changed = s.answers.tick(1.0, tx);
            assert_eq!(
                tx.requested().announcements().collect::<Vec<_>>(),
                vec![("Couldn't check", LiveRegion::Assertive)]
            );
            changed
        });
        rt.frame(1.0);
        rt.settle_all();
        rt.frame(1.1);
        assert!(rt.presented("about-check-update-warning").is_some());
        assert!(
            rt.elements()
                .iter()
                .any(|e| e.label.as_deref() == Some("Couldn't check"))
        );
        assert!(
            !rt.elements()
                .iter()
                .any(|e| e.key.as_deref().is_some_and(|k| k.starts_with("notice-")))
        );
        rt.update_if(|s, tx| {
            let changed = s.answers.tick(5.1, tx);
            assert_eq!(tx.requested().announcements().count(), 0);
            changed
        });
        rt.frame(5.1);
        rt.settle_all();
        rt.frame(5.2);
        assert!(rt.presented("about-check-update-warning").is_none());
        rt.update(|s, _| {
            s.settings_tab = SettingsTab::Server;
            s.apply_host_message(cinema_rpc::HostMessage::Disconnected {});
        });
        rt.frame(6.0);
        rt.settle_all();
        rt.frame(6.1);
        assert!(rt.presented("set-jf-reconnect").is_some());
        assert!(rt.elements().iter().any(|e| {
            e.text
                .as_deref()
                .is_some_and(|t| t.contains("Host disconnected"))
        }));
    }
}
