#![cfg(windows)]

use cinema_rpc::{CinemaRpcClient, GlassRect, HostMessage, ProfileState, SyncItem, ViewportRect};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, mpsc};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

struct ChildGuard(Child);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn find_host_exe() -> Option<PathBuf> {
    if let Ok(raw) = std::env::var("EXO_CINEMA_HOST_EXE") {
        let p = PathBuf::from(raw);
        if p.is_file() {
            return Some(p);
        }
    }
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir.parent()?.parent()?.parent()?;
    let candidates = [
        repo_root
            .join("src")
            .join("ExoCinema")
            .join("bin")
            .join("x64")
            .join("Release")
            .join("net11.0-windows10.0.26100.0")
            .join("win-x64")
            .join("publish")
            .join("ExoCinema.exe"),
        repo_root
            .join("src")
            .join("ExoCinema")
            .join("bin")
            .join("x64")
            .join("Release")
            .join("net11.0-windows10.0.26100.0")
            .join("win-x64")
            .join("ExoCinema.exe"),
        repo_root
            .join("src")
            .join("ExoCinema")
            .join("bin")
            .join("x64")
            .join("Debug")
            .join("net11.0-windows10.0.26100.0")
            .join("win-x64")
            .join("ExoCinema.exe"),
    ];
    candidates.into_iter().find(|p| p.is_file())
}

#[test]
fn live_host_pipe_roundtrips_hello_ready_viewport_settings_watch_glass_sync_and_profile() {
    let require = std::env::var("EXO_CINEMA_REQUIRE_HOST_E2E")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    let Some(host_exe) = find_host_exe() else {
        assert!(
            !require,
            "EXO_CINEMA_REQUIRE_HOST_E2E=1 set but ExoCinema.exe was not found"
        );
        return;
    };

    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let pipe_name = format!("exo-cinema-e2e-{}-{nonce}", std::process::id());
    let data_dir =
        std::env::temp_dir().join(format!("exo-cinema-e2e-{}-{nonce}", std::process::id()));
    std::fs::create_dir_all(&data_dir).expect("create temp data dir");

    let host_dir = host_exe.parent().expect("host exe dir");
    let child = Command::new(&host_exe)
        .arg("--host-pipe")
        .arg(&pipe_name)
        .current_dir(host_dir)
        .env("EXO_CINEMA_DATA", &data_dir)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn ExoCinema.exe --host-pipe");
    let _guard = ChildGuard(child);

    let (ev_tx, ev_rx) = mpsc::channel();
    let client = CinemaRpcClient::connect(
        &pipe_name,
        Duration::from_secs(12),
        Arc::new(move |msg| {
            let _ = ev_tx.send(msg);
        }),
    )
    .expect("connect CinemaRpcClient to live ExoCinema.exe host");

    client.send_ready(0x1234).expect("send ready");
    let mut got_hello = None;
    let deadline = std::time::Instant::now() + Duration::from_secs(8);
    while std::time::Instant::now() < deadline {
        if let Ok(msg) = ev_rx.recv_timeout(Duration::from_millis(250))
            && let HostMessage::Hello(h) = msg
        {
            got_hello = Some(h);
            break;
        }
    }
    let hello = got_hello.expect("receive hello payload from live host");
    assert!(
        hello
            .version
            .as_deref()
            .is_some_and(|v| !v.trim().is_empty()),
        "hello.version should be populated"
    );
    assert!(
        hello.video_hwnd.unwrap_or(0) != 0,
        "hello.videoHwnd should be non-zero"
    );
    assert!(
        hello.resolved_app_info().is_some(),
        "hello.appInfo should deserialize cleanly"
    );

    client
        .send_viewport(ViewportRect {
            x: 64,
            y: 48,
            w: 1280,
            h: 720,
            scale: 1.0,
            playing: false,
            visible: true,
            minimized: false,
        })
        .expect("send viewport");

    let settings = client
        .app_settings(Duration::from_secs(6))
        .expect("app:settings reply");
    assert_eq!(Some(settings.version.as_str()), hello.version.as_deref());

    let watch = client
        .jf_watch(Duration::from_secs(6))
        .expect("jf:watch reply");
    assert!(!watch.late);

    client
        .send_glass(
            vec![GlassRect {
                x: 24.0,
                y: 620.0,
                w: 1232.0,
                h: 72.0,
                r: 20.0,
                k: 1,
                a: 0.9,
            }],
            1.0,
            88.0,
        )
        .expect("send glass");

    client
        .send_sync_put(SyncItem {
            kind: "setting".into(),
            id: "material".into(),
            body: Some(serde_json::json!("solid")),
        })
        .expect("send sync-put");

    let saved = client
        .app_profile_save(
            &ProfileState {
                display_name: Some("E2E Viewer".into()),
                handle: Some("e2e".into()),
                bio: Some("Live pipe verification".into()),
                accent: Some("#60baff".into()),
                ..Default::default()
            },
            Duration::from_secs(6),
        )
        .expect("app:profile-save reply");
    assert_eq!(saved.display_name.as_deref(), Some("E2E Viewer"));
    assert_eq!(saved.handle.as_deref(), Some("e2e"));

    let loaded = client
        .app_profile_get(Duration::from_secs(6))
        .expect("app:profile-get reply");
    assert_eq!(loaded.display_name.as_deref(), Some("E2E Viewer"));

    let logs = client
        .app_logs(Duration::from_secs(6))
        .expect("app:logs reply");
    assert!(
        !logs.text.contains("sync: refused"),
        "sync-put should be accepted cleanly without refusal: {}",
        logs.text
    );

    client.close();
    drop(_guard);
    let _ = std::fs::remove_dir_all(&data_dir);
}
