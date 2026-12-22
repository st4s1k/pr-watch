use crate::common;
use common::{at, commit_files, item_of, tag_head, Lanes, Suite, LOOPS};
use prw_dev::reader::jobs::walk;
use prw_dev::reader::models::ModelRow;
use prw_dev::reader::procs::{ps_lines, Proc};
use prw_dev::reader::sessions::{self, Dirs};
use prw_dev::reader::shipping::StageState::{Held, Running, Waits};
use prw_dev::reader::stages::StageName;
use prw_dev::reader::Kept;
use prw_dev::ship::macwait::MacWait;
use serde_json::json;

const CHANGELOG: &str = "# Changelog\n\n## Unreleased\n\n**Fixed** a thing.\n\n## v1.2.3\n";

fn the_item(w: &Lanes, changelog: &str) -> String {
    let sha = commit_files(
        &w.t,
        "The item. More words",
        &[("a.txt", "x"), ("CHANGELOG.md", changelog)],
    );
    tag_head(&w.t, "v1.2.3");
    w.t.item(
        "app",
        "the-item",
        json!({"title": "The item.", "size": "M", "kind": "bug"}),
    );
    sha
}

fn words(
    s: &prw_dev::reader::stages::Stage,
) -> (prw_dev::reader::shipping::StageState, &str, &str, &str) {
    (
        s.state,
        s.value.as_str(),
        s.unit.as_str(),
        s.detail.as_str(),
    )
}

fn stage(f: &prw_dev::reader::flight::Flight, name: StageName) -> prw_dev::reader::stages::Stage {
    f.stages.iter().find(|s| s.name == name).unwrap().clone()
}

#[test]
fn a_suite_is_found_by_the_folder_it_works_in() {
    let w = Lanes::new("suites", LOOPS);
    let (mine, other) = (
        Suite::start(&w.test, "/bin/bash tests/run.sh", 90),
        Suite::start(&w.t.path().join("elsewhere"), "/bin/bash tests/run.sh", 90),
    );
    let launchd = Proc {
        pid: "1".into(),
        ppid: "0".into(),
        secs: 5,
        command: "/sbin/launchd".into(),
    };
    let table = vec![mine.1.clone(), other.1.clone(), launchd.clone()];
    let found = prw_dev::reader::procs::suites_in(&table, &w.test).unwrap();
    assert_eq!(
        found,
        std::slice::from_ref(&mine.1),
        "the one that works in the test checkout, not the build session's own run elsewhere"
    );
    assert_eq!(
        prw_dev::reader::procs::suites_in(&[launchd], &w.test).unwrap(),
        [],
        "none run: no lsof call"
    );
}

#[test]
fn an_item_checked_by_its_own_full_suite_or_a_rerun_shows_that_in_its_check() {
    let mut w = Lanes::new("ownsuite", LOOPS);
    std::fs::create_dir_all(&w.test).unwrap();
    let git = |args: &[&str]| common::git(&w.test, &common::ago(0), args);
    git(&["init", "-q"]);
    std::fs::write(w.test.join("a.txt"), "x").unwrap();
    git(&["add", "a.txt"]);
    git(&["commit", "-q", "-m", "The tested item. More words"]);
    let sha = git(&["rev-parse", "--short", "HEAD"]);
    let log = [
        "10:00 start: The tested item.",
        "10:10   the last suite: Ran 100 tests in 120.0s",
    ];
    let suite = Suite::start(&w.test, "/bin/bash tests/run.sh", 60);
    w.table = ps_lines(LOOPS);
    w.table.push(suite.1.clone());
    let f = item_of(&w.flights(&log), "queue");
    assert_eq!(f.commit, sha);
    assert_eq!(
        words(&stage(&f, StageName::Check)),
        (Running, "1", "of ~4 min", "the full suite · ends 10:32")
    );
    drop(suite);
    let item = the_item(&w, CHANGELOG);
    let rerun = Suite::start(&w.test, "/bin/bash tests/run.sh test_a.B.c test_a.B.d", 125);
    w.table = ps_lines(&format!(
        "{LOOPS}  210   200     0:10 /x/board-window/target/release/prw-dev run ship {item}\n"
    ));
    w.table.push(rerun.1.clone());
    let parsed = format!("10:29   {} parses", &item[..7]);
    let f = item_of(&w.flights(&[parsed.as_str()]), "queue");
    assert_eq!(
        words(&stage(&f, StageName::Check)),
        (Running, "2", "min", "rerunning 2 tests alone")
    );
}

