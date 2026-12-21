#[cfg(test)]
pub(crate) fn compatible_library() -> &'static serde_json::Value {
    use serde_json::{Value, json};
    use std::sync::OnceLock;
    static FIXTURE: OnceLock<Value> = OnceLock::new();
    FIXTURE.get_or_init(|| {
        if let Some(path) = std::env::var_os("EXO_CINEMA_TEST_LIBRARY") {
            return serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        }
        let film = json!({"id":"jf:m1","type":"movie","name":"The Bay"});
        let show = json!({"id":"jf:s1","type":"series","name":"West Pier"});
        json!({
            "rows": [
                {"id":"latest/A","type":"latest","title":"New movies","room":false},
                {"id":"library/A","type":"movie","title":"Movies","room":true},
                {"id":"latest/B","type":"latest","title":"New shows","room":false},
                {"id":"library/B","type":"series","title":"Shows","room":true}
            ],
            "catalogs": {
                "latest/A": [film],
                "library/A": [film, {"id":"jf:m2","type":"movie","name":"Evening Tide"}],
                "latest/B": [show],
                "library/B": [show]
            }
        })
    })
}

#[cfg(test)]
mod tests {
    use crate::player::{GlassSurfaceKind, build_glass_rects, format_time};
    use crate::player_stats::gpu_adapter_label;
    use crate::settings::format_bytes;
    use crate::shell;
    use crate::state::{AppState, Route, SettingsTab, load_whats_new_releases};
    use exo_kit::{
        BG, FG, PAGE_TOP, SETTINGS_SHEET_W, TOP_BAR_CAPSULE_H, TOP_BAR_CAPSULE_Y, TOP_BAR_H,
        TOP_BAR_X, TOP_TAB_H,
    };
    use rune::render::{KIND_BACKDROP_BLUR, KIND_RECT};
    use rune::{Env, Key, KeyEvent, Mods, Runtime};

    fn render_screen(state: AppState) -> Runtime<AppState> {
        render_screen_at(state, (1280.0, 800.0))
    }

    fn render_screen_at(state: AppState, size: (f32, f32)) -> Runtime<AppState> {
        let mut rt = Runtime::new(state, shell::view, size, Env::new(true, 1.0));
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(1.0 / 60.0);
        rt
    }

    fn rect_fills_for_key(rt: &Runtime<AppState>, key: &str) -> Vec<[f32; 4]> {
        let Some((rect, _)) = rt.presented(key) else {
            return Vec::new();
        };
        rt.instances
            .iter()
            .filter(|i| {
                i.params[1] == KIND_RECT
                    && (i.rect[0] - rect[0]).abs() < 1.5
                    && (i.rect[1] - rect[1]).abs() < 1.5
                    && (i.rect[2] - rect[2]).abs() < 1.5
                    && (i.rect[3] - rect[3]).abs() < 1.5
            })
            .map(|i| i.fill)
            .collect()
    }

    #[test]
    fn all_demo_screens_render_without_panicking() {
        for screen in [
            "home",
            "movies",
            "shows",
            "watch",
            "detail",
            "player",
            "player-tracks",
            "player-stats",
            "settings",
            "onboarding",
            "signin",
            "search",
            "whats-new",
        ] {
            let rt = render_screen(AppState::demo_fixture(screen));
            assert!(
                rt.presented("cinema-root").is_some(),
                "screen {screen} did not present cinema-root"
            );
        }
    }

    #[test]
    fn resting_on_play_says_the_title_to_the_host_once() {
        let mut rt = render_screen(AppState::demo_fixture("detail"));
        let (rect, _) = rt.presented("detail-play").expect("detail-play");
        assert_eq!(crate::detail::play_intent_said(), None);
        rt.pointer_move(rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5);
        rt.frame(0.1);
        let said = crate::detail::play_intent_said().expect("play intent");
        assert!(!said.is_empty());
        rt.pointer_move(2.0, 2.0);
        rt.frame(0.2);
        assert_eq!(crate::detail::play_intent_said(), Some(said));
    }

    #[test]
    fn detail_shows_the_skeleton_not_the_previous_title_while_loading() {
        let loaded = render_screen(AppState::demo_fixture("detail"));
        assert!(loaded.presented("detail-play").is_some());
        for previous_id in [None, Some("jf:previous")] {
            let mut state = AppState::demo_fixture("detail");
            if let Some(previous_id) = previous_id
                && let Some(ref mut detail) = state.library.detail
            {
                detail.id = previous_id.into();
            }
            state.library.detail_loading = true;
            let rt = render_screen(state);
            assert!(rt.presented("detail-skeleton-words").is_some());
            assert!(rt.presented("detail-play").is_none());
            assert!(rt.presented("detail-hero").is_none());
        }
    }

