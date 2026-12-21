use crate::{poll_state, shell, state::AppState};
use cinema_rpc::{CinemaRpcClient, read_frame, write_frame};
use rune::{Env, Runtime};
use serde_json::{Value, json};
use std::fs::File;
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::ptr::{null, null_mut};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{ERROR_PIPE_CONNECTED, GetLastError, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
use windows_sys::Win32::System::Pipes::{ConnectNamedPipe, CreateNamedPipeW};

struct Page {
    rt: Runtime<AppState>,
    wakes: mpsc::Receiver<()>,
}

impl Page {
    fn wait_for(&mut self, visible: impl Fn(&Runtime<AppState>) -> bool) {
        let start = Instant::now();
        while !visible(&self.rt) {
            self.wakes
                .recv_timeout(Duration::from_secs(12).saturating_sub(start.elapsed()))
                .expect("Home was not woken for the requested content");
            if self.rt.update_if(|s, tx| poll_state(s, 0.5, tx)) {
                self.rt.frame(0.016);
                self.rt.settle_all();
                self.rt.frame(0.016);
            }
        }
    }

    fn click(&mut self, key: &str) {
        let ([x, y, w, h], _) = self
            .rt
            .presented(key)
            .unwrap_or_else(|| panic!("missing {key}"));
        let (x, y) = (x + w / 2.0, y + h / 2.0);
        self.rt.pointer_move(x, y);
        self.rt.pointer_down(x, y);
        self.rt.pointer_up(x, y);
        self.rt.frame(0.016);
        self.rt.settle_all();
        self.rt.frame(0.016);
    }
}

fn with_host(
    mut answer: impl FnMut(&Value) -> Value + Send + 'static,
    drive: impl FnOnce(&mut Page),
) {
    with_profile(
        None,
        move |msg| match msg["what"].as_str() {
            Some("library-live" | "library-snapshot") => {
                if std::env::var_os("EXO_FRAME_TIMING").is_some() {
                    println!("first_content={}", msg["what"]);
                }
                Value::Null
            }
            _ if msg["op"] == "jellyfin" && std::env::var_os("EXO_FRAME_TIMING").is_some() => {
                account()
            }
            _ if msg["op"] == "jellyfin" => json!({}),
            _ => answer(msg),
        },
        drive,
    );
}

fn with_profile(
    snapshot: Option<String>,
    mut answer: impl FnMut(&Value) -> Value + Send + 'static,
    drive: impl FnOnce(&mut Page),
) {
    if std::env::var_os("EXO_LIBRARY_PROOF_CHILD").is_none() {
        let profile = std::env::temp_dir().join(format!(
            "exo-library-{}-{}",
            std::process::id(),
            std::thread::current().name().unwrap().replace(':', "-")
        ));
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", std::thread::current().name().unwrap()])
            .env("EXO_LIBRARY_PROOF_CHILD", "1")
            .env("EXO_CINEMA_DATA", &profile)
            .output()
            .unwrap();
        let _ = std::fs::remove_dir_all(profile);
        let out = String::from_utf8_lossy(&result.stdout);
        assert!(
            result.status.success() && out.contains("1 passed"),
            "{out}\n{}",
            String::from_utf8_lossy(&result.stderr)
        );
        return;
    }
    let name = format!("exo-library-proof-{}", std::process::id());
    if let Some(snapshot) = snapshot {
        std::fs::create_dir_all(snapshot_file().parent().unwrap()).unwrap();
        std::fs::write(snapshot_file(), snapshot).unwrap();
    }
    let path: Vec<_> = format!(r"\\.\pipe\{name}")
        .encode_utf16()
        .chain([0])
        .collect();
    let h = unsafe {
        CreateNamedPipeW(
            path.as_ptr(),
            PIPE_ACCESS_DUPLEX,
            0,
            1,
            65536,
            65536,
            0,
            null(),
        )
    };
    assert_ne!(h, INVALID_HANDLE_VALUE);
    let mut pipe = unsafe { File::from_raw_handle(h) };
    let server = std::thread::spawn(move || {
        if unsafe { ConnectNamedPipe(pipe.as_raw_handle(), null_mut()) } == 0 {
            assert_eq!(unsafe { GetLastError() }, ERROR_PIPE_CONNECTED);
        }
        while let Ok(frame) = read_frame(&mut pipe) {
            let msg: Value = serde_json::from_slice(&frame).unwrap();
            if msg["cmd"] == "get" && msg["name"] == "done" {
                break;
            }
            if msg["cmd"] == "jf" || msg["cmd"] == "app" {
                let data = answer(&msg);
                if data.is_null() {
                    continue;
                }
                let reply = json!({"type":"reply", "id":msg["id"], "ok":true, "data":data});
                write_frame(&mut pipe, &serde_json::to_vec(&reply).unwrap()).unwrap();
            } else if msg["cmd"] == "mark" {
                answer(&msg);
            }
        }
    });
    let mut state = AppState::default();
    state.app_info.server = true;
    state.prefs.reduced_motion = true;
    let client = CinemaRpcClient::connect(&name, Duration::from_secs(3), Arc::new(|_| {})).unwrap();
    shell::snapshot::restore(&client);
    state.set_rpc(client.clone());
    state.jellyfin = shell::effective_jellyfin(&state);
    let (wake, wakes) = mpsc::channel();
    state.waker = Some(Arc::new(move || {
        let _ = wake.send(());
    }));
    let mut rt = Runtime::new(state, shell::view, (1280.0, 800.0), Env::new(true, 1.0));
    exo_kit::proof::as_window(&mut rt);
    rt.frame(0.0);
    let mut page = Page { rt, wakes };
    drive(&mut page);
    client.send_get("done").unwrap();
    server.join().unwrap();
    page.rt.state.shutdown();
    let mut g = shell::live_store().lock().unwrap();
    let generation = g.library_load_generation.wrapping_add(1);
    *g = shell::LiveStore::default();
    g.library_load_generation = generation;
}

fn fallback(msg: &Value) -> Value {
    let library = crate::cinema_proof::compatible_library();
    match msg["op"].as_str().unwrap() {
        "watch" => json!({}),
        "rows" => library["rows"].clone(),
        "catalog" => library["catalogs"][msg["args"]["id"].as_str().unwrap()].clone(),
        other => panic!("unexpected call {other}"),
    }
}

#[test]
fn home_reports_failed_reads_and_try_again_reloads_the_library() {
    let (send, marks) = mpsc::channel();
    let mut attempt = 0;
    with_host(
        move |msg| {
            if msg["cmd"] == "mark" {
                send.send(msg.clone()).unwrap();
                return Value::Null;
            }
            if msg["op"] == "watch" {
                attempt += 1;
            }
            match (attempt, msg["op"].as_str().unwrap()) {
                (1, "watch" | "rows") | (2, "catalog") => json!("private server detail"),
                (2, "rows") => json!([{"type":"latest","id":"private-row-id","title":"Hidden"}]),
                _ => fallback(msg),
            }
        },
        |page| {
            for _ in 0..2 {
                page.wait_for(|rt| {
                    !rt.state.library.loading && rt.a11y_json().contains("Try again")
                });
                let words = page.rt.a11y_json();
                assert!(words.contains("Library unavailable"), "{words}");
                assert!(words.contains("Try again"), "{words}");
                assert!(!words.contains("private"));
                assert!(page.rt.presented("home-hero").is_none());
                let ([x, y, w, h], _) = page.rt.presented("home-library-error").unwrap();
                assert!((x + w / 2.0 - 640.0).abs() < 1.0);
                assert!((y + h / 2.0 - (800.0 + exo_kit::TOP_BAR_H) / 2.0).abs() < 1.0);
                let ([x, _, w, _], _) = page.rt.presented("home-empty-retry").unwrap();
                assert!((x + w / 2.0 - 640.0).abs() < 1.0);
                page.click("home-empty-retry");
            }
            page.wait_for(|rt| {
                !rt.state.library.loading && rt.presented("shelf-latest/A-head").is_some()
            });
            assert!(page.rt.a11y_json().contains("New movies"));
            assert!(page.rt.presented("home-empty-retry").is_none());
            for (what, row) in [
                ("watch-decode", None),
                ("rows-decode", None),
                ("catalog-decode", Some(1)),
            ] {
                let mark = marks.recv_timeout(Duration::from_secs(2)).unwrap();
                assert_eq!(mark["what"], what);
                assert_eq!(mark["row"].as_u64(), row);
                assert!(mark["elapsedMs"].is_u64());
                assert!(!mark.to_string().contains("private"));
            }
            assert!(marks.try_recv().is_err());
        },
    );
}

#[test]
fn home_wakes_for_up_next_after_a_late_watch_read() {
    let mut reads = 0;
    with_host(
        move |msg| match msg["op"].as_str().unwrap() {
            "rows" => json!([]),
            "watch" => {
                reads += 1;
                match reads {
                    1 => json!({"late": true, "airing":[{"title":"West Pier","pid":"jf:e1"}]}),
                    2 => {
                        json!({"late": false, "continue":[{"title":"Evening Tide","pid":"jf:m2","id":"jf:m2"}]})
                    }
                    _ => panic!("read beyond the complete answer"),
                }
            }
            _ => unreachable!(),
        },
        |page| {
            page.wait_for(|rt| {
                !rt.state.library.loading && rt.presented("shelf-airing-head").is_some()
            });
            assert!(page.rt.presented("shelf-continue-head").is_none());
            page.wait_for(|rt| rt.presented("shelf-continue-head").is_some());
            assert!(page.rt.presented("shelf-airing-head").is_none());
            let words = page.rt.a11y_json();
            assert!(words.contains("Up Next") && words.contains("Evening Tide"));
            page.click("shelf-continue-action");
            assert!(page.rt.presented("watch-continue-0").is_some());
            assert!(page.rt.a11y_json().contains("Evening Tide"));
        },
    );
}

#[test]
fn mixed_view_keeps_movie_and_series_replies_separate_for_the_same_folder() {
    with_host(
        |msg| match msg["op"].as_str().unwrap() {
            "rows" => json!([
                {"id":"latest/shared","type":"latest","title":"New in Library"},
                {"id":"library/shared","type":"movie","title":"Library","room":true},
                {"id":"library/shared","type":"series","title":"Library","room":true}
            ]),
            "catalog" => match msg["args"]["type"].as_str().unwrap() {
                "movie" => json!([{"id":"jf:m1","type":"movie","name":"The Bay"}]),
                "series" => json!([{"id":"jf:s1","type":"series","name":"West Pier"}]),
                _ => json!([]),
            },
            _ => fallback(msg),
        },
        |page| {
            page.wait_for(|rt| !rt.state.library.loading && rt.presented("home-hero").is_some());
            page.click("nav-movies");
            let words = page.rt.a11y_json();
            assert!(words.contains("The Bay") && !words.contains("West Pier"));
            page.click("nav-shows");
            let words = page.rt.a11y_json();
            assert!(words.contains("West Pier") && !words.contains("The Bay"));
        },
    );
}

#[test]
fn movies_stay_available_when_no_shows_folder_can_be_discovered() {
    with_host(
        |msg| {
            let mut answer = fallback(msg);
            if msg["op"] == "rows" {
                answer
                    .as_array_mut()
                    .unwrap()
                    .retain(|row| row["id"] == "latest/A" || row["id"] == "library/A");
            }
            answer
        },
        |page| {
            page.wait_for(|rt| {
                !rt.state.library.loading && rt.presented("shelf-latest/A-head").is_some()
            });
            assert!(!page.rt.a11y_json().contains("New shows"));
            page.click("nav-shows");
            assert!(page.rt.presented("cat-back-home-series").is_some());
            assert!(page.rt.presented("cat-card-series-0").is_none());
            page.click("nav-movies");
            assert!(page.rt.a11y_json().contains("The Bay"));
        },
    );
}

#[test]
fn home_opens_only_the_discovered_movies_and_shows_in_their_rooms() {
    let (release, pause) = mpsc::channel();
    let mut catalogs = 0;
    with_host(
        move |msg| {
            if msg["op"] == "catalog" {
                catalogs += 1;
                if catalogs == 1 || catalogs == 4 {
                    pause.recv_timeout(Duration::from_secs(8)).unwrap();
                }
            }
            fallback(msg)
        },
        |page| {
            page.wait_for(|rt| rt.state.library.loading);
            release.send(()).unwrap();
            page.wait_for(|rt| {
                rt.presented("shelf-latest/A-head").is_some()
                    || rt.presented("shelf-latest/B-head").is_some()
            });
            assert!(page.rt.state.library.loading);
            release.send(()).unwrap();
            page.wait_for(|rt| {
                !rt.state.library.loading && rt.presented("shelf-latest/A-head").is_some()
            });
            assert!(page.rt.a11y_json().contains("New movies"));
            assert!(page.rt.a11y_json().contains("New shows"));
            assert!(page.rt.presented("home-hero").is_some());
            page.click("shelf-latest/A-action");
            assert!(page.rt.presented("cat-card-movie-1").is_some());
            let words = page.rt.a11y_json();
            assert!(words.contains("The Bay") && words.contains("Evening Tide"));
            assert!(!words.contains("West Pier"));
            page.click("nav-shows");
            assert!(page.rt.presented("cat-card-series-0").is_some());
            let words = page.rt.a11y_json();
            assert!(words.contains("West Pier"));
            assert!(!words.contains("The Bay") && !words.contains("Evening Tide"));
        },
    );
}

#[test]
fn catalog_requests_the_selected_sort_from_page_one_and_keeps_server_order() {
    let (tx, requests) = mpsc::channel();
    with_host(
        move |msg| match msg["op"].as_str().unwrap() {
            "rows" => json!([{"id":"library/A","type":"movie","title":"Movies","room":true}]),
            "catalog" => {
                let args = &msg["args"];
                assert_eq!(args["paged"], true);
                let sort = args["sort"].as_str().unwrap();
                let skip = args["skip"].as_i64().unwrap();
                tx.send((sort.to_owned(), skip)).unwrap();
                match (sort, skip) {
                    ("recent", 0) => {
                        json!({"items":[{"id":"jf:z","name":"Zulu"},{"id":"jf:a","name":"Alpha"}],"nextSkip":60})
                    }
                    ("recent", 60) => json!({"items":[{"id":"jf:b","name":"Bay"}],"nextSkip":null}),
                    ("rating", 0) => {
                        json!({"items":[{"id":"jf:r","name":"Top rated"}],"nextSkip":60})
                    }
                    ("rating", 60) => {
                        json!({"items":[{"id":"jf:s","name":"Next rated"}],"nextSkip":null})
                    }
                    ("year", 0) => json!({"items":[{"id":"jf:y","name":"Latest year"}]}),
                    ("az", 0) => {
                        json!({"items":[{"id":"jf:t","name":"The Bay"},{"id":"jf:c","name":"Coast"}]})
                    }
                    _ => panic!("unexpected request"),
                }
            }
            _ => fallback(msg),
        },
        |page| {
            page.wait_for(|rt| !rt.state.library.loading && rt.presented("home-hero").is_some());
            page.click("nav-movies");
            let first = |rt: &Runtime<AppState>| {
                rt.elements()
                    .into_iter()
                    .find(|e| e.key.as_deref() == Some("cat-card-movie-0"))
                    .and_then(|e| e.label)
            };
            assert_eq!(first(&page.rt).as_deref(), Some("Zulu"));
            page.click("cat-more-movie");
            page.wait_for(|rt| rt.a11y_json().contains("Bay"));
            assert_eq!(first(&page.rt).as_deref(), Some("Zulu"));
            assert!(page.rt.presented("cat-more-movie").is_none());
            for (sort, title) in [
                ("rating", "Top rated"),
                ("year", "Latest year"),
                ("az", "The Bay"),
            ] {
                page.click("cat-movie-sort");
                page.click(&format!("cat-movie-sort-menu-opt-{sort}"));
                page.wait_for(|rt| first(rt).as_deref() == Some(title));
                assert!(!page.rt.a11y_json().contains("Zulu"));
                if sort == "rating" {
                    page.click("cat-more-movie");
                    page.wait_for(|rt| rt.a11y_json().contains("Next rated"));
                }
            }
            assert_eq!(
                requests.try_iter().collect::<Vec<_>>(),
                [
                    ("recent".into(), 0),
                    ("recent".into(), 60),
                    ("rating".into(), 0),
                    ("rating".into(), 60),
                    ("year".into(), 0),
                    ("az".into(), 0)
                ]
            );
        },
    );
}

fn snapshot_file() -> std::path::PathBuf {
    crate::window_placement::data_dir()
        .unwrap()
        .join("cache/library.json")
}

fn account() -> Value {
    json!({"server":"https://media.example.invalid/sub", "host":"media.example.invalid",
        "userId":"viewer-id", "serverId":"server-id", "userName":"Alex"})
}

fn seed() -> Value {
    let lib = crate::cinema_proof::compatible_library();
    let pages: Vec<_> = lib["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            let items = lib["catalogs"][row["id"].as_str().unwrap()].clone();
            json!({"row":row, "items":items,"next_skip":null})
        })
        .collect();
    json!({"schema":1,"server_id":"server-id","user_id":"viewer-id","saved_ms":100,
        "watch":{}, "pages":pages})
}