fn quiet_build(w: &Lanes, live: Option<&str>) -> (prw_dev::reader::sessions::Sessions, Vec<Proc>) {
    let name = "20261030-050000-build.txt";
    let answer = w.t.path().join("sessions").join(name);
    w.t.file(&format!("sessions/{name}.pid"), "103\n");
    let _ = std::fs::remove_file(format!("{}.live", answer.display()));
    if let Some(lines) = live {
        w.t.file(&format!("sessions/{name}.live"), lines);
    }
    let table = ps_lines(&format!(
        "{LOOPS}  101   200  5:30:00 bash\n  102   101  5:30:00 /t/board-window/target/release/prw-dev run live {} build\n  103   101  5:30:00 claude -p go\n",
        answer.display()
    ));
    let models = [ModelRow {
        alias: "sonnet".into(),
        version: "Sonnet 5.5".into(),
        line: String::new(),
    }];
    let dirs = Dirs::of(w.t.path(), &w.t.path().parent().unwrap().join("claude"));
    (
        sessions::read_in(
            &mut Kept::default(),
            &dirs,
            &Ok(table.clone()),
            &[],
            &models,
            w.now,
        ),
        table,
    )
}

#[test]
fn a_steps_time_in_the_session_file_keeps_a_quiet_build_from_looking_stuck() {
    let mut w = Lanes::new("livesteps", LOOPS);
    the_item(&w, CHANGELOG);
    let mut s = prw_dev::standing::Standing::new(
        "queue",
        "queue",
        prw_dev::standing::Stage::Build,
        at("2026-10-30 05:00").as_second(),
    );
    s.item = "The item.".into();
    s.pid = 200;
    s.write(&w.t.path().join("state/standing-queue.json"))
        .unwrap();
    let log = ["05:00 start: The item."];
    let build = |w: &mut Lanes, live: Option<&str>| {
        (w.sessions, w.table) = quiet_build(w, live);
        let step = w.sessions.runner.first().map(|s| s.step.clone());
        (
            stage(&item_of(&w.flights(&log), "queue"), StageName::Build),
            step,
        )
    };
    let (alive, step) = build(
        &mut w,
        Some("05:00 run    start\n10:25 edit   board-window/src/lib.rs\n"),
    );
    assert_eq!(
        (alive.state, alive.stuck, step.as_deref()),
        (Running, false, Some("10:25")),
        "the newest line that starts with a time"
    );
    let (quiet, step) = build(
        &mut w,
        Some("05:00 run    start\n05:01 edit   board-window/src/lib.rs\nnot a step\n"),
    );
    assert_eq!(
        (quiet.stuck, quiet.value.as_str(), step.as_deref()),
        (true, "stuck", Some("05:01"))
    );
    let (odd, step) = build(
        &mut w,
        Some("05:01 edit   board-window/src/lib.rs\n75:10 junk\n"),
    );
    assert_eq!((odd.stuck, step.as_deref()), (true, Some("75:10")));
    let (none, step) = build(&mut w, None);
    assert_eq!((none.stuck, step.as_deref()), (true, Some("")));
}

