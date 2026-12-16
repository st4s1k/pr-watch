use super::DevChatApi;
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
    let root = std::env::temp_dir().join(format!("prw-devchat-test-{name}-{}", std::process::id()));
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
        .handle_post("/api/chat/open", &json!({"args": {}}))
        .is_none());
    assert!(api
        .handle_read("/api/chat?id=regular-chat&since=0")
        .is_none());
    assert!(api
        .handle_post(
            "/api/chat/send",
            &json!({"id": "regular-chat", "text": "hello"})
        )
        .is_none());
    assert!(api
        .handle_post(
            "/api/chat/model",
            &json!({"id": "regular-chat", "model": "sonnet", "effort": "high"})
        )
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
        .handle_read(&format!("/api/chat?id={}&since=0", chat.id))
        .expect("dev chat read should be handled");
    assert!(read.ok, "{:?}", read.body);
    assert_eq!(read.body["chat"]["id"], chat.id);

    let seen = api
        .handle_post("/api/chat/seen", &json!({"id": chat.id, "n": 0}))
        .expect("seen should be handled");
    assert!(seen.ok, "{:?}", seen.body);

    let stop = api
        .handle_post("/api/chat/stop", &json!({"id": chat.id}))
        .expect("stop should be handled");
    assert!(stop.ok, "{:?}", stop.body);

    let cleared = api
        .handle_post("/api/chat/clear", &json!({"id": chat.id}))
        .expect("clear should be handled");
    let _ = cleared;

    let close = api
        .handle_post("/api/chat/close", &json!({"id": chat.id}))
        .expect("close should be handled");
    assert!(
        close.ok || close.body["message"].is_string(),
        "{:?}",
        close.body
    );

    let undo = api
        .handle_post("/api/chat/undo", &json!({"id": chat.id, "n": 1}))
        .expect("undo should be handled");
    assert!(!undo.ok);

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

    let (root, app_state, dev_home, checkout) = temp_world("send-program");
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
        Some(fs::canonicalize(&bundle_prw).unwrap())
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
        .handle_post("/api/chat/send", &json!({"id": chat.id, "text": "hello"}))
        .expect("send should be handled");
    assert!(!reply.ok);
    assert_eq!(
        prw_core::session::start::program().unwrap(),
        fs::canonicalize(&bundle_prw).unwrap()
    );
    assert!(
        marker.exists(),
        "expected host_exe to run {}, got {:?}",
        host.display(),
        reply.body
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
    api.handle_read(&format!("/api/chat?id={}", chat.id));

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
        .handle_post("/api/chat/open", &json!({"args": {"name": "pr-watch-dev"}}))
        .expect("dev chat open handled");
    assert!(opened.ok, "{:?}", opened.body);
    let first_id = opened.body["chat"]["id"].as_str().unwrap().to_string();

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
        .handle_post("/api/chat/clear", &json!({"id": first_id}))
        .expect("dev chat clear handled");
    assert!(cleared.ok, "{:?}", cleared.body);
    let second_id = cleared.body["chat"]["id"].as_str().unwrap().to_string();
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
        .handle_post(
            "/api/chat/model",
            &json!({"id": chat.id, "model": "sonnet", "effort": "high"}),
        )
        .expect("dev chat model should be handled");
    assert!(switched.ok, "{:?}", switched.body);

    let read = api
        .handle_read(&format!("/api/chat?id={}&since=0", chat.id))
        .expect("dev chat read should be handled");
    assert!(read.ok, "{:?}", read.body);
    assert_eq!(read.body["model"]["id"], "sonnet");
    assert_eq!(read.body["model"]["effort"], "high");

    let _ = fs::remove_dir_all(&root);
}
