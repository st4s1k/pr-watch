use super::DevChatApi;
use prw_answers::chat::{ChatPress, ChatSend};
use prw_core::cli::Cli;
use prw_core::config::Settings;
use prw_sessions::record::Record;
use prw_sessions::Session;
use prw_store::chat::Chat;
use prw_store::store;
use prw_types::statedir::StateDir;
use serde_json::json;
use std::fs;
use std::path::PathBuf;

fn temp_world(name: &str) -> (PathBuf, StateDir, PathBuf, PathBuf) {
    world_in(&std::env::temp_dir(), name)
}

fn temp_world_with_short_path(name: &str) -> (PathBuf, StateDir, PathBuf, PathBuf) {
    world_in(std::path::Path::new("/tmp"), name)
}

fn world_in(base: &std::path::Path, name: &str) -> (PathBuf, StateDir, PathBuf, PathBuf) {
    let root = base.join(format!("prw-devchat-test-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let app_state_dir = root.join("app-state");
    let dev_home = root.join("dev-home");
    let checkout = root.join("repo");
    fs::create_dir_all(&app_state_dir).unwrap();
    fs::create_dir_all(dev_home.join("state/devchat")).unwrap();
    fs::create_dir_all(dev_home.join("usage")).unwrap();
    fs::create_dir_all(dev_home.join("topics")).unwrap();
    fs::create_dir_all(&checkout).unwrap();
    (root, StateDir::new(app_state_dir), dev_home, checkout)
}

#[test]
fn routes_dev_chat_endpoints_against_dev_db_and_passes_regular_chats_through() {
    let (root, app_state, dev_home, checkout) = temp_world("routing");
    let api = DevChatApi::with_paths(app_state.clone(), dev_home.clone(), checkout.clone());

    assert!(api
        .handle_press(&ChatPress::Open { args: json!({}) })
        .is_none());
    assert!(api.read_chat("regular-chat", 0).is_none());
    assert!(api
        .handle_press(&ChatPress::Send {
            id: "regular-chat".into(),
            send: ChatSend {
                text: "hello".into(),
                ..ChatSend::default()
            },
        })
        .is_none());
    assert!(api
        .handle_press(&ChatPress::Model {
            id: "regular-chat".into(),
            model: "sonnet".into(),
            effort: "high".into(),
        })
        .is_none());

    let mut conn = store::open(&api.dev_state_dir().db()).unwrap();
    let chat = Chat::open_record(
        &mut conn,
        &json!({"folder": checkout, "name": "pr-watch-dev"}),
        100,
    )
    .unwrap();
    drop(conn);

    let read = api
        .read_chat(&chat.id, 0)
        .expect("dev chat read should be handled")
        .expect("dev chat read ok");
    assert_eq!(read.chat.id, chat.id);

    let seen = api
        .handle_press(&ChatPress::Seen {
            id: chat.id.clone(),
            n: 0,
        })
        .expect("seen should be handled");
    assert!(seen.is_ok(), "{seen:?}");

    let stop = api
        .handle_press(&ChatPress::Stop {
            id: chat.id.clone(),
        })
        .expect("stop should be handled");
    assert!(stop.is_ok(), "{stop:?}");

    let cleared = api
        .handle_press(&ChatPress::Clear {
            id: chat.id.clone(),
        })
        .expect("clear should be handled");
    let _ = cleared;

    let close = api
        .handle_press(&ChatPress::Close {
            id: chat.id.clone(),
        })
        .expect("close should be handled");
    assert!(
        close.is_ok() || close.as_ref().is_err_and(|r| !r.words.is_empty()),
        "{close:?}"
    );

    let undo = api
        .handle_press(&ChatPress::Undo {
            id: chat.id.clone(),
            n: 1,
        })
        .expect("undo should be handled");
    assert!(undo.is_err());

    assert!(!app_state.db().exists());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn selects_provider_from_app_chat_rule_and_hands_over_when_out_of_room() {
    let (root, app_state, dev_home, checkout) = temp_world("handover");
    Settings::put(
        &app_state,
        &["sessions", "provider_rules"],
        json!([{"session": "chat", "cli": "claude", "model": "sonnet", "effort": "medium"}]),
    )
    .unwrap();
    let api = DevChatApi::with_paths(app_state.clone(), dev_home.clone(), checkout);

    let (cli, model, effort) = api.pick_provider_with_room(true, true);
    assert_eq!(cli, Cli::Claude);
    assert_eq!(model, "sonnet");
    assert_eq!(effort, "medium");

    let mut conn = store::open(&api.dev_state_dir().db()).unwrap();
    let chat = Chat::open_record(&mut conn, &json!({"name": "pr-watch-dev"}), 10).unwrap();
    conn.write(|tx| tx.exec(
        "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, folder, began, pass, cli, cli_why, cli_model, cli_effort, continued_from) VALUES ('sess-1', 'chat', '', '', '', 'sess-1', '', 10, 'working', '/tmp', 10, 'once', 'claude', '', 'sonnet', 'medium', '')",
        [],
    ))
    .unwrap();
    Chat::set(&mut conn, &chat.id, Some("sess-1"), "running", "").unwrap();

    let (handed, _, _) = api.prepare_for(&mut conn, Some(&chat.id), false, true);
    assert_eq!(handed, Cli::Agy);
    let updated_chat = Chat::get(&conn, &chat.id).unwrap();
    assert_eq!(updated_chat.session, "");
    assert_eq!(updated_chat.state, "stopped");
    let updated_rec = Record::get(&conn, &"sess-1".parse().unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(updated_rec.state, Session::Ended.id());

    let settings = Settings::of(api.dev_state_dir());
    assert_eq!(settings.setting("sessions")["cli"], json!("agy"));

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn dev_chat_prepare_for_clears_stale_provider_rules_on_handover() {
    use prw_core::cli::pick::Pick;
    use prw_core::session::Kind;

    let (root, app_state, dev_home, checkout) = temp_world("clear-rules");
    Settings::put(
        &app_state,
        &["sessions", "provider_rules"],
        json!([{"session": "chat", "cli": "claude", "model": "sonnet", "effort": "medium"}]),
    )
    .unwrap();
    let api = DevChatApi::with_paths(app_state.clone(), dev_home, checkout);
    let mut conn = store::open(&api.dev_state_dir().db()).unwrap();
    let chat = Chat::open_record(&mut conn, &json!({"name": "pr-watch-dev"}), 10).unwrap();

    api.prepare_for(&mut conn, Some(&chat.id), true, true);
    let first = Pick::of(&Settings::of(api.dev_state_dir()), Kind::Chat);
    assert_eq!(first.cli, Cli::Claude);
    assert_eq!(first.model, "sonnet");
    assert_eq!(first.effort, "medium");

    api.prepare_for(&mut conn, Some(&chat.id), false, true);
    let handed = Pick::of(&Settings::of(api.dev_state_dir()), Kind::Chat);
    assert_eq!(handed.cli, Cli::Agy);
    assert_eq!(handed.model, "");
    assert_eq!(handed.effort, "");

    Settings::put(&app_state, &["sessions", "provider_rules"], json!([])).unwrap();
    Settings::put(&app_state, &["sessions", "cli"], json!("claude")).unwrap();
    api.prepare_for(&mut conn, Some(&chat.id), true, true);
    let cleared = Pick::of(&Settings::of(api.dev_state_dir()), Kind::Chat);
    assert_eq!(cleared.cli, Cli::Claude);
    assert_eq!(cleared.model, "");
    assert_eq!(cleared.effort, "");

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn dev_chat_send_points_use_program_at_bundle_bin_prw() {
    use std::os::unix::fs::PermissionsExt;

    let (root, app_state, dev_home, checkout) = temp_world_with_short_path("send-program");
    let app = root.join("PR Watch (Dev).app");
    let macos_exe = app.join("Contents/MacOS/PR Watch (Dev)");
    let res = app.join("Contents/Resources/pr-watch");
    let bin = res.join("bin");
    fs::create_dir_all(macos_exe.parent().unwrap()).unwrap();
    fs::create_dir_all(&bin).unwrap();
    fs::write(&macos_exe, "").unwrap();
    fs::write(res.join("VERSION"), "v1.0.0\n").unwrap();
    let bundle_prw = bin.join("ticket-workflow");
    fs::write(&bundle_prw, "").unwrap();

    let marker = root.join("host-started");
    let host = bin.join("pr-watch-session");
    fs::write(
        &host,
        format!("#!/bin/sh\ntouch \"{}\"\nexit 1\n", marker.display()),
    )
    .unwrap();
    fs::set_permissions(&host, fs::Permissions::from_mode(0o755)).unwrap();

    let fake_bin = root.join("fake-bin");
    fs::create_dir_all(&fake_bin).unwrap();
    let claude = fake_bin.join("claude");
    fs::write(&claude, "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(&claude, fs::Permissions::from_mode(0o755)).unwrap();
    let old_path = std::env::var_os("PATH").unwrap_or_default();
    let mut paths = vec![fake_bin];
    paths.extend(std::env::split_paths(&old_path));
    std::env::set_var("PATH", std::env::join_paths(paths).unwrap());

    assert_eq!(
        DevChatApi::program_for(Some(&macos_exe), None, &checkout),
        Some(prw_types::hostpath::HostPath::canonical(&bundle_prw).unwrap())
    );

    let api = DevChatApi::with_paths(app_state, dev_home, checkout.clone())
        .with_program(bundle_prw.clone());
    let mut conn = store::open(&api.dev_state_dir().db()).unwrap();
    let chat = Chat::open_record(
        &mut conn,
        &json!({"folder": checkout, "name": "pr-watch-dev"}),
        100,
    )
    .unwrap();
    drop(conn);

    let reply = api
        .handle_press(&ChatPress::Send {
            id: chat.id.clone(),
            send: ChatSend {
                text: "hello".into(),
                ..ChatSend::default()
            },
        })
        .expect("send should be handled");
    assert!(reply.is_err());
    assert_eq!(
        prw_core::session::start::program().unwrap(),
        prw_types::hostpath::HostPath::canonical(&bundle_prw).unwrap()
    );
    assert!(
        marker.exists(),
        "expected host_exe to run {}, got {:?}",
        host.display(),
        reply
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn dev_chat_prepare_for_copies_github_settings_from_app_state_dir() {
    let (root, app_state, dev_home, checkout) = temp_world("github-sync");
    let github = json!({
        "hosts": {
            "github.com": {
                "login": "octocat"
            }
        }
    });
    Settings::put(&app_state, &["github"], github.clone()).unwrap();
    let api = DevChatApi::with_paths(app_state, dev_home, checkout);
    let mut conn = store::open(&api.dev_state_dir().db()).unwrap();

    api.prepare_for(&mut conn, None, true, true);

    assert_eq!(Settings::of(api.dev_state_dir()).setting("github"), github);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn dev_chat_plain_read_follows_the_week_filling_between_sends() {
    let (root, app_state, dev_home, checkout) = temp_world("plain-read");
    let api = DevChatApi::with_paths(app_state.clone(), dev_home.clone(), checkout);
    let mut conn = store::open(&api.dev_state_dir().db()).unwrap();
    let chat = Chat::open_record(&mut conn, &json!({"name": "pr-watch-dev"}), 10).unwrap();
    api.prepare_for(&mut conn, Some(&chat.id), true, true);
    assert_eq!(
        Settings::of(api.dev_state_dir()).setting("sessions")["cli"],
        json!("claude")
    );

    fs::write(
        dev_home.join("state/sources-on.json"),
        json!({"antigravity-gemini-subscription": true}).to_string(),
    )
    .unwrap();
    fs::write(
        dev_home.join("usage/usage-live.json"),
        json!({"week": 100.0, "week_reset": "2999-01-01T00:00:00Z"}).to_string(),
    )
    .unwrap();
    let _ = api.read_chat(&chat.id, 0);

    assert_eq!(
        Settings::of(api.dev_state_dir()).setting("sessions")["cli"],
        json!("agy")
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn dev_chat_open_and_clear_ask_chips_with_first_words() {
    use prw_core::cli::provider::Provider;
    use prw_core::plan::Plan;
    use prw_core::process::Failed;
    use prw_core::turn::Turn;
    use prw_core::{PlanError, TurnError};
    use std::path::Path;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    struct DockCall {
        model: String,
        prompt: String,
    }

    struct FakeDockProvider {
        reply: String,
        calls: Arc<Mutex<Vec<DockCall>>>,
    }

    impl Provider for FakeDockProvider {
        fn message(&self, _: &Path, _: &str, _: &str) -> Result<String, Failed> {
            Ok(String::new())
        }

        fn turn<'a>(&self, turn: &'a Turn<'a>) -> Result<String, TurnError> {
            self.calls.lock().unwrap().push(DockCall {
                model: turn.flags.model.clone(),
                prompt: turn.prompt.to_string(),
            });
            Ok(self.reply.clone())
        }

        fn plan(&self) -> Result<Plan, PlanError> {
            Err(PlanError::NotLoggedIn)
        }
    }

    let reply = json!({
        "version": "1.0",
        "createSurface": {
            "surfaceId": "chips",
            "catalogId": "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json",
            "components": [
                {"id": "root", "component": "Row", "children": ["b1", "b2", "b3"]},
                {"id": "t1", "component": "Text", "text": "Lanes status"},
                {"id": "b1", "component": "Button", "child": "t1", "action": {"event": {"name": "say", "context": {"text": "Which lanes are running?"}}}},
                {"id": "t2", "component": "Text", "text": "Open topics"},
                {"id": "b2", "component": "Button", "child": "t2", "action": {"event": {"name": "say", "context": {"text": "What topics wait for me?"}}}},
                {"id": "t3", "component": "Text", "text": "Usage"},
                {"id": "b3", "component": "Button", "child": "t3", "action": {"event": {"name": "say", "context": {"text": "How much usage is left?"}}}}
            ]
        }
    })
    .to_string();

    let (root, app_state, dev_home, checkout) = temp_world("dock-chips");
    let calls = Arc::new(Mutex::new(Vec::new()));
    let provider: Arc<dyn Provider> = Arc::new(FakeDockProvider {
        reply,
        calls: Arc::clone(&calls),
    });
    let api = DevChatApi::with_paths(app_state, dev_home.clone(), checkout.clone())
        .with_provider(provider);

    let opened = api
        .handle_press(&ChatPress::Open {
            args: json!({"name": "pr-watch-dev"}),
        })
        .expect("dev chat open handled")
        .expect("dev chat open ok");
    let first_id = opened.chat_id.expect("dev chat open id");

    let mut found = None;
    for _ in 0..500 {
        let conn = store::open(&api.dev_state_dir().db()).unwrap();
        let msgs = Chat::messages(&conn, &first_id, 0);
        if !msgs.is_empty() {
            found = Some(msgs);
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let msgs = found.expect("dock open chips missing");
    assert_eq!(msgs[0]["fields"]["surfaceId"], "chips");

    let cleared = api
        .handle_press(&ChatPress::Clear {
            id: first_id.clone(),
        })
        .expect("dev chat clear handled")
        .expect("dev chat clear ok");
    let second_id = cleared.chat_id.expect("dev chat clear id");
    assert_ne!(second_id, first_id);

    let mut found = None;
    for _ in 0..500 {
        let conn = store::open(&api.dev_state_dir().db()).unwrap();
        let msgs = Chat::messages(&conn, &second_id, 0);
        if !msgs.is_empty() {
            found = Some(msgs);
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let msgs = found.expect("dock clear chips missing");
    assert_eq!(msgs[0]["fields"]["surfaceId"], "chips");

    let recorded = calls.lock().unwrap();
    assert_eq!(recorded.len(), 2);
    let expected_first = format!(
        "pr-watch-dev = devboard dock chat, in {}.",
        checkout.display()
    );
    for call in recorded.iter() {
        assert_eq!(call.model, "haiku");
        assert!(call.prompt.contains(&expected_first), "{}", call.prompt);
    }
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn dev_chat_model_route_updates_pick_and_handle_read_preserves_it() {
    let (root, app_state, dev_home, checkout) = temp_world("model-route");
    Settings::put(
        &app_state,
        &["sessions", "provider_rules"],
        json!([{"session": "chat", "cli": "claude", "model": "opus", "effort": "low"}]),
    )
    .unwrap();
    let api = DevChatApi::with_paths(app_state, dev_home, checkout.clone());

    let mut conn = store::open(&api.dev_state_dir().db()).unwrap();
    let chat = Chat::open_record(
        &mut conn,
        &json!({"folder": checkout, "name": "pr-watch-dev"}),
        100,
    )
    .unwrap();
    drop(conn);

    let switched = api
        .handle_press(&ChatPress::Model {
            id: chat.id.clone(),
            model: "sonnet".into(),
            effort: "high".into(),
        })
        .expect("dev chat model should be handled");
    assert!(switched.is_ok(), "{switched:?}");

    let read = api
        .read_chat(&chat.id, 0)
        .expect("dev chat read should be handled")
        .expect("dev chat read ok");
    assert_eq!(read.model.id, "sonnet");
    assert_eq!(read.model.effort, "high");

    let _ = fs::remove_dir_all(&root);
}

struct HeldHost {
    sessions: std::sync::Arc<dyn prw_core::sessions::Sessions>,
    release: std::sync::mpsc::SyncSender<()>,
    ended: std::sync::mpsc::Receiver<String>,
}

fn held_host(ends: usize) -> HeldHost {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{mpsc, Arc, Mutex};

    let gone = Arc::new(AtomicBool::new(false));
    let (release, wait) = mpsc::sync_channel::<()>(1);
    let (told, ended) = mpsc::sync_channel::<String>(1);
    let wait = Mutex::new(wait);
    let told = Mutex::new(told);
    let mut sessions = prw_core::sessions::MockSessions::new();
    let alive = Arc::clone(&gone);
    sessions.expect_info().returning(move |id| {
        if alive.load(Ordering::SeqCst) {
            Err(prw_core::session::ClientError::NotRunning(id.to_string()))
        } else {
            Ok(json!({}))
        }
    });
    sessions.expect_end().times(ends).returning(move |id| {
        let _ = wait.lock().unwrap().recv();
        gone.store(true, Ordering::SeqCst);
        let _ = told.lock().unwrap().send(id.to_string());
        Ok(())
    });
    HeldHost {
        sessions: Arc::new(sessions),
        release,
        ended,
    }
}

fn chat_with_host(api: &DevChatApi, checkout: &std::path::Path) -> Chat {
    let mut conn = store::open(&api.dev_state_dir().db()).unwrap();
    let chat = Chat::open_record(
        &mut conn,
        &json!({"folder": checkout, "name": "pr-watch-dev"}),
        100,
    )
    .unwrap();
    conn.write(|tx| tx.exec(
        "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, folder, began, pass, cli, cli_why, cli_model, cli_effort, continued_from) VALUES ('sess-1', 'chat', '', '', '', 'sess-1', '', 10, 'idle', '/tmp', 10, 'once', 'claude', '', '', '', '')",
        [],
    ))
    .unwrap();
    Chat::set(&mut conn, &chat.id, Some("sess-1"), "started", "").unwrap();
    chat
}

fn presses_while_host_stays_up(name: &str, make: fn(String) -> ChatPress, ends: usize) {
    let (root, app_state, dev_home, checkout) = temp_world(&format!("end-{name}"));
    let held = held_host(ends);
    let api = DevChatApi::with_paths(app_state, dev_home, checkout.clone())
        .with_hosts(std::sync::Arc::clone(&held.sessions), quiet_programs());
    let chat = chat_with_host(&api, &checkout);

    let outcome = api
        .handle_press(&make(chat.id))
        .expect("the press is handled");

    assert!(outcome.is_ok(), "{outcome:?}");
    assert!(
        held.ended.try_recv().is_err(),
        "the press answered before the host went"
    );
    held.release.send(()).unwrap();
    let host = held
        .ended
        .recv_timeout(std::time::Duration::from_secs(10))
        .expect("the host is ended in the background");
    assert_eq!(host, "sess-1");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn closing_the_dev_chat_ends_its_host_after_the_press_answered() {
    presses_while_host_stays_up("close", |id| ChatPress::Close { id }, 1);
}

#[test]
fn stopping_the_dev_chat_ends_its_host_after_the_press_answered() {
    presses_while_host_stays_up("stop", |id| ChatPress::Stop { id }, 1);
}

#[test]
fn clearing_the_dev_chat_ends_the_old_host_after_the_press_answered_and_opens_a_new_chat() {
    presses_while_host_stays_up("clear", |id| ChatPress::Clear { id }, 1);
}

fn quiet_programs() -> std::sync::Arc<dyn prw_core::programs::Programs> {
    let mut programs = prw_core::programs::MockPrograms::new();
    programs
        .expect_docker_prune()
        .returning(|_| Ok(String::new()));
    std::sync::Arc::new(programs)
}

fn sweeps_after(minutes: i64, ends: usize) {
    let (root, app_state, dev_home, checkout) = temp_world(&format!("sweep{minutes}"));
    let held = held_host(ends);
    held.release.send(()).unwrap();
    let api = DevChatApi::with_paths(app_state, dev_home, checkout.clone())
        .with_hosts(std::sync::Arc::clone(&held.sessions), quiet_programs());
    let chat = chat_with_host(&api, &checkout);

    api.sweep(chat.last + minutes * 60);

    let ended = held.ended.try_recv().ok();
    assert_eq!(ended.is_some(), ends == 1, "{minutes} idle minutes");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_dev_chat_idle_for_30_minutes_has_its_host_ended() {
    sweeps_after(30, 1);
}

#[test]
fn a_dev_chat_idle_for_29_minutes_keeps_its_host() {
    sweeps_after(29, 0);
}

#[test]
fn the_app_adds_the_dev_chat_sweep_to_its_check() {
    use prw_backend::BackendParts;
    use prw_store::check::Place;
    use prw_store::registry::Registry;

    let (root, app_state, _, _) = temp_world("own-steps");
    let mut registry = Registry::default();

    crate::parts::AppParts::new(&app_state).own_steps(&mut registry);

    assert_eq!(registry.steps(Place::After).count(), 1);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_dev_chat_host_left_behind_by_a_closed_chat_is_ended_at_start() {
    let (root, app_state, dev_home, checkout) = temp_world("leftover");
    let mut sessions = prw_core::sessions::MockSessions::new();
    sessions
        .expect_list()
        .returning(|| vec![json!({"id": "sess-1", "attached": false})]);
    sessions.expect_end().times(1).returning(|_| Ok(()));
    let api = DevChatApi::with_paths(app_state, dev_home, checkout.clone())
        .with_hosts(std::sync::Arc::new(sessions), quiet_programs());
    chat_with_host(&api, &checkout);
    let mut conn = store::open(&api.dev_state_dir().db()).unwrap();
    Record::set_state(&mut conn, &"sess-1".parse().unwrap(), Session::Ended).unwrap();
    drop(conn);

    api.end_leftovers();

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_dev_chat_read_with_nothing_changed_leaves_its_settings_file_alone() {
    use std::os::unix::fs::MetadataExt;
    let (root, app_state, dev_home, checkout) = temp_world("quiet-read");
    let api = DevChatApi::with_paths(app_state, dev_home, checkout);
    let mut conn = store::open(&api.dev_state_dir().db()).unwrap();
    let chat = Chat::open_record(&mut conn, &json!({"name": "pr-watch-dev"}), 10).unwrap();
    drop(conn);
    api.read_chat(&chat.id, 0)
        .expect("the first read")
        .expect("the first read ok");
    let file = api.dev_state_dir().config();
    let before = fs::metadata(&file).expect("the dev settings").ino();

    api.read_chat(&chat.id, 0)
        .expect("the second read")
        .expect("the second read ok");

    let after = fs::metadata(&file).expect("the dev settings").ino();
    assert_eq!(
        after,
        before,
        "a read 3 s later with the same pick wrote {} again",
        file.display()
    );
    let _ = fs::remove_dir_all(&root);
}

fn world_with_broken_dev_db(name: &str) -> (PathBuf, DevChatApi) {
    let (root, app_state, dev_home, checkout) = temp_world(name);
    let dev_db_dir = dev_home.join("state/devchat");
    fs::remove_dir_all(&dev_db_dir).unwrap();
    fs::write(&dev_db_dir, "not a folder").unwrap();
    let api = DevChatApi::with_paths(app_state, dev_home, checkout);
    assert!(store::open(&api.dev_state_dir().db()).is_err());
    (root, api)
}

#[test]
fn dev_chat_open_with_a_broken_dev_db_says_its_database_failed() {
    use prw_window::prw_dev::devchat::TITLE;
    let (root, api) = world_with_broken_dev_db("broken-open");

    let refusal = api
        .handle_press(&ChatPress::Open {
            args: json!({"name": TITLE}),
        })
        .expect("the dev chat's open is the dev chat's")
        .expect_err("a dev database that cannot be opened refuses the open");
    assert!(
        refusal.words.contains("dev chat's database"),
        "{}",
        refusal.words
    );
    let why = store::open(&api.dev_state_dir().db()).err().unwrap();
    assert!(
        refusal.words.contains(&why.to_string()),
        "{}",
        refusal.words
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn regular_chats_pass_through_while_the_dev_db_is_broken() {
    let (root, api) = world_with_broken_dev_db("broken-pass");

    assert!(api
        .handle_press(&ChatPress::Open {
            args: json!({"name": "another chat"}),
        })
        .is_none());
    assert!(api
        .handle_press(&ChatPress::Send {
            id: "regular-chat".into(),
            send: ChatSend {
                text: "hello".into(),
                ..ChatSend::default()
            },
        })
        .is_none());
    let _ = fs::remove_dir_all(&root);
}

struct FakeSessions {
    listed: Vec<serde_json::Value>,
    screen: Option<(String, serde_json::Value)>,
    resized: std::sync::Mutex<Vec<(String, u16, u16)>>,
    pressed: std::sync::Mutex<Vec<(String, Vec<u8>)>>,
    ended: std::sync::Mutex<Vec<String>>,
}

impl FakeSessions {
    fn listing(listed: Vec<serde_json::Value>) -> Self {
        Self {
            listed,
            screen: None,
            resized: std::sync::Mutex::new(Vec::new()),
            pressed: std::sync::Mutex::new(Vec::new()),
            ended: std::sync::Mutex::new(Vec::new()),
        }
    }

    fn with_screen(mut self, id: &str, screen: serde_json::Value) -> Self {
        self.screen = Some((id.into(), screen));
        self
    }

    fn resized(&self) -> Vec<(String, u16, u16)> {
        self.resized.lock().expect("resized lock").clone()
    }

    fn pressed(&self) -> Vec<(String, Vec<u8>)> {
        self.pressed.lock().expect("pressed lock").clone()
    }

    fn ended(&self) -> Vec<String> {
        self.ended.lock().expect("ended lock").clone()
    }
}

impl prw_core::sessions::Sessions for FakeSessions {
    fn start<'a>(
        &self,
        _id: &prw_types::sessionid::SessionId,
        _job: &'a prw_core::session::start::Job<'a>,
        _setup: &prw_core::session::start::Setup,
        _command: &[String],
    ) -> Result<(), prw_core::session::StartError> {
        unreachable!("fake sessions never start")
    }

    fn send(
        &self,
        _id: &prw_types::sessionid::SessionId,
        _text: &str,
    ) -> Result<(), prw_core::session::ClientError> {
        unreachable!("fake sessions never send")
    }

    fn press(
        &self,
        id: &prw_types::sessionid::SessionId,
        keys: &[u8],
    ) -> Result<(), prw_core::session::ClientError> {
        self.pressed
            .lock()
            .expect("pressed lock")
            .push((id.to_string(), keys.to_vec()));
        Ok(())
    }

    fn screen(
        &self,
        _id: &prw_types::sessionid::SessionId,
    ) -> Result<serde_json::Value, prw_core::session::ClientError> {
        unreachable!("fake sessions never read full screen")
    }

    fn screen_since(
        &self,
        id: &prw_types::sessionid::SessionId,
        _since: &str,
    ) -> Result<serde_json::Value, prw_core::session::ClientError> {
        let (expected, value) = self.screen.as_ref().expect("screen configured");
        assert_eq!(id.as_str(), expected);
        Ok(value.clone())
    }

    fn paint_screen(
        &self,
        ansi: &str,
        size: prw_core::session::TermSize,
    ) -> Vec<Vec<prw_core::session::TermRun>> {
        prw_adapters::session::LocalTerm::paint_rows(ansi, size)
    }

    fn info(
        &self,
        id: &prw_types::sessionid::SessionId,
    ) -> Result<serde_json::Value, prw_core::session::ClientError> {
        Err(prw_core::session::ClientError::NotRunning(id.to_string()))
    }

    fn end(
        &self,
        id: &prw_types::sessionid::SessionId,
    ) -> Result<(), prw_core::session::ClientError> {
        self.ended.lock().expect("ended lock").push(id.to_string());
        Ok(())
    }

    fn list(&self) -> Vec<serde_json::Value> {
        self.listed.clone()
    }

    fn resize(
        &self,
        id: &prw_types::sessionid::SessionId,
        cols: u16,
        rows: u16,
    ) -> Result<(u16, u16), prw_core::session::ClientError> {
        self.resized
            .lock()
            .expect("resized lock")
            .push((id.to_string(), cols, rows));
        Ok((cols, rows))
    }
}

fn insert_session(conn: &mut prw_store::store::Db, id: &str, kind: &str, state: &str, began: i64) {
    conn.write(|tx| {
        tx.exec(
            "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, folder, began, pass, cli, cli_why, cli_model, cli_effort, continued_from) VALUES (?1, ?2, '', '', '', ?1, '', ?3, ?4, '/tmp', ?3, 'once', 'claude', '', '', '', '')",
            rusqlite::params![id, kind, began, state],
        )
    })
    .unwrap();
}

#[test]
fn sessions_merges_live_ended_and_rogue_dev_chat_sessions_with_app_sessions() {
    let (root, app_state, dev_home, checkout) = temp_world("sessions-merge");

    let mut app_conn = store::open(&app_state.db()).unwrap();
    insert_session(&mut app_conn, "app-live", "review", "working", 100);
    insert_session(&mut app_conn, "app-ended", "review", "ended", 90);
    drop(app_conn);

    let app_sessions = FakeSessions::listing(vec![json!({"id": "app-live", "attached": false})]);
    let dev_sessions = FakeSessions::listing(vec![
        json!({"id": "dev-live", "attached": false, "job": "chat", "pr": "", "ticket": "", "since": "2026-12-24T10:00:00Z"}),
        json!({"id": "dev-rogue", "attached": false, "job": "chat", "pr": "", "ticket": "", "since": "2026-12-24T10:00:00Z"}),
    ]);

    let api = DevChatApi::with_paths(app_state, dev_home, checkout)
        .with_hosts(std::sync::Arc::new(dev_sessions), quiet_programs());
    let mut dev_conn = store::open(&api.dev_state_dir().db()).unwrap();
    insert_session(&mut dev_conn, "dev-live", "chat", "working", 200);
    insert_session(&mut dev_conn, "dev-ended", "chat", "ended", 80);
    drop(dev_conn);

    let answer = api.sessions(&app_sessions, 1).expect("merged sessions ok");
    let ids: Vec<&str> = answer.rows.iter().map(|r| r.id.as_str()).collect();
    assert!(ids.contains(&"app-live"), "{ids:?}");
    assert!(ids.contains(&"app-ended"), "{ids:?}");
    assert!(ids.contains(&"dev-live"), "{ids:?}");
    assert!(ids.contains(&"dev-ended"), "{ids:?}");
    assert!(ids.contains(&"dev-rogue"), "{ids:?}");
    assert_eq!(answer.live, 3);
    assert_eq!(answer.rogue, 1);
    assert_eq!(answer.total, answer.rows.len());
    assert_eq!(answer.page, 1);
    assert_eq!(answer.pages, 1);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn session_screen_size_and_keys_route_dev_chat_ids_and_skip_app_ids() {
    use std::sync::Arc;

    let (root, app_state, dev_home, checkout) = temp_world("sessions-io");
    let dev_sessions = Arc::new(FakeSessions::listing(Vec::new()).with_screen(
        "dev-sess",
        json!({
            "cols": 80,
            "rows": 24,
            "lines": ["hello from dev chat"],
            "cursor": "c1",
            "adds": false,
            "kept": 1,
        }),
    ));

    let api = DevChatApi::with_paths(app_state, dev_home, checkout).with_hosts(
        Arc::clone(&dev_sessions) as Arc<dyn prw_core::sessions::Sessions>,
        quiet_programs(),
    );
    let mut dev_conn = store::open(&api.dev_state_dir().db()).unwrap();
    insert_session(&mut dev_conn, "dev-sess", "chat", "working", 100);
    drop(dev_conn);

    assert!(api.session_screen("app-sess", "").is_none());
    assert!(api.session_size("app-sess", 80, 24).is_none());
    assert!(api.session_keys("app-sess", "hi").is_none());

    let screen = api
        .session_screen("dev-sess", "")
        .expect("dev screen routed")
        .expect("dev screen ok");
    assert!(screen.live);
    assert_eq!(screen.rows[0][0].text, "hello from dev chat");

    let size = api
        .session_size("dev-sess", 100, 30)
        .expect("dev size routed")
        .expect("dev size ok");
    assert_eq!(size.cols, 100);
    assert_eq!(size.rows, 30);
    assert_eq!(dev_sessions.resized(), vec![("dev-sess".into(), 100, 30)]);

    api.session_keys("dev-sess", "ls\n")
        .expect("dev keys routed")
        .expect("dev keys ok");
    assert_eq!(
        dev_sessions.pressed(),
        vec![("dev-sess".into(), b"ls\n".to_vec())]
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn press_session_routes_export_end_and_end_rogue_for_dev_chat_only() {
    use prw_action::action::ButtonWord;
    use prw_sessions::page::Page;
    use std::sync::Arc;

    let (root, app_state, dev_home, checkout) = temp_world("sessions-press");

    let mut app_conn = store::open(&app_state.db()).unwrap();
    insert_session(&mut app_conn, "app-sess", "review", "working", 100);
    drop(app_conn);

    let dev_sessions = Arc::new(FakeSessions::listing(vec![
        json!({"id": "dev-sess", "attached": false}),
        json!({"id": "dev-rogue", "attached": false}),
    ]));

    let api = DevChatApi::with_paths(app_state.clone(), dev_home, checkout).with_hosts(
        Arc::clone(&dev_sessions) as Arc<dyn prw_core::sessions::Sessions>,
        quiet_programs(),
    );
    let mut dev_conn = store::open(&api.dev_state_dir().db()).unwrap();
    insert_session(&mut dev_conn, "dev-sess", "chat", "idle", 100);
    drop(dev_conn);

    assert!(api.press_session("app-sess", Page::EXPORT).is_none());
    assert!(api
        .press_session("app-sess", ButtonWord::SessionEnd.as_str())
        .is_none());
    assert!(api
        .press_session("app-sess", ButtonWord::EndRogue.as_str())
        .is_none());

    let export = api
        .press_session("dev-sess", Page::EXPORT)
        .expect("dev export routed");
    let err = export.expect_err("dev session has no cli log yet");
    assert!(err.words.contains("nothing to export"), "{}", err.words);

    let end_rogue = api
        .press_session("dev-rogue", ButtonWord::EndRogue.as_str())
        .expect("dev rogue routed");
    assert!(end_rogue.is_ok(), "{end_rogue:?}");

    let end_session = api
        .press_session("dev-sess", ButtonWord::SessionEnd.as_str())
        .expect("dev end routed");
    assert!(end_session.is_ok(), "{end_session:?}");

    assert_eq!(
        dev_sessions.ended(),
        vec!["dev-rogue".to_string(), "dev-sess".to_string()]
    );

    let dev_conn = store::open(&api.dev_state_dir().db()).unwrap();
    let dev_rec = Record::get(&dev_conn, &"dev-sess".parse().unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(dev_rec.state, Session::Ended.id());

    let app_conn = store::open(&app_state.db()).unwrap();
    let app_rec = Record::get(&app_conn, &"app-sess".parse().unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(app_rec.state, "working");

    let _ = fs::remove_dir_all(&root);
}
