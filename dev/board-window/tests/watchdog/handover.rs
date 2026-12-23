use prw_core::cli::Cli;
use prw_dev::control::holds::{Holds, Stop};
use prw_dev::reader::procs::Proc;
use prw_dev::session::probe::Probe;
use prw_dev::session::End;
use prw_dev::watchdog::claudecheck::ClaudeSource;
use prw_dev::watchdog::clock::Clock;
use prw_dev::watchdog::handover::{Handover, DEFAULT_PROMPT, HANDOVER_SESSION};
use prw_dev::watchdog::sessions::Sessions;
use prw_dev::watchdog::state::WatchState;
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};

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
    now: i64,
    files: HashMap<String, String>,
    probes: VecDeque<Probe>,
    probed: Vec<i64>,
    rests_until: Option<i64>,
}

struct CellWorld(RefCell<FakeWorld>);

impl std::ops::Deref for CellWorld {
    type Target = RefCell<FakeWorld>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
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
            now: 1_800_000_000,
            files: HashMap::new(),
            probes: VecDeque::new(),
            probed: vec![],
            rests_until: None,
        }
    }
}

impl WatchState for CellWorld {
    fn tools(&self) -> String {
        "/tmp/repo/dev".into()
    }
    fn read(&self, name: &str) -> String {
        self.borrow().files.get(name).cloned().unwrap_or_default()
    }
    fn write(&self, name: &str, text: &str) {
        self.borrow_mut()
            .files
            .insert(name.to_string(), text.to_string());
    }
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
    fn holds(&self) -> Result<Holds, prw_dev::Error> {
        Ok(Holds::default())
    }
    fn keep_stop(&self, _id: &str, _stop: &Stop) {}
    fn set_pause(&self, _key: &str, _why: Option<&str>) {}
    fn read_topic(&self, _name: &str) -> String {
        self.borrow().topic.clone()
    }
}

