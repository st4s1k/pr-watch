use jiff::Timestamp;
use prw_dev::loops::gate::{GateAsk, GateWorld};
use prw_dev::reader::settings::{Rest, Settings, Source};
use prw_dev::reader::sources::Step;
use prw_dev::session::masters::Masters;
use prw_dev::Error;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const NOW: &str = "2026-10-13T02:00:00Z";

fn now() -> Timestamp {
    NOW.parse().unwrap()
}

struct Fake {
    board: Result<Value, String>,
    room: bool,
    answers: Vec<Option<String>>,
    said: Vec<String>,
    asked: Vec<Vec<String>>,
    reads: usize,
    slept: usize,
    goes: Option<(PathBuf, usize)>,
}

impl Fake {
    fn new(board: Result<Value, String>, room: bool) -> Fake {
        Fake {
            board,
            room,
            answers: vec![],
            said: vec![],
            asked: vec![],
            reads: 0,
            slept: 0,
            goes: None,
        }
    }

    fn answering(board: Result<Value, String>, answers: &[Option<&str>]) -> Fake {
        Fake {
            answers: answers.iter().rev().map(|a| a.map(String::from)).collect(),
            ..Fake::new(board, false)
        }
    }
}

impl GateWorld for Fake {
    fn say(&mut self, line: &str) {
        self.said.push(line.to_string());
    }

    fn sleep(&mut self, _seconds: u64) {
        self.slept += 1;
        if let Some((lock, _)) = self.goes.as_ref().filter(|(_, at)| *at == self.slept) {
            fs::remove_dir_all(lock).unwrap();
        }
    }

    fn board(&mut self) -> Result<Value, Error> {
        self.reads += 1;
        self.board.clone().map_err(Error::Failed)
    }

    fn usage(&mut self, figures: &[String]) -> Option<String> {
        self.asked.push(figures.to_vec());
        match self.answers.pop() {
            Some(answer) => answer,
            None => self.room.then(String::new),
        }
    }

    fn now(&mut self) -> Timestamp {
        now()
    }
}

fn state(name: &str) -> PathBuf {
    let state = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("gateask-{name}-{}", std::process::id()))
        .join("state");
    let _ = fs::remove_dir_all(&state);
    fs::create_dir_all(&state).unwrap();
    state
}

fn item(title: &str, cost: f64, spent: Option<f64>) -> Value {
    json!({"title": title, "building": spent.is_some(), "cost": cost, "spent": spent})
}

fn board() -> Value {
    json!({
        "queues": {"queue": {"rows": [item("a", 2.0, Some(0.5))]}, "bugs": {"rows": [item("x", 3.0, None)]}, "tools": {"rows": [item("t", 2.0, None)]}},
        "usage": {"week_unit": 10.0},
    })
}

fn claims(state: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(state.join(".gate-claims.json")).unwrap()).unwrap()
}

fn figures(cost: &str, running: &str) -> Vec<String> {
    ["--cost", cost, "--running", running]
        .map(String::from)
        .to_vec()
}

fn pool_figures(pools: &[Step]) -> Vec<String> {
    let words: Vec<&str> = pools.iter().map(Step::word).collect();
    vec!["--pool".to_string(), words.join(",")]
}

#[test]
fn the_next_builds_cost_and_the_builds_in_flight() {
    let state = state("figures");
    let mut w = Fake::new(Ok(board()), true);
    assert!(GateAsk::ask(&state, "bugs", &mut w));
    assert_eq!(w.asked, [figures("0.3", "0.15")]);
    assert_eq!(
        claims(&state),
        json!({"bugs": {"title": "x", "cost": 3.0, "at": "2026-10-13T02:00:00.000Z"}})
    );
    assert!(!state.join(".gate-ask").exists(), "its turn is over");
    assert_eq!(
        GateAsk::room(&board(), "queue", &json!({}), now()).0,
        figures("0", "0"),
        "its own build is not counted"
    );
}

