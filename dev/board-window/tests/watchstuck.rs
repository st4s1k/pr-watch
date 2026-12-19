use crate::watchkit;
use jiff::Timestamp;
use prw_dev::reader::hang::Note;
use prw_dev::reader::procs::Proc;
use prw_dev::standing::{CheckKind, Stage, Standing, WaitWhy};
use prw_dev::watchdog::lane::Lane;
use prw_dev::watchdog::look::Look;
use prw_dev::watchdog::seen::Seen;
use prw_dev::watchdog::stuck::Stuck;
use std::collections::{BTreeMap, HashMap, HashSet};
use watchkit::{ago, at, proc, NOW};

struct Case {
    log: Vec<String>,
    own: Vec<(&'static str, Vec<String>)>,
    procs: Vec<Proc>,
    asleep: Vec<Note>,
    standing: Option<Standing>,
    ship_standing: Option<Standing>,
}

fn case(log: &[String], procs: Vec<Proc>) -> Case {
    Case {
        own: Lane::lines_by_key(log),
        log: log.to_vec(),
        procs,
        asleep: vec![],
        standing: None,
        ship_standing: None,
    }
}

fn worker_s(lane: &str, stage: Stage, mins: i64, pid: i32) -> Standing {
    let mut s = Standing::new(lane, lane, stage, mins_ago(mins).as_second());
    s.pid = pid;
    s.at = NOW;
    s
}

fn ship_s(lane: &str, stage: Stage, mins: i64, pid: i32) -> Standing {
    worker_s(lane, stage, mins, pid)
}

fn look<'a>(c: &'a Case, key: &str) -> Look<'a> {
    Look {
        lines: Lane::lines_of(&c.own, key),
        log: &c.log,
        now: at(NOW),
        table: &c.procs,
        tree: c.procs.iter().map(|p| p.pid.clone()).collect(),
        lock: "",
        steps: HashMap::new(),
        report: None,
        asleep: &c.asleep,
        yields: false,
        held_at: None,
        born: None,
        waited_at: None,
        net_down: false,
        net_at: None,
        standing: c.standing.as_ref(),
        ship_standing: c.ship_standing.as_ref(),
    }
}

fn mins_ago(minutes: i64) -> Timestamp {
    at(NOW - minutes * 60)
}

fn steps(label: &str, minutes: i64) -> HashMap<String, Option<Timestamp>> {
    HashMap::from([(label.to_string(), Some(mins_ago(minutes)))])
}

fn stage(lane_key: &str, k: &Look) -> Option<&'static str> {
    k.stuck_in(&Lane::of(lane_key).unwrap()).map(|s| s.stage)
}

fn ships() -> Vec<String> {
    vec![
        ago(600, "start: Old."),
        ago(590, "  build session: READY d0828dd1 Old."),
        ago(590, "  d0828dd parses"),
        ago(589, "  pushed d0828dd to main"),
        ago(586, "  released v1.80.0"),
        ago(250, "start: New."),
        ago(241, "  build session: READY 3cf1224abc New."),
    ]
}

fn with(mut lines: Vec<String>, more: &[String]) -> Vec<String> {
    lines.extend(more.iter().cloned());
    lines
}

fn ship(minutes: u64) -> Vec<Proc> {
    vec![
        proc(
            "101",
            "100",
            600,
            "/t/board-window/target/release/prw-dev run loop",
        ),
        proc(
            "102",
            "101",
            minutes,
            "/t/board-window/target/release/prw-dev run ship 3cf1224abc /x/a",
        ),
    ]
}

#[test]
fn the_first_release_that_failed_from_the_line_given_on() {
    let lines = vec![
        ago(5, "  release v1.2.3 failed (see a)"),
        ago(4, "  released v1.2.4"),
        ago(3, "  release v1.2.5 failed (see b)"),
    ];
    assert_eq!(
        Look::release_in(&lines, 0),
        Some((0, lines[0].clone(), "v1.2.3".to_string()))
    );
    assert_eq!(
        Look::release_in(&lines, 1).map(|found| found.2),
        Some("v1.2.5".to_string())
    );
    assert_eq!(Look::release_in(&lines, 3), None);
}

