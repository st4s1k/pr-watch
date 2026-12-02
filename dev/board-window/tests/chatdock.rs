use egui_kittest::kittest::Queryable;
use prw_dev::chatdock::ChatDock;
use prw_window::chatstate::ChatUse;
use prw_window::chattabs::ChatTabs;
use prw_window::prw::{Prw, Told};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use crate::common;

type Calls = Arc<Mutex<Vec<(String, Value)>>>;

#[derive(Clone, Default)]
struct Fake {
    calls: Calls,
    busy: Arc<AtomicBool>,
}

impl Fake {
    fn told(body: Value) -> Receiver<Told> {
        let (send, receive) = channel();
        send.send(Told { ok: true, body }).unwrap();
        receive
    }

    fn paths(&self) -> Vec<String> {
        self.calls
            .lock()
            .unwrap()
            .iter()
            .map(|c| c.0.clone())
            .collect()
    }
}

impl Prw for Fake {
    fn tool_read(&self, path: String) -> Receiver<Told> {
        self.calls.lock().unwrap().push((path, json!({})));
        Self::told(json!({
            "chat": {"id": "c1", "state": "started"},
            "messages": [],
            "busy": self.busy.load(Ordering::SeqCst),
        }))
    }

    fn tool_post(&self, path: String, body: Value) -> Receiver<Told> {
        self.calls.lock().unwrap().push((path, body));
        Self::told(json!({"ok": true, "chat": {"id": "c1", "state": "started"}}))
    }
}

struct World(PathBuf);

impl World {
    fn new(name: &str) -> World {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("chatdock-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("dev/state")).unwrap();
        World(dir)
    }

    fn tools(&self) -> PathBuf {
        self.0.join("dev")
    }

    fn flag(&self) -> PathBuf {
        self.tools().join("state/.settle-clear")
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn dock_of(fake: &Fake) -> ChatDock {
    let mut tabs = ChatTabs::default();
    tabs.open(
        fake,
        ChatUse {
            args: json!({"name": "pr-watch-dev"}),
            title: "pr-watch-dev".into(),
        },
    );
    let mut dock = ChatDock::default();
    dock.open = true;
    dock.tabs = Some(tabs);
    dock.prw = Some(Box::new(fake.clone()));
    dock
}

fn read_until(dock: &mut ChatDock, busy: bool) {
    let (tabs, prw) = (dock.tabs.as_mut().unwrap(), dock.prw.as_deref().unwrap());
    let mut now = 0.0;
    for _ in 0..200 {
        now += 4.0;
        tabs.poll(prw, now, true, false);
        let seen = tabs
            .current()
            .and_then(|state| state.thread.as_ref())
            .map(|thread| thread.busy);
        if seen == Some(busy) {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("the thread never showed busy = {busy}");
}

#[test]
fn the_board_starts_with_the_dock_closed_and_calls_nothing() {
    let world = World::new("closed");
    let mut h = common::board(common::WIDE);
    h.state_mut().tools = Some(world.tools());
    common::settle(&mut h);
    common::settle(&mut h);
    assert!(!world.tools().join("state/devchat").exists());
    assert_eq!(h.query_all_by_label("pr-watch-dev").count(), 0);
}

#[test]
fn opening_the_dock_shows_pr_watch_dev_and_opens_its_chat() {
    let world = World::new("open");
    let fake = Fake::default();
    let mut h = common::board(common::WIDE);
    h.state_mut().tools = Some(world.tools());
    h.state_mut().dock.prw = Some(Box::new(fake.clone()));
    common::settle(&mut h);
    common::click(&mut h, "Chat", 0);
    common::settle(&mut h);
    assert_eq!(h.query_all_by_label("pr-watch-dev").count(), 1);
    let calls = fake.calls.lock().unwrap();
    assert_eq!(calls[0].0, "/api/chat/open");
    assert_eq!(calls[0].1["args"]["name"], "pr-watch-dev");
}

#[test]
fn settle_in_the_dock_clears_and_starts_a_fresh_session() {
    let world = World::new("settle");
    let fake = Fake::default();
    let mut dock = dock_of(&fake);
    read_until(&mut dock, false);
    fake.busy.store(true, Ordering::SeqCst);
    read_until(&mut dock, true);
    dock.settle_check(&world.tools(), SystemTime::now());
    assert!(dock.busy_at.is_some());
    std::fs::write(world.flag(), "pr-watch-dev").unwrap();
    fake.busy.store(false, Ordering::SeqCst);
    read_until(&mut dock, false);
    dock.settle_check(&world.tools(), SystemTime::now());
    assert!(!world.flag().exists());
    let (tabs, prw) = (dock.tabs.as_mut().unwrap(), dock.prw.as_deref().unwrap());
    tabs.poll(prw, 1000.0, true, false);
    dock.settle_check(&world.tools(), SystemTime::now());
    let calls = fake.calls.lock().unwrap();
    let clear = calls.iter().position(|c| c.0 == "/api/chat/clear").unwrap();
    let send = calls.iter().rposition(|c| c.0 == "/api/chat/send").unwrap();
    assert!(clear < send);
    assert_eq!(calls[send].1["start"], true);
}

#[test]
fn an_old_settle_flag_in_the_dock_stays_and_gets_no_call() {
    let world = World::new("old");
    let fake = Fake::default();
    std::fs::write(world.flag(), "pr-watch-dev").unwrap();
    let mut dock = dock_of(&fake);
    fake.busy.store(true, Ordering::SeqCst);
    read_until(&mut dock, true);
    dock.settle_check(&world.tools(), SystemTime::now() + Duration::from_secs(5));
    fake.busy.store(false, Ordering::SeqCst);
    read_until(&mut dock, false);
    dock.settle_check(&world.tools(), SystemTime::now() + Duration::from_secs(10));
    assert!(world.flag().exists());
    assert!(!fake.paths().contains(&"/api/chat/clear".to_string()));
}

#[test]
fn a_flag_written_in_a_terminal_chat_leaves_the_dock_untouched() {
    for owner in ["", "some-runner-session"] {
        let world = World::new("terminal");
        let fake = Fake::default();
        let mut dock = dock_of(&fake);
        fake.busy.store(true, Ordering::SeqCst);
        read_until(&mut dock, true);
        dock.settle_check(&world.tools(), SystemTime::now());
        std::fs::write(world.flag(), owner).unwrap();
        fake.busy.store(false, Ordering::SeqCst);
        read_until(&mut dock, false);
        dock.settle_check(&world.tools(), SystemTime::now());
        assert!(world.flag().exists());
        assert!(!fake.paths().contains(&"/api/chat/clear".to_string()));
    }
}