impl Sessions for CellWorld {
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
        w.claude_room && w.rests_until.is_none()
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

impl Clock for CellWorld {
    fn seconds(&self) -> i64 {
        self.borrow().now
    }
    fn sleep(&self, _seconds: u64) {}
    fn nap(&self, _seconds: u64) {}
}

impl ClaudeSource for CellWorld {
    fn probe(&self) -> Probe {
        let mut w = self.borrow_mut();
        let now = w.now;
        w.probed.push(now);
        w.probes.pop_front().unwrap_or(Probe::Unclear)
    }
    fn refused(&self) -> bool {
        self.borrow().rests_until.is_some()
    }
    fn rest(&self, until: i64) {
        self.borrow_mut().rests_until = Some(until);
    }
    fn answered(&self) -> bool {
        self.borrow_mut().rests_until.take().is_some()
    }
}

const MINUTE: i64 = 60;

fn away_with_room(probes: &[Probe]) -> CellWorld {
    let mut inner = FakeWorld::new();
    inner.claude_room = true;
    inner.probes = probes.iter().copied().collect();
    CellWorld(RefCell::new(inner))
}

fn look_for(w: &CellWorld, minutes: i64) {
    let start = w.borrow().now;
    for minute in 0..=minutes {
        w.borrow_mut().now = start + minute * MINUTE;
        Handover::look(w, w, w, w);
    }
}

fn probed_at(w: &CellWorld) -> Vec<i64> {
    let w = w.borrow();
    w.probed
        .iter()
        .map(|at| (at - w.probed[0]) / MINUTE)
        .collect()
}

#[test]
fn two_refused_probes_five_minutes_apart_start_one_agy_session() {
    let w = away_with_room(&[Probe::Refused, Probe::Refused]);
    look_for(&w, 4);
    assert_eq!(w.borrow().started, Vec::new(), "one refusal is not enough");
    look_for(&w, 60);
    assert_eq!(probed_at(&w), [0, 5]);
    let w = w.borrow();
    assert_eq!(w.started.len(), 1);
    assert!(w.started[0].1.contains("agy "), "{}", w.started[0].1);
    assert_eq!(w.rests_until, Some(w.probed[1] + 60 * MINUTE));
    assert_eq!(w.said.len(), 2, "the rest and the start: {:?}", w.said);
}

#[test]
fn a_refused_probe_then_an_answer_starts_none() {
    let w = away_with_room(&[Probe::Refused, Probe::Answered, Probe::Refused]);
    look_for(&w, 36);
    assert_eq!(probed_at(&w), [0, 5, 35]);
    let w = w.borrow();
    assert_eq!((w.started.len(), w.rests_until), (0, None));
    assert_eq!(w.said, Vec::<String>::new());
}

#[test]
fn unclear_probes_start_none_and_come_every_thirty_minutes() {
    let w = away_with_room(&[Probe::Unclear, Probe::Unclear, Probe::Unclear]);
    look_for(&w, 60);
    assert_eq!(probed_at(&w), [0, 30, 60]);
    let w = w.borrow();
    assert_eq!((w.started.len(), w.rests_until), (0, None));
    assert_eq!(w.said, Vec::<String>::new());
}

#[test]
fn refusals_hours_apart_are_not_in_a_row() {
    let w = away_with_room(&[Probe::Refused, Probe::Refused]);
    look_for(&w, 0);
    w.borrow_mut().now += 180 * MINUTE;
    look_for(&w, 0);
    assert_eq!((w.borrow().probed.len(), w.borrow().rests_until), (2, None));
}

#[test]
fn an_answer_ends_a_rest_and_says_so_once() {
    let w = away_with_room(&[Probe::Refused, Probe::Answered, Probe::Answered]);
    let ends = w.borrow().now + 5 * MINUTE;
    {
        let mut inner = w.borrow_mut();
        inner.rests_until = Some(ends);
        inner.agy_room = false;
    }
    look_for(&w, 0);
    assert_eq!(
        w.borrow().rests_until,
        Some(w.borrow().now + 60 * MINUTE),
        "a refusal while it rests makes the rest longer"
    );
    look_for(&w, 60);
    let w = w.borrow();
    assert_eq!((w.probed.len(), w.rests_until), (3, None));
    assert_eq!(w.said.len(), 1, "{:?}", w.said);
}

#[test]
fn claude_is_not_asked_when_away_mode_is_off_or_the_chat_runs_on_agy() {
    let normal = away_with_room(&[]);
    normal.borrow_mut().away = false;
    look_for(&normal, 60);
    let on_agy = away_with_room(&[]);
    on_agy.borrow_mut().provider = Some(Cli::Agy);
    look_for(&on_agy, 60);
    assert_eq!(
        (normal.borrow().probed.len(), on_agy.borrow().probed.len()),
        (0, 0)
    );
}

#[test]
fn away_claude_limited_starts_one_agy_session_and_skips_second() {
    let mut inner = FakeWorld::new();
    inner.topic =
        "## Start\n\n```sh\ncd ~/Workspace/pr-watch && agy -i \"Custom start prompt.\"\n```\n"
            .into();
    let w = CellWorld(RefCell::new(inner));
    Handover::look(&w, &w, &w, &w);
    assert_eq!(w.borrow().started.len(), 1);
    assert_eq!(w.borrow().started[0].0, HANDOVER_SESSION);
    assert!(w.borrow().started[0].1.contains("PRW_DEV_CHAT=1"));
    assert!(w.borrow().started[0]
        .1
        .contains("agy -i 'Custom start prompt.'"));

    Handover::look(&w, &w, &w, &w);
    assert_eq!(w.borrow().started.len(), 1);
}

#[test]
fn away_agy_limited_starts_claude_session() {
    let mut inner = FakeWorld::new();
    inner.provider = Some(Cli::Agy);
    inner.agy_room = false;
    inner.claude_room = true;
    let w = CellWorld(RefCell::new(inner));
    Handover::look(&w, &w, &w, &w);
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
    let w = CellWorld(RefCell::new(inner));
    Handover::look(&w, &w, &w, &w);
    assert_eq!(w.borrow().started, Vec::new());
}

#[test]
fn handover_normal_mode_asks_no_provider_and_no_room() {
    let mut inner = FakeWorld::new();
    inner.away = false;
    let w = CellWorld(RefCell::new(inner));
    Handover::look(&w, &w, &w, &w);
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
    let w = CellWorld(RefCell::new(inner));
    Handover::look(&w, &w, &w, &w);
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
    let w = CellWorld(RefCell::new(inner));
    Handover::look(&w, &w, &w, &w);
    let w = w.borrow();
    assert_eq!((w.claude_room_asks, w.agy_room_asks), (0, 0));
    assert_eq!(w.started, Vec::new());
}

#[test]
fn room_left_starts_none() {
    let mut inner = FakeWorld::new();
    inner.claude_room = true;
    let w = CellWorld(RefCell::new(inner));
    Handover::look(&w, &w, &w, &w);
    assert_eq!(w.borrow().started, Vec::new());
}

#[test]
fn both_providers_out_starts_none() {
    let mut inner = FakeWorld::new();
    inner.claude_room = false;
    inner.agy_room = false;
    let w = CellWorld(RefCell::new(inner));
    Handover::look(&w, &w, &w, &w);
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
        prw_dev::watchdog::world::dev_chat_provider_in(
            &[proc_with("26506", "1", "claude --settings /tmp/s.json")],
            &[],
            Some(&dir),
        ),
        Some(Cli::Claude)
    );
    assert_eq!(
        prw_dev::watchdog::world::dev_chat_provider_in(
            &[proc_with("26506", "1", "claude")],
            &[],
            Some(&dir),
        ),
        Some(Cli::Claude)
    );
    assert_eq!(
        prw_dev::watchdog::world::dev_chat_provider_in(
            &[proc_with("99999", "1", "claude --settings /tmp/s.json")],
            &[],
            Some(&dir),
        ),
        None
    );
    assert_eq!(
        prw_dev::watchdog::world::dev_chat_provider_in(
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
        prw_dev::watchdog::world::dev_chat_provider_in(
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
    use prw_dev::reader::sources::{Pool, Step, Way};
    use prw_dev::session::pool::KeyRest;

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
    assert!(prw_dev::watchdog::world::agy_has_room_in(&dir, now));

    KeyRest::rest(
        &dir,
        Step::Agy(Pool::Gemini, Way::Subscription),
        until,
        "429",
        now,
    );
    assert!(!prw_dev::watchdog::world::agy_has_room_in(&dir, now));

    let _ = std::fs::remove_dir_all(&dir);
}