#[test]
fn a_ship_whose_check_runs_4_h_with_no_line_is_stuck_and_one_at_5_min_or_with_a_line_a_minute_ago_is_not(
) {
    let mut hung = case(&ships(), ship(240));
    hung.ship_standing = Some(ship_s("queue", Stage::Check, 240, 102));
    let found = look(&hung, "runner").stuck_in(&Lane::of("runner").unwrap());
    assert_eq!(
        found,
        Some(Stuck {
            stage: "Check",
            since: mins_ago(240),
            usual: 0.0,
            sha: "3cf1224abc".into(),
            id: format!("102 3cf1224abc {}", mins_ago(240).as_second()),
            step: None
        })
    );
    let mut fresh = case(&ships(), ship(5));
    fresh.ship_standing = Some(ship_s("queue", Stage::Check, 5, 102));
    assert_eq!(stage("runner", &look(&fresh, "runner")), None);
    let mut active = case(&with(ships(), &[ago(1, "start: Next.")]), ship(240));
    active.ship_standing = Some(ship_s("queue", Stage::Check, 240, 102));
    assert_eq!(stage("runner", &look(&active, "runner")), None);
}

#[test]
fn a_release_within_its_usual_time_is_not_stuck_one_far_past_it_is_and_a_push_waiting_for_github_never_is(
) {
    let mut pushed = case(
        &with(
            ships(),
            &[
                ago(9, "  3cf1224 parses"),
                ago(8, "  pushed 3cf1224 to main"),
            ],
        ),
        ship(10),
    );
    pushed.ship_standing = Some(ship_s("queue", Stage::Release, 8, 102));
    assert_eq!(stage("runner", &look(&pushed, "runner")), None);
    let mut late = case(
        &with(
            ships(),
            &[
                ago(39, "  3cf1224 parses"),
                ago(38, "  pushed 3cf1224 to main"),
            ],
        ),
        ship(40),
    );
    late.ship_standing = Some(ship_s("queue", Stage::Release, 38, 102));
    assert_eq!(stage("runner", &look(&late, "runner")), Some("Release"));
    let mut waits = case(&ships(), ship(60));
    let mut s_retry = ship_s("queue", Stage::Push, 58, 102);
    s_retry.set_wait(WaitWhy::PushRetry, None, mins_ago(58).as_second());
    waits.ship_standing = Some(s_retry);
    assert_eq!(stage("runner", &look(&waits, "runner")), None);
    let mut s_lock = ship_s("queue", Stage::Release, 38, 102);
    s_lock.set_wait(WaitWhy::Lock, None, mins_ago(38).as_second());
    late.ship_standing = Some(s_lock);
    assert_eq!(
        stage("runner", &look(&late, "runner")),
        None,
        "the other's turn"
    );
}

#[test]
fn a_fix_session_after_a_failed_check_is_stuck_past_its_usual_time_not_while_the_sessions_are_held()
{
    let mut fixing = case(
        &with(ships(), &[ago(120, "  3cf1224 does not parse: a.py")]),
        ship(121),
    );
    fixing.ship_standing = Some(ship_s("queue", Stage::Fix, 120, 102));
    assert_eq!(
        look(&fixing, "runner")
            .stuck_in(&Lane::of("runner").unwrap())
            .map(|s| s.usual),
        Some(20.0)
    );
    let mut paused = ship_s("queue", Stage::Fix, 120, 102);
    paused.set_wait(WaitWhy::Paused, None, mins_ago(10).as_second());
    fixing.ship_standing = Some(paused);
    assert_eq!(stage("runner", &look(&fixing, "runner")), None);
}

#[test]
fn the_next_fix_session_after_one_that_did_not_finish_is_a_session_too_its_steps_its_signs_of_life()
{
    let again = with(
        ships(),
        &[
            ago(120, "  3cf1224 does not parse: a.py"),
            ago(60, "  fix session: no result line (see /x/a)"),
            ago(
                60,
                "  the fix session did not finish: one more, on Opus, high",
            ),
        ],
    );
    let mut fixing = case(&again, ship(121));
    fixing.ship_standing = Some(ship_s("queue", Stage::Fix, 60, 102));
    assert_eq!(
        look(&fixing, "runner")
            .stuck_in(&Lane::of("runner").unwrap())
            .map(|s| s.usual),
        Some(20.0),
        "a fix session's time, not a check's"
    );
    assert_eq!(
        stage(
            "runner",
            &Look {
                steps: steps("fix", 1),
                ..look(&fixing, "runner")
            }
        ),
        None
    );
    let mut paused = ship_s("queue", Stage::Fix, 60, 102);
    paused.set_wait(WaitWhy::Paused, None, mins_ago(10).as_second());
    fixing.ship_standing = Some(paused);
    assert_eq!(stage("runner", &look(&fixing, "runner")), None);
}

