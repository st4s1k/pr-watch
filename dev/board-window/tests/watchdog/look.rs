use jiff::tz::TimeZone;
use jiff::Timestamp;
use prw_dev::reader::procs::Proc;
use prw_dev::standing::Standing;
use prw_dev::watchdog::lane::Lane;
use prw_dev::watchdog::look::Look;
use prw_dev::watchdog::seen::Seen;
use std::collections::BTreeMap;
use std::collections::HashMap;

const NOW: i64 = 1_760_000_000;

fn at(sec: i64) -> Timestamp {
    Timestamp::from_second(sec).unwrap()
}

fn ago(minutes: i64, text: &str) -> String {
    let stamp = at(NOW - minutes * 60)
        .to_zoned(TimeZone::system())
        .strftime("%Y-%m-%d %H:%M")
        .to_string();
    format!("{stamp} {text}")
}

fn proc(pid: &str, ppid: &str, mins: u64, command: &str) -> Proc {
    Proc {
        pid: pid.into(),
        ppid: ppid.into(),
        secs: mins * 60,
        command: command.into(),
    }
}

fn seen(lane: &Lane, log: Vec<String>, table: Vec<Proc>) -> Seen {
    let own = Lane::lines_by_key(&log);
    Seen {
        log,
        own,
        table,
        panes: vec![(lane.tmux.into(), "100".into())],
        held: false,
        now: at(NOW),
        pid: String::new(),
        lock: String::new(),
        cargo: vec![],
        asleep: vec![],
        yields: false,
        held_at: None,
        net_down: false,
        net_at: None,
        first_seen: HashMap::new(),
        standings: BTreeMap::new(),
    }
}

#[test]
fn silent_fix_session_is_detected_even_when_other_workers_log_to_the_lane() {
    let lane = Lane::of("tools").unwrap();
    let answer = "/t/s/fix-1.txt";
    let log = vec![
        ago(90, "[tools] start: Fix A"),
        ago(1, "[tools] start: Other worker item"),
    ];
    let table = vec![
        proc("100", "1", 120, "zsh"),
        proc(
            "101",
            "100",
            90,
            "/t/board-window/target/release/prw-dev run loop",
        ),
        proc(
            "102",
            "101",
            70,
            &format!("/t/board-window/target/release/prw-dev run live {answer} fix"),
        ),
        proc("103", "101", 70, "agy -p # Who does what"),
    ];
    let mut s = seen(&lane, log, table);
    let mut standing = Standing::new(
        "tools",
        "tools",
        prw_dev::standing::Stage::Fix,
        NOW - 70 * 60,
    );
    standing.pid = 101;
    standing.at = NOW;
    s.standings.insert("standing-tools.json".into(), standing);
    let silent = Look::of(&lane, &s, &mut |_| String::new(), &mut |path| {
        (path == format!("{answer}.live")).then_some((NOW - 65 * 60) * 1000)
    });
    let stuck = silent.stuck_in(&lane).expect("silent fix session is stuck");
    assert_eq!(stuck.stage, "Fix");
    assert_eq!(stuck.id, format!("101 {}", NOW - 70 * 60));
    assert_eq!(silent.life_of(&stuck), Some(at(NOW - 65 * 60)));

    let active = Look::of(&lane, &s, &mut |_| String::new(), &mut |path| {
        (path == format!("{answer}.live")).then_some((NOW - 2 * 60) * 1000)
    });
    assert_eq!(active.stuck_in(&lane), None);
}

#[test]
fn plan_and_review_sessions_are_tracked_by_their_own_start_and_live_mtime() {
    let lane = Lane::of("runner").unwrap();
    for (label, stage, expected_stage) in [
        ("plan", prw_dev::standing::Stage::Plan, "Plan"),
        ("review", prw_dev::standing::Stage::Review, "Review"),
    ] {
        let answer = format!("/t/s/{label}-1.txt");
        let log = vec![ago(1, "start: Other item")];
        let table = vec![
            proc("100", "1", 120, "zsh"),
            proc(
                "101",
                "100",
                50,
                &format!("/t/board-window/target/release/prw-dev run live {answer} {label}"),
            ),
        ];
        let mut s = seen(&lane, log, table);
        let mut standing = Standing::new("queue", "queue", stage, NOW - 50 * 60);
        standing.pid = 101;
        standing.at = NOW;
        s.standings.insert("standing-queue.json".into(), standing);
        let k = Look::of(&lane, &s, &mut |_| String::new(), &mut |_| None);
        let stuck = k.stuck_in(&lane).expect("silent session is stuck");
        assert_eq!(stuck.stage, expected_stage);
        assert_eq!(k.life_of(&stuck), None);
    }
}