#[test]
fn a_claim_counts_for_the_next_runner_and_a_wait_leaves_none() {
    let state = state("claim");
    assert!(GateAsk::ask(
        &state,
        "bugs",
        &mut Fake::new(Ok(board()), true)
    ));
    let mut tools = Fake::new(Ok(board()), false);
    assert!(!GateAsk::ask(&state, "tools", &mut tools));
    assert_eq!(tools.asked, [figures("0.2", "0.45")]);
    assert_eq!(
        claims(&state)
            .as_object()
            .unwrap()
            .keys()
            .collect::<Vec<_>>(),
        ["bugs"],
        "the tools runner waits: no claim of its own"
    );
}

#[test]
fn a_board_that_cannot_be_read_is_said() {
    let state = state("unread");
    let mut w = Fake::new(Err("boom".to_string()), true);
    assert!(GateAsk::ask(&state, "bugs", &mut w));
    assert_eq!(
        w.asked,
        [Vec::<String>::new()],
        "the gate looks at the week alone"
    );
    assert_eq!(w.said, ["the usage gate could not read the dev board (boom): it looks at the week alone this time"]);
}

#[test]
fn one_ask_at_a_time() {
    let state = state("turn");
    let lock = state.join(".gate-ask");
    fs::create_dir(&lock).unwrap();
    let mut waits = Fake::new(Ok(board()), true);
    waits.goes = Some((lock.clone(), 2));
    assert!(GateAsk::ask(&state, "bugs", &mut waits));
    assert_eq!(waits.slept, 2);

    fs::create_dir(&lock).unwrap();
    fs::File::open(&lock)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(240))
        .unwrap();
    let mut takes = Fake::new(Ok(board()), true);
    assert!(GateAsk::ask(&state, "bugs", &mut takes));
    assert_eq!(takes.slept, 0, "no wait for a dead lock");
    assert!(!lock.exists());

    fs::write(&lock, "").unwrap();
    fs::File::open(&lock)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(240))
        .unwrap();
    let mut file = Fake::new(Ok(board()), true);
    assert!(GateAsk::ask(&state, "bugs", &mut file));
    assert_eq!((file.slept, lock.exists()), (0, false));
}

#[test]
fn the_whole_week_asks_nothing() {
    let state = state("whole");
    let lock = state.join(".gate-ask");
    fs::create_dir(&lock).unwrap();
    for gate in [r#"{"mode": "whole"}"#, r#"{"points": 0, "on": false}"#] {
        fs::write(state.join("gate.json"), gate).unwrap();
        fs::write(state.join("gate-held.json"), "{}").unwrap();
        let mut w = Fake::new(Ok(board()), false);
        assert!(GateAsk::ask(&state, "bugs", &mut w), "{gate}");
        assert_eq!((w.reads, w.asked.len(), w.slept), (0, 0, 0), "{gate}");
        assert!(!state.join("gate-held.json").exists(), "{gate}");
    }
    assert!(lock.exists());
}

fn three() -> Value {
    json!({
        "queues": {"queue": {"rows": [item("a", 1.0, Some(0.5)), item("b", 6.0, None)]}, "bugs": {"rows": [item("x", 1.0, None)]}, "tools": {"rows": [item("t", 3.0, None)]}},
        "usage": {"week_unit": 10.0},
    })
}

fn args(board: &Value, lane: &str, claims: &Value) -> Vec<String> {
    GateAsk::room(board, lane, claims, now()).0
}

