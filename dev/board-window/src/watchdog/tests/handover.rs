use super::*;
use crate::control::holds::{Holds, Stop};
use crate::reader::procs::Proc;
use crate::session::End;
use crate::watchdog::sessions::Sessions;
use crate::watchdog::state::WatchState;
use std::cell::RefCell;

struct FakeWorld {
    away: bool,
    running_sessions: Vec<String>,
    provider: Option<Cli>,
    claude_room: bool,
    agy_room: bool,
    topic: String,
    started: Vec<(String, String)>,
    said: Vec<String>,
    provider_asks: u32,
    claude_room_asks: u32,
    agy_room_asks: u32,
}

impl FakeWorld {
    fn new() -> Self {
        Self {
            away: true,
            running_sessions: vec![],
            provider: Some(Cli::Claude),
            claude_room: false,
            agy_room: true,
            topic: String::new(),
            started: vec![],
            said: vec![],
            provider_asks: 0,
            claude_room_asks: 0,
            agy_room_asks: 0,
        }
    }
}

impl WatchState for RefCell<FakeWorld> {
    fn tools(&self) -> String {
        "/tmp/repo/dev".into()
    }
    fn read(&self, _name: &str) -> String {
        String::new()
    }
    fn write(&self, _name: &str, _text: &str) {}
    fn there(&self, _name: &str) -> bool {
        false
    }
    fn lane_mark(&self, _key: &str, _kind: &str) -> String {
        String::new()
    }
    fn set_lane_mark(&self, _key: &str, _kind: &str, _text: &str) {}
    fn say(&self, line: &str) {
        self.borrow_mut().said.push(line.to_string());
    }
    fn lines(&self) -> Vec<String> {
        vec![]
    }
    fn stopped(&self) -> bool {
        false
    }
    fn holds(&self) -> Holds {
        Holds::default()
    }
    fn keep_stop(&self, _id: &str, _stop: &Stop) {}
    fn set_pause(&self, _key: &str, _why: Option<&str>) {}
    fn read_topic(&self, _name: &str) -> String {
        self.borrow().topic.clone()
    }
}

impl Sessions for RefCell<FakeWorld> {
    fn session(&self, _task: &str, _label: &str) -> End {
        End::default()
    }
    fn has(&self, name: &str) -> bool {
        self.borrow().running_sessions.iter().any(|s| s == name)
    }
    fn start(&self, name: &str, command: &str) {
        let mut w = self.borrow_mut();
        w.running_sessions.push(name.to_string());
        w.started.push((name.to_string(), command.to_string()));
    }
    fn kill(&self, _name: &str) {}
    fn start_runner(&self, _name: &str, _first: &str) {}
    fn start_loop(&self, _name: &str) {}
    fn running(&self, _pattern: &str) -> bool {
        false
    }
    fn end(&self, _pid: &str) {}
    fn panes(&self) -> Vec<(String, String)> {
        vec![]
    }
    fn away_mode(&self) -> bool {
        self.borrow().away
    }
    fn claude_has_room(&self) -> bool {
        let mut w = self.borrow_mut();
        w.claude_room_asks += 1;
        w.claude_room
    }
    fn agy_has_room(&self) -> bool {
        let mut w = self.borrow_mut();
        w.agy_room_asks += 1;
        w.agy_room
    }
    fn dev_chat_provider(&self) -> Option<Cli> {
        let mut w = self.borrow_mut();
        w.provider_asks += 1;
        w.provider
    }
}

#[test]
fn away_claude_limited_starts_one_agy_session_and_skips_second() {
    let mut inner = FakeWorld::new();
    inner.topic =
        "## Start\n\n```sh\ncd ~/Workspace/pr-watch && agy -i \"Custom start prompt.\"\n```\n"
            .into();
    let w = RefCell::new(inner);
    Handover::look(&w, &w);
    assert_eq!(w.borrow().started.len(), 1);
    assert_eq!(w.borrow().started[0].0, HANDOVER_SESSION);
    assert!(w.borrow().started[0].1.contains("PRW_DEV_CHAT=1"));
    assert!(w.borrow().started[0]
        .1
        .contains("agy -i 'Custom start prompt.'"));

    Handover::look(&w, &w);
    assert_eq!(w.borrow().started.len(), 1);
}

#[test]
fn away_agy_limited_starts_claude_session() {
    let mut inner = FakeWorld::new();
    inner.provider = Some(Cli::Agy);
    inner.agy_room = false;
    inner.claude_room = true;
    let w = RefCell::new(inner);
    Handover::look(&w, &w);
    assert_eq!(w.borrow().started.len(), 1);
    assert_eq!(w.borrow().started[0].0, HANDOVER_SESSION);
    assert!(w.borrow().started[0].1.contains("PRW_DEV_CHAT=1"));
    assert!(w.borrow().started[0].1.contains("claude "));
    assert!(w.borrow().started[0].1.contains(DEFAULT_PROMPT));
}