    #[cfg(windows)]
    #[test]
    fn reopening_loaded_detail_keeps_its_page_without_flashing_the_skeleton() {
        use cinema_rpc::pipe::{decode_frame_len, encode_frame};
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use std::ptr::{null, null_mut};
        use windows_sys::Win32::Foundation::{
            CloseHandle, ERROR_PIPE_CONNECTED, GetLastError, INVALID_HANDLE_VALUE,
        };
        use windows_sys::Win32::Storage::FileSystem::{PIPE_ACCESS_DUPLEX, ReadFile, WriteFile};
        use windows_sys::Win32::System::Pipes::{
            ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
            PIPE_TYPE_BYTE, PIPE_WAIT,
        };

        let pipe_name = format!(
            "exo-cinema-detail-retain-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let full = format!(r"\\.\pipe\{pipe_name}");
        let wide: Vec<u16> = OsStr::new(&full).encode_wide().chain(Some(0)).collect();
        let server_handle = unsafe {
            CreateNamedPipeW(
                wide.as_ptr(),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                1,
                65536,
                65536,
                0,
                null(),
            )
        };
        assert_ne!(server_handle, INVALID_HANDLE_VALUE);
        let server_addr = server_handle as usize;
        let (meta_tx, meta_rx) = std::sync::mpsc::channel();
        let server = std::thread::spawn(move || {
            let h = server_addr as windows_sys::Win32::Foundation::HANDLE;
            let connected = unsafe { ConnectNamedPipe(h, null_mut()) };
            if connected == 0 {
                assert_eq!(unsafe { GetLastError() }, ERROR_PIPE_CONNECTED);
            }
            let read_one = |h| -> Option<serde_json::Value> {
                let mut hdr = [0u8; 4];
                let mut got = 0usize;
                while got < 4 {
                    let mut n = 0u32;
                    let ok = unsafe {
                        ReadFile(
                            h,
                            hdr[got..].as_mut_ptr(),
                            (4 - got) as u32,
                            &mut n,
                            null_mut(),
                        )
                    };
                    if ok == 0 || n == 0 {
                        return None;
                    }
                    got += n as usize;
                }
                let len = decode_frame_len(hdr).ok()?;
                let mut body = vec![0u8; len];
                let mut pos = 0usize;
                while pos < len {
                    let mut n = 0u32;
                    let ok = unsafe {
                        ReadFile(
                            h,
                            body[pos..].as_mut_ptr(),
                            (len - pos) as u32,
                            &mut n,
                            null_mut(),
                        )
                    };
                    if ok == 0 || n == 0 {
                        return None;
                    }
                    pos += n as usize;
                }
                serde_json::from_slice(&body).ok()
            };
            let mut pending_replies: Vec<(u64, String)> = Vec::new();
            while let Some(msg) = read_one(h) {
                if msg["cmd"] == "jf"
                    && let Some(id) = msg["id"].as_u64()
                {
                    let op = msg["op"].as_str().unwrap_or_default().to_string();
                    if op == "meta" {
                        let _ = meta_tx.send(());
                    }
                    pending_replies.push((id, op));
                }
                if msg["cmd"] == "get" && msg["name"] == "detail-retain-done" {
                    break;
                }
            }
            for (id, op) in pending_replies {
                let data = if op == "sources" {
                    serde_json::json!([])
                } else {
                    serde_json::json!({ "id": "jf:other", "type": "movie", "name": "Other" })
                };
                let reply =
                    serde_json::json!({ "type": "reply", "id": id, "ok": true, "data": data });
                if let Ok(frame) = encode_frame(reply.to_string().as_bytes()) {
                    let mut written = 0u32;
                    unsafe {
                        let _ = WriteFile(
                            h,
                            frame.as_ptr(),
                            frame.len() as u32,
                            &mut written,
                            null_mut(),
                        );
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
            unsafe {
                DisconnectNamedPipe(h);
                CloseHandle(h);
            }
        });

        let client = cinema_rpc::CinemaRpcClient::connect(
            &pipe_name,
            std::time::Duration::from_secs(3),
            std::sync::Arc::new(|_| {}),
        )
        .expect("connect detail page to test host");

        let demo_detail = AppState::demo_fixture("detail");
        let mut detail = demo_detail.library.detail.clone().expect("demo detail");
        let same_id = "jf:retain-same-title".to_string();
        detail.id = same_id.clone();
        let versions = demo_detail.library.versions.clone();

        if let Ok(mut guard) = crate::shell::live_store().lock() {
            guard.initialized = true;
            guard.detail_id = Some(same_id.clone());
            guard.detail = Some(std::sync::Arc::new(detail));
            guard.detail_loading = false;
            guard.versions_id = Some(same_id.clone());
            guard.versions = Some(std::sync::Arc::new(versions));
        }

        let mut state = AppState::demo_fixture("home");
        state.set_rpc(client);
        let mut rt = render_screen(state);

        rt.update(|s, _| {
            crate::shell::open_detail(s, same_id.clone(), None);
        });
        rt.frame(0.1);
        assert!(!rt.state.library.detail_loading);
        assert!(rt.presented("detail-hero").is_some());
        assert!(rt.presented("detail-play").is_some());
        assert!(rt.presented("detail-versions-toggle").is_some());
        assert!(rt.presented("detail-skeleton-words").is_none());

        rt.update(|s, _| {
            crate::shell::open_detail(s, "jf:different-title".into(), None);
        });
        rt.frame(0.2);
        rt.settle_all();
        rt.frame(0.3);
        assert!(rt.state.library.detail_loading);
        assert!(rt.presented("detail-skeleton-words").is_some());
        assert!(rt.presented("detail-play").is_none());
        assert!(rt.presented("detail-hero").is_none());

        for _ in 0..2 {
            meta_rx
                .recv_timeout(std::time::Duration::from_secs(3))
                .expect("expected jf meta request on pipe");
        }
        rt.update(|s, _| {
            if let Some(ref rpc) = s.rpc {
                let _ = rpc.send_get("detail-retain-done");
            }
        });
        server.join().unwrap();
        rt.update(|s, _| s.shutdown());
    }

    #[test]
    fn loading_skeleton_hero_sits_exactly_where_the_loaded_hero_will() {
        for size in [(1280.0, 800.0), (640.0, 400.0)] {
            let loaded = render_screen_at(AppState::demo_fixture("detail"), size);
            let loaded_hero = rect_of(&loaded, "detail-hero");
            let mut state = AppState::demo_fixture("detail");
            state.library.detail_loading = true;
            let skeleton = render_screen_at(state, size);
            let skeleton_hero = rect_of(&skeleton, "detail-skeleton-hero");
            for axis in 0..4 {
                assert!(
                    (skeleton_hero[axis] - loaded_hero[axis]).abs() <= 1.5,
                    "skeleton {skeleton_hero:?} != loaded hero {loaded_hero:?} at {size:?}"
                );
            }
            let title = rect_of(&skeleton, "detail-skeleton-title");
            assert!((title[0] - exo_kit::room_gutter(size.0)).abs() <= 1.5);
            assert!((title[1] - (loaded_hero[1] + loaded_hero[3])).abs() <= 1.5);
            assert!(skeleton.presented("detail-skeleton-words").is_some());
        }
    }

    #[test]
    fn series_with_no_episodes_shows_a_quiet_line_not_an_empty_heading() {
        let loaded = render_screen(AppState::demo_fixture("detail"));
        assert!(loaded.presented("detail-episodes-head-block").is_some());
        assert!(loaded.presented("detail-episodes-empty").is_none());

        let mut state = AppState::demo_fixture("detail");
        if let Some(ref mut detail) = state.library.detail {
            detail.videos.clear();
        }
        let rt = render_screen(state);
        assert!(rt.presented("detail-episodes-head-block").is_none());
        assert!(rt.presented("detail-episodes-empty").is_some());
        assert!(rt.presented("detail-play").is_some());
    }

    #[cfg(windows)]
    #[test]
    fn loaded_player_page_requests_peek_ahead_on_the_scrub_grid() {
        use cinema_rpc::pipe::decode_frame_len;
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use std::ptr::{null, null_mut};
        use windows_sys::Win32::Foundation::{
            CloseHandle, ERROR_PIPE_CONNECTED, GetLastError, INVALID_HANDLE_VALUE,
        };
        use windows_sys::Win32::Storage::FileSystem::{PIPE_ACCESS_DUPLEX, ReadFile};
        use windows_sys::Win32::System::Pipes::{
            ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
            PIPE_TYPE_BYTE, PIPE_WAIT,
        };

        let pipe_name = format!(
            "exo-cinema-peek-ahead-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let full = format!(r"\\.\pipe\{pipe_name}");
        let wide: Vec<u16> = OsStr::new(&full).encode_wide().chain(Some(0)).collect();
        let server_handle = unsafe {
            CreateNamedPipeW(
                wide.as_ptr(),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                1,
                65536,
                65536,
                0,
                null(),
            )
        };
        assert_ne!(server_handle, INVALID_HANDLE_VALUE);
        let server_addr = server_handle as usize;
        let (request_tx, request_rx) = std::sync::mpsc::channel();
        let server = std::thread::spawn(move || {
            let h = server_addr as windows_sys::Win32::Foundation::HANDLE;
            let connected = unsafe { ConnectNamedPipe(h, null_mut()) };
            if connected == 0 {
                assert_eq!(unsafe { GetLastError() }, ERROR_PIPE_CONNECTED);
            }
            let read_one = |h| -> serde_json::Value {
                let mut hdr = [0u8; 4];
                let mut got = 0usize;
                while got < 4 {
                    let mut n = 0u32;
                    let ok = unsafe {
                        ReadFile(
                            h,
                            hdr[got..].as_mut_ptr(),
                            (4 - got) as u32,
                            &mut n,
                            null_mut(),
                        )
                    };
                    assert_ne!(ok, 0);
                    got += n as usize;
                }
                let len = decode_frame_len(hdr).unwrap();
                let mut body = vec![0u8; len];
                let mut pos = 0usize;
                while pos < len {
                    let mut n = 0u32;
                    let ok = unsafe {
                        ReadFile(
                            h,
                            body[pos..].as_mut_ptr(),
                            (len - pos) as u32,
                            &mut n,
                            null_mut(),
                        )
                    };
                    assert_ne!(ok, 0);
                    pos += n as usize;
                }
                serde_json::from_slice(&body).unwrap()
            };
            let mut tracks = false;
            let mut chapters = false;
            for _ in 0..12 {
                let request = read_one(h);
                match request["cmd"].as_str() {
                    Some("tracks") => tracks = true,
                    Some("chapters") => chapters = true,
                    Some("peek-ahead") => {
                        assert!(tracks && chapters);
                        request_tx.send(request).unwrap();
                        break;
                    }
                    _ => {}
                }
            }
            unsafe {
                DisconnectNamedPipe(h);
                CloseHandle(h);
            }
        });

        let client = cinema_rpc::CinemaRpcClient::connect(
            &pipe_name,
            std::time::Duration::from_secs(3),
            std::sync::Arc::new(|_| {}),
        )
        .expect("connect the player to its test host");
        let mut state = AppState::demo_fixture("player");
        state.player.duration = 5_400.0;
        state.set_rpc(client);
        if let Ok(mut guard) = crate::shell::live_store().lock() {
            guard.initialized = true;
        }
        let mut rt = render_screen(state);
        let generation = rt.state.player.peek.generation;
        rt.update(|s, _| {
            s.apply_host_message(cinema_rpc::HostMessage::Event {
                name: "file-loaded".into(),
                data: None,
            });
        });
        rt.frame(0.1);
        assert!(rt.presented("cinema-player").is_some());

        let request = request_rx
            .recv_timeout(std::time::Duration::from_secs(3))
            .expect("the loaded page asks the host to make preview pictures");
        assert_eq!(request["cmd"], "peek-ahead");
        assert_eq!(request["d"], 5_400.0);
        assert_eq!(request["step"], 9.0);
        assert_eq!(request["w"], 304);
        assert_eq!(request["h"], 171);
        assert_eq!(request["v"], generation + 1);
        server.join().unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn stationary_scrub_hover_snaps_peek_to_grid_and_displays_arriving_frame() {
        use cinema_rpc::pipe::decode_frame_len;
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use std::ptr::{null, null_mut};
        use windows_sys::Win32::Foundation::{
            CloseHandle, ERROR_PIPE_CONNECTED, GetLastError, INVALID_HANDLE_VALUE,
        };
        use windows_sys::Win32::Storage::FileSystem::{PIPE_ACCESS_DUPLEX, ReadFile};
        use windows_sys::Win32::System::Pipes::{
            ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
            PIPE_TYPE_BYTE, PIPE_WAIT,
        };

        let pipe_name = format!(
            "exo-cinema-peek-snap-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let full = format!(r"\\.\pipe\{pipe_name}");
        let wide: Vec<u16> = OsStr::new(&full).encode_wide().chain(Some(0)).collect();
        let server_handle = unsafe {
            CreateNamedPipeW(
                wide.as_ptr(),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                1,
                65536,
                65536,
                0,
                null(),
            )
        };
        assert_ne!(server_handle, INVALID_HANDLE_VALUE);
        let server_addr = server_handle as usize;
        let (request_tx, request_rx) = std::sync::mpsc::channel();
        let server = std::thread::spawn(move || {
            let h = server_addr as windows_sys::Win32::Foundation::HANDLE;
            let connected = unsafe { ConnectNamedPipe(h, null_mut()) };
            if connected == 0 {
                assert_eq!(unsafe { GetLastError() }, ERROR_PIPE_CONNECTED);
            }
            let read_one = |h| -> serde_json::Value {
                let mut hdr = [0u8; 4];
                let mut got = 0usize;
                while got < 4 {
                    let mut n = 0u32;
                    let ok = unsafe {
                        ReadFile(
                            h,
                            hdr[got..].as_mut_ptr(),
                            (4 - got) as u32,
                            &mut n,
                            null_mut(),
                        )
                    };
                    assert_ne!(ok, 0);
                    got += n as usize;
                }
                let len = decode_frame_len(hdr).unwrap();
                let mut body = vec![0u8; len];
                let mut pos = 0usize;
                while pos < len {
                    let mut n = 0u32;
                    let ok = unsafe {
                        ReadFile(
                            h,
                            body[pos..].as_mut_ptr(),
                            (len - pos) as u32,
                            &mut n,
                            null_mut(),
                        )
                    };
                    assert_ne!(ok, 0);
                    pos += n as usize;
                }
                serde_json::from_slice(&body).unwrap()
            };
            let mut got_peek = false;
            let mut got_intent = false;
            for _ in 0..16 {
                let request = read_one(h);
                match request["cmd"].as_str() {
                    Some("peek") => {
                        got_peek = true;
                        request_tx.send(request).unwrap();
                    }
                    Some("seek-intent") => {
                        got_intent = true;
                        request_tx.send(request).unwrap();
                    }
                    _ => {}
                }
                if got_peek && got_intent {
                    break;
                }
            }
            unsafe {
                DisconnectNamedPipe(h);
                CloseHandle(h);
            }
        });

        let client = cinema_rpc::CinemaRpcClient::connect(
            &pipe_name,
            std::time::Duration::from_secs(3),
            std::sync::Arc::new(|_| {}),
        )
        .expect("connect player to test host");
        let mut state = AppState::demo_fixture("player");
        state.player.duration = 5_400.0;
        state.set_rpc(client);
        if let Ok(mut guard) = crate::shell::live_store().lock() {
            guard.initialized = true;
        }
        let mut rt = render_screen(state);
        let scrub = rect_of(&rt, "player-scrub");
        let frac = 0.2513_f32;
        let x = scrub[0] + scrub[2] * frac;
        let y = scrub[1] + scrub[3] * 0.5;
        rt.pointer_move(x, y);
        rt.frame(0.1);
        assert!(rt.presented("player-peek-popover").is_some());
        assert!(rt.presented("player-peek-image").is_none());

        let exact_time = rt.state.player.peek.time;
        let generation = rt.state.player.peek.generation;
        let step = 9.0_f64;
        let expected_snapped = ((exact_time / step) + 1e-9).floor() * step;
        assert!(
            (exact_time - expected_snapped).abs() > 0.5,
            "test pointer should land off-grid: exact={exact_time}, snapped={expected_snapped}"
        );

        let mut peek_req = None;
        let mut intent_req = None;
        for _ in 0..2 {
            let msg = request_rx
                .recv_timeout(std::time::Duration::from_secs(3))
                .expect("receive peek and seek-intent commands");
            if msg["cmd"] == "peek" {
                peek_req = Some(msg);
            } else if msg["cmd"] == "seek-intent" {
                intent_req = Some(msg);
            }
        }
        let peek_req = peek_req.expect("peek command");
        let intent_req = intent_req.expect("seek-intent command");
        assert_eq!(peek_req["t"].as_f64(), Some(expected_snapped));
        assert_eq!(peek_req["v"].as_i64(), Some(i64::from(generation)));
        assert!(
            (intent_req["t"].as_f64().unwrap() - exact_time).abs() < 1e-6,
            "seek-intent keeps exact hover time"
        );
        server.join().unwrap();

        let frame = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../exo-kit/assets/brand/logo.png"
        );
        rt.update(|s, _| {
            s.apply_host_message(cinema_rpc::HostMessage::Peek(cinema_rpc::PeekPayload {
                v: Some(generation),
                t: Some(expected_snapped - 1e-12),
                path: Some(frame.into()),
                none: Some(false),
                ..Default::default()
            }));
        });
        rt.frame(0.2);
        assert!(rt.presented("player-peek-image").is_some());
    }

    #[test]
    fn scrub_previews_start_fresh_when_the_player_opens_another_item() {
        let mut rt = render_screen(AppState::demo_fixture("player"));
        let scrub = rect_of(&rt, "player-scrub");
        let x = scrub[0] + scrub[2] * 0.25;
        let y = scrub[1] + scrub[3] * 0.5;
        rt.pointer_move(x, y);
        rt.frame(0.1);
        assert!(rt.presented("player-peek-popover").is_some());

        let asked = rt.state.player.peek.time;
        let generation = rt.state.player.peek.generation;
        let frame = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../exo-kit/assets/brand/logo.png"
        );
        rt.update(|s, _| {
            s.apply_host_message(cinema_rpc::HostMessage::Peek(cinema_rpc::PeekPayload {
                v: Some(generation),
                t: Some(asked),
                path: Some(frame.into()),
                none: Some(false),
                ..Default::default()
            }));
        });
        rt.frame(0.2);
        assert!(rt.presented("player-peek-image").is_some());

        rt.update(|s, _| {
            s.player.peek.none = true;
            crate::shell::play_item(s, "jf:next".into(), false, None, "Next".into(), None);
        });
        rt.frame(0.3);
        assert_eq!(rt.state.player.item_id.as_deref(), Some("jf:next"));
        assert_eq!(rt.state.player.peek.generation, generation + 1);
        assert!(rt.state.player.peek.path.is_none());
        assert!(!rt.state.player.peek.none);
        assert!(rt.presented("player-peek-image").is_none());

        rt.update(|s, _| {
            s.apply_host_message(cinema_rpc::HostMessage::Peek(cinema_rpc::PeekPayload {
                v: Some(generation),
                t: Some(asked),
                path: Some(frame.into()),
                none: Some(true),
                ..Default::default()
            }));
        });
        rt.pointer_move(x, y);
        rt.frame(0.4);
        assert!(rt.state.player.peek.path.is_none());
        assert!(rt.presented("player-peek-image").is_none());
    }

    #[test]
    fn host_stream_changes_and_no_picture_answers_clear_the_scrub_frame() {
        let mut rt = render_screen(AppState::demo_fixture("player"));
        let scrub = rect_of(&rt, "player-scrub");
        let x = scrub[0] + scrub[2] * 0.25;
        let y = scrub[1] + scrub[3] * 0.5;
        rt.pointer_move(x, y);
        rt.frame(0.1);
        let first_hover_generation = rt.state.player.peek.generation;
        let asked = rt.state.player.peek.time;
        let frame = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../exo-kit/assets/brand/logo.png"
        );
        rt.update(|s, _| {
            s.apply_host_message(cinema_rpc::HostMessage::Peek(cinema_rpc::PeekPayload {
                v: Some(first_hover_generation),
                t: Some(asked),
                path: Some(frame.into()),
                none: Some(false),
                ..Default::default()
            }));
        });
        rt.frame(0.2);
        assert!(rt.presented("player-peek-image").is_some());

        rt.update(|s, _| {
            s.apply_host_message(cinema_rpc::HostMessage::Peek(cinema_rpc::PeekPayload {
                v: Some(first_hover_generation),
                t: Some(asked),
                path: Some(frame.into()),
                none: Some(true),
                ..Default::default()
            }));
        });
        rt.frame(0.3);
        assert!(rt.state.player.peek.path.is_none());
        assert!(rt.presented("player-peek-image").is_none());

        rt.update(|s, _| {
            s.apply_host_message(cinema_rpc::HostMessage::Playing {
                title: Some("Host choice".into()),
                started: None,
            });
        });
        rt.frame(0.4);
        assert!(rt.state.player.peek.generation > first_hover_generation);
        assert!(!rt.state.player.peek.visible);
        let after_playing = rt.state.player.peek.generation;
        rt.update(|s, _| {
            s.player.peek.path = Some(frame.into());
            s.player.peek.none = true;
            s.apply_host_message(cinema_rpc::HostMessage::Event {
                name: "file-loaded".into(),
                data: None,
            });
        });
        assert_eq!(rt.state.player.peek.generation, after_playing + 1);
        assert!(rt.state.player.peek.path.is_none());
        assert!(!rt.state.player.peek.none);
        rt.update(|s, _| {
            s.apply_host_message(cinema_rpc::HostMessage::Prop {
                name: "duration".into(),
                value: Some(serde_json::json!(8040.0)),
            });
        });

        rt.pointer_move(x, y);
        rt.frame(0.5);
        let bucket_generation = rt.state.player.peek.generation;
        rt.pointer_move(scrub[0] + scrub[2] * 0.75, y);
        rt.frame(0.6);
        assert!(rt.state.player.peek.generation > bucket_generation);
    }

    #[test]
    fn player_route_uses_transparent_root_for_video_underlay() {
        let rt = render_screen(AppState::demo_fixture("player"));
        assert!(rt.presented("cinema-player").is_some());
        assert!(rt.presented("player-osd-bar").is_some());
        assert!(rt.presented("player-osd-title").is_some());

        let opaque_full_rects: Vec<_> = rt
            .instances
            .iter()
            .filter(|i| {
                i.params[1] == KIND_RECT
                    && i.rect[2] >= 1270.0
                    && i.rect[3] >= 790.0
                    && i.fill[3] > 0.01
            })
            .collect();
        assert!(
            opaque_full_rects.is_empty(),
            "player stage must remain transparent over libmpv, found full-viewport fill: {opaque_full_rects:?}"
        );
    }

    #[test]
    fn player_chrome_stays_out_of_the_bars_band() {
        let rt = render_screen(AppState::demo_fixture("player"));
        let bar = rect_of(&rt, "top-bar");
        let title = rect_of(&rt, "player-osd-title");
        assert!(
            title[1] >= bar[1] + bar[3],
            "the player's own chrome starts below the bar: {title:?} under {bar:?}"
        );
        for key in ["search-capsule", "nav-capsule", "titlebar-tools"] {
            let capsule = rect_of(&rt, key);
            assert!(rt.state.player.glass_rects.is_empty());
            for own_key in [
                "player-back",
                "player-osd-title",
                "player-osd-bar",
                "player-btn-tracks",
            ] {
                if let Some((own, _)) = rt.presented(own_key) {
                    let overlap = own[0] < capsule[0] + capsule[2]
                        && own[0] + own[2] > capsule[0]
                        && own[1] < capsule[1] + capsule[3]
                        && own[1] + own[3] > capsule[1];
                    assert!(!overlap, "{own_key} {own:?} overlaps {key} {capsule:?}");
                }
            }
        }
        for key in ["player-top-left", "player-top-right"] {
            assert!(
                rt.presented(key).is_none(),
                "{key} duplicates the bar's capsules"
            );
        }
    }

    fn assert_void_sheet(fills: &[[f32; 4]], what: &str) {
        let void = [BG.r, BG.g, BG.b, BG.a];
        assert!(
            fills
                .iter()
                .any(|f| (0..4).all(|i| (f[i] - void[i]).abs() < 1.0e-4)),
            "{what} must fill with the kit's opaque void black {void:?}: {fills:?}"
        );
    }

    fn assert_opaque_sheet(fills: &[[f32; 4]], what: &str) {
        assert!(
            fills.iter().any(|f| f[3] >= 0.95 && f[0] <= 0.02),
            "{what} must be an opaque sheet over the dim: {fills:?}"
        );
    }

    #[test]
    fn void_fill_is_opaque_across_sheets() {
        let rt = render_screen(AppState::demo_fixture("onboarding"));
        assert!(rt.presented("cinema-onboarding").is_some());
        let fills = rect_fills_for_key(&rt, "cinema-onboarding");
        assert_void_sheet(&fills, "onboarding/cinema-onboarding");

        let mut state = AppState::demo_fixture("home");
        state.open_settings(SettingsTab::General);
        let rt = render_screen(state);
        let sheet = rect_of(&rt, "cinema-settings");
        assert!(
            sheet[2] < 1280.0 && sheet[3] < 800.0,
            "settings is a sheet smaller than the room, not a full-window fill: {sheet:?}"
        );
        let fills = rect_fills_for_key(&rt, "cinema-settings");
        assert_opaque_sheet(&fills, "settings sheet");

        let rt = render_screen(AppState::demo_fixture("whats-new"));
        let fills = rect_fills_for_key(&rt, "whats-new-dialog");
        assert_opaque_sheet(&fills, "whats-new-dialog");

        let mut upd_state = AppState::demo_fixture("home");
        upd_state.updates.sheet_open = true;
        let rt = render_screen(upd_state);
        let fills = rect_fills_for_key(&rt, "update-offer-dialog");
        assert_opaque_sheet(&fills, "update-offer-dialog");
    }

    #[test]
    fn glass_rect_builder_scales_and_clears_when_hidden_or_solid() {
        let entries = [
            (GlassSurfaceKind::Pill, [14.0, 12.0, 260.0, 38.0], 999.0),
            (GlassSurfaceKind::Pill, [150.0, 720.0, 980.0, 58.0], 999.0),
            (GlassSurfaceKind::Panel, [910.0, 58.0, 356.0, 420.0], 18.0),
        ];

        let (hidden_rects, hidden_lift) =
            build_glass_rects(false, false, 1.5, 800.0, Some(720.0), &entries);
        assert!(hidden_rects.is_empty());
        assert_eq!(hidden_lift, 0.0);

        let (solid_rects, solid_lift) =
            build_glass_rects(true, true, 1.5, 800.0, Some(720.0), &entries);
        assert!(solid_rects.is_empty());
        assert_eq!(solid_lift, 132.0);

        let (rects, lift) = build_glass_rects(true, false, 1.5, 800.0, Some(720.0), &entries);
        assert_eq!(rects.len(), 3);
        assert_eq!(lift, 132.0);

        assert_eq!(rects[0].x, 21.0);
        assert_eq!(rects[0].y, 18.0);
        assert_eq!(rects[0].w, 390.0);
        assert_eq!(rects[0].h, 57.0);
        assert_eq!(rects[0].r, 28.5);
        assert_eq!(rects[0].k, 0);
        assert_eq!(rects[0].a, 1.0);

        assert_eq!(rects[2].k, 1);
        assert_eq!(rects[2].r, 27.0);
    }

    #[test]
    fn heartbeat_arms_at_one_hertz() {
        assert!(!crate::heartbeat_due(10.0, 10.9));
        assert!(crate::heartbeat_due(10.0, 11.0));
        assert!(crate::should_arm_heartbeat(true));
        assert!(!crate::should_arm_heartbeat(false));
    }

    #[test]
    fn an_updates_picture_fades_only_into_the_app_itself() {
        let up = || AppState {
            host_connected: true,
            ..AppState::default()
        };
        assert!(crate::shows_its_screen(&up(), || true));
        assert!(
            !crate::shows_its_screen(&up(), || false),
            "not before the library is on it"
        );

        let mut intro = AppState::with_intro();
        intro.host_connected = true;
        assert!(!crate::shows_its_screen(&intro, || true), "not the intro");

        let mut waiting = up();
        waiting.waiting_for_local_library = true;
        assert!(
            !crate::shows_its_screen(&waiting, || true),
            "not the wait for the host"
        );

        let mut alone = up();
        alone.host_connected = false;
        assert!(
            !crate::shows_its_screen(&alone, || true),
            "not without the host"
        );
    }

    #[test]
    fn only_the_visible_controls_move_subtitles_without_creating_blur_rectangles() {
        let mut state = AppState {
            route: Route::Player,
            ..Default::default()
        };
        crate::player::clear_all_glass_rects(&mut state);
        state.player.osd_visible = true;
        crate::player::report_controls_top(&mut state, 700.0);
        crate::player::sync_glass_rects(&mut state, 1.5, 800.0);
        assert!(state.player.glass_rects.is_empty());
        assert_eq!(state.player.subtitle_lift, 162.0);
        state.player.buffering = true;
        state.player.tracks_menu_open = true;
        state.player.stats_open = true;
        state.player.osd_visible = false;
        crate::player::sync_glass_rects(&mut state, 1.5, 800.0);
        assert!(state.player.glass_rects.is_empty());
        assert_eq!(state.player.subtitle_lift, 0.0);
        state.player.osd_visible = true;
        crate::player::sync_glass_rects(&mut state, 1.0, 720.0);
        assert_eq!(state.player.subtitle_lift, 28.0);
        state.window_minimized = true;
        crate::player::sync_glass_rects(&mut state, 1.0, 720.0);
        assert_eq!(state.player.subtitle_lift, 0.0);
        crate::player::clear_all_glass_rects(&mut state);
    }

    fn episode_playing_state() -> AppState {
        let mut state = AppState::demo_fixture("player");
        state.player.item_id = Some("jf:ep2".into());
        state.player.show_id = Some("jf:show-1".into());
        state.player.duration = 1800.0;
        state.player.position = 1780.0;
        state.player.skip_prompt = None;
        state.player.up_next_countdown = None;
        state.prefs.autoplay_next = true;
        state
    }

    #[test]
    fn playback_tick_surfaces_skip_intro_and_the_real_pill_seeks() {
        let mut state = episode_playing_state();
        state.player.position = 100.0;
        let mut rt = render_screen(state);
        assert!(rt.presented("player-skip-pill").is_none());
        rt.update(|s, tx| {
            crate::player::tick_playback(s, 100.0, 0.0, tx);
        });
        rt.frame(0.1);
        let pill = rect_of(&rt, "player-skip-pill");
        assert_eq!(
            rt.state.player.skip_prompt.as_ref().map(|p| p.target_time),
            Some(740.0)
        );
        rt.pointer_down(pill[0] + pill[2] * 0.5, pill[1] + pill[3] * 0.5);
        rt.pointer_up(pill[0] + pill[2] * 0.5, pill[1] + pill[3] * 0.5);
        rt.frame(0.2);
        assert_eq!(rt.state.player.position, 740.0);
    }

    #[test]
    fn up_next_counts_down_and_its_button_plays_the_new_item() {
        let mut rt = render_screen(episode_playing_state());
        assert!(rt.presented("player-up-next").is_none());
        rt.update(|s, tx| {
            crate::player::tick_playback(s, 100.0, 0.0, tx);
        });
        rt.frame(0.1);
        assert_eq!(rt.state.player.up_next_countdown, Some(10.0));
        let play = rect_of(&rt, "player-up-next-play");
        rt.pointer_down(play[0] + play[2] * 0.5, play[1] + play[3] * 0.5);
        rt.pointer_up(play[0] + play[2] * 0.5, play[1] + play[3] * 0.5);
        rt.frame(0.2);
        assert_eq!(rt.state.player.item_id.as_deref(), Some("jf:ep-3"));
        assert_eq!(rt.state.player.show_id.as_deref(), Some("jf:show-1"));
        assert!(
            rt.state
                .player
                .title
                .starts_with("Meridian Station · S1:E3")
        );
        assert!(rt.state.player.up_next.is_none());

        let mut state = episode_playing_state();
        state.player.up_next_countdown = Some(0.1);
        let mut rt = render_screen(state);
        rt.update(|s, tx| {
            crate::player::tick_playback(s, 100.0, 0.25, tx);
        });
        rt.frame(0.1);
        assert_eq!(rt.state.player.item_id.as_deref(), Some("jf:ep-3"));
        assert_eq!(rt.state.player.up_next_countdown, None);
    }

    #[test]
    fn clean_end_of_file_plays_next_including_an_answer_already_in_flight() {
        let mut state = episode_playing_state();
        state.player.position = 1800.0;
        let mut rt = render_screen(state);
        rt.update(|s, _| {
            s.apply_host_message(cinema_rpc::HostMessage::Event {
                name: "end-file".into(),
                data: Some(serde_json::json!({ "reason": 0, "error": null })),
            });
        });
        rt.frame(0.1);
        assert_eq!(rt.state.player.item_id.as_deref(), Some("jf:ep-3"));
        assert!(rt.state.player.error.is_none());

        let mut state = episode_playing_state();
        state.player.position = 1800.0;
        state.player.up_next = None;
        state.player.up_next_for = Some("jf:ep2".into());
        let next = AppState::demo_fixture("player").player.up_next;
        let mut rt = render_screen(state);
        rt.update(|s, _| {
            s.apply_host_message(cinema_rpc::HostMessage::Event {
                name: "end-file".into(),
                data: Some(serde_json::json!({ "reason": 0, "error": null })),
            });
            assert!(s.player.up_next_play_on_answer);
            if let Ok(mut guard) = crate::shell::live_store().lock() {
                guard.up_next_answer = Some(("jf:ep2".into(), next.clone(), false));
            }
            assert!(crate::shell::drain_up_next(s));
        });
        rt.frame(0.1);
        assert_eq!(rt.state.player.item_id.as_deref(), Some("jf:ep-3"));
        assert!(!rt.state.player.up_next_play_on_answer);

        let mut state = episode_playing_state();
        state.player.position = 1800.0;
        state.prefs.autoplay_next = false;
        let mut rt = render_screen(state);
        rt.update(|s, _| {
            s.apply_host_message(cinema_rpc::HostMessage::Event {
                name: "end-file".into(),
                data: Some(serde_json::json!({ "reason": 0, "error": null })),
            });
        });
        assert_eq!(rt.state.player.item_id.as_deref(), Some("jf:ep2"));
    }

    #[cfg(windows)]
    #[test]
    fn in_flight_next_episode_ignores_previous_episode_eof_and_ticks() {
        use cinema_rpc::pipe::{decode_frame_len, encode_frame};
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use std::ptr::{null, null_mut};
        use windows_sys::Win32::Foundation::{
            CloseHandle, ERROR_PIPE_CONNECTED, GetLastError, INVALID_HANDLE_VALUE,
        };
        use windows_sys::Win32::Storage::FileSystem::{PIPE_ACCESS_DUPLEX, ReadFile, WriteFile};
        use windows_sys::Win32::System::Pipes::{
            ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
            PIPE_TYPE_BYTE, PIPE_WAIT,
        };

        let pipe_name = format!(
            "exo-cinema-await-load-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let full = format!(r"\\.\pipe\{pipe_name}");
        let wide: Vec<u16> = OsStr::new(&full).encode_wide().chain(Some(0)).collect();
        let server_handle = unsafe {
            CreateNamedPipeW(
                wide.as_ptr(),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                1,
                65536,
                65536,
                0,
                null(),
            )
        };
        assert_ne!(server_handle, INVALID_HANDLE_VALUE);
        let server_addr = server_handle as usize;
        let (cmd_tx, cmd_rx) = std::sync::mpsc::channel();
        let server = std::thread::spawn(move || {
            let h = server_addr as windows_sys::Win32::Foundation::HANDLE;
            let connected = unsafe { ConnectNamedPipe(h, null_mut()) };
            if connected == 0 {
                assert_eq!(unsafe { GetLastError() }, ERROR_PIPE_CONNECTED);
            }
            let read_one = |h| -> Option<serde_json::Value> {
                let mut hdr = [0u8; 4];
                let mut got = 0usize;
                while got < 4 {
                    let mut n = 0u32;
                    let ok = unsafe {
                        ReadFile(
                            h,
                            hdr[got..].as_mut_ptr(),
                            (4 - got) as u32,
                            &mut n,
                            null_mut(),
                        )
                    };
                    if ok == 0 || n == 0 {
                        return None;
                    }
                    got += n as usize;
                }
                let len = decode_frame_len(hdr).ok()?;
                let mut body = vec![0u8; len];
                let mut pos = 0usize;
                while pos < len {
                    let mut n = 0u32;
                    let ok = unsafe {
                        ReadFile(
                            h,
                            body[pos..].as_mut_ptr(),
                            (len - pos) as u32,
                            &mut n,
                            null_mut(),
                        )
                    };
                    if ok == 0 || n == 0 {
                        return None;
                    }
                    pos += n as usize;
                }
                serde_json::from_slice(&body).ok()
            };
            let mut pending_replies: Vec<u64> = Vec::new();
            while let Some(msg) = read_one(h) {
                if msg["cmd"] == "jf"
                    && let Some(id) = msg["id"].as_u64()
                {
                    pending_replies.push(id);
                }
                let done = msg["cmd"] == "get" && msg["name"] == "test-done";
                let _ = cmd_tx.send(msg);
                if done {
                    break;
                }
            }
            for id in pending_replies {
                let reply =
                    serde_json::json!({ "type": "reply", "id": id, "ok": true, "data": {} });
                if let Ok(frame) = encode_frame(reply.to_string().as_bytes()) {
                    let mut written = 0u32;
                    unsafe {
                        let _ = WriteFile(
                            h,
                            frame.as_ptr(),
                            frame.len() as u32,
                            &mut written,
                            null_mut(),
                        );
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
            unsafe {
                DisconnectNamedPipe(h);
                CloseHandle(h);
            }
        });

        let client = cinema_rpc::CinemaRpcClient::connect(
            &pipe_name,
            std::time::Duration::from_secs(3),
            std::sync::Arc::new(|_| {}),
        )
        .expect("connect player to test host");
        let mut state = episode_playing_state();
        state.player.position = 1799.6;
        state.set_rpc(client);
        if let Ok(mut guard) = crate::shell::live_store().lock() {
            guard.initialized = true;
        }
        let mut rt = render_screen(state);

        rt.update(|s, tx| {
            crate::player::tick_playback(s, 100.0, 0.0, tx);
        });
        rt.frame(0.1);
        assert_eq!(rt.state.player.item_id.as_deref(), Some("jf:ep-3"));
        assert_eq!(rt.state.player.position, 0.0);
        assert!(rt.state.player.awaiting_load);

        rt.update(|s, tx| {
            s.apply_host_message(cinema_rpc::HostMessage::Prop {
                name: "duration".into(),
                value: Some(serde_json::json!(1800.0)),
            });
            s.apply_host_message(cinema_rpc::HostMessage::Prop {
                name: "time-pos".into(),
                value: Some(serde_json::json!(1799.8)),
            });
            s.apply_host_message(cinema_rpc::HostMessage::Event {
                name: "end-file".into(),
                data: Some(serde_json::json!({ "reason": 0, "error": null })),
            });
            crate::player::tick_playback(s, 101.0, 1.0, tx);
        });
        rt.frame(0.2);
        assert_eq!(rt.state.player.item_id.as_deref(), Some("jf:ep-3"));
        assert!(rt.state.player.up_next_for.is_none());
        assert!(rt.state.player.skip_prompt.is_none());
        assert!(rt.state.player.up_next_countdown.is_none());
        assert!(rt.presented("player-up-next").is_none());

        rt.update(|s, _| {
            s.apply_host_message(cinema_rpc::HostMessage::Playing {
                title: Some("Meridian Station · S1:E3".into()),
                started: Some(true),
            });
        });
        rt.frame(0.3);
        assert!(!rt.state.player.awaiting_load);
        assert_eq!(rt.state.player.position, 0.0);

        rt.update(|s, _| {
            s.player.awaiting_load = true;
            s.apply_host_message(cinema_rpc::HostMessage::Event {
                name: "file-loaded".into(),
                data: None,
            });
        });
        assert!(!rt.state.player.awaiting_load);

        let mut sent = Vec::new();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while !sent
            .iter()
            .any(|m: &serde_json::Value| m["cmd"] == "jf" && m["op"] == "play")
        {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            let msg = cmd_rx
                .recv_timeout(left)
                .expect("expected jf play command on pipe");
            sent.push(msg);
        }
        rt.update(|s, _| {
            if let Some(ref rpc) = s.rpc {
                let _ = rpc.send_get("test-done");
            }
        });
        server.join().unwrap();
        sent.extend(cmd_rx.try_iter());
        rt.update(|s, _| s.shutdown());
        assert!(
            sent.iter()
                .any(|m| m["cmd"] == "jf" && m["op"] == "play" && m["args"]["id"] == "jf:ep-3"),
            "expected jf play for ep-3, got: {sent:?}"
        );
        assert!(
            !sent
                .iter()
                .any(|m| m["cmd"] == "jf" && m["op"] == "next" && m["args"]["id"] == "jf:ep-3"),
            "previous episode EOF must not request next for ep-3: {sent:?}"
        );
        assert!(
            !sent.iter().any(|m| m["cmd"] == "peek-ahead"),
            "stale duration during awaiting_load must not trigger peek-ahead: {sent:?}"
        );
    }

    #[test]
    fn media_key_next_and_paused_or_disabled_autoplay_respect_state() {
        let mut home = AppState::demo_fixture("home");
        home.player.up_next = AppState::demo_fixture("player").player.up_next;
        home.player.item_id = Some("jf:ep2".into());
        let mut rt = render_screen(home);
        rt.update(|s, _| {
            s.apply_host_message(cinema_rpc::HostMessage::MediaKey { key: "next".into() });
        });
        rt.frame(0.1);
        assert_eq!(rt.state.route, Route::Home);
        assert_eq!(rt.state.player.item_id.as_deref(), Some("jf:ep2"));

        let mut rt = render_screen(episode_playing_state());
        rt.update(|s, _| {
            s.apply_host_message(cinema_rpc::HostMessage::MediaKey { key: "next".into() });
        });
        rt.frame(0.1);
        assert_eq!(rt.state.player.item_id.as_deref(), Some("jf:ep-3"));

        let mut paused = episode_playing_state();
        paused.player.position = 1799.6;
        paused.player.paused = true;
        let mut rt = render_screen(paused);
        rt.update(|s, tx| {
            crate::player::tick_playback(s, 100.0, 0.0, tx);
        });
        rt.frame(0.1);
        assert_eq!(rt.state.player.item_id.as_deref(), Some("jf:ep2"));

        let mut midflight = episode_playing_state();
        midflight.player.position = 1800.0;
        midflight.player.up_next = None;
        midflight.player.up_next_for = Some("jf:ep2".into());
        let next = AppState::demo_fixture("player").player.up_next;
        let mut rt = render_screen(midflight);
        rt.update(|s, _| {
            s.apply_host_message(cinema_rpc::HostMessage::Event {
                name: "end-file".into(),
                data: Some(serde_json::json!({ "reason": 0, "error": null })),
            });
            assert!(s.player.up_next_play_on_answer);
            s.prefs.autoplay_next = false;
            if let Ok(mut guard) = crate::shell::live_store().lock() {
                guard.up_next_answer = Some(("jf:ep2".into(), next.clone(), false));
            }
            assert!(crate::shell::drain_up_next(s));
        });
        rt.frame(0.1);
        assert_eq!(rt.state.player.item_id.as_deref(), Some("jf:ep2"));
        assert!(!rt.state.player.up_next_play_on_answer);
    }

    #[test]
    fn item_transition_clears_active_scrub_drag_and_resets_position() {
        let mut rt = render_screen(episode_playing_state());
        let scrub = rect_of(&rt, "player-scrub");
        let x = scrub[0] + scrub[2] * 0.5;
        let y = scrub[1] + scrub[3] * 0.5;
        rt.pointer_down(x, y);
        rt.pointer_move(x + 12.0, y);
        rt.frame(0.1);
        assert!(crate::player::scrub_dragging());
        assert!(rt.state.player.position > 100.0);

        rt.update(|s, _| {
            crate::shell::play_item(s, "jf:ep-3".into(), false, None, "Episode 3".into(), None);
        });
        rt.frame(0.2);
        assert!(!crate::player::scrub_dragging());
        assert_eq!(rt.state.player.position, 0.0);

        rt.update(|s, _| {
            s.apply_host_message(cinema_rpc::HostMessage::Prop {
                name: "time-pos".into(),
                value: Some(serde_json::json!(14.5)),
            });
        });
        rt.frame(0.3);
        assert_eq!(rt.state.player.position, 14.5);
    }

    #[test]
    fn hidden_osd_leaves_no_title_or_controls_glass_during_buffering() {
        let mut rt = render_screen(AppState::demo_fixture("player"));
        let _ = rect_of(&rt, "player-osd-title");
        let _ = rect_of(&rt, "player-osd-bar");
        assert!(rt.state.player.glass_rects.is_empty());
        rt.update(|s, _| {
            s.player.osd_visible = false;
            s.player.buffering = true;
            crate::player::refresh_glass_rects(s);
        });
        rt.settle_all();
        rt.frame(0.1);
        assert!(rt.presented("player-osd-title").is_none());
        assert!(rt.presented("player-osd-bar").is_none());
        assert!(rt.presented("player-buffering-pill").is_some());
        assert!(rt.state.player.glass_rects.is_empty());
        assert_eq!(rt.state.player.subtitle_lift, 0.0);
    }

    #[test]
    fn whats_new_json_has_beta_0_1_0_release_schema() {
        let releases = load_whats_new_releases();
        assert!(!releases.is_empty());
        let head = &releases[0];
        assert_eq!(head.version, "0.1.0");
        assert!(head.items.len() >= 3);
        let combined: String = head
            .items
            .iter()
            .map(|i| format!("{} {}", i.title, i.detail))
            .collect::<Vec<_>>()
            .join(" ");
        assert!(!combined.is_empty());
        for stale in ["amoled", "obsidian", "webview2", "native rust rune"] {
            assert!(
                !combined.to_lowercase().contains(stale),
                "What's New no longer claims {stale}: {combined}"
            );
        }

        for rel in &releases {
            assert!(!rel.version.is_empty());
            assert!(!rel.items.is_empty());
            for item in &rel.items {
                assert!(!item.icon.is_empty());
                assert!(!item.title.is_empty());
                assert!(!item.detail.is_empty());
            }
        }
    }

    #[test]
    fn settings_tabs_onboarding_steps_and_formatters_work() {
        for tab in [
            SettingsTab::General,
            SettingsTab::Playback,
            SettingsTab::Server,
            SettingsTab::About,
        ] {
            let mut s = AppState::demo_fixture("settings");
            s.settings_tab = tab;
            let rt = render_screen(s);
            assert!(rt.presented("cinema-settings").is_some());
        }

        let rt = render_screen(AppState::demo_fixture("onboarding"));
        assert!(rt.presented("cinema-onboarding").is_some());

        assert_eq!(format_time(0.0), "0:00");
        assert_eq!(format_time(125.0), "2:05");
        assert_eq!(format_time(3661.0), "1:01:01");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2 * 1024 * 1024), "2.0 MB");
        assert_eq!(
            gpu_adapter_label(r#"{"gpu":"NVIDIA GeForce RTX 4090"}"#),
            "NVIDIA GeForce RTX 4090"
        );

        let mut rt = render_screen(AppState::demo_fixture("player"));
        rt.update(|s, _| {
            s.player.tracks_menu_open = true;
            s.player.up_next_countdown = Some(8.0);
        });
        rt.frame(2.0 / 60.0);
        assert!(rt.presented("player-tracks-panel").is_some());
        assert!(rt.presented("player-up-next").is_some());

        rt.update(|s, _| {
            s.player.tracks_menu_open = false;
            s.player.stats_open = true;
            s.player.buffering = true;
        });
        rt.frame(3.0 / 60.0);
        assert!(rt.presented("player-stats-panel").is_some());
        assert!(rt.presented("player-buffering-pill").is_some());

        let mut ob_rt = render_screen(AppState::demo_fixture("onboarding"));
        ob_rt.update(|s, _| {
            s.app_info.onboarded = true;
            s.navigate(Route::Home);
        });
        ob_rt.frame(4.0 / 60.0);
        assert_eq!(ob_rt.state.route, Route::Home);
    }

    fn rect_of(rt: &Runtime<AppState>, key: &str) -> [f32; 4] {
        rt.presented(key)
            .unwrap_or_else(|| panic!("missing {key}"))
            .0
    }

    #[test]
    fn top_bar_is_three_capsules_in_one_band() {
        for screen in ["home", "movies", "shows", "watch"] {
            let rt = render_screen(AppState::demo_fixture(screen));
            assert!(rt.presented("cinema-titlebar").is_none());
            assert!(rt.presented("top-bar").is_some(), "{screen} has no bar");
            for key in ["search-capsule", "nav-capsule", "titlebar-tools"] {
                let capsule = rect_of(&rt, key);
                assert!(
                    (capsule[3] - TOP_BAR_CAPSULE_H).abs() < 0.5,
                    "{screen} {key} h={}",
                    capsule[3]
                );
                assert!(
                    (capsule[1] - TOP_BAR_CAPSULE_Y).abs() < 0.5,
                    "{screen} {key} y={}",
                    capsule[1]
                );
            }
            let search = rect_of(&rt, "search-capsule");
            let nav = rect_of(&rt, "nav-capsule");
            let tools = rect_of(&rt, "titlebar-tools");
            assert!((search[0] - TOP_BAR_X).abs() < 0.5, "{screen} search x");
            assert!(
                nav[0] > search[0] + search[2] && nav[0] + nav[2] < tools[0],
                "{screen}: capsules overlap or wrap"
            );
            assert!(
                (tools[0] + tools[2] - (1280.0 - TOP_BAR_X)).abs() < 1.0,
                "{screen} tools x={}",
                tools[0]
            );
            let strips: Vec<[f32; 4]> = rt
                .instances
                .iter()
                .filter(|i| {
                    i.params[1] == KIND_RECT
                        && i.rect[1] <= 1.0
                        && i.rect[3] <= TOP_BAR_H + 1.0
                        && i.rect[2] >= 1270.0
                        && i.fill[3] > 0.01
                })
                .map(|i| i.rect)
                .collect();
            assert!(
                strips.is_empty(),
                "{screen}: the bar is capsules, not a strip: {strips:?}"
            );
        }
    }

    #[test]
    fn the_bar_overlays_content_instead_of_pushing_it_down() {
        let rt = render_screen(AppState::demo_fixture("home"));
        let bar = rect_of(&rt, "top-bar");
        assert!(
            bar[1].abs() < 0.5 && (bar[3] - TOP_BAR_H).abs() < 0.5,
            "the bar is pinned to the top of the window: {bar:?}"
        );
        let hero = rect_of(&rt, "home-hero");
        assert!(
            hero[1].abs() < 1.0,
            "the home hero bleeds under the bar: {hero:?}"
        );

        for (size, top) in [
            ((640.0, 400.0), exo_kit::TOP_BAR_ROOM_INSET),
            (
                (1280.0, 800.0),
                exo_kit::TOP_BAR_ROOM_INSET + exo_kit::SPACE_8,
            ),
            ((1920.0, 1080.0), PAGE_TOP),
        ] {
            let rt = render_screen_at(AppState::demo_fixture("watch"), size);
            let head = rect_of(&rt, "watch-head-block");
            assert!(
                (head[1] - top).abs() < 1.0 && head[1] >= TOP_BAR_H,
                "a padded page clears the bar once, at {top} for {size:?}: {head:?}"
            );
        }

        let rt = render_screen(AppState::demo_fixture("detail"));
        let hero = rect_of(&rt, "detail-hero");
        assert!(
            hero[1].abs() < 1.0,
            "the detail hero bleeds under the bar: {hero:?}"
        );
        let back = rect_of(&rt, "detail-back");
        let search = rect_of(&rt, "search-capsule");
        let overlap = back[0] < search[0] + search[2]
            && back[0] + back[2] > search[0]
            && back[1] < search[1] + search[3]
            && back[1] + back[3] > search[1];
        assert!(
            !overlap,
            "the detail back pill sits under the search capsule: {back:?} over {search:?}"
        );

        for hidden in [false, true] {
            let mut state = AppState::demo_fixture("player");
            state.window_focused = true;
            state.top_bar.hidden = hidden;
            let rt = render_screen(state);
            let stage = rect_of(&rt, "player-video-stage");
            assert!(
                stage[1].abs() < 1.0 && (stage[3] - 800.0).abs() < 1.0,
                "the stage fills the window with the bar hidden={hidden}: {stage:?}"
            );
        }
    }

    #[test]
    fn room_tabs_keep_one_label_and_slide_the_shared_selection_behind_it() {
        let rt = render_screen(AppState::demo_fixture("movies"));
        let nav = rect_of(&rt, "nav-capsule");
        let tree = rt.elements();
        for (key, label) in [
            ("nav-home", "Home"),
            ("nav-movies", "Movies"),
            ("nav-shows", "Shows"),
            ("nav-watch", "Watch"),
        ] {
            let tab = rect_of(&rt, key);
            assert!((tab[3] - TOP_TAB_H).abs() < 0.5, "{key} h={}", tab[3]);
            assert!(
                tab[0] >= nav[0] - 0.5 && tab[0] + tab[2] <= nav[0] + nav[2] + 0.5,
                "{key} leaves the capsule: {tab:?} in {nav:?}"
            );
            let names: Vec<_> = tree
                .iter()
                .filter(|e| {
                    e.text.as_deref() == Some(label)
                        && e.rect[0] >= tab[0] - 0.5
                        && e.rect[0] + e.rect[2] <= tab[0] + tab[2] + 0.5
                        && e.rect[1] >= tab[1] - 0.5
                        && e.rect[1] + e.rect[3] <= tab[1] + tab[3] + 0.5
                })
                .collect();
            assert_eq!(names.len(), 1, "{key} has one stationary label");
            let ink = if key == "nav-movies" {
                FG
            } else {
                exo_kit::fg_secondary()
            };
            assert_eq!(names[0].text_color, Some(ink));
        }
        let icons: Vec<[f32; 4]> = rt
            .instances
            .iter()
            .filter(|i| {
                (i.rect[2] - 16.0).abs() < 0.5
                    && (i.rect[3] - 16.0).abs() < 0.5
                    && i.rect[0] >= nav[0] - 1.0
                    && i.rect[0] + i.rect[2] <= nav[0] + nav[2] + 1.0
                    && i.rect[1] >= nav[1] - 1.0
                    && i.rect[1] + i.rect[3] <= nav[1] + nav[3] + 1.0
            })
            .map(|i| i.rect)
            .collect();
        assert!(
            icons.is_empty(),
            "room tabs are words only, found glyphs {icons:?}"
        );
        let active = rect_of(&rt, "nav-movies");
        let selection = rect_of(&rt, "nav-active-pill");
        assert!((0..4).all(|c| (selection[c] - active[c]).abs() < 1.0));
        let alpha = exo_kit::segment_selected_on_glass().a;
        let pill = rt.instances.iter().any(|i| {
            i.params[1] == KIND_RECT
                && (0..4).all(|c| (i.fill[c] - alpha).abs() < 1.0e-3)
                && (i.rect[0] - active[0]).abs() < 1.0
                && (i.rect[1] - active[1]).abs() < 1.0
                && (i.rect[2] - active[2]).abs() < 1.5
                && (i.rect[3] - active[3]).abs() < 1.0
        });
        assert!(pill, "the current room uses the shared selection fill");
    }

    #[test]
    fn the_void_page_holds_zero_blur_under_the_bar() {
        for screen in ["signin", "onboarding"] {
            let rt = render_screen(AppState::demo_fixture(screen));
            let blurs = rt
                .instances
                .iter()
                .filter(|i| i.params[1] == KIND_BACKDROP_BLUR && i.rect[1] < TOP_BAR_H)
                .count();
            assert_eq!(blurs, 0, "{screen}: the bar blurs over the void page");
        }
    }

    #[test]
    fn the_art_first_pages_let_the_bar_glass_their_art() {
        for screen in ["home", "detail", "movies", "shows", "watch"] {
            let rt = render_screen(AppState::demo_fixture(screen));
            let blurs = rt
                .instances
                .iter()
                .filter(|i| i.params[1] == KIND_BACKDROP_BLUR && i.rect[1] < TOP_BAR_H)
                .count();
            assert_eq!(blurs, 0, "{screen}: pure AMOLED bar emits zero blur");
        }
    }

    #[test]
    fn hero_controls_frost_the_art_only_while_the_room_is_uncovered() {
        for (screen, keys) in [
            ("home", &["hero-details", "hero-watchlist"][..]),
            (
                "detail",
                &[
                    "detail-back",
                    "detail-watched",
                    "detail-watchlist",
                    "detail-versions-toggle",
                ][..],
            ),
        ] {
            let rt = render_screen(AppState::demo_fixture(screen));
            for key in keys {
                let _ = rect_of(&rt, key);
            }
            assert!(
                !rt.instances
                    .iter()
                    .any(|i| i.params[1] == KIND_BACKDROP_BLUR),
                "{screen}: pure AMOLED emits zero backdrop blur"
            );
            let mut state = AppState::demo_fixture(screen);
            state.open_settings(SettingsTab::General);
            let covered = render_screen(state);
            assert!(
                !covered
                    .instances
                    .iter()
                    .any(|i| i.params[1] == KIND_BACKDROP_BLUR),
                "{screen} still blurs under settings"
            );
        }
    }

    #[test]
    fn settings_is_a_sheet_over_the_room_not_a_route() {
        let mut state = AppState::demo_fixture("home");
        state.open_settings(SettingsTab::General);
        let rt = render_screen(state);
        assert!(
            rt.presented("cinema-home").is_some(),
            "the room stays behind"
        );
        assert!(rt.presented("cinema-settings").is_some());
        let sheet = rect_of(&rt, "cinema-settings");
        let (want_w, want_h) = exo_kit::settings_sheet_size(1280.0, 800.0);
        assert!((sheet[2] - want_w).abs() < 1.0, "sheet w={}", sheet[2]);
        assert_eq!(sheet[3], want_h);
        assert!(sheet[1] >= TOP_BAR_H, "sheet y={}", sheet[1]);
        assert!(sheet[1] + sheet[3] <= 800.0, "sheet runs off the window");
        assert!(
            sheet[2] >= SETTINGS_SHEET_W - 0.5,
            "the sheet uses a 1280 window"
        );

        let mut rt = rt;
        rt.key(KeyEvent {
            key: Key::Escape,
            mods: Mods::default(),
        });
        rt.frame(2.0 / 60.0);
        assert!(!rt.state.settings_open, "Escape closes the sheet");
    }

    #[test]
    fn bar_hides_after_two_and_a_half_seconds_over_video_and_returns_on_pointer_move() {
        let mut state = AppState::demo_fixture("player");
        state.window_focused = true;
        state.last_now = 10.0;
        state.top_bar.last_input_s = 10.0;
        state.top_bar.active_surface = true;
        let mut rt = render_screen(state);
        assert!(rt.presented("top-bar").is_some());

        rt.update(|s, tx| {
            s.last_now = 12.4;
            assert!(!crate::shell::tick_top_bar(s, 12.4, tx));
        });
        rt.frame(2.0 / 60.0);
        assert!(rt.presented("top-bar").is_some(), "still up at 2.4 s");

        rt.update(|s, tx| {
            s.last_now = 12.6;
            assert!(crate::shell::tick_top_bar(s, 12.6, tx));
        });
        rt.settle_all();
        rt.frame(3.0 / 60.0);
        assert!(rt.state.top_bar.hidden);
        assert!(
            rt.state
                .player
                .glass_rects
                .iter()
                .all(|r| r.y >= f64::from(TOP_BAR_H))
        );
        assert!(
            rt.presented("top-bar").is_none(),
            "the bar hides over video"
        );
        assert!(
            !rt.state.player.osd_visible,
            "the player's controls hide with the bar, on the one 2.5 s rule"
        );
        assert!(
            rt.presented("player-osd-bar").is_none(),
            "the player draws no controls while the bar is away"
        );
        assert!(rt.presented("top-bar-drag-strip").is_some());

        rt.pointer_move(400.0, 300.0);
        rt.frame(4.0 / 60.0);
        assert!(!rt.state.top_bar.hidden, "a pointer move brings it back");
        assert!(rt.presented("top-bar").is_some());
        assert!(
            rt.state.player.osd_visible,
            "the controls come back with the bar"
        );
        assert!(rt.presented("player-osd-bar").is_some());
    }

    #[test]
    fn video_glass_follows_fullscreen_and_modal_changes_at_the_same_size() {
        let mut rt = render_screen(AppState::demo_fixture("player"));
        for (fullscreen, settings) in [(true, false), (true, true), (false, false)] {
            rt.update(|s, tx| {
                s.player.fullscreen = fullscreen;
                s.settings_open = settings;
                crate::player::tick_playback(s, 0.0, 0.0, tx);
            });
            rt.settle_all();
            rt.frame(0.1);
            assert!(rt.state.player.glass_rects.is_empty());
        }
    }

    #[test]
    fn player_pills_use_filled_glass_without_capsule_outlines() {
        let mut proof = exo_kit::proof::Proof::new();
        let mut rt = exo_kit::proof::Proof::runtime(
            AppState::demo_fixture("player"),
            shell::view,
            (1280.0, 800.0),
            1.0,
        );
        rt.set_system_reduced_motion(true);
        exo_kit::proof::settle(&mut rt);
        rt.frame(0.5);
        rt.settle_all();
        let pixels = proof.render(&mut rt, (1280, 800));
        for key in ["player-osd-bar", "player-skip-pill"] {
            let r = rect_of(&rt, key);
            let sample_x = (r[0] + 10.0) as u32;
            let sample_y = (r[1] + 5.0) as u32;
            let interior = exo_kit::proof::pixel(&pixels, 1280, sample_x, sample_y);
            assert!(
                interior[0] <= 10 && interior[1] <= 10 && interior[2] <= 10,
                "{key} interior should be pure AMOLED black: {interior:?}"
            );
        }

        let state = AppState::demo_fixture("player");
        let fill = crate::player::player_surface_fill(&state, GlassSurfaceKind::Pill);
        assert_eq!(fill, exo_kit::BG);
        assert!(exo_kit::proof::contrast([255, 255, 255], [0, 0, 0]) >= 4.5);
    }

    #[test]
    fn poll_reports_when_the_top_bar_hides_over_video_on_idle() {
        let mut state = AppState::demo_fixture("player");
        state.window_focused = true;
        state.last_now = 10.0;
        state.top_bar.last_input_s = 10.0;
        state.top_bar.active_surface = true;
        let mut rt = render_screen(state);
        assert!(rt.presented("top-bar").is_some());

        assert!(
            !rt.update_if(|s, tx| crate::poll_state(s, 12.4, tx)),
            "poll must not claim a change before the bar hides"
        );
        assert!(rt.presented("top-bar").is_some());

        assert!(
            rt.update_if(|s, tx| crate::poll_state(s, 12.6, tx)),
            "poll must report the idle hide so the view re-runs"
        );
        assert!(rt.state.top_bar.hidden);
        assert!(
            !rt.state.player.osd_visible,
            "the player's controls hide with the bar, on the one 2.5 s rule"
        );
    }

    #[test]
    #[ignore = "tests/idle-poll.tear.cjs runs each case alone with a fresh live store"]
    fn offline_poll_leaves_host_replies_alone_and_times_answers_from_arrival() {
        let start = std::env::var("EXO_IDLE_POLL_START")
            .map(|v| v.parse::<f64>().unwrap())
            .unwrap_or(10.0);
        let mut state = AppState::demo_fixture("player");
        state.window_focused = true;
        state.top_bar.active_surface = true;
        state.top_bar.last_input_s = start;
        state.last_now = start;
        let mut rt = render_screen(state);
        let reply = Some(("another-title".to_string(), vec![]));
        shell::live_store().lock().unwrap().segments_answer = reply.clone();
        rt.update(|s, tx| {
            s.answers.set(
                "test",
                exo_kit::Answer::failed("Couldn't save", "Offline"),
                start,
                tx,
            )
        });
        let settle = |rt: &mut Runtime<AppState>, now| {
            rt.frame(now);
            rt.settle_all();
            rt.frame(now);
        };
        settle(&mut rt, start);
        assert!(rt.state.answers.get("test").is_some());
        assert!(!rt.update_if(|s, tx| crate::poll_state(s, start, tx)));
        assert_eq!(shell::live_store().lock().unwrap().segments_answer, reply);
        assert!(rt.update_if(|s, tx| crate::poll_state(s, start + 2.5, tx)));
        settle(&mut rt, start + 2.5);
        assert!(rt.presented("top-bar").is_none());
        assert!(rt.state.answers.get("test").is_some());
        assert!(rt.update_if(|s, tx| crate::poll_state(s, start + 4.0, tx)));
        settle(&mut rt, start + 4.0);
        assert!(rt.state.answers.get("test").is_none());
        rt.pointer_move(600.0, 300.0);
        settle(&mut rt, start + 4.1);
        assert!(rt.presented("top-bar").is_some());
        let (x, y) = rt.find("player-skip-pill").expect("skip pill after wake");
        let before = rt.state.player.position;
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        settle(&mut rt, start + 4.2);
        assert!(rt.state.player.position > before);
        assert!(rt.presented("player-skip-pill").is_none());
    }

    #[test]
    fn bar_stays_up_while_a_sheet_is_open_over_video() {
        let mut state = AppState::demo_fixture("player");
        state.top_bar.last_input_s = 10.0;
        let mut rt = render_screen(state);
        rt.update(|s, tx| {
            s.settings_open = true;
            s.last_now = 40.0;
            assert!(!crate::shell::tick_top_bar(s, 40.0, tx));
        });
        rt.frame(2.0 / 60.0);
        assert!(!rt.state.top_bar.hidden);
        assert!(
            rt.state.player.osd_visible,
            "a sheet keeps the controls up too"
        );
        assert!(rt.presented("top-bar").is_some());
    }

    #[test]
    fn the_profile_avatar_answers_hover_and_focus_like_its_neighbours() {
        let mut rt = render_screen(AppState::demo_fixture("home"));
        let (rect, _) = rt.presented("nav-profile").expect("profile presented");
        let before = rect_fills_for_key(&rt, "nav-profile");
        let resting = before
            .iter()
            .map(|f| f[0] + f[1] + f[2])
            .fold(0.0f32, f32::max);
        assert!(resting > 0.0, "the avatar paints its fill: {before:?}");

        rt.pointer_move(rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0);
        rt.frame(0.25);
        rt.settle_all();
        rt.frame(1.0 / 60.0);
        let hovered = rect_fills_for_key(&rt, "nav-profile");
        let lit = hovered
            .iter()
            .map(|f| f[0] + f[1] + f[2])
            .fold(0.0f32, f32::max);
        assert!(
            lit > resting + 0.05,
            "hovering the avatar lightens it like every other top-bar button:              resting {before:?}, hovered {hovered:?}"
        );

        rt.update(|_, tx| tx.focus("nav-profile", true));
        rt.frame(1.0 / 60.0);
        let focused = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("nav-profile"));
        assert!(
            focused.is_some_and(|e| e.focused),
            "the avatar takes keyboard focus"
        );
        let rings = rt
            .instances
            .iter()
            .filter(|i| i.params[1] == KIND_RECT && (i.params[0] > 0.0 || i.border[3] > 0.5))
            .filter(|i| {
                i.rect[0] < rect[0] + rect[2] + 8.0
                    && i.rect[0] + i.rect[2] > rect[0] - 8.0
                    && i.rect[1] < rect[1] + rect[3] + 8.0
                    && i.rect[1] + i.rect[3] > rect[1] - 8.0
            })
            .count();
        assert!(
            rings >= 2,
            "focus draws the ring and its contrast pill around the avatar,              like the settings and caption buttons: {rings} ring(s)"
        );
    }

    #[test]
    fn the_close_button_answers_hover_with_a_red_glyph() {
        fn red_glyph_alphas(rt: &Runtime<AppState>, rect: [f32; 4]) -> Vec<f32> {
            let red = exo_kit::bad().premul_srgb(1.0);
            assert!(rt.srgb_blend());
            rt.instances
                .iter()
                .filter(|i| i.params[1] == rune::render::KIND_GLYPH && i.fill[3] > 0.0)
                .filter(|i| {
                    i.rect[0] + i.rect[2] / 2.0 > rect[0]
                        && i.rect[0] + i.rect[2] / 2.0 < rect[0] + rect[2]
                        && i.rect[1] + i.rect[3] / 2.0 > rect[1]
                        && i.rect[1] + i.rect[3] / 2.0 < rect[1] + rect[3]
                        && (i.fill[0] / i.fill[3] - red[0]).abs() < 0.03
                        && (i.fill[1] / i.fill[3] - red[1]).abs() < 0.03
                        && (i.fill[2] / i.fill[3] - red[2]).abs() < 0.03
                })
                .map(|i| i.fill[3])
                .collect()
        }

        let mut rt = render_screen(AppState::demo_fixture("home"));
        let rect = rect_of(&rt, "win-close");
        let resting = red_glyph_alphas(&rt, rect);
        assert!(
            resting.iter().all(|alpha| *alpha < 0.5),
            "at rest the red close glyph is faded out: {resting:?}"
        );

        rt.pointer_move(rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0);
        rt.frame(0.25);
        rt.settle_all();
        rt.frame(1.0 / 60.0);
        let hovered = red_glyph_alphas(&rt, rect);
        assert!(
            hovered.iter().any(|alpha| *alpha > 0.5),
            "hovering close turns its glyph red, like Launcher's: {hovered:?}"
        );
    }

    #[test]
    fn system_reduced_motion_reaches_the_kit_even_when_the_pref_is_off() {
        for (pref, system, expected) in [
            (false, true, true),
            (true, false, true),
            (false, false, false),
        ] {
            let mut state = AppState::demo_fixture("home");
            state.prefs.reduced_motion = pref;
            let mut rt = Runtime::new(state, shell::view, (1280.0, 800.0), Env::new(true, 1.0));
            rt.set_system_reduced_motion(system);
            rt.frame(0.0);
            assert_eq!(
                exo_kit::motion_reduced(),
                expected,
                "pref {pref} system {system}"
            );
        }
        exo_kit::set_motion_reduced(false);
    }

    #[test]
    #[ignore = "writes the Cinema proof shots at 1920x1080 to EXO_PROOF_DIR"]
    fn render_proof_shots() {
        use exo_kit::proof::{Proof, out_dir, settle};

        let dir = out_dir("exo-proofs-cinema");
        let snapshot = super::compatible_library();
        let mut fallback = AppState::demo_fixture("home");
        fallback.library = crate::state::LibraryState {
            rows: serde_json::from_value(snapshot["rows"].clone()).unwrap(),
            catalogs: serde_json::from_value(snapshot["catalogs"].clone()).unwrap(),
            ..Default::default()
        };
        let mut shows = AppState::demo_fixture("shows");
        shows.library = fallback.library.clone();

        let mut failed = AppState::demo_fixture("home");
        failed.library = Default::default();
        failed.library.error = Some("offline".into());
        let mut shots: Vec<(String, AppState)> = vec![
            ("home".into(), AppState::demo_fixture("home")),
            ("home-fallback".into(), fallback),
            ("home-unavailable".into(), failed),
            ("catalog-shows-compatible".into(), shows),
            ("catalog-movies".into(), AppState::demo_fixture("movies")),
            ("detail".into(), AppState::demo_fixture("detail")),
            ("player-with-osd".into(), AppState::demo_fixture("player")),
            ("palette".into(), AppState::demo_fixture("search")),
            ("signin".into(), AppState::demo_fixture("signin")),
        ];
        for (tab, name) in [
            (SettingsTab::General, "settings-general"),
            (SettingsTab::Playback, "settings-playback"),
            (SettingsTab::Server, "settings-server"),
            (SettingsTab::About, "settings-about"),
        ] {
            let mut state = AppState::demo_fixture("settings");
            state.settings_tab = tab;
            shots.push((name.into(), state));
        }
        let mut signed_out = AppState::demo_fixture("settings");
        signed_out.settings_tab = SettingsTab::Server;
        signed_out.jellyfin = None;
        shots.push(("settings-server-signed-out".into(), signed_out));
        let first_run = || {
            let mut state = AppState::demo_fixture("onboarding");
            state.jellyfin = None;
            state.signin.found = vec![cinema_rpc::FoundServer {
                name: "Living room".into(),
                address: "http://192.168.1.20:8096".into(),
            }];
            state
        };
        let with_code = || {
            let mut state = first_run();
            state.signin.chosen = Some(cinema_rpc::ServerProbe {
                server: "https://media.example.com".into(),
                name: "Media".into(),
                quick: true,
            });
            state.signin.code = Some("482913".into());
            state
        };
        shots.push(("first-run".into(), first_run()));
        shots.push(("first-run-code".into(), with_code()));
        let mut password = with_code();
        password.signin.use_password = true;
        shots.push(("first-run-password".into(), password));
        shots.push((
            "first-run-signed-in".into(),
            AppState::demo_fixture("onboarding"),
        ));
        let mut proof = Proof::new();
        for (name, state) in shots {
            let mut rt = Proof::runtime(state, shell::view, (1920.0, 1080.0), 1.0);
            rt.set_system_reduced_motion(true);
            settle(&mut rt);
            rt.frame(0.5);
            rt.settle_all();
            let path = dir.join(format!("{name}.png"));
            proof.save(&mut rt, (1920, 1080), &path);
            assert!(path.is_file(), "{}", path.display());
            println!("{}", path.display());
        }
        let mut rt = Proof::runtime(
            {
                let mut state = AppState::demo_fixture("home");
                state.updates.state = state.app_info.update.clone();
                state.updates.state.as_mut().unwrap().latest = Some("1.0".into());
                state
            },
            shell::view,
            (1920.0, 1080.0),
            1.0,
        );
        rt.set_system_reduced_motion(true);
        settle(&mut rt);
        rt.frame(0.5);
        rt.settle_all();
        let path = dir.join("update-dot.png");
        proof.save(&mut rt, (1920, 1080), &path);
        assert!(path.is_file(), "{}", path.display());
        println!("{}", path.display());
    }
}