#[test]
fn antigravity_adds_nothing_while_it_runs() {
    let mut d = three();
    d["queues"]["bugs"]["rows"] = json!([item("x", 1.0, Some(0.0))]);
    let with = |switch: bool, until: Option<i64>, features: bool| {
        let mut set = Settings {
            on: Masters::two(false, switch),
            ..Settings::default()
        };
        for step in Step::AGY {
            set.rests.insert(
                step.word().into(),
                Rest {
                    until: Ok(until),
                    why: String::new(),
                },
            );
        }
        set.orders.plan = set.orders.build.clone();
        set.lanes.get_mut("bugs").unwrap().source = Ok(Source::Antigravity);
        set.lanes.get_mut("").unwrap().source = Ok(if features {
            Source::Antigravity
        } else {
            Source::Subscription
        });
        let mut read = d.clone();
        read["settings"] = json!(set);
        read
    };
    assert_eq!(args(&d, "tools", &json!({})), figures("0.3", "0.15"));
    assert_eq!(
        args(&with(true, None, false), "tools", &json!({})),
        figures("0.3", "0.05")
    );
    assert_eq!(
        args(&with(false, None, false), "tools", &json!({})),
        figures("0.3", "0.15"),
        "the switch is off"
    );
    let rest = Timestamp::now().as_second();
    assert_eq!(
        args(&with(true, Some(rest + 600), false), "tools", &json!({})),
        figures("0.3", "0.15"),
        "a wait ahead"
    );
    assert_eq!(
        args(&with(true, Some(rest - 600), false), "tools", &json!({})),
        figures("0.3", "0.05"),
        "it passed"
    );
    assert_eq!(
        args(&with(true, Some(rest - 600), true), "tools", &json!({})),
        figures("0.3", "0"),
        "no build spends the week: 0, never -0"
    );
}

#[test]
fn a_claim_counts_until_its_item_builds_or_an_hour() {
    let d = three();
    let claim = |title: &str, minutes: i64| json!({"title": title, "cost": 1, "at": (now() - jiff::SignedDuration::from_mins(minutes)).to_string()});
    assert_eq!(
        args(&d, "tools", &json!({"bugs": claim("x", 5)})),
        figures("0.3", "0.15")
    );
    assert_eq!(
        args(&d, "tools", &json!({"bugs": claim("gone", 5)})),
        figures("0.3", "0.05")
    );
    assert_eq!(
        args(&d, "tools", &json!({"bugs": claim("x", 61)})),
        figures("0.3", "0.05")
    );
    assert_eq!(
        args(&d, "tools", &json!({"queue": claim("a", 5)})),
        figures("0.3", "0.05")
    );
    assert_eq!(
        args(&d, "bugs", &json!({"bugs": claim("x", 5)})),
        figures("0.1", "0.05")
    );
    let mut unread = d.clone();
    unread["runners"] = json!({"bugs": Err::<(), _>("ps failed")});
    assert_eq!(
        args(&unread, "tools", &json!({"bugs": claim("x", 5)})),
        figures("0.3", "0.15"),
        "its claim"
    );
    assert_eq!(
        args(&unread, "bugs", &json!({})),
        figures("0.1", "0.05"),
        "its own next build's cost"
    );
}

#[test]
fn no_week_unit_gives_no_figures() {
    let mut d = three();
    d["usage"] = json!({});
    let (figures, claim) = GateAsk::room(&d, "bugs", &json!({}), now());
    assert!(
        figures.is_empty() && claim.is_none(),
        "the gate looks at the week alone"
    );
    d["usage"] = json!({"week_unit": 0});
    assert_eq!(
        GateAsk::room(&d, "bugs", &json!({}), now()).0,
        Vec::<String>::new()
    );
}

fn asks(tools: &Path, lane: &str) -> Option<i32> {
    let mut run = std::process::Command::new(env!("CARGO_BIN_EXE_prw-dev"));
    run.args(["run", "gate-ask"])
        .env("PR_WATCH_TOOLS", tools)
        .env("LANE", lane)
        .env_remove("WORKER");
    run.status().unwrap().code()
}