#[test]
fn a_ship_stuck_is_known_by_its_process_though_ps_says_a_second_more_at_each_look_and_the_next_ship_is_another(
) {
    let id = |procs: Vec<Proc>, pid: i32| {
        let mut c = case(&ships(), procs);
        c.ship_standing = Some(ship_s("queue", Stage::Check, 240, pid));
        look(&c, "runner")
            .stuck_in(&Lane::of("runner").unwrap())
            .map(|s| s.id)
    };
    let mut second = ship(240);
    second[1].secs += 1;
    let mut next = ship(240);
    next[1].pid = "105".into();
    let since = mins_ago(240).as_second();
    assert_eq!(
        [id(ship(240), 102), id(second, 102), id(next, 105)].map(Option::unwrap),
        [
            format!("102 3cf1224abc {since}"),
            format!("102 3cf1224abc {since}"),
            format!("105 3cf1224abc {since}")
        ]
    );
}

#[test]
fn a_later_stage_keeps_its_lines_time_in_its_name_though_the_ship_began_in_that_same_minute() {
    let cargo = with(ships(), &[ago(240, "  3cf1224 runs cargo")]);
    let id = |procs: Vec<Proc>| {
        let mut c = case(&cargo, procs);
        let mut s = ship_s("queue", Stage::Check, 240, 102);
        s.set_check(CheckKind::Cargo, mins_ago(240).as_second());
        c.ship_standing = Some(s);
        look(&c, "runner")
            .stuck_in(&Lane::of("runner").unwrap())
            .map(|s| s.id)
            .unwrap()
    };
    let mut second = ship(240);
    second[1].secs += 1;
    let named = format!("102 3cf1224abc {}", mins_ago(240).as_second());
    assert_eq!(
        [id(ship(240)), id(second)],
        [named.clone(), named],
        "one hang, one name: one doctor"
    );
}

#[test]
fn the_bug_runners_ship_is_its_own_lanes_its_tag_taken_off() {
    let bugs: Vec<String> = ships()
        .iter()
        .map(|l| format!("{}[bugs] {}", &l[..17], &l[17..]))
        .collect();
    let mut c = case(&bugs, ship(240));
    c.ship_standing = Some(ship_s("bugs", Stage::Check, 240, 102));
    assert_eq!(stage("runner", &look(&c, "bugs")), Some("Check"));
    assert_eq!(
        look(&c, "runner")
            .stuck_in(&Lane::of("runner").unwrap())
            .map(|s| s.usual),
        Some(1.0),
        "no checks of its own"
    );
}

#[test]
fn a_build_past_three_times_its_usual_time_is_stuck_beside_a_ship_that_waits_for_github_too_and_not_while_held(
) {
    let build = vec![
        proc(
            "101",
            "100",
            200,
            "/t/board-window/target/release/prw-dev run loop",
        ),
        proc(
            "102",
            "101",
            120,
            "/t/board-window/target/release/prw-dev run live /t/s/1-build.txt build",
        ),
        proc("103", "101", 120, "claude -p # Who does what"),
    ];
    let lines = vec![
        ago(400, "start: A."),
        ago(390, "  build session: READY abc1234 A."),
        ago(120, "start: B."),
    ];
    let mut c = case(&lines, build.clone());
    c.standing = Some(worker_s("queue", Stage::Build, 120, 101));
    assert_eq!(stage("runner", &look(&c, "runner")), Some("Build"));
    let mut paused = worker_s("queue", Stage::Build, 120, 101);
    paused.set_wait(WaitWhy::Paused, None, mins_ago(10).as_second());
    c.standing = Some(paused);
    assert_eq!(stage("runner", &look(&c, "runner")), None);
    let mut idle = case(&lines, build[..1].to_vec());
    idle.standing = Some(worker_s("queue", Stage::Idle, 120, 101));
    assert_eq!(
        stage("runner", &look(&idle, "runner")),
        None,
        "no build session runs"
    );
    let waits = vec![
        lines[0].clone(),
        lines[1].clone(),
        ago(119, "  abc1234 parses"),
        ago(118, "  push failed (GitHub not reachable?): x"),
        lines[2].clone(),
    ];
    let both = with_procs(
        build,
        proc(
            "104",
            "101",
            120,
            "/t/board-window/target/release/prw-dev run ship abc1234def /x/a",
        ),
    );
    let mut c_both = case(&waits, both);
    c_both.standing = Some(worker_s("queue", Stage::Build, 120, 101));
    let mut ship_wait = ship_s("queue", Stage::Push, 118, 104);
    ship_wait.set_wait(WaitWhy::PushRetry, None, mins_ago(118).as_second());
    c_both.ship_standing = Some(ship_wait);
    assert_eq!(stage("runner", &look(&c_both, "runner")), Some("Build"));
}