fn offline(msg: &Value) -> Value {
    match msg["op"].as_str() {
        Some("jellyfin") if msg["args"]["local"] == true => account(),
        _ => Value::Null,
    }
}

#[test]
fn snapshot_is_the_first_home_movies_shows_and_watch_frame_without_a_server() {
    let mut snapshot = seed();
    snapshot["watch"] = json!({"watchlist":[{"pid":"jf:favorite","id":"jf:favorite","title":"Saved film"}],
        "history":[{"pid":"jf:played","id":"jf:played","title":"Played film","at":1000}]});
    with_profile(Some(snapshot.to_string()), offline, |page| {
        let words = page.rt.a11y_json();
        for title in ["New movies", "The Bay", "New shows", "West Pier"] {
            assert!(words.contains(title), "{title}");
        }
        assert!(page.rt.presented("home-skeleton-hero").is_none());
        page.click("nav-movies");
        assert!(page.rt.a11y_json().contains("Evening Tide"));
        page.click("nav-shows");
        assert!(page.rt.a11y_json().contains("West Pier"));
        page.click("nav-watch");
        for title in ["Saved film", "Played film"] {
            assert!(page.rt.a11y_json().contains(title), "{title}");
        }
    });
}

#[test]
fn no_snapshot_keeps_the_skeleton_while_the_server_is_silent() {
    with_profile(None, offline, |page| {
        assert!(page.rt.presented("home-skeleton-hero").is_some());
        assert!(!page.rt.a11y_json().contains("The Bay"));
    });
}

