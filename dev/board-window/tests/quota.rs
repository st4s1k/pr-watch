use crate::common::{at, built, traced, Tools};
use jiff::Timestamp;
use prw_dev::quota_read::QuotaRead;
use prw_dev::reader::agy::AgyCatalog;
use prw_dev::reader::buildcosts::{self, Built, PriceOn};
use prw_dev::reader::estimate::{CostUnit, Estimate};
use prw_dev::reader::itemcosts;
use prw_dev::reader::items::{Kind, Size};
use prw_dev::reader::queue::QueueRow;
use prw_dev::reader::quota::{self, Limit, Quota, QuotaReading, Span};
use prw_dev::reader::settings::{self, Settings as BoardSettings, Source};
use prw_dev::reader::sources::{Pool, Step, Way};
use prw_dev::reader::Kept;
use prw_dev::session::clock::Clock;
use prw_dev::session::config::SessionConfig;
use prw_dev::session::masters::Masters;
use prw_dev::session::pool::KeyRest;
use prw_dev::session::sessions::Sessions;
use prw_dev::session::sources::SessionSources;
use prw_dev::session::state::SessionState;
use prw_dev::session::world::Real as SessionWorld;
use prw_dev::session::{Opts, Session, Settings};
use prw_dev::ship::macwait::Hold;
use prw_dev::stalewait::StaleWait;
use prw_dev::usage::UsageCard;
use prw_ui::theme::SPRING_NIGHT;
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

fn fake_agy_script(dir: &Path, log: &Path, body: &str) -> PathBuf {
    fs::create_dir_all(dir).unwrap();
    let script = dir.join("fake-agy");
    let content = format!(
        "#!/bin/sh\necho \"$*|key=${{GEMINI_API_KEY:-unset}}\" >> \"{}\"\nprintf '%s\\n' '{}'\n",
        log.display(),
        body.replace('\'', "'\\''")
    );
    fs::write(&script, content).unwrap();
    let mut perms = fs::metadata(&script).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&script, perms).unwrap();
    script
}

struct QuotaWorld {
    state: PathBuf,
    agy_bin: PathBuf,
    order: Vec<Step>,
    pick: Source,
    turns: RefCell<Vec<(String, String, String)>>,
    files: RefCell<BTreeMap<String, String>>,
    refused_until: RefCell<BTreeMap<Step, i64>>,
    reads: RefCell<Vec<bool>>,
    bins: RefCell<Vec<String>>,
    waits: RefCell<Vec<Option<i64>>>,
    no_room_sleeps: Cell<usize>,
    now: Cell<i64>,
    gate_fallback: bool,
    sub_ready: bool,
    pinned: Option<Step>,
    held_steps: Vec<Step>,
    seen_pools: RefCell<Vec<Vec<Step>>>,
}