fn with_procs(mut procs: Vec<Proc>, one: Proc) -> Vec<Proc> {
    procs.push(one);
    procs
}

fn suite(took: u32, minutes: i64) -> Vec<String> {
    vec![
        ago(400, "tests v1.79.0: the full suite, beside the builds"),
        ago(
            385,
            &format!("  suite abc1234: ALL CHECKS PASSED · {took} min"),
        ),
        ago(384, "tests v1.79.0: passed"),
        ago(minutes, "tests v1.80.0: the full suite, beside the builds"),
    ]
}

#[test]
fn the_tests_job_the_errors_triage_and_the_health_check_stuck() {
    let mut running_tests = case(&suite(45, 200), vec![]);
    running_tests.standing = Some(worker_s("tests", Stage::Suite, 200, 0));
    assert_eq!(
        stage("tests", &look(&running_tests, "tests")),
        Some("suite")
    );
    let mut idle_tests = case(&suite(45, 200)[..3], vec![]);
    idle_tests.standing = Some(worker_s("tests", Stage::Idle, 200, 0));
    assert_eq!(stage("tests", &look(&idle_tests, "tests")), None);
    let triage = vec![ago(60, "errors: 2 new: a, b")];
    let mut running_triage = case(&triage, vec![]);
    running_triage.standing = Some(worker_s("errors", Stage::Triage, 60, 0));
    assert_eq!(
        stage("errors", &look(&running_triage, "errors")),
        Some("triage")
    );
    let mut done_triage = case(
        &with(triage, &[ago(50, "errors:   triage session: READY")]),
        vec![],
    );
    done_triage.standing = Some(worker_s("errors", Stage::Idle, 50, 0));
    assert_eq!(stage("errors", &look(&done_triage, "errors")), None);
    let health = |minutes: u64| {
        vec![
            proc(
                "101",
                "100",
                600,
                "/t/board-window/target/release/prw-dev run health-loop",
            ),
            proc(
                "102",
                "101",
                minutes,
                "/t/board-window/target/release/prw-dev run health-check",
            ),
        ]
    };
    let mut h_stuck = case(&[], health(11));
    h_stuck.standing = Some(worker_s("health", Stage::HealthCheck, 11, 102));
    assert_eq!(
        stage("health", &look(&h_stuck, "health")),
        Some("health check")
    );
    let mut h_ok = case(&[], health(1));
    h_ok.standing = Some(worker_s("health", Stage::HealthCheck, 1, 102));
    assert_eq!(stage("health", &look(&h_ok, "health")), None);
    let mut h_idle = case(&[], health(11)[..1].to_vec());
    h_idle.standing = Some(worker_s("health", Stage::Idle, 11, 101));
    assert_eq!(
        stage("health", &look(&h_idle, "health")),
        None,
        "between two checks"
    );
}

#[test]
fn a_suite_past_its_usual_time_whose_suite_log_grew_a_minute_ago_is_not_stuck_and_one_whose_log_stopped_is(
) {
    let procs = vec![proc(
        "101",
        "100",
        3600,
        "/t/dev/board-window/target/release/prw-dev run tests",
    )];
    assert_eq!(
        Look::life_files(&procs, &HashSet::from(["101".to_string()])),
        ["/t/dev/sessions/suite-*.log"]
    );
    let mut c = case(&suite(15, 60), procs);
    c.standing = Some(worker_s("tests", Stage::Suite, 60, 101));
    assert_eq!(
        stage(
            "tests",
            &Look {
                report: Some(mins_ago(1)),
                ..look(&c, "tests")
            }
        ),
        None
    );
    assert_eq!(
        stage(
            "tests",
            &Look {
                report: Some(mins_ago(50)),
                ..look(&c, "tests")
            }
        ),
        Some("suite")
    );
}