#[test]
fn the_command_answers_for_the_runner_lane_names() {
    let state = state("command");
    let tools = state.parent().unwrap();
    let claim = json!({"title": "x", "cost": 1.0, "at": NOW});
    fs::write(state.join("gate.json"), r#"{"mode": "whole"}"#).unwrap();
    fs::write(
        state.join(".gate-claims.json"),
        json!({"queue": claim, "bugs": claim, "tools": claim}).to_string(),
    )
    .unwrap();
    assert_eq!(asks(tools, "bugs"), Some(0), "room is exit 0");
    assert_eq!(
        claims(&state),
        json!({"queue": claim, "tools": claim}),
        "the bug runner's own claim goes"
    );
    assert_eq!(asks(tools, ""), Some(0));
    assert_eq!(claims(&state), json!({"tools": claim}));
}

#[test]
fn a_session_asking_for_room_leaves_no_claim_and_takes_none_away() {
    let state = state("session-room");
    assert!(GateAsk::ask(
        &state,
        "bugs",
        &mut Fake::new(Ok(board()), true)
    ));
    let mut w = Fake::new(Ok(board()), true);
    assert!(
        GateAsk::has_room(&state, "tools", &mut w),
        "the same answer"
    );
    assert!(!GateAsk::has_room(
        &state,
        "bugs",
        &mut Fake::new(Ok(board()), false)
    ));
    assert_eq!(
        claims(&state)
            .as_object()
            .unwrap()
            .keys()
            .collect::<Vec<_>>(),
        ["bugs"],
        "no claim of tools; bugs' own stays"
    );
}

fn row(id: &str, title: &str, cost: f64, building: bool) -> Value {
    json!({"id": id, "title": title, "building": building, "cost": cost})
}

fn parts(part: u32, total: u32, queued: bool) -> Value {
    json!({"part": part, "total": total, "pushes": 0, "last_push": null, "queued": queued})
}

fn held_board() -> Value {
    json!({
        "queues": {"queue": {"rows": [row("q1", "a", 2.0, false), row("q2", "b", 2.0, false)]}},
        "runners": {"queue": {"Ok": {"running": true, "state": "Waiting", "paused": null, "stopped": null,
            "bugs_wait": 0, "building": null, "ship": null}}},
        "holds": {"pause": null, "lanes": {}, "here": {}, "stops": {}, "stop": null},
        "usage": {"week_unit": 10.0},
    })
}

fn after_an_ask(board: Value) -> (Value, Vec<Vec<String>>) {
    let state = state("held");
    let claim = json!({"title": "a", "cost": 2.0, "at": NOW});
    fs::write(
        state.join(".gate-claims.json"),
        json!({"queue": claim}).to_string(),
    )
    .unwrap();
    let mut w = Fake::new(Ok(board), true);
    assert!(GateAsk::ask(&state, "queue", &mut w));
    (claims(&state), w.asked)
}

#[test]
fn a_lane_that_waits_for_room_claims_its_next_item() {
    let (claims, asked) = after_an_ask(held_board());
    assert_eq!(
        claims,
        json!({"queue": {"title": "a", "cost": 2.0, "at": "2026-10-13T02:00:00.000Z"}})
    );
    assert_eq!(asked, [figures("0.2", "0")]);
}

#[test]
fn a_lane_at_its_pause_here_drops_its_claim_and_asks_for_nothing() {
    let mut d = held_board();
    d["holds"]["here"] = json!({"queue": "q1"});
    let (claims, asked) = after_an_ask(d);
    assert_eq!(claims, json!({}));
    assert_eq!(asked, [figures("0", "0")]);
}

#[test]
fn a_paused_lane_drops_its_claim() {
    let mut own = held_board();
    own["holds"]["lanes"] = json!({"queue": {"Ok": "2026-10-13T01:00:00Z"}});
    assert_eq!(after_an_ask(own).0, json!({}));
    let mut top = held_board();
    top["holds"]["pause"] =
        json!({"by": "You", "since": {"Ok": "2026-10-13T01:00:00Z"}, "waiting_for": []});
    assert_eq!(after_an_ask(top).0, json!({}));
}

#[test]
fn a_stopped_lane_drops_its_claim() {
    let mut d = held_board();
    d["runners"]["queue"]["Ok"]["running"] = json!(false);
    assert_eq!(after_an_ask(d).0, json!({}));
}

#[test]
fn a_lane_with_parts_left_claims_the_estimate_left_for_the_parts_after_the_running_one() {
    let mut d = held_board();
    d["queues"]["queue"]["rows"] = json!([
        row("q0", "Split", 3.0, true),
        row("q1", "Other", 9.0, false)
    ]);
    d["queues"]["queue"]["rows"][0]["parts"] = parts(13, 15, false);
    let (figures, claim) = GateAsk::room(&d, "queue", &json!({}), now());
    let claim = claim.unwrap();
    assert_eq!((claim.title.as_str(), claim.part), ("Split", Some(14)));
    assert_eq!(figures, self::figures("0.04", "0"));
}

#[test]
fn the_last_part_left_still_claims_above_zero() {
    let mut d = held_board();
    d["queues"]["queue"]["rows"] = json!([row("q0", "Split", 3.0, true)]);
    d["queues"]["queue"]["rows"][0]["parts"] = parts(14, 15, false);
    let (figures, claim) = GateAsk::room(&d, "queue", &json!({}), now());
    assert_eq!(claim.unwrap().part, Some(15));
    assert_eq!(figures, self::figures("0.02", "0"));
}

#[test]
fn a_waiting_part_built_item_claims_its_whole_cost() {
    let mut d = held_board();
    d["queues"]["queue"]["rows"] = json!([row("q2", "Split", 3.0, false)]);
    d["queues"]["queue"]["rows"][0]["parts"] = parts(4, 6, true);
    let (figures, claim) = GateAsk::room(&d, "queue", &json!({}), now());
    assert_eq!(claim.unwrap().part, Some(4));
    assert_eq!(figures, self::figures("0.3", "0"));
}

#[test]
fn a_part_built_item_that_waits_claims_its_next_part_before_an_earlier_row() {
    let mut d = held_board();
    d["queues"]["queue"]["rows"] = json!([
        row("q1", "Other", 9.0, false),
        row("q2", "Split", 3.0, false)
    ]);
    d["queues"]["queue"]["rows"][1]["parts"] = parts(4, 6, true);
    let claim = GateAsk::room(&d, "queue", &json!({}), now()).1.unwrap();
    assert_eq!((claim.title.as_str(), claim.part), ("Split", Some(4)));
}

#[test]
fn a_lane_with_no_parts_left_claims_its_first_waiting_row() {
    let mut d = held_board();
    d["queues"]["queue"]["rows"] = json!([
        row("q0", "Split", 3.0, true),
        row("q1", "Other", 9.0, false)
    ]);
    d["queues"]["queue"]["rows"][0]["parts"] = parts(15, 15, false);
    let claim = GateAsk::room(&d, "queue", &json!({}), now()).1.unwrap();
    assert_eq!((claim.title.as_str(), claim.part), ("Other", None));
}

#[test]
fn gate_claims_room_only_for_claude_subscription_builds() {
    use prw_dev::reader::sources::{Pool, Way};

    let agy_gemini = Step::Agy(Pool::Gemini, Way::Subscription);
    let mut agy_board = held_board();
    agy_board["queues"]["queue"]["rows"] = json!([
        {"id": "q1", "title": "On Agy", "building": false, "cost": 3.0, "source": agy_gemini}
    ]);
    let (figs, claim) = GateAsk::room(&agy_board, "queue", &json!({}), now());
    assert_eq!(figs, Vec::<String>::new());
    assert!(claim.is_none());

    let state = state("only-claude");
    let mut set = Settings {
        on: Masters::two(false, true),
        ..Settings::default()
    };
    set.orders.plan = vec![agy_gemini, Step::Subscription];
    set.orders.build = vec![agy_gemini, Step::Subscription];
    set.orders.mirror = false;
    set.orders.gate_fallback = true;
    agy_board["settings"] = json!(set);
    let mut w = Fake::new(Ok(agy_board), true);
    assert!(GateAsk::ask(&state, "queue", &mut w));
    assert_eq!(
        w.asked,
        [pool_figures(&[agy_gemini, Step::Subscription])],
        "an Antigravity build asks the gate for every pool of its order, with no Claude figures"
    );
    assert_eq!(claims(&state), json!({}));

    let mut claude_board = held_board();
    claude_board["queues"]["queue"]["rows"] = json!([
        {"id": "q2", "title": "On Claude", "building": false, "cost": 3.0, "source": Step::Subscription}
    ]);
    let (figs, claim) = GateAsk::room(&claude_board, "queue", &json!({}), now());
    assert_eq!(figs, figures("0.3", "0"));
    assert_eq!(claim.unwrap().title, "On Claude");

    let mut w2 = Fake::new(Ok(claude_board), true);
    assert!(GateAsk::ask(&state, "queue", &mut w2));
    assert_eq!(w2.asked, [figures("0.3", "0")]);
    assert_eq!(claims(&state)["queue"]["title"], json!("On Claude"));
}

#[test]
fn has_room_and_mixed_stage_ask_still_check_claude_gate() {
    use prw_dev::reader::sources::{Pool, Way};

    let agy_gemini = Step::Agy(Pool::Gemini, Way::Subscription);
    let mut set_all_agy = Settings {
        on: Masters::two(false, true),
        ..Settings::default()
    };
    set_all_agy.orders.plan = vec![agy_gemini, Step::Subscription];
    set_all_agy.orders.build = vec![agy_gemini, Step::Subscription];
    set_all_agy.orders.mirror = false;
    set_all_agy.orders.gate_fallback = true;
    set_all_agy.lanes.get_mut("bugs").unwrap().source = Ok(Source::Subscription);

    let mut has_room_board = held_board();
    has_room_board["queues"]["queue"]["rows"] = json!([
        {"id": "q1", "title": "On Agy", "building": false, "cost": 3.0, "source": agy_gemini}
    ]);
    has_room_board["queues"]["bugs"] = json!({"rows": [item("b", 2.0, Some(0.5))]});
    has_room_board["settings"] = json!(set_all_agy);

    let state = state("has-room-and-mixed");
    let mut w_room = Fake::new(Ok(has_room_board), false);
    assert!(!GateAsk::has_room(&state, "queue", &mut w_room));
    assert_eq!(
        w_room.asked,
        [pool_figures(&[agy_gemini, Step::Subscription])]
    );
    assert!(!state.join(".gate-claims.json").exists());

    let mut set_mixed = Settings {
        on: Masters::two(false, true),
        ..Settings::default()
    };
    set_mixed.orders.plan = vec![Step::Subscription];
    set_mixed.orders.build = vec![agy_gemini, Step::Subscription];
    set_mixed.orders.mirror = false;
    set_mixed.orders.gate_fallback = true;
    set_mixed.lanes.get_mut("bugs").unwrap().source = Ok(Source::Subscription);

    let mut mixed_board = held_board();
    mixed_board["queues"]["queue"]["rows"] = json!([
        {"id": "q1", "title": "Mixed", "size": "M", "building": false, "cost": 3.0, "source": agy_gemini}
    ]);
    mixed_board["queues"]["bugs"] = json!({"rows": [item("b", 2.0, Some(0.5))]});
    mixed_board["settings"] = json!(set_mixed);

    let mut w_closed = Fake::new(Ok(mixed_board.clone()), false);
    assert!(!GateAsk::ask(&state, "queue", &mut w_closed));
    assert_eq!(
        w_closed.asked,
        [pool_figures(&[agy_gemini, Step::Subscription])]
    );
    assert_eq!(claims(&state), json!({}));

    let mut w_open = Fake::new(Ok(mixed_board), true);
    assert!(GateAsk::ask(&state, "queue", &mut w_open));
    assert_eq!(
        w_open.asked,
        [pool_figures(&[agy_gemini, Step::Subscription])]
    );
    assert_eq!(claims(&state), json!({}));
}

#[test]
fn a_lane_on_a_pool_asks_the_gate_for_its_pools() {
    use prw_dev::reader::sources::{Pool, Way};

    let claude = Step::Agy(Pool::Claude, Way::Subscription);
    let gemini = Step::Agy(Pool::Gemini, Way::Subscription);
    let mut set = Settings {
        on: Masters::two(false, true),
        ..Settings::default()
    };
    set.orders.build = vec![claude, gemini, Step::Subscription];
    set.orders.mirror = false;
    set.orders.gate_fallback = true;
    let mut order = held_board();
    order["settings"] = json!(set);
    let mut w = Fake::new(Ok(order.clone()), true);
    assert!(GateAsk::ask(&state("pools"), "queue", &mut w));
    assert_eq!(w.asked.len(), 1);
    let mut want = figures("0.2", "0");
    want.extend(pool_figures(&[claude, gemini, Step::Subscription]));
    assert_eq!(w.asked, [want]);

    let mut priced = order.clone();
    for row in priced["queues"]["queue"]["rows"].as_array_mut().unwrap() {
        row["source"] = json!(claude);
    }
    let mut w = Fake::new(Ok(priced), true);
    assert!(GateAsk::ask(&state("priced"), "queue", &mut w));
    assert_eq!(
        w.asked,
        [pool_figures(&[claude, gemini, Step::Subscription])],
        "a row priced on the first pool still asks every pool"
    );

    let mut api_first = Settings {
        on: Masters::two(true, false),
        ..Settings::default()
    };
    api_first.orders.build = vec![Step::Api, Step::Subscription];
    api_first.orders.mirror = false;
    let mut board = held_board();
    board["settings"] = json!(api_first);
    let mut w = Fake::new(Ok(board), false);
    assert!(
        GateAsk::ask(&state("api-first"), "queue", &mut w) && w.asked.is_empty(),
        "an unpaced first step opens with no ask"
    );
}

#[test]
fn gate_ask_checks_first_ready_paced_step_when_fallback_off() {
    use prw_dev::reader::sources::{Pool, Way};

    let claude = Step::Agy(Pool::Claude, Way::Subscription);
    let gemini = Step::Agy(Pool::Gemini, Way::Subscription);
    let mut set = Settings {
        on: Masters::two(false, true),
        ..Settings::default()
    };
    set.orders.build = vec![claude, gemini, Step::Subscription];
    set.orders.mirror = false;
    assert!(!set.orders.gate_fallback);

    let mut board = held_board();
    board["settings"] = json!(set);
    let mut w = Fake::new(Ok(board), true);
    assert!(GateAsk::ask(&state("fallback-off-first"), "queue", &mut w));
    assert_eq!(w.asked, [pool_figures(&[claude])]);

    let mut set_off = Settings {
        on: Masters::two(false, true).with(claude, false),
        ..Settings::default()
    };
    set_off.orders.build = vec![claude, gemini, Step::Subscription];
    set_off.orders.mirror = false;
    let mut board_off = held_board();
    board_off["settings"] = json!(set_off);
    let mut w2 = Fake::new(Ok(board_off), true);
    assert!(GateAsk::ask(
        &state("fallback-off-unavail"),
        "queue",
        &mut w2
    ));
    assert_eq!(w2.asked, [pool_figures(&[gemini])]);
}

fn agy_and_subscription() -> (Step, Value) {
    use prw_dev::reader::sources::{Pool, Way};

    let agy = Step::Agy(Pool::Gemini, Way::Subscription);
    let mut set = Settings {
        on: Masters::two(false, true),
        ..Settings::default()
    };
    set.orders.build = vec![agy, Step::Subscription];
    set.orders.mirror = false;
    set.orders.gate_fallback = true;
    let mut board = held_board();
    board["settings"] = json!(set);
    (agy, board)
}

fn checked(state: &Path, w: &mut Fake, pools: &[Step]) -> Option<Step> {
    let mut agains = 0;
    let picked = GateAsk::room_check(state, "queue", w, pools, |_| agains += 1);
    assert_eq!(
        agains,
        w.asked.len() - 1,
        "the hook runs before the second ask alone"
    );
    picked
}

#[test]
fn a_room_check_that_picks_a_fallback_reads_the_board_once() {
    let (agy, board) = agy_and_subscription();
    let pools = [agy, Step::Subscription];
    let state = state("fallback-once");
    let mut w = Fake::answering(Ok(board), &[Some(agy.word()), None]);
    let picked = checked(&state, &mut w, &pools);
    assert_eq!(picked, Some(agy));
    assert_eq!(
        w.reads, 1,
        "the subscription's ask answers from the board the first ask read"
    );
    let mut first = figures("0.2", "0");
    first.extend(pool_figures(&pools));
    assert_eq!(w.asked, [first, figures("0.2", "0")]);
    assert!(!state.join(".gate-ask").exists(), "each ask frees its turn");
}

#[test]
fn a_room_check_that_picks_the_subscription_asks_once() {
    let (agy, board) = agy_and_subscription();
    let state = state("subscription-once");
    let mut w = Fake::answering(Ok(board.clone()), &[Some(Step::Subscription.word())]);
    assert_eq!(
        checked(&state, &mut w, &[agy, Step::Subscription]),
        Some(Step::Subscription)
    );
    assert_eq!((w.reads, w.asked.len()), (1, 1));

    let mut w = Fake::answering(Ok(board), &[Some("")]);
    assert_eq!(
        checked(&state, &mut w, &[Step::Subscription, agy]),
        Some(Step::Subscription),
        "the empty word picks the first pool"
    );
    assert_eq!((w.reads, w.asked.len()), (1, 1));
}

#[test]
fn a_room_check_on_a_board_that_cannot_be_read_reads_it_once_and_says_so_each_ask() {
    let (agy, _) = agy_and_subscription();
    let pools = [agy, Step::Subscription];
    let mut w = Fake::answering(Err("boom".to_string()), &[Some(agy.word()), None]);
    assert_eq!(checked(&state("unread-once"), &mut w, &pools), Some(agy));
    assert_eq!(w.reads, 1);
    let line =
        "the usage gate could not read the dev board (boom): it looks at the week alone this time";
    assert_eq!(w.said, [line, line]);
    assert_eq!(w.asked, [pool_figures(&pools), vec![]]);
}

#[test]
fn the_claims_are_replaced_whole() {
    let state = state("claims-whole");
    let claim = json!({"title": "x", "cost": 1.0, "at": NOW});
    let file = state.join(".gate-claims.json");
    fs::write(state.join("gate.json"), r#"{"mode": "whole"}"#).unwrap();
    fs::write(
        &file,
        json!({"queue": claim, "bugs": claim, "tools": claim}).to_string(),
    )
    .unwrap();
    assert!(GateAsk::ask(
        &state,
        "bugs",
        &mut Fake::new(Ok(board()), false)
    ));
    let old = state.join("second-name");
    fs::hard_link(&file, &old).unwrap();
    assert!(GateAsk::ask(
        &state,
        "queue",
        &mut Fake::new(Ok(board()), false)
    ));
    let read = |path: &Path| -> Value {
        serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
    };
    assert_eq!(read(&old), json!({"queue": claim, "tools": claim}));
    assert_eq!(read(&file), json!({"tools": claim}));
}
