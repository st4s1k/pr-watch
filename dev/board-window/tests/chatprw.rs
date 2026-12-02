use eframe::egui;
use prw_chat::view::View;
use prw_core::chat::Chat;
use prw_core::statedir::StateDir;
use prw_core::store;
use prw_dev::chatprw::ChatPrw;
use prw_window::prw::{Prw, Told};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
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
    assert!(View::of(&world.state_dir(), &conn).read(&id, 0, 6).0 < 300);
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