#[test]
fn damaged_outdated_and_foreign_snapshots_never_draw() {
    for bad in [
        "{".to_owned(),
        "invalid".to_owned(),
        seed().to_string().replace("\"schema\":1", "\"schema\":0"),
        seed().to_string().replace("server-id", "other"),
        seed().to_string().replace("viewer-id", "other"),
    ] {
        with_profile(Some(bad), offline, |page| {
            assert!(page.rt.presented("home-skeleton-hero").is_some());
            assert!(!snapshot_file().exists());
        });
    }
}

#[test]
fn snapshot_survives_error_and_retries_with_status_in_server_settings() {
    let mut tries = 0;
    with_profile(
        Some(seed().to_string()),
        move |msg| match msg["op"].as_str() {
            Some("jellyfin") => account(),
            Some("rows") => {
                tries += 1;
                if tries == 1 {
                    return json!("server error");
                }
                let mut rows = fallback(msg);
                rows[0]["title"] = json!("Back online");
                rows
            }
            Some(_) => fallback(msg),
            None => Value::Null,
        },
        |page| {
            page.wait_for(|rt| {
                rt.state
                    .jellyfin
                    .as_ref()
                    .is_some_and(|account| account.offline)
            });
            assert!(!page.rt.a11y_json().contains("isn’t answering"));
            page.rt
                .update(|s, _| s.open_settings(crate::state::SettingsTab::Server));
            page.rt.frame(0.016);
            assert!(page.rt.a11y_json().contains("isn’t answering"));
            page.click("settings-back");
            assert!(page.rt.a11y_json().contains("The Bay"));
            assert!(!page.rt.a11y_json().contains("Library unavailable"));
            page.wait_for(|rt| rt.a11y_json().contains("Back online"));
            assert!(!page.rt.a11y_json().contains("isn’t answering"));
        },
    );
}