impl QuotaWorld {
    fn new(name: &str, order: Vec<Step>, turns: Vec<(&str, &str, &str)>, agy_body: &str) -> Self {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("quota-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let state = dir.join("state");
        fs::create_dir_all(&state).unwrap();
        let agy_bin = fake_agy_script(&dir.join("bin"), &dir.join("agy-usage.log"), agy_body);
        Self {
            state,
            agy_bin,
            order,
            pick: Source::Order,
            turns: RefCell::new(
                turns
                    .into_iter()
                    .map(|(a, e, s)| (a.to_string(), e.to_string(), s.to_string()))
                    .collect(),
            ),
            files: RefCell::new(BTreeMap::new()),
            refused_until: RefCell::new(BTreeMap::new()),
            reads: RefCell::new(Vec::new()),
            bins: RefCell::new(Vec::new()),
            waits: RefCell::new(Vec::new()),
            no_room_sleeps: Cell::new(0),
            now: Cell::new(1_800_000_000),
            gate_fallback: false,
            sub_ready: true,
            pinned: None,
            held_steps: Vec::new(),
            seen_pools: RefCell::new(Vec::new()),
        }
    }

    fn usage_log(&self) -> String {
        fs::read_to_string(self.state.parent().unwrap().join("agy-usage.log")).unwrap_or_default()
    }
}

impl Clock for QuotaWorld {
    fn seconds(&self) -> i64 {
        self.now.get()
    }
    fn clock(&self) -> String {
        "12:00".into()
    }
    fn sleep(&self, seconds: u64) {
        self.now
            .set(self.now.get() + i64::try_from(seconds).unwrap_or(0));
        let left = self.no_room_sleeps.get();
        if left > 0 {
            self.no_room_sleeps.set(left - 1);
        }
    }
    fn now(&self) -> Timestamp {
        Timestamp::from_second(self.now.get()).unwrap()
    }
}

impl SessionState for QuotaWorld {
    fn stopped(&self) -> String {
        String::new()
    }
    fn paused(&self) -> bool {
        false
    }
    fn came(&self, _stop: &str) -> bool {
        false
    }
    fn waiting(&self, _why: &str) {}
    fn red(&self) -> Option<String> {
        None
    }
    fn login_read(&self) -> String {
        String::new()
    }
    fn login_write(&self, _text: &str) {}
    fn login_clear(&self) {}
    fn say(&self, _line: &str) {}
    fn write(&self, path: &str, text: &str) {
        self.files
            .borrow_mut()
            .insert(path.to_string(), text.to_string());
    }
    fn read(&self, path: &str) -> String {
        self.files.borrow().get(path).cloned().unwrap_or_default()
    }
}

impl SessionConfig for QuotaWorld {
    fn charter(&self) -> String {
        String::new()
    }
    fn lane(&self) -> String {
        "tools".into()
    }
    fn pauses(&self) -> String {
        "tools".into()
    }
    fn held(&self) -> String {
        String::new()
    }
    fn guard(&self) -> String {
        String::new()
    }
    fn mcp(&self) -> String {
        String::new()
    }
    fn settings(&self, _stage: &str, _size: &str) -> Settings {
        Settings {
            model: "sonnet".into(),
            effort: "high".into(),
            flows: "off".into(),
        }
    }
    fn answer_file(&self, label: &str) -> String {
        format!("/tmp/ans-{label}.txt")
    }
    fn started(&self, _answer: &str) {}
    fn probe(&self) -> bool {
        true
    }
    fn mac_holds(&self, _h: &mut Hold) -> bool {
        false
    }
    fn gate_fallback(&self) -> bool {
        self.gate_fallback
    }
}

impl SessionSources for QuotaWorld {
    fn order(&self, _stage: &str) -> prw_dev::session::sources::StageOrder {
        prw_dev::session::sources::StageOrder {
            steps: self.order.clone(),
            pinned: self.pinned,
            unread: None,
        }
    }
    fn settings_of(&self, step: &Step, _stage: &str, _size: &str) -> Option<Settings> {
        matches!(step, Step::Agy(Pool::Gemini, _)).then(|| Settings {
            model: "gemini-4-neon".into(),
            effort: "high".into(),
            flows: String::new(),
        })
    }
    fn pick(&self, _stage: &str) -> Source {
        self.pick
    }
    fn masters(&self) -> Masters {
        Masters::two(true, true)
    }
    fn ready(&self, step: &Step) -> bool {
        if *step == Step::Subscription && !self.sub_ready {
            return false;
        }
        self.refused_until
            .borrow()
            .get(step)
            .is_none_or(|until| self.now.get() >= *until)
    }
    fn refused(&self, step: &Step, _words: &str, until: i64) {
        self.refused_until.borrow_mut().insert(*step, until);
    }
    fn opens_at(&self, steps: &[Step]) -> Option<i64> {
        let now = self.now.get();
        let map = self.refused_until.borrow();
        steps
            .iter()
            .filter_map(|s| map.get(s).copied().filter(|u| *u > now))
            .min()
    }
    fn room_on(&self, pools: &[Step]) -> prw_dev::session::sources::Room {
        self.seen_pools.borrow_mut().push(pools.to_vec());
        let step = pools.iter().copied().find(|step| {
            !self.held_steps.contains(step)
                && (*step != Step::Subscription || self.no_room_sleeps.get() == 0)
        });
        prw_dev::session::sources::Room {
            step,
            why: String::new(),
        }
    }
    fn waits_for_room(&self, _label: &str, back: Option<i64>, _full: bool, _why: &str) {
        self.waits.borrow_mut().push(back);
    }
    fn agy_missed(&self, _step: &Step) -> u32 {
        0
    }
    fn answered(&self, _step: &Step) {}
    fn read_quota(&self, force: bool) -> Option<Quota> {
        self.reads.borrow_mut().push(force);
        let q = QuotaRead::refresh_bin(
            &self.state,
            self.agy_bin.to_str().unwrap(),
            force,
            Timestamp::from_second(self.now.get()).unwrap(),
        );
        Some(q)
    }
}

impl Sessions for QuotaWorld {
    fn claude(&self, answer: &str, _label: &str, _args: &[String], bin: &str) -> u64 {
        self.bins.borrow_mut().push(bin.to_string());
        let mut turns = self.turns.borrow_mut();
        let (out, err, sid) = if turns.is_empty() {
            ("READY abc1234 done\n".into(), String::new(), "s1\n".into())
        } else {
            turns.remove(0)
        };
        self.write(answer, &out);
        self.write(&format!("{answer}.err"), &err);
        self.write(&format!("{answer}.sid"), &sid);
        0
    }
    fn usage(&self, _sids: &[String]) -> String {
        "0.1 M units".into()
    }
    fn commit_of(&self, sha: &str) -> String {
        sha.into()
    }
    fn agy_catalog(&self) -> AgyCatalog {
        AgyCatalog::fallback("test")
    }
    fn agy_note(&self) -> String {
        String::new()
    }
    fn agy_guard_dir(&self, _answer: &str, _reuse: &str, _task: &str) -> String {
        String::new()
    }
    fn agy_guard_drop(&self, _dir: &str) {}
    fn credit_used_up(&self, _where_next: &str) {}
}

#[test]
fn quota_read_runs_before_signin_pick_and_after_refusal_only() {
    let body = "Gemini\t5-hour\t80%\t2026-12-05T17:00:00Z\nGemini\tWeek\t60%\t2026-12-10T07:00:00Z\nClaude\tWeek\t50%\t2026-12-10T07:00:00Z";
    let w = QuotaWorld::new(
        "signin-refusal",
        vec![
            Step::Agy(Pool::Gemini, Way::Subscription),
            Step::Subscription,
        ],
        vec![
            ("", "ECONNRESET", "conv-1\n"),
            (
                "",
                "AGY_ERROR: RESOURCE_EXHAUSTED (code 429): quota reached. Resets in 2h.",
                "conv-1\n",
            ),
            ("READY abc1234 done\n", "", "claude-1\n"),
        ],
        body,
    );
    let end = Session::new(&w, &w, &w, &w, &w).run("Task", "build", Opts::default());
    assert!(end.result.starts_with("READY "), "{}", end.result);
    assert_eq!(
        *w.reads.borrow(),
        vec![false, true],
        "once before picking sign-in, not on continuation turn, once after refusal"
    );
    let lines: Vec<String> = w.usage_log().lines().map(String::from).collect();
    assert_eq!(lines.len(), 2, "{lines:?}");
    for line in &lines {
        assert!(line.starts_with("-p /usage|key=unset"), "{line}");
        assert!(!line.contains("--model"), "{line}");
    }
    let saved = quota::read_file(&w.state).unwrap();
    assert_eq!(saved.limits.len(), 3);
    assert_eq!(quota::read_history(&w.state).len(), 2);
}

#[test]
fn quota_read_skips_api_sources() {
    let body = "Gemini\tWeek\t80%\t2026-12-10T07:00:00Z";
    for step in [
        Step::Agy(Pool::Gemini, Way::Api),
        Step::Agy(Pool::Claude, Way::Api),
    ] {
        let w = QuotaWorld::new(
            &format!("api-{}", step.word()),
            vec![step, Step::Subscription],
            vec![("READY abc1234 done\n", "", "s1\n")],
            body,
        );
        let end = Session::new(&w, &w, &w, &w, &w).run("Task", "build", Opts::default());
        assert!(end.result.starts_with("READY "));
        assert!(w.reads.borrow().is_empty(), "{}", step.word());
        assert!(w.usage_log().is_empty(), "{}", step.word());
    }
}

#[test]
fn held_antigravity_rereads_quota_after_waiting_for_rest() {
    let refill = Timestamp::from_second(1_800_000_000 + 1800)
        .unwrap()
        .to_string();
    let body = format!("Gemini\t5-hour\t0%\t{refill}\nGemini\tWeek\t60%\t2027-01-20T07:00:00Z");
    let mut w = QuotaWorld::new(
        "held-wake-reread",
        vec![Step::Agy(Pool::Gemini, Way::Subscription)],
        vec![("READY abc1234 done\n", "", "conv-1\n")],
        &body,
    );
    w.pick = Source::Antigravity;
    let end = Session::new(&w, &w, &w, &w, &w).run("Task", "build", Opts::default());
    assert!(end.result.starts_with("READY "), "{}", end.result);
    assert_eq!(
        *w.reads.borrow(),
        vec![false, false],
        "must re-read quota after waking from a held rest"
    );
    assert_eq!(w.usage_log().lines().count(), 2);
}

#[test]
fn signin_estimate_uses_bracketed_quota_pct_and_falls_back_to_tokens() {
    let t = Tools::new("quota-est");
    let claude = t.path().parent().unwrap().join("claude");
    let state = t.path().join("state");
    fs::create_dir_all(&state).unwrap();
    t.item("done/bugs", "a", json!({"kind": "bug", "size": "S"}));
    t.item("done/bugs", "b", json!({"kind": "bug", "size": "S"}));

    let agy_gemini = Step::Agy(Pool::Gemini, Way::Subscription);
    let write_build = |name: &str, title: &str, sid: &str, tokens: u64, done: &str| {
        t.file(
            &format!("sessions/{name}"),
            &format!("READY abc1234 {title}\n"),
        );
        t.file(&format!("sessions/{name}.sid"), &format!("{sid}\n"));
        t.file(&format!("sessions/{name}.how"), "build\nbugs\n");
        t.file(&format!("sessions/{name}.tokens"), &format!("{tokens}\n"));
        t.file(
            &format!("sessions/{name}.source"),
            r#"{"source":"antigravity","step":"antigravity-gemini-subscription","model":"gemini-4-neon","effort":"low","out_till":0}"#,
        );
        let file = fs::File::options()
            .write(true)
            .open(t.path().join("sessions").join(name))
            .unwrap();
        file.set_modified(at(done).into()).unwrap();
    };

    write_build(
        "20261205-100000-build.txt",
        "Title of a",
        "conv-a",
        120_000,
        "2026-12-05 10:10",
    );
    let reads = vec![
        QuotaReading {
            at: at("2026-12-05 09:55").as_second(),
            limits: vec![Limit {
                family: "Gemini".into(),
                span: Span::Week,
                left: Some(80.0),
                refill: "2026-12-10T07:00:00Z".into(),
            }],
        },
        QuotaReading {
            at: at("2026-12-05 10:15").as_second(),
            limits: vec![Limit {
                family: "Gemini".into(),
                span: Span::Week,
                left: Some(76.0),
                refill: "2026-12-10T07:00:00Z".into(),
            }],
        },
    ];
    fs::write(
        state.join(quota::HISTORY_FILE),
        serde_json::to_string(&reads).unwrap(),
    )
    .unwrap();

    let all = buildcosts::read_at(
        &mut Kept::default(),
        t.path(),
        &claude,
        at("2026-12-05 12:00"),
    );
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].quota_pct, Some(4.0));

    let mut set = BoardSettings {
        on: Masters::two(false, true),
        ..BoardSettings::default()
    };
    set.orders.build = vec![agy_gemini, Step::Subscription];
    set.orders.mirror = false;
    set.orders.plan = set.orders.build.clone();
    let mut rows = [QueueRow {
        size: Some(Size::S),
        kind: Some(Kind::Bug),
        ..QueueRow::default()
    }];
    let empty_costs = BTreeMap::new();
    Estimate::price_on(
        &mut rows,
        &PriceOn {
            built: &all,
            items: &empty_costs,
            usual: None,
            unit: Some(10.0),
            building: None,
            settings: Some(&set),
            lane_key: "bugs",
            now: at("2026-12-05 12:00"),
            log: &[],
        },
    );
    let est = rows[0].estimate.as_ref().unwrap();
    assert_eq!(est.unit, CostUnit::QuotaPct);
    assert_eq!(est.short(), "~4 % Gemini quota");

    let unbracketed = [Built {
        source: agy_gemini,
        model: "gemini-4-neon".into(),
        effort: "low".into(),
        quota_pct: None,
        ..built(0.12, "S", "bug", None)
    }];
    let mut fallback_rows = [QueueRow {
        size: Some(Size::S),
        kind: Some(Kind::Bug),
        ..QueueRow::default()
    }];
    Estimate::price_on(
        &mut fallback_rows,
        &PriceOn {
            built: &unbracketed,
            items: &empty_costs,
            usual: None,
            unit: Some(10.0),
            building: None,
            settings: Some(&set),
            lane_key: "bugs",
            now: at("2026-12-05 12:00"),
            log: &[],
        },
    );
    let fb = fallback_rows[0].estimate.as_ref().unwrap();
    assert_eq!(fb.unit, CostUnit::Tokens);
    assert_eq!(fb.short(), "~120k tokens on Antigravity Gemini");
}