#[test]
fn normal_mode_starts_none() {
    let mut inner = FakeWorld::new();
    inner.away = false;
    let w = RefCell::new(inner);
    Handover::look(&w, &w);
    assert_eq!(w.borrow().started, Vec::new());
}

#[test]
fn handover_normal_mode_asks_no_provider_and_no_room() {
    let mut inner = FakeWorld::new();
    inner.away = false;
    let w = RefCell::new(inner);
    Handover::look(&w, &w);
    let w = w.borrow();
    assert_eq!(
        (w.provider_asks, w.claude_room_asks, w.agy_room_asks),
        (0, 0, 0)
    );
    assert_eq!(w.started, Vec::new());
}

#[test]
fn handover_already_running_asks_no_provider_and_no_room() {
    let mut inner = FakeWorld::new();
    inner.running_sessions = vec![HANDOVER_SESSION.to_string()];
    let w = RefCell::new(inner);
    Handover::look(&w, &w);
    let w = w.borrow();
    assert_eq!(
        (w.provider_asks, w.claude_room_asks, w.agy_room_asks),
        (0, 0, 0)
    );
    assert_eq!(w.started, Vec::new());
}

#[test]
fn handover_no_dev_chat_asks_no_room() {
    let mut inner = FakeWorld::new();
    inner.provider = None;
    let w = RefCell::new(inner);
    Handover::look(&w, &w);
    let w = w.borrow();
    assert_eq!((w.claude_room_asks, w.agy_room_asks), (0, 0));
    assert_eq!(w.started, Vec::new());
}

#[test]
fn room_left_starts_none() {
    let mut inner = FakeWorld::new();
    inner.claude_room = true;
    let w = RefCell::new(inner);
    Handover::look(&w, &w);
    assert_eq!(w.borrow().started, Vec::new());
}

#[test]
fn both_providers_out_starts_none() {
    let mut inner = FakeWorld::new();
    inner.claude_room = false;
    inner.agy_room = false;
    let w = RefCell::new(inner);
    Handover::look(&w, &w);
    assert_eq!(w.borrow().started, Vec::new());
}

#[test]
fn dev_chat_provider_reads_claude_session_file_and_bare_commands() {
    let dir = std::env::temp_dir().join(format!("prw-handover-sess-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("26506.json"),
        r#"{"pid":26506,"name":"pr-watch-dev"}"#,
    )
    .unwrap();
    std::fs::write(dir.join("99999.json"), r#"{"pid":99999,"name":"other"}"#).unwrap();

    let proc_with = |pid: &str, ppid: &str, command: &str| Proc {
        pid: pid.into(),
        ppid: ppid.into(),
        secs: 10,
        command: command.into(),
    };

    assert_eq!(
        crate::watchdog::world::dev_chat_provider_in(
            &[proc_with("26506", "1", "claude --settings /tmp/s.json")],
            &[],
            Some(&dir),
        ),
        Some(Cli::Claude)
    );
    assert_eq!(
        crate::watchdog::world::dev_chat_provider_in(
            &[proc_with("26506", "1", "claude")],
            &[],
            Some(&dir),
        ),
        Some(Cli::Claude)
    );
    assert_eq!(
        crate::watchdog::world::dev_chat_provider_in(
            &[proc_with("99999", "1", "claude --settings /tmp/s.json")],
            &[],
            Some(&dir),
        ),
        None
    );
    assert_eq!(
        crate::watchdog::world::dev_chat_provider_in(
            &[
                proc_with("100", "1", "-zsh"),
                proc_with("101", "100", "agy"),
            ],
            &[("pr-watch-dev".into(), "100".into())],
            Some(&dir),
        ),
        Some(Cli::Agy)
    );
    assert_eq!(
        crate::watchdog::world::dev_chat_provider_in(
            &[
                proc_with("200", "1", "-zsh"),
                proc_with("201", "200", "agy"),
            ],
            &[("pr-watch-queue".into(), "200".into())],
            Some(&dir),
        ),
        None
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn agy_has_room_is_false_when_both_subscription_pools_are_resting() {
    use crate::reader::sources::{Pool, Step, Way};
    use crate::session::pool::KeyRest;

    let dir = std::env::temp_dir().join(format!("prw-handover-agy-room-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("antigravity.on"), "").unwrap();

    let now = jiff::Timestamp::from_second(1_700_000_000).unwrap();
    let until = now.as_second() + 600;
    KeyRest::rest(
        &dir,
        Step::Agy(Pool::Claude, Way::Subscription),
        until,
        "429",
        now,
    );
    assert!(crate::watchdog::world::agy_has_room_in(&dir, now));

    KeyRest::rest(
        &dir,
        Step::Agy(Pool::Gemini, Way::Subscription),
        until,
        "429",
        now,
    );
    assert!(!crate::watchdog::world::agy_has_room_in(&dir, now));

    let _ = std::fs::remove_dir_all(&dir);
}