#[test]
fn delayed_refresh_keeps_the_hero_card_and_scroll_and_writes_private_first_pages() {
    let (send, hold) = mpsc::channel();
    let cards: Vec<_> = (0..20)
        .map(|n| json!({"id":format!("jf:{n}"),"name":format!("Film {n}")}))
        .collect();
    let mut initial = seed();
    initial["pages"][0]["items"] = json!(cards);
    with_profile(
        Some(initial.to_string()),
        move |msg| match msg["op"].as_str() {
            Some("jellyfin") => account(),
            Some("watch") => json!({"continue":[{"pid":"jf:next","title":"Another hero"}],
                "nextUp":[{"pid":"jf:next","title":"Next one"}],"history":[{"pid":"jf:old","title":"Played"}],
                "airing":[{"pid":"jf:soon","title":"Soon"}],"watchlist":[{"pid":"jf:saved","title":"Saved"}]}),
            Some("rows") => {
                hold.recv_timeout(Duration::from_secs(5)).unwrap();
                let mut rows = fallback(msg);
                rows[0]["title"] = json!("Refreshed movies");
                rows
            }
            Some("catalog") if msg["args"]["id"] == "latest/A" => {
                let mut updated = cards.clone();
                updated[1] = json!({"id":"jf:new","name":"Added","poster":"https://media.example.invalid/sub/Items/abc/Images/Primary?tag=t1&api_key=fixture-secret"});
                updated.reverse();
                json!(updated)
            }
            Some("catalog") => fallback(msg),
            _ => Value::Null,
        },
        |page| {
            assert!(page.rt.a11y_json().contains("New movies"));
            page.rt.update(|_, tx| {
                tx.scroll_to_instant("shelf-latest/A-rail-track", 400.0, 0.0);
                tx.focus("shelf-latest/A-4", true);
            });
            page.rt.frame(0.016);
            page.rt.settle_all();
            page.rt.frame(0.016);
            let before = page.rt.state.shelf_scroll("shelf-latest/A").get().offset[0];
            assert!(before > 0.0);
            send.send(()).unwrap();
            page.wait_for(|rt| rt.a11y_json().contains("Refreshed movies"));
            let after = page.rt.state.shelf_scroll("shelf-latest/A").get().offset[0];
            assert!((after - before).abs() < 0.5, "{before} -> {after}");
            let current = shell::effective_catalog(&page.rt.state, "latest", "latest/A");
            assert!(
                page.rt
                    .elements()
                    .iter()
                    .any(|e| e.focused && e.key.as_deref() == Some("shelf-latest/A-4"))
            );
            assert_eq!(current[4].name, "Film 4");
            assert_eq!(current[1].name, "Added");
            assert!(!current.iter().any(|c| c.name == "Film 1"));
            assert_eq!(
                shell::live_store().lock().unwrap().hero_id.as_deref(),
                Some("jf:0")
            );
            let data = std::fs::read_to_string(snapshot_file()).unwrap();
            for private in ["media.example.invalid", "fixture-secret", "https://"] {
                assert!(!data.contains(private));
            }
            for expected in [
                "/Items/abc/Images/Primary?tag=t1",
                "Next one",
                "Soon",
                "Saved",
                "Played",
                "Refreshed movies",
            ] {
                assert!(data.contains(expected), "{expected}");
            }
        },
    );
}

