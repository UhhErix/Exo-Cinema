use super::*;
use serde_json::json;
use std::fs;

fn sample() -> WindowPlacement {
    WindowPlacement {
        position: (-1920, 0),
        content_size: (1920, 1040),
        scale: 1.25,
        maximized: true,
        restore: Some(((-1750, 70), (1280, 800))),
        ..Default::default()
    }
}

fn scratch(case: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("exo-placement-{}-{case}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir.join("ui-window.json")
}

#[test]
fn normal_and_maximized_frames_round_trip_without_transient_state() {
    let path = scratch("roundtrip");
    let normal = WindowPlacement {
        maximized: false,
        restore: None,
        ..sample()
    };
    for p in [normal, sample()] {
        let saved = Saved::capture(p).unwrap();
        disk::write(&path, saved).unwrap();
        let json: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert!(json.get("minimized").is_none() && json.get("full_screen").is_none());
        assert_eq!(disk::load(&path).unwrap(), (Some(saved), Some(p)));
    }
    fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[test]
fn rejects_corrupt_partial_incompatible_and_unsafe_files() {
    let path = scratch("invalid");
    for bytes in [b"{".as_slice(), br#"{"schema":1}"#, &[b' '; 4097]] {
        fs::write(&path, bytes).unwrap();
        assert!(disk::load(&path).is_err());
    }
    for (key, value) in [
        ("schema", json!(2)),
        ("content_size", json!([0, 800])),
        ("content_size", json!([999999, 800])),
        ("restore", json!([[0, 0], [1280, 999999]])),
        ("position", json!([i32::MIN, 0])),
        ("scale", json!(0)),
        ("minimized", json!(true)),
        ("full_screen", json!(true)),
    ] {
        let mut file = serde_json::to_value(Saved::capture(sample()).unwrap()).unwrap();
        file[key] = value;
        fs::write(&path, file.to_string()).unwrap();
        assert!(disk::load(&path).is_err(), "{key}");
    }
    fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[test]
fn only_windowed_transitions_update_the_caption_and_writer() {
    let (tx, rx) = mpsc::channel();
    let store = Store(Some(tx));
    let mut maximized = false;
    assert!(store.observe(sample(), &mut maximized));
    assert!(maximized);
    assert!(matches!(rx.try_recv(), Ok(Message::Changed(_))));
    let normal = WindowPlacement {
        maximized: false,
        restore: None,
        ..sample()
    };
    for p in [
        WindowPlacement {
            minimized: true,
            ..normal
        },
        WindowPlacement {
            full_screen: true,
            ..normal
        },
    ] {
        assert!(!store.observe(p, &mut maximized));
        assert!(maximized && rx.try_recv().is_err());
    }
    assert!(store.observe(normal, &mut maximized));
    assert!(!maximized);
    assert!(!store.observe(normal, &mut maximized));
}

#[test]
fn drag_waits_for_quiet_flush_is_immediate_and_reverting_cancels() {
    let mut pending = Debounce::default();
    let now = Instant::now();
    let a = Saved::capture(sample()).unwrap();
    let b = Saved::capture(WindowPlacement {
        position: (0, 0),
        ..sample()
    })
    .unwrap();
    pending.change(a, now);
    pending.change(b, now + QUIET / 2);
    pending.change(b, now + QUIET);
    assert_eq!(pending.due(now + QUIET, false), None);
    assert_eq!(pending.due(now + QUIET + QUIET / 2, false), Some(b));
    pending.written = Some(b);
    let later = now + QUIET * 2;
    pending.change(a, later);
    pending.change(b, later);
    assert_eq!(pending.due(later, true), None);
    pending.change(a, later);
    assert_eq!(pending.due(later, true), Some(a));
    pending.written = Some(a);
    assert_eq!(pending.due(later, true), None);
}