#[test]
fn usage_card_shows_agy_signin_quota_apart_from_claude_week() {
    assert!(UsageCard::agy_rows(false, None, &SPRING_NIGHT).is_empty());

    let unread = UsageCard::agy_rows(true, None, &SPRING_NIGHT);
    assert_eq!(unread.len(), 1);
    assert_eq!(
        (
            unread[0].name.as_str(),
            unread[0].words.as_str(),
            unread[0].colour
        ),
        ("Antigravity", "not read yet", SPRING_NIGHT.faint)
    );

    let failed = Quota {
        at: at("2026-12-05 14:30").as_second(),
        limits: vec![],
        error: Some("agy /usage timed out after 20 s".into()),
    };
    let err_rows = UsageCard::agy_rows(true, Some(&failed), &SPRING_NIGHT);
    assert_eq!(err_rows.len(), 1);
    assert_eq!(
        (
            err_rows[0].name.as_str(),
            err_rows[0].words.as_str(),
            err_rows[0].colour
        ),
        (
            "Antigravity",
            "agy /usage timed out after 20 s",
            SPRING_NIGHT.red
        )
    );

    let ok = Quota {
        at: at("2026-12-05 14:30").as_second(),
        limits: vec![
            Limit {
                family: "Claude".into(),
                span: Span::FiveHours,
                left: Some(90.0),
                refill: "2026-12-05T19:00:00Z".into(),
            },
            Limit {
                family: "Claude".into(),
                span: Span::Week,
                left: Some(45.0),
                refill: "2026-12-10T07:00:00Z".into(),
            },
            Limit {
                family: "Gemini".into(),
                span: Span::FiveHours,
                left: Some(0.0),
                refill: "2026-12-05T19:00:00Z".into(),
            },
            Limit {
                family: "Gemini".into(),
                span: Span::Week,
                left: Some(72.0),
                refill: "2026-12-10T07:00:00Z".into(),
            },
        ],
        error: None,
    };
    let resets = "2026-12-10T07:00:00Z"
        .parse::<jiff::Timestamp>()
        .unwrap()
        .to_zoned(jiff::tz::TimeZone::system())
        .strftime("resets %a %H:%M")
        .to_string();
    let rows = UsageCard::agy_rows(true, Some(&ok), &SPRING_NIGHT);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].name, "Antigravity Claude");
    assert_eq!(
        rows[0].words,
        format!("55.0 % week used · 10 % 5h used · {resets} · read 14:30")
    );
    assert_eq!(rows[0].colour, SPRING_NIGHT.muted);
    assert_eq!(rows[1].name, "Antigravity Gemini");
    assert_eq!(
        rows[1].words,
        format!("28.0 % week used · 100 % 5h used · {resets} · read 14:30")
    );
    assert_eq!(rows[1].colour, SPRING_NIGHT.red);
}

#[test]
fn waiting_for_room_does_not_poll_usage() {
    let body = "Gemini\t5-hour\t0%\t2027-01-15T12:00:00Z\nGemini\tWeek\t60%\t2027-01-20T07:00:00Z";
    let w = QuotaWorld::new(
        "wait-no-poll",
        vec![
            Step::Agy(Pool::Gemini, Way::Subscription),
            Step::Subscription,
        ],
        vec![("READY abc1234 done\n", "", "claude-1\n")],
        body,
    );
    w.no_room_sleeps.set(4);
    let end = Session::new(&w, &w, &w, &w, &w).run("Task", "build", Opts::default());
    assert!(end.result.starts_with("READY "), "{}", end.result);
    assert_eq!(
        *w.reads.borrow(),
        vec![false],
        "waiting loop must not poll /usage every ROOM_LOOK sleep"
    );
    assert_eq!(w.usage_log().lines().count(), 1);

    let resting = QuotaWorld::new(
        "resting-no-poll",
        vec![
            Step::Agy(Pool::Gemini, Way::Subscription),
            Step::Subscription,
        ],
        vec![("READY abc1234 done\n", "", "claude-1\n")],
        body,
    );
    resting
        .refused_until
        .borrow_mut()
        .insert(Step::Agy(Pool::Gemini, Way::Subscription), 1_800_003_600);
    resting.no_room_sleeps.set(3);
    let end = Session::new(&resting, &resting, &resting, &resting, &resting).run(
        "Task",
        "build",
        Opts::default(),
    );
    assert!(end.result.starts_with("READY "), "{}", end.result);
    assert!(
        resting.reads.borrow().is_empty(),
        "already resting sign-in step must not call /usage while waiting for room"
    );
}