#[test]
fn the_suite_the_job_runs_shows_what_it_failed_so_far_and_its_rerun_what_it_runs_again() {
    let w = Lanes::new("livejob", LOOPS);
    std::fs::create_dir_all(&w.test).unwrap();
    let git = |args: &[&str]| common::git(&w.test, &common::ago(0), args);
    git(&["init", "-q"]);
    std::fs::write(w.test.join("a.txt"), "x").unwrap();
    git(&["add", "a.txt"]);
    git(&["commit", "-q", "-m", "The tested item"]);
    let sha = git(&["rev-parse", "--short", "HEAD"]);
    let root = format!("{}/", w.test.display());
    let d = "-".repeat(70);
    let log = format!(
        "{d}\nFAIL: test_x (tests.test_app.Built)\n{d}\nTraceback (most recent call last):\n  File \"{root}tests/test_app.py\", line 12, in test_x\nAssertionError: 1 != 2\n\n{d}\nERROR: test_y (tests.test_app.Built)\n{d}\nTraceback (most recent call last):\n  File \"{root}tests/test_app.py\", line 20, in test_y\nKeyError: 'k'\n"
    );
    std::fs::create_dir_all(w.t.path().join("sessions")).unwrap();
    std::fs::write(
        w.t.path().join("sessions").join(format!("suite-{sha}.log")),
        log,
    )
    .unwrap();
    let job = Proc {
        pid: "400".into(),
        ppid: "1".into(),
        secs: 600,
        command: "/x/board-window/target/release/prw-dev run tests".into(),
    };
    let under = |s: &Suite| Proc {
        ppid: "400".into(),
        ..s.1.clone()
    };
    let full = Suite::start(&w.test, "/bin/bash tests/run.sh", 300);
    let started =
        ["2026-10-30 09:00 tests v1.2.3: the full suite, the night's run, beside the builds"];
    let lines = |l: &[&str]| {
        l.iter()
            .map(std::string::ToString::to_string)
            .collect::<Vec<_>>()
    };
    let tools = w.t.path();
    let got = prw_dev::reader::testsjob::live(
        tools,
        &w.test,
        &[job.clone(), under(&full)],
        &walk(&lines(&started)).runs,
    )
    .unwrap();
    assert_eq!(got, (2, None));
    assert_eq!(
        prw_dev::reader::testsjob::live(
            tools,
            &w.test,
            &[job.clone(), full.1.clone()],
            &walk(&lines(&started)).runs
        )
        .unwrap(),
        (0, None)
    );
    let rerun = Suite::start(
        &w.test,
        "/bin/bash tests/run.sh test_app.Built.test_x test_app.Built.test_y",
        30,
    );
    let mut said = lines(&started);
    said.push(
        "2026-10-30 09:30   suite abc1234 (30 min): failed test_app.Built - rerunning 2 alone"
            .into(),
    );
    assert_eq!(
        prw_dev::reader::testsjob::live(
            tools,
            &w.test,
            &[job.clone(), under(&rerun)],
            &walk(&said).runs
        )
        .unwrap(),
        (0, Some(2))
    );
    assert_eq!(
        prw_dev::reader::testsjob::live(tools, &w.test, &[job], &walk(&said).runs).unwrap(),
        (0, None),
        "no suite runs: none"
    );
}

fn secs(stamp: &str) -> f64 {
    num_traits::ToPrimitive::to_f64(&at(stamp).as_second()).unwrap()
}

const HELD_LOG: [&str; 4] = [
    "12:23 start: The accounts item.",
    "14:02   build session: READY abc1234",
    "14:06   review session: READY 2 finds",
    "14:06   holds: accounts-197 waits for the Mac since 14:02",
];

fn waiting_lane(name: &str) -> Lanes {
    let mut w = Lanes::new(name, LOOPS);
    w.now = at("2026-10-30 14:30");
    w.mac = vec![MacWait {
        pid: 4242,
        since: Some(secs("2026-10-30 14:02")),
        folder: "/w/accounts-197".into(),
        key: Some("accounts-197".into()),
    }];
    w
}

