use eframe::egui;
use jiff::Timestamp;
use prw_chat::view::View;
use prw_core::chat::Chat;
use prw_core::cli::Cli;
use prw_core::config::Settings;
use prw_core::jira::RestBoard;
use prw_core::session::start::{Job, Setup};
use prw_core::session::{ClientError, Kind, StartError};
use prw_core::sessions::Sessions;
use prw_core::statedir::StateDir;
use prw_core::store;
use prw_dev::chatprovider::ChatProvider;
use prw_dev::chatprw::{first_words_for, ChatPrw};
use prw_sessions::record::{Claim, Record};
use prw_window::prw::{Prw, Told};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

struct World(PathBuf);

impl World {
    fn new(name: &str) -> World {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("chatprw-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("dev")).unwrap();
        World(dir)
    }

    fn tools(&self) -> PathBuf {
        self.0.join("dev")
    }

    fn prw(&self) -> ChatPrw {
        ChatPrw::new(&self.tools(), egui::Context::default())
    }

    fn state_dir(&self) -> StateDir {
        StateDir::new(self.tools().join("state/devchat"))
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn told(answer: &std::sync::mpsc::Receiver<Told>) -> Told {
    answer.recv_timeout(Duration::from_secs(20)).unwrap()
}

fn open(prw: &ChatPrw, world: &World) -> Value {
    let args = ChatPrw::args(&world.0);
    let answer = told(&prw.tool_post("/api/chat/open".into(), json!({"args": args})));
    assert!(answer.ok, "{}", answer.body);
    answer.body["chat"].clone()
}

#[test]
fn opening_twice_gives_the_same_chat_with_the_checkout_and_name() {
    let world = World::new("twice");
    let first = open(&world.prw(), &world);
    let second = open(&world.prw(), &world);
    assert_eq!(first["id"], second["id"]);
    let conn = store::open(&world.state_dir().db()).unwrap();
    let chat = Chat::get(&conn, first["id"].as_str().unwrap()).unwrap();
    assert_eq!(chat.args["folder"], json!(world.0));
    assert_eq!(chat.args["name"], "pr-watch-dev");
}

#[test]
fn a_restart_reads_the_same_messages() {
    let world = World::new("restart");
    let id = open(&world.prw(), &world)["id"]
        .as_str()
        .unwrap()
        .to_string();
    {
        let mut conn = store::open(&world.state_dir().db()).unwrap();
        Chat::add(&mut conn, &id, "you", "text", "hello", &json!({}), 5).unwrap();
    }
    let read = told(&world.prw().tool_read(format!("/api/chat?id={id}&since=0")));
    assert!(read.ok, "{}", read.body);
    assert!(read.body.to_string().contains("hello"), "{}", read.body);
    let conn = store::open(&world.state_dir().db()).unwrap();
    let state_dir = world.state_dir();
    let board = RestBoard::new(&state_dir);
    assert!(View::of(&state_dir, &conn, &board).read(&id, 0, 6).0 < 300);
}

#[test]
fn clear_opens_a_new_chat_with_the_same_args() {
    let world = World::new("clear");
    let prw = world.prw();
    let old = open(&prw, &world);
    let cleared = told(&prw.tool_post("/api/chat/clear".into(), json!({"id": old["id"]})));
    assert!(cleared.ok, "{}", cleared.body);
    let new = &cleared.body["chat"];
    assert_ne!(new["id"], old["id"]);
    let conn = store::open(&world.state_dir().db()).unwrap();
    let chat = Chat::get(&conn, new["id"].as_str().unwrap()).unwrap();
    assert_eq!(chat.args, ChatPrw::args(&world.0));
}

#[derive(Default)]
struct FakeSessions {
    ended: Mutex<Vec<String>>,
}

impl Sessions for FakeSessions {
    fn start<'a>(
        &self,
        _id: &str,
        _job: &'a Job<'a>,
        _setup: &Setup,
        _command: &[String],
    ) -> Result<(), StartError> {
        Ok(())
    }

    fn send(&self, _id: &str, _text: &str) -> Result<(), ClientError> {
        Ok(())
    }

    fn press(&self, _id: &str, _keys: &[u8]) -> Result<(), ClientError> {
        Ok(())
    }

    fn screen(&self, _id: &str) -> Result<Value, ClientError> {
        Ok(Value::Null)
    }

    fn screen_since(&self, _id: &str, _since: &str) -> Result<Value, ClientError> {
        Ok(Value::Null)
    }

    fn info(&self, _id: &str) -> Result<Value, ClientError> {
        Ok(Value::Null)
    }

    fn end(&self, id: &str) -> Result<(), ClientError> {
        self.ended.lock().unwrap().push(id.to_string());
        Ok(())
    }

    fn list(&self) -> Vec<Value> {
        Vec::new()
    }
}

#[test]
fn auto_switches_to_agy_when_claude_week_is_full_and_back() {
    let world = World::new("auto-provider");
    let state_dir = world.state_dir();
    let mut conn = store::open(&state_dir.db()).unwrap();
    let sessions = FakeSessions::default();

    assert_eq!(ChatProvider::load(&state_dir), ChatProvider::Auto);
    ChatProvider::Agy.save(&state_dir);
    assert_eq!(ChatProvider::load(&state_dir), ChatProvider::Agy);
    ChatProvider::Auto.save(&state_dir);

    assert_eq!(ChatProvider::Auto.resolve(true, true), Cli::Claude);
    assert_eq!(ChatProvider::Auto.resolve(false, true), Cli::Agy);
    assert_eq!(ChatProvider::Auto.resolve(false, false), Cli::Claude);
    assert_eq!(ChatProvider::Claude.resolve(false, true), Cli::Claude);
    assert_eq!(ChatProvider::Agy.resolve(true, false), Cli::Agy);

    let agy_words = first_words_for(&world.0, &world.tools(), Cli::Agy);
    assert!(agy_words.contains("topics/handover-agy.md"), "{agy_words}");
    assert!(agy_words.contains("AGENTS.md"), "{agy_words}");
    assert!(!first_words_for(&world.0, &world.tools(), Cli::Claude).contains("handover-agy.md"));

    let chat = Chat::open_record(&mut conn, &ChatPrw::args(&world.0), 10).unwrap();
    let claude_record = Record {
        id: "s-claude".into(),
        kind: Kind::Chat,
        host: "host-claude".into(),
        state: "started".into(),
        cli: Cli::Claude,
        ..Record::default()
    };
    assert!(matches!(
        Record::claim(&mut conn, &claude_record, false).unwrap(),
        Claim::Placed(_)
    ));
    Chat::set(&mut conn, &chat.id, Some("s-claude"), "started", "").unwrap();

    let active = ChatPrw::prepare_provider(
        &state_dir,
        &sessions,
        &mut conn,
        Some(&chat.id),
        ChatProvider::Auto,
        false,
        true,
    );
    assert_eq!(active, Cli::Agy);
    assert_eq!(
        Settings::of(&state_dir).setting("sessions")["cli"],
        json!("agy")
    );
    assert_eq!(
        Settings::of(&state_dir).setting("sessions")["usage_fallback"],
        json!(true)
    );
    assert!(Cli::usage_fallback(&Settings::of(&state_dir)));

    let pinned_claude = ChatPrw::prepare_provider(
        &state_dir,
        &sessions,
        &mut conn,
        Some(&chat.id),
        ChatProvider::Claude,
        false,
        true,
    );
    assert_eq!(pinned_claude, Cli::Claude);
    assert_eq!(
        Settings::of(&state_dir).setting("sessions")["usage_fallback"],
        json!(false)
    );
    assert!(!Cli::usage_fallback(&Settings::of(&state_dir)));

    let pinned_agy = ChatPrw::prepare_provider(
        &state_dir,
        &sessions,
        &mut conn,
        Some(&chat.id),
        ChatProvider::Agy,
        true,
        false,
    );
    assert_eq!(pinned_agy, Cli::Agy);
    assert_eq!(
        Settings::of(&state_dir).setting("sessions")["usage_fallback"],
        json!(false)
    );
    assert!(!Cli::usage_fallback(&Settings::of(&state_dir)));

    let back_auto = ChatPrw::prepare_provider(
        &state_dir,
        &sessions,
        &mut conn,
        Some(&chat.id),
        ChatProvider::Auto,
        false,
        true,
    );
    assert_eq!(back_auto, Cli::Agy);
    assert_eq!(
        Settings::of(&state_dir).setting("sessions")["usage_fallback"],
        json!(true)
    );
    assert!(Cli::usage_fallback(&Settings::of(&state_dir)));
    assert_eq!(
        *sessions.ended.lock().unwrap(),
        vec!["s-claude".to_string()]
    );
    assert_eq!(Chat::get(&conn, &chat.id).unwrap().session, "");
    assert_eq!(
        Record::get(&conn, "s-claude").unwrap().unwrap().state,
        "ended"
    );

    let agy_record = Record {
        id: "s-agy".into(),
        kind: Kind::Chat,
        host: "host-agy".into(),
        state: "started".into(),
        cli: Cli::Agy,
        ..Record::default()
    };
    assert!(matches!(
        Record::claim(&mut conn, &agy_record, false).unwrap(),
        Claim::Placed(_)
    ));
    Chat::set(&mut conn, &chat.id, Some("s-agy"), "started", "").unwrap();

    let back = ChatPrw::prepare_provider(
        &state_dir,
        &sessions,
        &mut conn,
        Some(&chat.id),
        ChatProvider::Auto,
        true,
        false,
    );
    assert_eq!(back, Cli::Claude);
    assert_eq!(
        Settings::of(&state_dir).setting("sessions")["cli"],
        json!("claude")
    );
    assert_eq!(
        *sessions.ended.lock().unwrap(),
        vec!["s-claude".to_string(), "s-agy".to_string()]
    );
    assert_eq!(Chat::get(&conn, &chat.id).unwrap().session, "");
    assert_eq!(Record::get(&conn, "s-agy").unwrap().unwrap().state, "ended");

    let home = world.tools();
    let future = "2099-01-01T00:00:00Z";
    std::fs::create_dir_all(home.join("usage")).unwrap();
    std::fs::write(
        home.join("usage/usage-live.json"),
        json!({"week": 100.0, "week_reset": future}).to_string(),
    )
    .unwrap();
    std::fs::write(home.join("state/antigravity.on"), "").unwrap();
    let now = Timestamp::from_second(1_700_000_000).unwrap();
    assert!(!ChatPrw::claude_has_room(&home, now));
    assert!(ChatPrw::agy_has_room(&home, now));
    assert_eq!(ChatPrw::active_cli(&home, &state_dir, now), Cli::Agy);
}