#[test]
fn sign_out_and_delete_my_data_each_remove_the_snapshot() {
    for signout in [true, false] {
        with_profile(Some(seed().to_string()), offline, |page| {
            assert!(snapshot_file().exists());
            page.rt.update(|s, _| {
                s.open_settings(if signout {
                    crate::state::SettingsTab::Server
                } else {
                    crate::state::SettingsTab::About
                })
            });
            page.rt.frame(0.016);
            page.rt.settle_all();
            page.rt.frame(0.016);
            if signout {
                page.click("set-jf-signout");
                assert!(!page.rt.a11y_json().contains("The Bay"));
            } else {
                page.rt
                    .update(|_, tx| tx.scroll_to_instant("settings-scroll", 0.0, 10000.0));
                page.rt.frame(0.016);
                page.click("set-privacy-delete");
                page.rt
                    .update(|_, tx| tx.scroll_to_instant("settings-scroll", 0.0, 10000.0));
                page.rt.frame(0.016);
                page.click("set-privacy-delete-confirm");
            }
            assert!(!snapshot_file().exists());
        });
    }
}

#[test]
fn saved_posters_draw_offline_and_settings_clears_both_art_caches() {
    use crate::image_cache::{ArtRoom, disk};
    let mut snapshot = seed();
    let relative = "/Items/abc/Images/Primary?tag=t1&maxWidth=1920";
    snapshot["pages"][0]["items"][0]["poster"] = json!(relative);
    let url = format!("https://media.example.invalid/sub{relative}");
    if std::env::var_os("EXO_LIBRARY_PROOF_CHILD").is_some() {
        assert_eq!(
            disk::path(&url, 4).unwrap().file_name().unwrap(),
            "BFA8EC66B7CAC2628C7F801611D873A9DA7D1DEDE903AE1F56989B07B4DAFF72"
        );
        for bucket in [4, 20] {
            let path = disk::path(&url, bucket).unwrap();
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            rune::render::write_png(&path, 8, 8, &[8, 220, 112, 255].repeat(64)).unwrap();
        }
    }
    with_profile(
        Some(snapshot.to_string()),
        |msg| match msg["op"].as_str() {
            Some("art-fetch") => panic!("the stand-in has no images"),
            Some("cache-size" | "cache-clear") => {
                let mut size = 0;
                for f in std::fs::read_dir(snapshot_file().parent().unwrap().join("art"))
                    .unwrap()
                    .flatten()
                {
                    if msg["op"] == "cache-clear" {
                        std::fs::remove_file(f.path()).unwrap();
                    } else {
                        size += f.metadata().unwrap().len();
                    }
                }
                json!({"bytes":size})
            }
            _ => offline(msg),
        },
        |page| {
            page.wait_for(|_| {
                shell::unified_image_cache()
                    .lock()
                    .unwrap()
                    .resolve_art(&url, ArtRoom::Browse, 232.5, 1.0, None)
                    .is_some_and(|img| img.is_ready())
            });
            page.rt.frame(0.016);
            page.rt.settle_all();
            page.rt.frame(0.016);
            let ([x, y, w, h], _) = page.rt.presented("shelf-latest/A-0-cover").unwrap();
            let mut proof = exo_kit::proof::Proof::new();
            let pixels = proof.render(&mut page.rt, (1280, 800));
            let index = 4 * ((x + w * 0.5) as usize + 1280 * (y + h * 0.5) as usize);
            assert!(
                pixels[index + 1] > 160 && pixels[index] < 80,
                "{:?}",
                &pixels[index..index + 4]
            );
            let size = [4, 20]
                .iter()
                .map(|b| disk::path(&url, *b).unwrap().metadata().unwrap().len())
                .sum::<u64>();
            page.rt
                .update(|s, _| s.open_settings(crate::state::SettingsTab::General));
            page.rt.frame(0.016);
            page.wait_for(|rt| {
                rt.a11y_json()
                    .contains(&crate::settings::format_bytes(size as i64))
            });
            page.click("set-cache-clear");
            page.wait_for(|rt| rt.a11y_json().contains("Cache cleared."));
            assert!(page.rt.a11y_json().contains("0 B"));
            assert!(shell::unified_image_cache().lock().unwrap().is_empty());
            assert!(!disk::path(&url, 4).unwrap().exists());
            assert!(!disk::path(&url, 20).unwrap().exists());
        },
    );
}