#[test]
fn stale_wait_keeps_non_quota_and_newer_rests_and_clears_older_quota_rest() {
    let dir =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("stale-wait-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let state = dir.join("state");
    fs::create_dir_all(&state).unwrap();
    let step = Step::Agy(Pool::Gemini, Way::Subscription);
    let read_at = at("2026-12-05 14:00");
    let before = at("2026-12-05 13:50");
    let after = at("2026-12-05 14:05");
    let until = at("2026-12-05 16:00").as_second();
    let ok = Quota {
        at: read_at.as_second(),
        limits: vec![Limit {
            family: "Gemini".into(),
            span: Span::Week,
            left: Some(50.0),
            refill: "2026-12-10T07:00:00Z".into(),
        }],
        error: None,
    };
    let set_mtime = |ts: Timestamp| {
        let f = fs::File::options()
            .write(true)
            .open(state.join(KeyRest::until_file(step)))
            .unwrap();
        f.set_modified(ts.into()).unwrap();
    };

    for why in ["rate limit", "billing", ""] {
        KeyRest::clear(&state, step);
        KeyRest::rest(&state, step, until, why, before);
        set_mtime(before);
        StaleWait::clear(&state, &ok);
        assert_eq!(
            KeyRest::until(&state, step, read_at),
            Some(until),
            "non-quota rest ({why:?}) must stay"
        );
    }

    KeyRest::clear(&state, step);
    KeyRest::rest(&state, step, until, "quota", after);
    set_mtime(after);
    StaleWait::clear(&state, &ok);
    assert_eq!(
        KeyRest::until(&state, step, read_at),
        Some(until),
        "rest written after the quota read must stay"
    );

    KeyRest::clear(&state, step);
    KeyRest::rest(&state, step, until, "quota", before);
    set_mtime(before);
    StaleWait::clear(&state, &ok);
    assert_eq!(
        KeyRest::until(&state, step, read_at),
        None,
        "older quota rest must clear when fresh read shows quota > 0 %"
    );
}

#[test]
fn exhausted_signin_pool_writes_rest_and_falls_through_in_chain_settings_and_gate() {
    let refill = "2026-12-05T19:00:00Z";
    let refill_sec = refill.parse::<Timestamp>().unwrap().as_second();
    let before: Timestamp = "2026-12-05T18:00:00Z".parse().unwrap();
    let after: Timestamp = "2026-12-05T19:05:00Z".parse().unwrap();
    let body = format!("Gemini\t5-hour\t0%\t{refill}\nGemini\tWeek\t60%\t2026-12-10T07:00:00Z");
    let gemini = Step::Agy(Pool::Gemini, Way::Subscription);

    let w = QuotaWorld::new(
        "exhausted-rest",
        vec![gemini, Step::Subscription],
        vec![("READY abc1234 done\n", "", "claude-1\n")],
        &body,
    );
    w.now.set(before.as_second());
    w.no_room_sleeps.set(1);
    let end = Session::new(&w, &w, &w, &w, &w).run("Task", "build", Opts::default());
    assert!(end.result.starts_with("READY "), "{}", end.result);
    assert_eq!(
        w.refused_until.borrow().get(&gemini).copied(),
        Some(refill_sec),
        "skipping an exhausted sign-in pool must record its refill rest"
    );
    assert_eq!(
        *w.waits.borrow(),
        vec![Some(refill_sec)],
        "Session::refill must report the exhausted pool's refill time"
    );

    let t = Tools::new("quota-ready");
    let state = t.path().join("state");
    fs::create_dir_all(&state).unwrap();
    fs::write(state.join("antigravity.on"), "").unwrap();
    fs::write(
        state.join(prw_dev::reader::sources::FILE),
        serde_json::to_string(&json!({
            "order_version": 2,
            "plan": ["antigravity-gemini-subscription", "subscription"],
            "build": ["antigravity-gemini-subscription", "subscription"],
        }))
        .unwrap(),
    )
    .unwrap();
    let q = Quota {
        at: before.as_second(),
        limits: vec![Limit {
            family: "Gemini".into(),
            span: Span::FiveHours,
            left: Some(0.0),
            refill: refill.into(),
        }],
        error: None,
    };
    fs::write(state.join(quota::FILE), serde_json::to_string(&q).unwrap()).unwrap();

    assert!(
        !SessionWorld::source_state(&state, before).step_ready(gemini),
        "SourcePick must treat an exhausted sign-in pool as not ready before refill"
    );
    assert!(
        SessionWorld::source_state(&state, after).step_ready(gemini),
        "SourcePick must treat the pool as ready once its refill time passes"
    );

    let set = settings::read(
        &mut Kept::default(),
        &state,
        &t.path().join("sessions"),
        t.path(),
    );
    assert_eq!(
        set.first_step("bugs", "build", "S", before).0,
        Step::Subscription,
        "Settings::first_step must fall through to subscription while sign-in pool is at 0 %"
    );
    assert_eq!(
        set.first_step("bugs", "build", "S", after).0,
        gemini,
        "Settings::first_step must pick the sign-in pool again after refill"
    );

    let mut rows = [QueueRow {
        size: Some(Size::S),
        kind: Some(Kind::Bug),
        ..QueueRow::default()
    }];
    let empty_costs = BTreeMap::new();
    Estimate::price_on(
        &mut rows,
        &PriceOn {
            built: &[],
            items: &empty_costs,
            usual: None,
            unit: Some(10.0),
            building: None,
            settings: Some(&set),
            lane_key: "bugs",
            now: before,
            log: &[],
        },
    );
    assert_eq!(rows[0].source, Some(Step::Subscription));
    assert!(rows[0].on_subscription());
}

#[test]
fn started_and_shipped_store_signin_quota_pct_for_estimates_and_table() {
    let t = Tools::new("quota-itemcosts");
    let state = t.path().join("state");
    fs::create_dir_all(&state).unwrap();
    t.item("bugs", "first", json!({"kind": "bug", "size": "S"}));
    t.item("bugs", "second", json!({"kind": "bug", "size": "S"}));

    let gemini = Step::Agy(Pool::Gemini, Way::Subscription);
    let name = "20261205-100000-build.txt";
    t.file(
        &format!("sessions/{name}"),
        "READY abc1234 Title of first\n",
    );
    t.file(&format!("sessions/{name}.sid"), "conv-first\n");
    t.file(&format!("sessions/{name}.how"), "build\nbugs\n");
    t.file(&format!("sessions/{name}.tokens"), "120000\n");
    t.file(
        &format!("sessions/{name}.source"),
        r#"{"source":"antigravity-gemini-subscription","step":"antigravity-gemini-subscription","model":"gemini-4-neon","effort":"low","out_till":0}"#,
    );
    let file = fs::File::options()
        .write(true)
        .open(t.path().join("sessions").join(name))
        .unwrap();
    file.set_modified(at("2026-12-05 10:10").into()).unwrap();

    let reads = vec![
        QuotaReading {
            at: at("2026-12-05 09:55").as_second(),
            limits: vec![Limit {
                family: "Gemini".into(),
                span: Span::Week,
                left: Some(80.0),
                refill: "2026-12-10T07:00:00Z".into(),
            }],
        },
        QuotaReading {
            at: at("2026-12-05 10:15").as_second(),
            limits: vec![Limit {
                family: "Gemini".into(),
                span: Span::Week,
                left: Some(76.0),
                refill: "2026-12-10T07:00:00Z".into(),
            }],
        },
    ];
    fs::write(
        state.join(quota::HISTORY_FILE),
        serde_json::to_string(&reads).unwrap(),
    )
    .unwrap();

    let answer = t.path().join("sessions").join(name);
    itemcosts::started_now(
        t.path(),
        "bugs",
        "Title of first",
        answer.to_str().unwrap(),
        gemini,
        |_| ("gemini-4-neon".into(), "low".into()),
    );
    itemcosts::shipped_now(t.path(), "first");

    let rec = itemcosts::read(&mut Kept::default(), t.path());
    assert_eq!(
        rec["first"].real_quota_pct,
        Some(4.0),
        "shipped sign-in item must store real_quota_pct"
    );

    let second_answer = t.path().join("sessions/20261205-110000-build.txt");
    itemcosts::started_now(
        t.path(),
        "bugs",
        "Title of second",
        second_answer.to_str().unwrap(),
        gemini,
        |_| ("gemini-4-neon".into(), "low".into()),
    );
    let rec = itemcosts::read(&mut Kept::default(), t.path());
    assert_eq!(
        rec["second"].estimate_quota_pct,
        Some(4.0),
        "next started sign-in item must learn estimate_quota_pct from shipped items"
    );

    let rows = itemcosts::table(&rec, Timestamp::now(), Some(10.0));
    let s_row = rows
        .iter()
        .find(|r| r.source == gemini.short_name() && r.size == "S")
        .expect("Antigravity Gemini S row");
    assert_eq!(s_row.real, "4 %");
}

#[test]
fn quota_read_uses_home_local_bin_agy() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("quota-home-bin-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let home = dir.join("home");
    let state = dir.join("state");
    let local_bin = home.join(".local/bin");
    fs::create_dir_all(&local_bin).unwrap();
    fs::create_dir_all(&state).unwrap();

    let empty_home = dir.join("empty-home");
    fs::create_dir_all(&empty_home).unwrap();
    assert_eq!(prw_dev::reader::agy::agy_program_in(&empty_home), "agy");

    let log = dir.join("agy.log");
    let script = local_bin.join("agy");
    let body = "Gemini\tWeek\t75%\t2026-12-10T07:00:00Z";
    fs::write(
        &script,
        format!(
            "#!/bin/sh\necho \"$*\" >> \"{}\"\nprintf '%s\\n' '{}'\n",
            log.display(),
            body
        ),
    )
    .unwrap();
    let mut perms = fs::metadata(&script).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&script, perms).unwrap();

    assert_eq!(
        prw_dev::reader::agy::agy_program_in(&home),
        script.display().to_string()
    );
    let got = QuotaRead::refresh_in(&state, &home, true, at("2026-12-05 15:00"));
    assert_eq!(got.error, None);
    assert_eq!(got.limits.len(), 1);
    assert_eq!(got.limits[0].left, Some(75.0));
    assert_eq!(fs::read_to_string(&log).unwrap().trim(), "-p /usage");
}