#[test]
fn a_suite_52_min_old_with_48_min_of_sleep_is_not_stuck_and_the_same_suite_with_no_sleep_is() {
    let mut c = case(&suite(15, 52), vec![]);
    c.standing = Some(worker_s("tests", Stage::Suite, 52, 0));
    assert_eq!(stage("tests", &look(&c, "tests")), Some("suite"));
    c.asleep = vec![
        Note {
            at: NOW - 53 * 60,
            slept: 600,
        },
        Note {
            at: NOW - 49 * 60,
            slept: 600,
        },
        Note {
            at: NOW,
            slept: 600 + 48 * 60,
        },
    ];
    assert_eq!(stage("tests", &look(&c, "tests")), None);
    c.asleep = vec![
        Note {
            at: NOW - 400 * 60,
            slept: 600,
        },
        Note {
            at: NOW - 53 * 60,
            slept: 600 + 300 * 60,
        },
        Note {
            at: NOW,
            slept: 600 + 300 * 60,
        },
    ];
    assert_eq!(
        stage("tests", &look(&c, "tests")),
        Some("suite"),
        "it slept before the suite"
    );
}

fn seen(log: &[String], table: Vec<Proc>, tmux: &str) -> Seen {
    Seen {
        own: Lane::lines_by_key(log),
        log: log.to_vec(),
        panes: vec![(tmux.to_string(), table[0].pid.clone())],
        table,
        held: false,
        now: at(NOW),
        pid: String::new(),
        train_pid: String::new(),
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

fn written(s: &Seen, key: &str, path: &str, minutes: i64) -> Option<&'static str> {
    let k = Look::of(
        &Lane::of(key).unwrap(),
        s,
        &mut |_| String::new(),
        &mut |p| (p == path).then_some((NOW - minutes * 60) * 1000),
    );
    k.stuck_in(&Lane::of(key).unwrap()).map(|found| found.stage)
}

#[test]
fn a_suite_60_min_old_whose_report_file_grew_1_min_ago_is_not_stuck_and_one_whose_file_stopped_is()
{
    let file = "/var/folders/x/T/pr-watch-run.Ab12Cd34.report";
    let mut s = seen(
        &suite(15, 60),
        vec![proc("201", "200", 3600, &format!("tee {file}"))],
        "pr-watch-tests",
    );
    s.standings.insert(
        "standing-tests.json".into(),
        worker_s("tests", Stage::Suite, 60, 201),
    );
    assert_eq!(written(&s, "tests", file, 1), None);
    assert_eq!(written(&s, "tests", file, 50), Some("suite"));
    assert_eq!(
        written(&s, "tests", "no such file", 1),
        Some("suite"),
        "no file: by time"
    );
}

#[test]
fn a_build_18_min_old_with_a_step_1_min_ago_is_not_stuck_and_its_last_step_18_min_old_it_is() {
    let build = vec![
        proc(
            "101",
            "100",
            200,
            "/t/board-window/target/release/prw-dev run loop",
        ),
        proc(
            "102",
            "101",
            18,
            "/t/board-window/target/release/prw-dev run live /t/s/2-build.txt build",
        ),
        proc("103", "101", 18, "claude -p # Who does what"),
    ];
    let mut c = case(
        &[
            ago(400, "start: A."),
            ago(394, "  build session: READY abc1234 A."),
            ago(18, "start: B."),
        ],
        build,
    );
    c.standing = Some(worker_s("queue", Stage::Build, 18, 101));
    assert_eq!(
        stage(
            "runner",
            &Look {
                steps: steps("build", 1),
                ..look(&c, "runner")
            }
        ),
        None
    );
    assert_eq!(
        Look {
            steps: steps("build", 18),
            ..look(&c, "runner")
        }
        .stuck_in(&Lane::of("runner").unwrap())
        .and_then(|s| s.step),
        Some(mins_ago(18))
    );
    assert_eq!(
        stage("runner", &look(&c, "runner")),
        Some("Build"),
        "no steps seen"
    );
}

#[test]
fn a_fix_a_rebase_or_a_triage_sessions_steps_keep_it_from_stuck_and_another_sessions_steps_do_not()
{
    let mut fixing = case(
        &with(ships(), &[ago(120, "  3cf1224 does not parse: a.py")]),
        ship(121),
    );
    fixing.ship_standing = Some(ship_s("queue", Stage::Fix, 120, 102));
    assert_eq!(
        stage(
            "runner",
            &Look {
                steps: steps("fix", 1),
                ..look(&fixing, "runner")
            }
        ),
        None
    );
    assert_eq!(
        stage(
            "runner",
            &Look {
                steps: steps("build", 1),
                ..look(&fixing, "runner")
            }
        ),
        Some("Fix"),
        "the build beside it is not its session"
    );
    let mut parsing = case(&ships(), ship(240));
    parsing.ship_standing = Some(ship_s("queue", Stage::Check, 240, 102));
    assert_eq!(
        stage(
            "runner",
            &Look {
                steps: steps("build", 1),
                ..look(&parsing, "runner")
            }
        ),
        Some("Check"),
        "a parse check is no session"
    );
    let mut rebasing = case(
        &with(
            ships(),
            &[
                ago(120, "  3cf1224 parses"),
                ago(119, "  3cf1224 clashes with main: a rebase session"),
            ],
        ),
        ship(121),
    );
    rebasing.ship_standing = Some(ship_s("queue", Stage::Rebase, 119, 102));
    assert_eq!(
        stage(
            "runner",
            &Look {
                steps: steps("rebase", 1),
                ..look(&rebasing, "runner")
            }
        ),
        None
    );
    assert_eq!(
        stage(
            "runner",
            &Look {
                steps: steps("fix", 1),
                ..look(&rebasing, "runner")
            }
        ),
        Some("Push")
    );
    let mut triage = case(&[ago(60, "errors: 2 new: a, b")], vec![]);
    triage.standing = Some(worker_s("errors", Stage::Triage, 60, 0));
    assert_eq!(
        stage(
            "errors",
            &Look {
                steps: steps("triage", 2),
                ..look(&triage, "errors")
            }
        ),
        None
    );
}

#[test]
fn a_ships_tests_60_min_old_its_report_gone_is_not_stuck_while_its_tests_log_was_written_to_a_minute_ago(
) {
    let log = [
        ago(70, "start: A."),
        ago(61, "  build session: READY abc1234def A."),
        ago(59, "  abc1234 runs its changed files' tests"),
    ];
    let table = vec![proc(
        "101",
        "100",
        3600,
        "/t/dev/board-window/target/release/prw-dev run ship abc1234def",
    )];
    assert_eq!(
        Look::life_files(&table, &HashSet::from(["101".to_string()])),
        [
            "/t/dev/sessions/tests-abc1234.log",
            "/t/dev/sessions/tests-abc1234-main.log",
            "/t/dev/sessions/cargo-abc1234.log"
        ]
    );
    let mut s = seen(&log, table, "pr-watch-queue");
    s.standings.insert(
        "standing-queue-ship.json".into(),
        ship_s("queue", Stage::Tests, 59, 101),
    );
    assert_eq!(
        written(&s, "runner", "/t/dev/sessions/tests-abc1234-main.log", 1),
        None
    );
    assert_eq!(
        written(&s, "runner", "/t/dev/sessions/tests-abc1234.log", 1),
        None
    );
    assert_eq!(
        written(&s, "runner", "/t/dev/sessions/tests-abc1234.log", 50),
        Some("Tests")
    );
}

#[test]
fn a_ships_push_42_min_old_whose_tree_gained_a_process_1_min_ago_or_whose_cargo_log_grew_is_not_stuck(
) {
    let log = [
        ago(70, "start: A."),
        ago(61, "  build session: READY abc1234def A."),
        ago(55, "  abc1234 passes cargo"),
        ago(48, "  abc1234 parses"),
        ago(42, "  abc1234 passes its changed files' tests"),
    ];
    let table = vec![
        proc(
            "101",
            "100",
            2500,
            "/t/dev/board-window/target/release/prw-dev run ship abc1234def",
        ),
        proc("102", "101", 60, "cargo nextest run"),
    ];
    let first_seen =
        |second: i64| HashMap::from([("101".to_string(), NOW - 3000), ("102".to_string(), second)]);
    let mut new = Seen {
        first_seen: first_seen(NOW - 60),
        ..seen(&log, table.clone(), "pr-watch-queue")
    };
    new.standings.insert(
        "standing-queue-ship.json".into(),
        ship_s("queue", Stage::Push, 42, 101),
    );
    assert_eq!(written(&new, "runner", "none", 1), None, "a new process");
    let mut old = Seen {
        first_seen: first_seen(NOW - 1800),
        ..seen(&log, table, "pr-watch-queue")
    };
    old.standings.insert(
        "standing-queue-ship.json".into(),
        ship_s("queue", Stage::Push, 42, 101),
    );
    assert_eq!(
        written(&old, "runner", "none", 1),
        Some("Push"),
        "none new for 30 min"
    );
    assert_eq!(
        written(&old, "runner", "/t/dev/sessions/cargo-abc1234.log", 1),
        None,
        "the log grew"
    );
}

#[test]
fn a_triage_that_sat_held_is_stuck_only_when_quiet_past_its_time_after_the_hold_ended() {
    let mut c = case(
        &[
            ago(140, "errors: 2 new: a, b"),
            ago(
                125,
                "errors: paused: Claude not answering; goes on by itself when green",
            ),
        ],
        vec![],
    );
    c.standing = Some(worker_s("errors", Stage::Triage, 140, 0));
    assert_eq!(
        stage(
            "errors",
            &Look {
                held_at: Some(mins_ago(0)),
                ..look(&c, "errors")
            }
        ),
        None,
        "the hold ended just now, no \"resumed\" yet"
    );
    assert_eq!(
        stage(
            "errors",
            &Look {
                held_at: Some(mins_ago(38)),
                ..look(&c, "errors")
            }
        ),
        Some("triage"),
        "quiet 38 min after it"
    );
    assert_eq!(
        stage("errors", &look(&c, "errors")),
        Some("triage"),
        "never held: as before"
    );
}

#[test]
fn a_triage_waiting_for_quota_room_is_not_stuck_and_one_quiet_past_its_time_after_the_resume_is() {
    let waiting = vec![ago(140, "errors: 2 new: a, b")];
    let mut c = case(&waiting, vec![]);
    let mut s = worker_s("errors", Stage::Triage, 140, 0);
    s.set_wait(WaitWhy::WeekFull, None, mins_ago(130).as_second());
    c.standing = Some(s.clone());
    assert_eq!(stage("errors", &look(&c, "errors")), None);
    let resumed = |minutes| {
        let mut next = s.clone();
        next.clear_wait(mins_ago(minutes).as_second());
        let mut c2 = case(&waiting, vec![]);
        c2.standing = Some(next);
        c2
    };
    assert_eq!(stage("errors", &look(&resumed(5), "errors")), None);
    assert_eq!(
        stage("errors", &look(&resumed(60), "errors")),
        Some("triage")
    );
}

#[test]
fn a_push_whose_lock_wait_ended_a_minute_ago_is_not_stuck_and_one_quiet_past_its_time_after_it_is()
{
    let log = with(ships(), &[ago(41, "  3cf1224 passes cargo")]);
    let mut c = case(&log, ship(45));
    c.ship_standing = Some(ship_s("queue", Stage::Push, 41, 102));
    let after = |minutes| {
        stage(
            "runner",
            &Look {
                waited_at: Some(mins_ago(minutes)),
                ..look(&c, "runner")
            },
        )
    };
    assert_eq!(after(1), None);
    assert_eq!(after(60), Some("Push"));
}

#[test]
fn a_lane_paused_for_the_network_is_not_stuck_and_its_clock_restarts_when_it_ends() {
    let mut hung = case(&ships(), ship(240));
    hung.ship_standing = Some(ship_s("queue", Stage::Check, 240, 102));
    let mut k = look(&hung, "runner");
    let lane = Lane::of("runner").unwrap();
    assert!(k.stuck_in(&lane).is_some());
    k.net_down = true;
    assert_eq!(k.stuck_in(&lane), None);
    k.net_down = false;
    k.net_at = Some(mins_ago(1));
    assert_eq!(k.stuck_in(&lane), None);
}