#[test]
fn the_first_content_mark_ignores_skeletons_and_fires_once() {
    for cached in [false, true] {
        let (tx, rx) = mpsc::channel();
        with_profile(
            cached.then(|| seed().to_string()),
            move |msg| {
                if msg["cmd"] == "mark" {
                    if matches!(
                        msg["what"].as_str(),
                        Some("library-snapshot" | "library-live")
                    ) {
                        tx.send(msg.clone()).unwrap();
                    }
                    return Value::Null;
                }
                if msg["op"] == "jellyfin" {
                    return account();
                }
                if cached {
                    return Value::Null;
                }
                fallback(msg)
            },
            |page| {
                if !cached {
                    assert!(page.rt.presented("home-skeleton-hero").is_some());
                    assert!(rx.try_recv().is_err());
                }
                page.wait_for(|rt| rt.presented("shelf-latest/A-head").is_some());
                assert!(page.rt.a11y_json().contains("The Bay"));
                page.click("nav-movies");
                page.click("nav-home");
            },
        );
        if std::env::var_os("EXO_LIBRARY_PROOF_CHILD").is_some() {
            let marks: Vec<_> = rx.try_iter().collect();
            assert_eq!(marks.len(), 1);
            assert_eq!(
                marks[0]["what"],
                if cached {
                    "library-snapshot"
                } else {
                    "library-live"
                }
            );
            assert!(!marks[0].to_string().contains("media.example"));
        }
    }
}