#[test]
fn a_held_item_stays_in_flight() {
    let w = waiting_lane("held-item");
    let runners = w.runners(&HELD_LOG);
    let queue = runners.iter().find(|(k, _)| *k == "queue").unwrap();
    assert_eq!(
        queue.1.as_ref().unwrap().mac_held,
        "accounts-197 uses the Mac since 14:02"
    );
    let f = item_of(&w.flights(&HELD_LOG), "queue");
    assert_eq!(f.item, "The accounts item");
    let build = f
        .stages
        .iter()
        .find(|s| s.name == StageName::Build)
        .unwrap();
    assert_eq!(build.state, Held);
    assert_eq!(build.detail, "fix of 2 review finds, waits for the Mac");
    assert!(!build.stuck);
}

const PIPELINED_LOG: [&str; 6] = [
    "12:23 start: The earlier item.",
    "12:40   build session: READY abc1234",
    "13:02 start: The accounts item (while the item before is tested)",
    "13:28   pushed 8e997be to main",
    "14:02   build session: READY abc1234",
    "14:06   review session: READY 2 finds",
];

#[test]
fn the_earlier_items_push_does_not_end_a_pipelined_start() {
    let w = waiting_lane("held-pipelined");
    let mut log = PIPELINED_LOG.to_vec();
    log.push("14:06   holds: accounts-197 waits for the Mac since 14:02");
    let f = item_of(&w.flights(&log), "queue");
    assert_eq!(f.item, "The accounts item");
    let build = f
        .stages
        .iter()
        .find(|s| s.name == StageName::Build)
        .unwrap();
    assert_eq!(build.state, Held);
    assert_eq!(build.detail, "fix of 2 review finds, waits for the Mac");
}

#[test]
fn a_second_push_ends_a_pipelined_item() {
    let w = waiting_lane("held-second-push");
    let mut log = w.log(&PIPELINED_LOG);
    assert!(prw_dev::reader::building::held_item(&log).is_some());
    log.push("2026-10-30 14:30   pushed f90082f to main".into());
    assert!(prw_dev::reader::building::held_item(&log).is_none());
}

#[test]
fn the_next_step_follows_the_last_session() {
    let w = waiting_lane("held-next");
    for (session, next) in [
        ("14:06   build session: READY abc1234", "review"),
        ("14:06   fix session: READY abc1234", "review"),
        ("14:06   plan session: READY", "build"),
        ("14:06   review session: READY 0 finds", "next step"),
    ] {
        let after_build = [
            "12:23 start: The accounts item.",
            "14:02   build session: READY abc1234",
        ];
        let before = if session.contains("plan session") {
            &after_build[..1]
        } else {
            &after_build[..]
        };
        let mut log = before.to_vec();
        log.extend([
            session,
            "14:07   holds: accounts-197 waits for the Mac since 14:02",
        ]);
        let f = item_of(&w.flights(&log), "queue");
        let build = f
            .stages
            .iter()
            .find(|s| s.name == StageName::Build)
            .unwrap();
        assert_eq!(
            build.detail,
            format!("{next}, waits for the Mac"),
            "{session}"
        );
    }
}

#[test]
fn a_wait_that_ended_leaves_no_hold() {
    let w = waiting_lane("held-ended");
    let mut log = HELD_LOG.to_vec();
    log.extend([
        "14:20   goes on: no ticket waits",
        "14:25   pushed abc1234 to main",
    ]);
    let runners = w.runners(&log);
    let queue = runners.iter().find(|(k, _)| *k == "queue").unwrap();
    assert_eq!(queue.1.as_ref().unwrap().mac_held, "");
    let flights = w.flights(&log);
    let held = flights.iter().any(|(_, f)| {
        matches!(f, Ok(prw_dev::reader::flight::InFlight::Item(f)) if f.stages.iter().any(|s| s.state == Held))
    });
    assert!(!held);
}

