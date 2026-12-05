use super::*;
use crate::control::holds::{Holds, Stop};
use crate::reader::procs::Proc;
use crate::session::End;
use crate::Error;
use serde_json::Value;

struct FakeWorld {
    away: bool,
    running_sessions: Vec<String>,
    provider: Option<Provider>,
    claude_room: bool,
    agy_room: bool,
    topic: String,
    started: Vec<(String, String)>,
    said: Vec<String>,
}

impl FakeWorld {
    fn new() -> Self {
        Self {
            away: true,
            running_sessions: vec![],
            provider: Some(Provider::Claude),
            claude_room: false,
            agy_room: true,
            topic: String::new(),
            started: vec![],
            said: vec![],
        }
    }
}

impl WatchWorld for FakeWorld {
    fn tools(&self) -> String {
        "/tmp/repo/dev".into()
    }
    fn read(&mut self, _name: &str) -> String {
        String::new()
    }
    fn write(&mut self, _name: &str, _text: &str) {}
    fn there(&mut self, _name: &str) -> bool {
        false
    }
    fn lane_mark(&mut self, _key: &str, _kind: &str) -> String {
        String::new()
    }
    fn set_lane_mark(&mut self, _key: &str, _kind: &str, _text: &str) {}
    fn say(&mut self, line: &str) {
        self.said.push(line.to_string());
    }
    fn lines(&mut self) -> Vec<String> {
        vec![]
    }
    fn seconds(&mut self) -> i64 {
        0
    }
    fn sleep(&mut self, _seconds: u64) {}
    fn nap(&mut self, _seconds: u64) {}
    fn stopped(&mut self) -> bool {
        false
    }
    fn session(&mut self, _task: &str, _label: &str) -> End {
        End::default()
    }
    fn has(&mut self, name: &str) -> bool {
        self.running_sessions.iter().any(|s| s == name)
    }
    fn start(&mut self, name: &str, command: &str) {
        self.running_sessions.push(name.to_string());
        self.started.push((name.to_string(), command.to_string()));
    }
    fn kill(&mut self, _name: &str) {}
    fn start_runner(&mut self, _name: &str, _first: &str) {}
    fn start_loop(&mut self, _name: &str) {}
    fn holds(&mut self) -> Holds {
        Holds::default()
    }
    fn keep_stop(&mut self, _id: &str, _stop: &Stop) {}
    fn running(&mut self, _pattern: &str) -> bool {
        false
    }
    fn end(&mut self, _pid: &str) {}
    fn tag_at(&mut self) -> i64 {
        0
    }
    fn tagged(&mut self, _version: &str) -> bool {
        false
    }
    fn unreleased(&mut self) -> bool {
        false
    }
    fn fix_at(&mut self) -> Option<i64> {
        None
    }
    fn cut_waits(&mut self) -> Option<String> {
        None
    }
    fn table(&mut self) -> Vec<Proc> {
        vec![]
    }
    fn panes(&mut self) -> Vec<(String, String)> {
        vec![]
    }
    fn held(&mut self) -> bool {
        false
    }
    fn yields(&mut self) -> bool {
        false
    }
    fn cargo_lock(&mut self) -> Vec<String> {
        vec![]
    }
    fn steps(&mut self, _answer: &str) -> String {
        String::new()
    }
    fn mtime(&mut self, _path: &str) -> Option<i64> {
        None
    }
    fn asleep(&mut self) -> Option<i64> {
        None
    }
    fn claude_at(&mut self) -> Option<f64> {
        None
    }
    fn dark(&mut self) -> bool {
        false
    }
    fn code(&mut self) -> String {
        String::new()
    }
    fn again(&mut self) {}
    fn manual_checks(&mut self) -> bool {
        false
    }
    fn tables(&mut self) -> Result<Value, Error> {
        Ok(Value::Null)
    }
    fn moves(&mut self, _since: &str) -> Result<Value, Error> {
        Ok(Value::Null)
    }
    fn dev_problems(&mut self) -> Vec<crate::control::health::Problem> {
        vec![]
    }
    fn app_health(&mut self) -> Result<Value, Error> {
        Ok(Value::Null)
    }
    fn groom_tick(&mut self) -> String {
        String::new()
    }
    fn target_net(&mut self) {}
    fn orphan_net(&mut self) {}
    fn sonar_net(&mut self) {}
    fn away_mode(&mut self) -> bool {
        self.away
    }
    fn claude_has_room(&mut self) -> bool {
        self.claude_room
    }
    fn agy_has_room(&mut self) -> bool {
        self.agy_room
    }
    fn dev_chat_provider(&mut self) -> Option<Provider> {
        self.provider
    }
    fn read_topic(&mut self, _name: &str) -> String {
        self.topic.clone()
    }
}

#[test]
fn away_claude_limited_starts_one_agy_session_and_skips_second() {
    let mut w = FakeWorld::new();
    w.topic =
        "## Start\n\n```sh\ncd ~/Workspace/pr-watch && agy -i \"Custom start prompt.\"\n```\n"
            .into();
    Handover::look(&mut w);
    assert_eq!(w.started.len(), 1);
    assert_eq!(w.started[0].0, HANDOVER_SESSION);
    assert!(w.started[0].1.contains("PRW_DEV_CHAT=1"));
    assert!(w.started[0].1.contains("agy -i 'Custom start prompt.'"));

    Handover::look(&mut w);
    assert_eq!(w.started.len(), 1);
}

#[test]
fn away_agy_limited_starts_claude_session() {
    let mut w = FakeWorld::new();
    w.provider = Some(Provider::Agy);
    w.agy_room = false;
    w.claude_room = true;
    Handover::look(&mut w);
    assert_eq!(w.started.len(), 1);
    assert_eq!(w.started[0].0, HANDOVER_SESSION);
    assert!(w.started[0].1.contains("PRW_DEV_CHAT=1"));
    assert!(w.started[0].1.contains("claude "));
    assert!(w.started[0].1.contains(DEFAULT_PROMPT));
}

#[test]
fn normal_mode_starts_none() {
    let mut w = FakeWorld::new();
    w.away = false;
    Handover::look(&mut w);
    assert_eq!(w.started, Vec::new());
}

#[test]
fn room_left_starts_none() {
    let mut w = FakeWorld::new();
    w.claude_room = true;
    Handover::look(&mut w);
    assert_eq!(w.started, Vec::new());
}

#[test]
fn both_providers_out_starts_none() {
    let mut w = FakeWorld::new();
    w.claude_room = false;
    w.agy_room = false;
    Handover::look(&mut w);
    assert_eq!(w.started, Vec::new());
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
        Some(Provider::Claude)
    );
    assert_eq!(
        crate::watchdog::world::dev_chat_provider_in(
            &[proc_with("26506", "1", "claude")],
            &[],
            Some(&dir),
        ),
        Some(Provider::Claude)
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
        Some(Provider::Agy)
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