#[test]
#[ignore = "measures the first rendered library frame in a new fixture process"]
fn delayed_start() {
    let (release, delayed) = mpsc::channel();
    with_host(
        move |msg| {
            if msg["cmd"] == "mark" {
                return Value::Null;
            }
            if msg["op"] == "rows" {
                release.send(()).unwrap();
                std::thread::sleep(Duration::from_secs(5));
            }
            fallback(msg)
        },
        |page| {
            page.wait_for(|rt| rt.presented("shelf-latest/A-head").is_some());
            println!("frame_ms={}", shell::current_unix_ms());
            assert!(page.rt.a11y_json().contains("The Bay"));
            delayed.recv_timeout(Duration::from_secs(3)).unwrap();
        },
    );
}

#[test]
fn signed_in_timeout_keeps_the_saved_page_through_reveal() {
    with_profile(Some(seed().to_string()), offline, |page| {
        page.rt.update(|s, _| {
            s.intro = exo_kit::intro::IntroPhase::Playing { start: 0.0 };
            s.prefs.reduced_motion = false;
        });
        page.rt.update(|s, tx| {
            crate::intro::tick(s, 1.0, tx);
        });
        page.rt.update(|s, tx| {
            crate::intro::tick(s, 2.0, tx);
        });
        page.rt.frame(0.016);
        assert!(!page.rt.state.intro.holds_input());
        assert!(page.rt.presented("shelf-latest/A-head").is_some());
        assert!(page.rt.a11y_json().contains("The Bay"));
        page.wait_for(|rt| {
            rt.state
                .jellyfin
                .as_ref()
                .is_some_and(|account| account.offline)
        });
        assert!(!page.rt.a11y_json().contains("isn’t answering"));
        assert!(!page.rt.a11y_json().contains("Library unavailable"));
        assert!(page.rt.presented("shelf-latest/A-head").is_some());
    });
}