fn session_start_asks_agy_with_kept_quota_aged(name: &str, age: i64) -> (bool, Quota) {
    let now: Timestamp = "2026-12-05T19:00:00Z".parse().unwrap();
    let kept = Quota {
        at: now.as_second() - age,
        limits: vec![Limit {
            family: "Gemini".into(),
            span: Span::FiveHours,
            left: Some(40.0),
            refill: "2026-12-05T23:00:00Z".into(),
        }],
        error: None,
    };
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("quota-kept-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let state = dir.join("state");
    fs::create_dir_all(&state).unwrap();
    fs::write(
        state.join(quota::FILE),
        serde_json::to_string(&kept).unwrap(),
    )
    .unwrap();
    let mut asked = false;
    let got = QuotaRead::refresh_with(&state, false, now, || {
        asked = true;
        Ok("Gemini\t5-hour\t100%\t2026-12-06T00:00:00Z\n".into())
    });
    let _ = fs::remove_dir_all(&dir);
    (asked, got)
}

#[test]
fn session_start_uses_a_kept_quota_90_s_old() {
    let (asked, got) = session_start_asks_agy_with_kept_quota_aged("90", 90);
    assert!(
        !asked,
        "a kept quota 90 s old must be used without asking agy"
    );
    assert_eq!(got.limits[0].left, Some(40.0));
}

#[test]
fn session_start_uses_a_kept_quota_as_old_as_the_beat_lets_it_get() {
    let (asked, got) = session_start_asks_agy_with_kept_quota_aged("260", 260);
    assert!(
        !asked,
        "a kept quota 260 s old must be used without asking agy"
    );
    assert_eq!(got.limits[0].left, Some(40.0));
}

#[test]
fn session_start_rereads_a_kept_quota_300_s_old() {
    let (asked, got) = session_start_asks_agy_with_kept_quota_aged("300", 300);
    assert!(asked, "a kept quota 300 s old must be read again");
    assert_eq!(got.limits[0].left, Some(100.0));
}

#[test]
fn refill_passing_while_waiting_rereads_quota_and_runs_signin_pool() {
    use prw_dev::session::quota::PoolQuota;

    let before: Timestamp = "2026-12-05T18:59:30Z".parse().unwrap();
    let within_fresh: Timestamp = "2026-12-05T19:00:10Z".parse().unwrap();
    let refill = "2026-12-05T19:00:00Z";
    let expired_zero = Quota {
        at: before.as_second(),
        limits: vec![Limit {
            family: "Gemini".into(),
            span: Span::FiveHours,
            left: Some(0.0),
            refill: refill.into(),
        }],
        error: None,
    };
    assert_eq!(
        PoolQuota::refill_at(&expired_zero, Pool::Gemini, within_fresh),
        None
    );

    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("quota-refill-fresh-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let state = dir.join("state");
    fs::create_dir_all(&state).unwrap();
    fs::write(
        state.join(quota::FILE),
        serde_json::to_string(&expired_zero).unwrap(),
    )
    .unwrap();
    let mut asked = false;
    let reread = QuotaRead::refresh_with(&state, false, within_fresh, || {
        asked = true;
        Ok("Gemini\t5-hour\t100%\t2026-12-06T00:00:00Z\n".into())
    });
    assert!(asked, "expired 0 % cache within FRESH must re-read /usage");
    assert_eq!(reread.limits[0].left, Some(100.0));

    let w = QuotaWorld::new(
        "refill-passes",
        vec![
            Step::Agy(Pool::Gemini, Way::Subscription),
            Step::Subscription,
        ],
        vec![("READY abc1234 done\n", "", "conv-ok\n")],
        "",
    );
    let log = w.state.parent().unwrap().join("agy-usage.log");
    fs::write(
        &w.agy_bin,
        format!(
            "#!/bin/sh\necho \"$*|key=${{GEMINI_API_KEY:-unset}}\" >> \"{}\"\nif [ $(wc -l < \"{}\") -le 1 ]; then\n  printf 'Gemini\\t5-hour\\t0%%\\t{refill}\\nGemini\\tWeek\\t60%%\\t2026-12-10T07:00:00Z\\n'\nelse\n  printf 'Gemini\\t5-hour\\t100%%\\t2026-12-06T00:00:00Z\\nGemini\\tWeek\\t60%%\\t2026-12-10T07:00:00Z\\n'\nfi\n",
            log.display(),
            log.display()
        ),
    )
    .unwrap();
    w.now.set(before.as_second());
    w.no_room_sleeps.set(1);

    let end = Session::new(&w, &w, &w, &w, &w).run("Task", "build", Opts::default());
    assert!(end.result.starts_with("READY "), "{}", end.result);
    assert_eq!(*w.reads.borrow(), vec![false, false]);
    assert_eq!(w.usage_log().lines().count(), 2);
    assert_eq!(w.bins.borrow().last().map(String::as_str), Some("agy"));
}

#[test]
fn concurrent_quota_writes_keep_valid_json_and_every_reading() {
    use std::sync::{Arc, Barrier};

    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("quota-concurrent-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let state = dir.join("state");
    fs::create_dir_all(&state).unwrap();

    let barrier = Arc::new(Barrier::new(6));
    let handles: Vec<_> = (0..6_i64)
        .map(|tid| {
            let state = state.clone();
            let barrier = Arc::clone(&barrier);
            std::thread::spawn(move || {
                barrier.wait();
                for i in 0..3_i64 {
                    let ts = Timestamp::from_second(1_800_000_000 + tid * 10 + i).unwrap();
                    QuotaRead::refresh_with(&state, true, ts, || {
                        Ok("Gemini\tWeek\t75%\t2026-12-10T07:00:00Z\n".into())
                    });
                }
            })
        })
        .collect();
    for handle in handles {
        handle.join().unwrap();
    }

    let latest = quota::read_file(&state).expect("latest quota file must parse");
    assert_eq!(latest.error, None);
    assert_eq!(latest.limits.len(), 1);
    let history = quota::read_history(&state);
    assert_eq!(history.len(), 18, "all 18 concurrent readings must survive");

    let state2 = dir.join("state-corrupt");
    fs::create_dir_all(&state2).unwrap();
    fs::write(state2.join(quota::HISTORY_FILE), "{not valid json").unwrap();
    quota::append_history(
        &state2,
        QuotaReading {
            at: 1_800_000_000,
            limits: vec![],
        },
    );
    assert_eq!(
        fs::read_to_string(state2.join(quota::HISTORY_FILE)).unwrap(),
        "{not valid json",
        "corrupt history file must not be silently wiped"
    );
}

#[test]
fn overlapping_non_build_or_failed_session_prevents_build_quota_pct() {
    let setup = |name: &str| {
        let t = Tools::new(name);
        let claude = t.path().parent().unwrap().join("claude");
        let state = t.path().join("state");
        fs::create_dir_all(&state).unwrap();
        t.item("done/bugs", "a", json!({"kind": "bug", "size": "S"}));
        t.file(
            "sessions/20261205-100000-build.txt",
            "READY abc1234 Title of a\n",
        );
        t.file("sessions/20261205-100000-build.txt.sid", "conv-a\n");
        t.file("sessions/20261205-100000-build.txt.how", "build\nbugs\n");
        t.file("sessions/20261205-100000-build.txt.tokens", "120000\n");
        t.file(
            "sessions/20261205-100000-build.txt.source",
            r#"{"source":"antigravity-gemini-subscription","step":"antigravity-gemini-subscription","model":"gemini-4-neon","effort":"low","out_till":0}"#,
        );
        fs::File::options()
            .write(true)
            .open(t.path().join("sessions/20261205-100000-build.txt"))
            .unwrap()
            .set_modified(at("2026-12-05 10:10").into())
            .unwrap();
        let reads = vec![
            QuotaReading {
                at: at("2026-12-05 09:55").as_second(),
                limits: vec![Limit {
                    family: "Gemini".into(),
                    span: Span::Week,
                    left: Some(80.0),
                    refill: "2026-12-10T07:00:00Z".into(),
                }],
            },
            QuotaReading {
                at: at("2026-12-05 10:15").as_second(),
                limits: vec![Limit {
                    family: "Gemini".into(),
                    span: Span::Week,
                    left: Some(76.0),
                    refill: "2026-12-10T07:00:00Z".into(),
                }],
            },
        ];
        fs::write(
            state.join(quota::HISTORY_FILE),
            serde_json::to_string(&reads).unwrap(),
        )
        .unwrap();
        (t, claude)
    };

    let (t_plan, claude_plan) = setup("quota-overlap-plan");
    t_plan.file("sessions/20261205-100200-plan.txt", "PLAN ready\n");
    t_plan.file(
        "sessions/20261205-100200-plan.txt.source",
        r#"{"source":"antigravity-gemini-subscription","step":"antigravity-gemini-subscription","model":"gemini-4-neon","effort":"low","out_till":0}"#,
    );
    fs::File::options()
        .write(true)
        .open(t_plan.path().join("sessions/20261205-100200-plan.txt"))
        .unwrap()
        .set_modified(at("2026-12-05 10:06").into())
        .unwrap();
    let all_plan = buildcosts::read_at(
        &mut Kept::default(),
        t_plan.path(),
        &claude_plan,
        at("2026-12-05 12:00"),
    );
    assert_eq!(all_plan.len(), 1);
    let plan_pct = all_plan[0].quota_pct.expect("split with overlapping plan");
    assert!(plan_pct > 0.0 && plan_pct < 4.0, "plan_pct={plan_pct}");

    let (t_fail, claude_fail) = setup("quota-overlap-failed");
    t_fail.file("sessions/20261205-100300-build.txt", "");
    t_fail.file("sessions/20261205-100300-build.txt.err", "error\n");
    t_fail.file("sessions/20261205-100300-build.txt.sid", "conv-fail\n");
    t_fail.file(
        "sessions/20261205-100300-build.txt.source",
        r#"{"source":"antigravity-gemini-subscription","step":"antigravity-gemini-subscription","model":"gemini-4-neon","effort":"low","out_till":0}"#,
    );
    fs::File::options()
        .write(true)
        .open(t_fail.path().join("sessions/20261205-100300-build.txt"))
        .unwrap()
        .set_modified(at("2026-12-05 10:03").into())
        .unwrap();
    fs::File::options()
        .write(true)
        .open(t_fail.path().join("sessions/20261205-100300-build.txt.err"))
        .unwrap()
        .set_modified(at("2026-12-05 10:07").into())
        .unwrap();
    let all_fail = buildcosts::read_at(
        &mut Kept::default(),
        t_fail.path(),
        &claude_fail,
        at("2026-12-05 12:00"),
    );
    assert_eq!(all_fail.len(), 1);
    let fail_pct = all_fail[0]
        .quota_pct
        .expect("split with overlapping failed");
    assert!(fail_pct > 0.0 && fail_pct < 4.0, "fail_pct={fail_pct}");

    let (t_other, claude_other) = setup("quota-overlap-other-pool");
    t_other.file("sessions/20261205-100200-plan.txt", "PLAN ready\n");
    t_other.file(
        "sessions/20261205-100200-plan.txt.source",
        r#"{"source":"antigravity-claude-subscription","step":"antigravity-claude-subscription","model":"claude-sonnet-5-5","effort":"low","out_till":0}"#,
    );
    fs::File::options()
        .write(true)
        .open(t_other.path().join("sessions/20261205-100200-plan.txt"))
        .unwrap()
        .set_modified(at("2026-12-05 10:06").into())
        .unwrap();
    let all_other = buildcosts::read_at(
        &mut Kept::default(),
        t_other.path(),
        &claude_other,
        at("2026-12-05 12:00"),
    );
    assert_eq!(all_other.len(), 1);
    assert_eq!(all_other[0].quota_pct, Some(4.0));
}

#[test]
fn backfill_quota_skips_pre_cutoff_files_and_unchanged_history() {
    use prw_dev::reader::itemcosts::{Costs, ItemCost};
    use prw_dev::reader::Moment;

    let t = Tools::new("quota-backfill-perf");
    let state = t.path().join("state");
    fs::create_dir_all(&state).unwrap();
    fs::write(t.path().join("now.txt"), "2026-12-05 12:00\n").unwrap();

    for i in 0..20 {
        let name = format!("20261101-10{i:02}00-build.txt");
        t.file(&format!("sessions/{name}"), "FAILED nothing\n");
        t.file(&format!("sessions/{name}.sid"), &format!("old-{i}\n"));
        t.file(
            &format!("sessions/{name}.source"),
            r#"{"source":"antigravity-gemini-subscription","step":"antigravity-gemini-subscription","model":"gemini-4-neon"}"#,
        );
    }
    for i in 0..4 {
        let name = format!("20261205-01{i:02}00-build.txt");
        t.file(&format!("sessions/{name}"), "FAILED nothing\n");
        t.file(&format!("sessions/{name}.sid"), &format!("early-{i}\n"));
        t.file(
            &format!("sessions/{name}.source"),
            r#"{"source":"antigravity-gemini-subscription","step":"antigravity-gemini-subscription","model":"gemini-4-neon"}"#,
        );
        fs::File::options()
            .write(true)
            .open(t.path().join("sessions").join(&name))
            .unwrap()
            .set_modified(at("2026-12-05 01:05").into())
            .unwrap();
    }

    t.file(
        "sessions/20261205-100000-build.txt",
        "READY abc1234 Unbracketed\n",
    );
    t.file(
        "sessions/20261205-100000-build.txt.sid",
        "conv-unbracketed\n",
    );
    t.file("sessions/20261205-100000-build.txt.tokens", "120000\n");
    t.file(
        "sessions/20261205-100000-build.txt.source",
        r#"{"source":"antigravity-gemini-subscription","step":"antigravity-gemini-subscription","model":"gemini-4-neon"}"#,
    );
    fs::File::options()
        .write(true)
        .open(t.path().join("sessions/20261205-100000-build.txt"))
        .unwrap()
        .set_modified(at("2026-12-05 10:10").into())
        .unwrap();

    t.file("sessions/20261205-100200-plan.txt", "PLAN ready\n");
    t.file(
        "sessions/20261205-100200-plan.txt.source",
        r#"{"source":"antigravity-gemini-subscription","step":"antigravity-gemini-subscription","model":"gemini-4-neon"}"#,
    );
    fs::File::options()
        .write(true)
        .open(t.path().join("sessions/20261205-100200-plan.txt"))
        .unwrap()
        .set_modified(at("2026-12-05 10:06").into())
        .unwrap();

    let gemini = Step::Agy(Pool::Gemini, Way::Subscription);
    let mut rec = Costs::new();
    rec.insert(
        "unbracketed".into(),
        ItemCost {
            source: gemini.word().into(),
            size: "S".into(),
            kind: "bug".into(),
            lane: "bugs".into(),
            started: "2026-12-05T10:00:00Z".into(),
            shipped: "2026-12-05T10:12:00Z".into(),
            real_units: Some(0.12),
            real_quota_pct: None,
            sessions: vec!["20261205-100000-build.txt".into()],
            ..ItemCost::default()
        },
    );
    fs::write(
        state.join("item-costs.json"),
        serde_json::to_string(&rec).unwrap(),
    )
    .unwrap();

    let mut reads = vec![
        QuotaReading {
            at: at("2026-12-05 09:55").as_second(),
            limits: vec![Limit {
                family: "Gemini".into(),
                span: Span::Week,
                left: Some(80.0),
                refill: "2026-12-09T07:00:00Z".into(),
            }],
        },
        QuotaReading {
            at: at("2026-12-05 10:15").as_second(),
            limits: vec![Limit {
                family: "Gemini".into(),
                span: Span::Week,
                left: Some(76.0),
                refill: "2026-12-10T07:00:00Z".into(),
            }],
        },
    ];
    fs::write(
        state.join(quota::HISTORY_FILE),
        serde_json::to_string(&reads).unwrap(),
    )
    .unwrap();

    let mut kept = Kept::default();
    let mut out = json!({});
    let before = prw_dev::reader::quota_span_reads();
    Moment::made_up(t.path(), t.path()).overlay(&mut kept, &mut out);
    let first_reads = prw_dev::reader::quota_span_reads() - before;
    assert!(
        first_reads <= 8,
        "must skip 20 pre-cutoff and 4 out-of-window files, read {first_reads}"
    );

    let before_warm = prw_dev::reader::quota_span_reads();
    Moment::made_up(t.path(), t.path()).overlay(&mut kept, &mut out);
    assert_eq!(
        prw_dev::reader::quota_span_reads() - before_warm,
        0,
        "warm refresh must not scan sessions"
    );

    let before_cold = prw_dev::reader::quota_span_reads();
    Moment::made_up(t.path(), t.path()).overlay(&mut Kept::default(), &mut out);
    assert_eq!(
        prw_dev::reader::quota_span_reads() - before_cold,
        0,
        "cold refresh with unchanged quota history must not scan sessions"
    );

    t.file(
        "sessions/20261205-110000-build.txt",
        "READY def5678 Later\n",
    );
    t.file("sessions/20261205-110000-build.txt.sid", "conv-later\n");
    t.file("sessions/20261205-110000-build.txt.tokens", "100000\n");
    t.file(
        "sessions/20261205-110000-build.txt.source",
        r#"{"source":"antigravity-gemini-subscription","step":"antigravity-gemini-subscription","model":"gemini-4-neon"}"#,
    );
    fs::File::options()
        .write(true)
        .open(t.path().join("sessions/20261205-110000-build.txt"))
        .unwrap()
        .set_modified(at("2026-12-05 11:10").into())
        .unwrap();

    let mut rec_with_later = itemcosts::owned(t.path());
    rec_with_later.insert(
        "later".into(),
        ItemCost {
            source: gemini.word().into(),
            size: "S".into(),
            kind: "bug".into(),
            lane: "bugs".into(),
            started: "2026-12-05T11:00:00Z".into(),
            shipped: "2026-12-05T11:12:00Z".into(),
            real_units: Some(0.1),
            real_quota_pct: None,
            sessions: vec!["20261205-110000-build.txt".into()],
            ..ItemCost::default()
        },
    );
    fs::write(
        state.join("item-costs.json"),
        serde_json::to_string(&rec_with_later).unwrap(),
    )
    .unwrap();

    reads.push(QuotaReading {
        at: at("2026-12-05 10:55").as_second(),
        limits: vec![Limit {
            family: "Gemini".into(),
            span: Span::Week,
            left: Some(76.0),
            refill: "2026-12-10T07:00:00Z".into(),
        }],
    });
    fs::write(
        state.join(quota::HISTORY_FILE),
        serde_json::to_string(&reads).unwrap(),
    )
    .unwrap();

    let before_waiting = prw_dev::reader::quota_span_reads();
    Moment::made_up(t.path(), t.path()).overlay(&mut kept, &mut out);
    assert_eq!(
        prw_dev::reader::quota_span_reads() - before_waiting,
        0,
        "item with no after-reading yet must not scan sessions"
    );
    assert_eq!(
        itemcosts::read(&mut Kept::default(), t.path())["later"].real_quota_pct,
        None
    );

    reads.push(QuotaReading {
        at: at("2026-12-05 11:15").as_second(),
        limits: vec![Limit {
            family: "Gemini".into(),
            span: Span::Week,
            left: Some(72.0),
            refill: "2026-12-10T07:00:00Z".into(),
        }],
    });
    fs::write(
        state.join(quota::HISTORY_FILE),
        serde_json::to_string(&reads).unwrap(),
    )
    .unwrap();

    Moment::made_up(t.path(), t.path()).overlay(&mut kept, &mut out);
    let final_rec = itemcosts::read(&mut Kept::default(), t.path());
    assert_eq!(final_rec["unbracketed"].real_quota_pct, None);
    assert_eq!(final_rec["later"].real_quota_pct, Some(4.0));
}

#[test]
fn overlapping_builds_on_one_pool_each_get_real_quota_pct() {
    let t = Tools::new("quota-overlap-split");
    let state = t.path().join("state");
    fs::create_dir_all(&state).unwrap();
    t.item("bugs", "first", json!({"kind": "bug", "size": "S"}));
    t.item("bugs", "second", json!({"kind": "bug", "size": "S"}));

    let gemini = Step::Agy(Pool::Gemini, Way::Subscription);
    let write_session = |name: &str, title: &str, sid: &str, tokens: u64, done: &str| {
        t.file(
            &format!("sessions/{name}"),
            &format!("READY abc1234 {title}\n"),
        );
        t.file(&format!("sessions/{name}.sid"), &format!("{sid}\n"));
        t.file(&format!("sessions/{name}.how"), "build\nbugs\n");
        t.file(&format!("sessions/{name}.tokens"), &format!("{tokens}\n"));
        t.file(
            &format!("sessions/{name}.source"),
            r#"{"source":"antigravity-gemini-subscription","step":"antigravity-gemini-subscription","model":"gemini-4-neon","effort":"low","out_till":0}"#,
        );
        fs::File::options()
            .write(true)
            .open(t.path().join("sessions").join(name))
            .unwrap()
            .set_modified(at(done).into())
            .unwrap();
    };

    write_session(
        "20261206-100000-build.txt",
        "Title of first",
        "conv-first",
        100_000,
        "2026-12-06 10:10",
    );
    write_session(
        "20261206-100200-build.txt",
        "Title of second",
        "conv-second",
        300_000,
        "2026-12-06 10:12",
    );

    let reads = vec![
        QuotaReading {
            at: at("2026-12-06 09:10").as_second(),
            limits: vec![Limit {
                family: "Gemini".into(),
                span: Span::Week,
                left: Some(80.0),
                refill: "2026-12-10T07:00:00Z".into(),
            }],
        },
        QuotaReading {
            at: at("2026-12-06 10:15").as_second(),
            limits: vec![Limit {
                family: "Gemini".into(),
                span: Span::Week,
                left: Some(72.0),
                refill: "2026-12-10T07:00:00Z".into(),
            }],
        },
    ];
    fs::write(
        state.join(quota::HISTORY_FILE),
        serde_json::to_string(&reads).unwrap(),
    )
    .unwrap();

    let first_answer = t.path().join("sessions/20261206-100000-build.txt");
    let second_answer = t.path().join("sessions/20261206-100200-build.txt");
    itemcosts::started_now(
        t.path(),
        "bugs",
        "Title of first",
        first_answer.to_str().unwrap(),
        gemini,
        |_| ("gemini-4-neon".into(), "low".into()),
    );
    itemcosts::started_now(
        t.path(),
        "bugs",
        "Title of second",
        second_answer.to_str().unwrap(),
        gemini,
        |_| ("gemini-4-neon".into(), "low".into()),
    );
    itemcosts::shipped_now(t.path(), "first");
    itemcosts::shipped_now(t.path(), "second");

    let rec = itemcosts::read(&mut Kept::default(), t.path());
    let p1 = rec["first"].real_quota_pct.expect("first real_quota_pct");
    let p2 = rec["second"].real_quota_pct.expect("second real_quota_pct");
    assert!((p1 - 2.0).abs() < 1e-6, "p1={p1}");
    assert!((p2 - 6.0).abs() < 1e-6, "p2={p2}");
    assert!(((p1 + p2) - 8.0).abs() < 1e-6, "sum={}", p1 + p2);
}

#[test]
fn backfill_upgrades_checked_records_and_splits_overlap() {
    use prw_dev::reader::itemcosts::{Costs, ItemCost};

    let t = Tools::new("quota-upgrade-checked");
    let state = t.path().join("state");
    fs::create_dir_all(&state).unwrap();

    let gemini = Step::Agy(Pool::Gemini, Way::Subscription);
    let write_session = |name: &str, title: &str, sid: &str, tokens: u64, done: &str| {
        t.file(
            &format!("sessions/{name}"),
            &format!("READY abc1234 {title}\n"),
        );
        t.file(&format!("sessions/{name}.sid"), &format!("{sid}\n"));
        t.file(&format!("sessions/{name}.how"), "build\nbugs\n");
        t.file(&format!("sessions/{name}.tokens"), &format!("{tokens}\n"));
        t.file(
            &format!("sessions/{name}.source"),
            r#"{"source":"antigravity-gemini-subscription","step":"antigravity-gemini-subscription","model":"gemini-4-neon","effort":"low","out_till":0}"#,
        );
        fs::File::options()
            .write(true)
            .open(t.path().join("sessions").join(name))
            .unwrap()
            .set_modified(at(done).into())
            .unwrap();
    };

    write_session(
        "20261206-100000-build.txt",
        "Title of first",
        "conv-first",
        100_000,
        "2026-12-06 10:10",
    );
    write_session(
        "20261206-100200-build.txt",
        "Title of second",
        "conv-second",
        300_000,
        "2026-12-06 10:12",
    );

    let max_hist = at("2026-12-06 10:15").as_second();
    let reads = vec![
        QuotaReading {
            at: at("2026-12-06 09:55").as_second(),
            limits: vec![Limit {
                family: "Gemini".into(),
                span: Span::Week,
                left: Some(80.0),
                refill: "2026-12-10T07:00:00Z".into(),
            }],
        },
        QuotaReading {
            at: max_hist,
            limits: vec![Limit {
                family: "Gemini".into(),
                span: Span::Week,
                left: Some(72.0),
                refill: "2026-12-10T07:00:00Z".into(),
            }],
        },
    ];
    fs::write(
        state.join(quota::HISTORY_FILE),
        serde_json::to_string(&reads).unwrap(),
    )
    .unwrap();

    let mut rec = Costs::new();
    for (id, name) in [
        ("first", "20261206-100000-build.txt"),
        ("second", "20261206-100200-build.txt"),
    ] {
        rec.insert(
            id.into(),
            ItemCost {
                source: gemini.word().into(),
                size: "S".into(),
                kind: "bug".into(),
                lane: "bugs".into(),
                started: "2026-12-06T10:00:00Z".into(),
                shipped: "2026-12-06T10:12:00Z".into(),
                real_units: Some(5.0),
                real_quota_pct: None,
                quota_checked_at: Some(max_hist),
                sessions: vec![name.into()],
                ..ItemCost::default()
            },
        );
    }
    fs::write(
        state.join("item-costs.json"),
        serde_json::to_string(&rec).unwrap(),
    )
    .unwrap();

    let mut kept = Kept::default();
    let mut loaded = itemcosts::read(&mut kept, t.path());
    itemcosts::backfill_quota_now(&mut kept, t.path(), &mut loaded);
    assert_eq!(loaded["first"].real_quota_pct, Some(2.0));
    assert_eq!(loaded["second"].real_quota_pct, Some(6.0));
    assert_eq!(loaded["first"].real_units, Some(0.1));
    assert_eq!(loaded["second"].real_units, Some(0.3));

    let before = prw_dev::reader::quota_span_reads();
    let mut cold_kept = Kept::default();
    let mut cold = itemcosts::read(&mut cold_kept, t.path());
    itemcosts::backfill_quota_now(&mut cold_kept, t.path(), &mut cold);
    assert_eq!(
        prw_dev::reader::quota_span_reads() - before,
        0,
        "second backfill call must scan zero sessions"
    );
}

#[test]
fn history_keeps_8_days() {
    let state = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("quota-history-{}", std::process::id()))
        .join("state");
    let _ = fs::remove_dir_all(&state);
    fs::create_dir_all(&state).unwrap();
    let day = 24 * 3600;
    let new = 1_800_000_000;
    let read = |at: i64| QuotaReading { at, limits: vec![] };
    quota::append_history(&state, read(new - 9 * day));
    for n in 0..299 {
        quota::append_history(&state, read(new - 7 * day + n * 60));
    }
    assert_eq!(quota::read_history(&state).len(), 300);
    quota::append_history(&state, read(new));
    let kept = quota::read_history(&state);
    assert_eq!(
        kept.len(),
        300,
        "the 299 reads inside 8 days stay, the one 9 days old went"
    );
    assert!(kept.iter().all(|r| r.at >= new - 8 * day));
}

fn beat_world(name: &str) -> (std::path::PathBuf, Quota) {
    let state = std::env::temp_dir().join(format!("prw-beat-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&state);
    fs::create_dir_all(&state).unwrap();
    let old = Quota {
        at: at("2026-12-10 10:00").as_second(),
        limits: vec![Limit {
            family: "Gemini".into(),
            span: Span::Week,
            left: Some(60.0),
            refill: String::new(),
        }],
        error: None,
    };
    quota::write_file(&state, &old);
    (state, old)
}

const BEAT_OUT: &str = "Gemini\tweek\t59% left\t\n";

#[test]
fn the_beat_reads_again_when_the_read_is_old() {
    let (state, _) = beat_world("old");
    let now = at("2026-12-10 10:10");
    let calls = Cell::new(0);
    QuotaRead::beat_with(&state, now, || {
        calls.set(calls.get() + 1);
        Ok(BEAT_OUT.to_string())
    });
    assert_eq!(calls.get(), 1);
    assert_eq!(quota::read_file(&state).unwrap().at, now.as_second());
    let _ = fs::remove_dir_all(&state);
}

#[test]
fn the_beat_leaves_a_young_read_alone() {
    let (state, old) = beat_world("young");
    let calls = Cell::new(0);
    let ran = QuotaRead::beat_with(&state, at("2026-12-10 10:01"), || {
        calls.set(calls.get() + 1);
        Ok(BEAT_OUT.to_string())
    });
    assert!(!ran);
    assert_eq!(calls.get(), 0);
    assert_eq!(quota::read_file(&state), Some(old));
    let _ = fs::remove_dir_all(&state);
}

#[test]
fn a_failed_beat_read_keeps_the_old_read() {
    let (state, old) = beat_world("failed");
    QuotaRead::beat_with(&state, at("2026-12-10 10:10"), || {
        Err(prw_dev::error::Error::Failed("timed out".into()))
    });
    assert_eq!(quota::read_file(&state), Some(old));
    let _ = fs::remove_dir_all(&state);
}

#[test]
fn parse_keeps_decimal_precision() {
    let got = quota::parse("Claude\tweek\t99.43% left\t2026-12-20T00:00:00Z\n");
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].left, Some(99.43));
    let used = got[0].used().unwrap();
    assert!((used - 0.57).abs() < 1e-9, "got {used}");
}

#[test]
fn integer_json_reads_into_decimal_left() {
    let quota_json = r#"{"at":1700000000,"limits":[{"family":"Claude","span":"Week","left":99,"refill":"2026-12-20T00:00:00Z"}],"error":null}"#;
    let q: Quota = serde_json::from_str(quota_json).unwrap();
    assert_eq!(q.limits[0].left, Some(99.0));

    let hist_json = r#"[{"at":1700000000,"limits":[{"family":"Gemini","span":"FiveHours","left":100,"refill":""}]}]"#;
    let hist: Vec<QuotaReading> = serde_json::from_str(hist_json).unwrap();
    assert_eq!(hist[0].limits[0].left, Some(100.0));
}

#[test]
fn agy_rows_formats_decimal_and_whole_percent() {
    use prw_dev::usage::UsageCard;
    use prw_ui::themes::LIGHT;

    let q = Quota {
        at: at("2026-12-13 10:00").as_second(),
        limits: vec![
            Limit {
                family: "Claude".into(),
                span: Span::Week,
                left: Some(99.43),
                refill: "2026-12-20T00:00:00Z".into(),
            },
            Limit {
                family: "Gemini".into(),
                span: Span::Week,
                left: Some(99.0),
                refill: "2026-12-20T00:00:00Z".into(),
            },
        ],
        error: None,
    };
    let rows = UsageCard::agy_rows(true, Some(&q), &LIGHT);
    assert_eq!(rows.len(), 2);
    assert!(
        rows[0].words.starts_with("0.6 % week used"),
        "got {}",
        rows[0].words
    );
    assert!(
        rows[1].words.starts_with("1.0 % week used"),
        "got {}",
        rows[1].words
    );
}

#[test]
fn fallback_on_gate_skips_live_exhausted_signin_pool_in_session() {
    let body =
        "Claude\t5-hour\t0%\t2027-02-01T07:00:00Z\nGemini\t5-hour\t80%\t2027-02-01T07:00:00Z";
    let mut w = QuotaWorld::new(
        "fallback-live-exhausted",
        vec![
            Step::Subscription,
            Step::Agy(Pool::Claude, Way::Subscription),
            Step::Agy(Pool::Gemini, Way::Subscription),
        ],
        vec![("READY abc1234 done\n", "", "gem-1\n")],
        body,
    );
    w.gate_fallback = true;
    w.held_steps = vec![Step::Subscription];
    let end = Session::new(&w, &w, &w, &w, &w).run("Task", "build", Opts::default());
    assert!(end.result.starts_with("READY "), "{}", end.result);
    assert_eq!(w.bins.borrow().as_slice(), &["agy"]);
    assert_eq!(
        *w.seen_pools.borrow(),
        vec![vec![
            Step::Subscription,
            Step::Agy(Pool::Gemini, Way::Subscription),
        ]]
    );
}

#[test]
fn unready_subscription_respects_ready_flag_in_source_state() {
    let body = "Gemini\t5-hour\t80%\t2027-02-01T07:00:00Z";
    let mut w = QuotaWorld::new("unready-sub", vec![Step::Subscription], vec![], body);
    w.pick = Source::Order;
    w.pinned = Some(Step::Subscription);
    w.sub_ready = false;
    let end = Session::new(&w, &w, &w, &w, &w).run(
        "Task",
        "build",
        Opts {
            no_source_wait: true,
            ..Opts::default()
        },
    );
    assert!(end.waits(), "{:?}", end.result);
}

#[test]
fn a_session_starts_quota_read_writes_one_start_span_and_the_forced_read_none() {
    let body = "Gemini\t5-hour\t80%\t2026-12-05T17:00:00Z\nClaude\tWeek\t50%\t2026-12-10T07:00:00Z";
    let w = QuotaWorld::new(
        "start-span",
        vec![
            Step::Agy(Pool::Gemini, Way::Subscription),
            Step::Subscription,
        ],
        vec![
            ("", "ECONNRESET", "conv-1\n"),
            (
                "",
                "AGY_ERROR: RESOURCE_EXHAUSTED (code 429): quota reached. Resets in 2h.",
                "conv-1\n",
            ),
            ("READY abc1234 done\n", "", "claude-1\n"),
        ],
        body,
    );
    let (end, lines) = traced("start-quota", || {
        Session::new(&w, &w, &w, &w, &w).run("Task", "build", Opts::default())
    });
    assert!(end.result.starts_with("READY "), "{}", end.result);
    assert_eq!(*w.reads.borrow(), vec![false, true]);
    let session = lines.iter().find(|line| line.name == "session").unwrap();
    let quotas: Vec<_> = lines
        .iter()
        .filter(|line| line.name == "start" && line.fields["step"] == "quota")
        .collect();
    let [quota] = quotas.as_slice() else {
        panic!("{lines:?}")
    };
    assert_eq!(quota.parent.as_deref(), Some(session.id.as_str()));
}