#[test]
fn a_failed_mac_wait_read_reads_as_today() {
    let mut w = waiting_lane("held-failed");
    w.mac = vec![];
    let runners = w.runners(&HELD_LOG);
    let queue = runners.iter().find(|(k, _)| *k == "queue").unwrap();
    assert_eq!(queue.1.as_ref().unwrap().mac_held, "");
    let flights = w.flights(&HELD_LOG);
    let held = flights.iter().any(|(_, f)| {
        matches!(f, Ok(prw_dev::reader::flight::InFlight::Item(f)) if f.stages.iter().any(|s| s.state == Held))
    });
    assert!(!held);
    let bad: Result<Vec<MacWait>, prw_dev::Error> =
        Err(prw_dev::Error::Waits("prw is not found".into()));
    assert_eq!(
        prw_dev::reader::moment::mac_unread(&bad).as_deref(),
        Some("mac-waits: prw is not found: the runners go on as before")
    );
    assert_eq!(prw_dev::reader::moment::mac_unread(&Ok(vec![])), None);
}

#[test]
fn held_words_name_who_uses_the_mac() {
    let wait = |key: &str, since: &str| MacWait {
        pid: 1,
        since: Some(secs(since)),
        folder: String::new(),
        key: Some(key.into()),
    };
    let one = [wait("accounts-197", "2026-10-30 14:02")];
    assert_eq!(
        MacWait::held_words(&one),
        "accounts-197 uses the Mac since 14:02"
    );
    let two = [
        wait("a-1", "2026-10-30 14:09"),
        wait("b-2", "2026-10-30 14:02"),
    ];
    assert_eq!(
        MacWait::held_words(&two),
        "a-1, b-2 use the Mac since 14:02"
    );
}

fn rebased(name: &str, lines: &[&str]) -> (Lanes, String, String, Vec<String>) {
    let mut w = Lanes::new(name, LOOPS);
    w.now = at("2026-10-30 16:30");
    let old = commit_files(&w.t, "The item. More words", &[("a.txt", "1")]);
    let new = commit_files(&w.t, "The item. More words", &[("a.txt", "2")]);
    let (old, new) = (old[..7].to_string(), new[..7].to_string());
    let said: Vec<String> = lines
        .iter()
        .map(|l| l.replace("{old}", &old).replace("{new}", &new))
        .collect();
    (w, old, new, said)
}

const REBASED: [&str; 5] = [
    "14:20 start: The item.",
    "14:54   {old} parses",
    "15:32   {old} clashes with main",
    "15:38   {old} replayed over main: {new}",
    "15:49   {new} runs cargo (fmt, clippy)",
];

fn flights_of(w: &Lanes, said: &[String]) -> common::Flights {
    w.flights(&said.iter().map(String::as_str).collect::<Vec<_>>())
}

#[test]
fn a_rebase_moves_the_check() {
    let (w, old, new, said) = rebased("rebase-moves", &REBASED);
    let f = item_of(&flights_of(&w, &said), "queue");
    assert_eq!(f.commit, new);
    assert!(f
        .check_logs
        .iter()
        .any(|(_, file)| file == &format!("sessions/cargo-{new}.log")));
    assert!(f.check_logs.iter().all(|(_, file)| !file.contains(&old)));
    let log = w.log(&said.iter().map(String::as_str).collect::<Vec<_>>());
    let ship = prw_dev::reader::shipping::read(
        &mut Kept::default(),
        w.t.path().parent().unwrap(),
        &log,
        None,
        None,
        true,
        w.now,
    )
    .unwrap()
    .unwrap();
    assert_eq!(ship.commit, new);
    assert!(ship.checked.contains(&format!("{new} runs cargo")));
    assert!(ship.checked.contains("15:49"));
}

#[test]
fn a_rebase_with_no_check_yet_waits() {
    let (w, old, new, said) = rebased("rebase-waits", &REBASED[..4]);
    let f = item_of(&flights_of(&w, &said), "queue");
    assert_eq!(f.commit, new);
    assert_ne!(f.commit, old);
    let check = f
        .stages
        .iter()
        .find(|s| s.name == StageName::Check)
        .unwrap();
    assert_eq!(check.state, Waits);
}