#[test]
fn first_live_load_saves_the_rooms_and_watch_lists_without_credentials() {
    with_profile(
        None,
        |msg| match msg["op"].as_str() {
            Some("jellyfin") => account(),
            Some("watch") => json!({
                "continue":[{"id":"jf:resume","title":"Resume here","thumbnail":"https://media.example.invalid/sub/Items/resume/Images/Primary?tag=red&api_key=fixture-secret"}],
                "history":[{"id":"jf:played","title":"Played here","at":1234}],
                "watchlist":[{"id":"jf:saved","title":"Saved here"}],
                "airing":[{"id":"jf:airing","title":"Airing here"}],
                "nextUp":[{"id":"jf:next","title":"Next here"}]
            }),
            Some("rows" | "catalog") => fallback(msg),
            _ => Value::Null,
        },
        |page| {
            page.wait_for(|rt| {
                !rt.state.library.loading
                    && snapshot_file().exists()
                    && rt.presented("shelf-latest/A-head").is_some()
            });
            let bytes = std::fs::read(snapshot_file()).unwrap();
            assert!(bytes.len() < 4 * 1024 * 1024);
            let text = String::from_utf8(bytes).unwrap();
            for secret in ["media.example.invalid", "fixture-secret", "https://"] {
                assert!(!text.contains(secret));
            }
            for expected in [
                "Resume here",
                "Played here",
                "Saved here",
                "Airing here",
                "Next here",
                "Evening Tide",
                "West Pier",
            ] {
                assert!(text.contains(expected), "{expected}");
            }
            let stored: Value = serde_json::from_str(&text).unwrap();
            assert_eq!(stored["pages"].as_array().unwrap().len(), 4);
            assert_eq!(stored["user_id"], "viewer-id");
            assert_eq!(stored["server_id"], "server-id");
            assert!(stored["saved_ms"].as_i64().unwrap() > 0);
            page.click("nav-movies");
            assert!(page.rt.a11y_json().contains("Evening Tide"));
        },
    );
}
