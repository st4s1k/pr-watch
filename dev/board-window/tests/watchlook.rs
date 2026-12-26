use crate::watchkit;
use num_traits::ToPrimitive;
use prw_dev::control::holds::Stop;
use prw_dev::session::limitwait::LimitWait;
use prw_dev::standing::{CheckKind, Stage, Standing, Stop as StandingStop, WaitWhy};
use prw_dev::watchdog::doctor::Doctor;
use std::fs;
use std::path::Path;
use watchkit::*;

fn put_standing(w: &mut Made, file: &str, s: &Standing) {
    w.set(file, &serde_json::to_string(s).unwrap());
}

fn worker_standing(lane: &str, stage: Stage, mins_back: i64, pid: i32) -> Standing {
    let mut s = Standing::new(lane, lane, stage, NOW - mins_back * 60);
    s.pid = pid;
    s.at = NOW;
    s
}

fn stop_standing(lane: &str, stop: StandingStop, mins_back: i64) -> Standing {
    let mut s = Standing::new(lane, lane, Stage::Idle, NOW - mins_back * 60);
    s.set_stop(stop, NOW - mins_back * 60);
    s.pid = 0;
    s
}

fn watching(w: &mut Made, then: impl Fn(&mut Made) + 'static) {
    w.at_first_look = Some(Box::new(then));
    watchkit::run_watch(w);
}

fn pass(w: &mut Made) {
    w.stop_at = w.looks + 2;
    watchkit::run_watch(w);
}

fn without(said: &[String], part: &str) -> Vec<String> {
    said.iter()
        .filter(|line| !line.contains(part))
        .cloned()
        .collect()
}

fn names(started: &[String]) -> Vec<&str> {
    started
        .iter()
        .map(|s| s.split(' ').next().unwrap())
        .collect()
}

#[test]
fn a_stop_of_its_own_gets_one_doctor_and_ready_with_a_commit_starts_the_runner_again_with_it_first()
{
    let mut w = Made {
        results: [doc("READY 1234567890abc doctor · rebased it onto main")].into(),
        stop_at: 3,
        ..world()
    };
    watching(&mut w, |w| {
        w.log = vec![ago(1, "stopping: the build session did not finish")];
        put_standing(
            w,
            "standing-queue.json",
            &stop_standing("queue", StandingStop::Error, 1),
        );
    });
    assert_eq!(w.tasks, ["doctor"]);
    assert_eq!(w.started, ["pr-watch-queue FIRST=1234567890abc"]);
    assert_eq!(
        w.said,
        [
            "watchdog: the runner stopped (stopping: the build session did not finish): a doctor session is on it",
            "watchdog: the runner stopped (stopping: the build session did not finish): rebased it onto main; started again, 1234567 first"
        ]
    );
    assert_eq!(w.mark("runner", "tries"), format!("{NOW}\n"));
}

#[test]
fn the_bug_runners_stop_gets_its_own_doctor_and_the_maintainers_stop_is_no_trouble() {
    let mut w = Made {
        results: [doc("READY - doctor · settled")].into(),
        stop_at: 3,
        ..world()
    };
    watching(&mut w, |w| {
        w.log = vec![
            ago(3, "stopped (STOP file)"),
            ago(2, "the queue is empty: nothing to build"),
            ago(1, "[bugs] stopping: x"),
        ];
        put_standing(
            w,
            "standing-queue.json",
            &stop_standing("queue", StandingStop::Done, 2),
        );
        put_standing(
            w,
            "standing-bugs.json",
            &stop_standing("bugs", StandingStop::Error, 1),
        );
    });
    assert_eq!(w.tasks, ["doctor"]);
    assert_eq!(
        w.said,
        [
            "watchdog: the bug runner stopped (stopping: x): a doctor session is on it",
            "watchdog: the bug runner stopped (stopping: x): settled; started again"
        ]
    );
    assert_eq!(w.started, ["pr-watch-bugs FIRST="]);
    assert_eq!(w.mark("bugs", "tries"), format!("{NOW}\n"));
}

#[test]
fn a_runner_paused_by_you_gets_no_doctor_until_resume_and_the_headers_pause_holds_every_runner() {
    let mut w = Made {
        results: [
            doc("READY - doctor · settled"),
            doc("READY - doctor · settled"),
        ]
        .into(),
        log: vec![ago(2, "stopping: x"), ago(1, "[bugs] stopping: y")],
        ..world()
    };
    put_standing(
        &mut w,
        "standing-queue.json",
        &stop_standing("queue", StandingStop::Error, 2),
    );
    put_standing(
        &mut w,
        "standing-bugs.json",
        &stop_standing("bugs", StandingStop::Error, 1),
    );
    w.holds.as_mut().unwrap().paused.insert(
        "app".into(),
        prw_dev::control::holds::Pause {
            at: "2026-10-09T21:04:00".into(),
            why: String::new(),
            by_scan: false,
        },
    );
    assert!(watchkit::look_once(&mut w));
    assert!(
        !watchkit::look_once(&mut w),
        "the bug runner's stop settled; the runner's waits for Resume"
    );
    assert_eq!(
        (w.tasks.len(), &w.started),
        (1, &vec!["pr-watch-bugs FIRST=".to_string()])
    );
    w.holds.as_mut().unwrap().paused.clear();
    assert!(watchkit::look_once(&mut w));
    assert_eq!(w.tasks, ["doctor", "doctor"]);
    let mut all = Made {
        results: [doc("READY - doctor · settled")].into(),
        log: vec![
            ago(3, "stopping: x"),
            ago(2, "[bugs] stopping: y"),
            ago(1, "[tools] stopping: z"),
        ],
        ..world()
    };
    put_standing(
        &mut all,
        "standing-queue.json",
        &stop_standing("queue", StandingStop::Error, 3),
    );
    put_standing(
        &mut all,
        "standing-bugs.json",
        &stop_standing("bugs", StandingStop::Error, 2),
    );
    put_standing(
        &mut all,
        "standing-tools.json",
        &stop_standing("tools", StandingStop::Error, 1),
    );
    all.holds.as_mut().unwrap().paused.insert(
        "all".into(),
        prw_dev::control::holds::Pause {
            at: String::new(),
            why: String::new(),
            by_scan: false,
        },
    );
    assert!(!watchkit::look_once(&mut all));
    assert_eq!(all.tasks, Vec::<String>::new());
}

#[test]
fn the_tests_job_paused_by_you_is_left_alone_and_under_the_headers_pause_it_is_still_watched() {
    let mut own = world();
    own.alive(&[]);
    own.set(".watchdog-up", "pr-watch-tests\n");
    own.holds.as_mut().unwrap().paused.insert(
        "suite".into(),
        prw_dev::control::holds::Pause {
            at: "2026-10-15T03:18:00".into(),
            why: String::new(),
            by_scan: false,
        },
    );
    assert!(!watchkit::look_once(&mut own));
    assert_eq!(own.started, Vec::<String>::new());
    let mut all = world();
    all.alive(&[]);
    all.set(".watchdog-up", "pr-watch-tests\n");
    all.holds.as_mut().unwrap().paused.insert(
        "all".into(),
        prw_dev::control::holds::Pause {
            at: String::new(),
            why: String::new(),
            by_scan: false,
        },
    );
    watchkit::look_once(&mut all);
    assert_eq!(all.started, ["pr-watch-tests loop"]);
}

#[test]
fn a_stop_before_it_started_is_settled_by_whoever_started_it() {
    let mut w = Made {
        log: vec![ago(5, "stopping: x")],
        stop_at: 2,
        ..world()
    };
    put_standing(
        &mut w,
        "standing-queue.json",
        &stop_standing("queue", StandingStop::Error, 5),
    );
    watchkit::run_watch(&mut w);
    assert_eq!(w.tasks, Vec::<String>::new());
    assert_eq!(
        w.mark("runner", "seen"),
        format!("{}\n", ago(5, "stopping: x"))
    );
}

#[test]
fn a_handled_trouble_is_remembered_by_its_line_so_the_same_log_split_another_way_finds_it_once() {
    let failed = ago(5, "  release v1.80.0 failed (see x)");
    let mut w = Made {
        log: vec![ago(6, "  pushed abc1234 to main"), failed.clone()],
        stop_at: 4,
        ..world()
    };
    w.set_mark("runner", "seen", &format!("{failed}\n"));
    let more = failed.clone();
    watching(&mut w, move |w| {
        w.log = vec![
            ago(9, "a"),
            ago(8, "b"),
            ago(7, "c"),
            ago(6, "  pushed abc1234 to main"),
            more.clone(),
            ago(1, "next item"),
        ];
    });
    assert!(w.tasks.is_empty() && w.started.is_empty());
    let mut old = Made {
        log: vec![ago(6, "x"), failed.clone()],
        stop_at: 2,
        ..world()
    };
    old.set_mark("runner", "seen", "2\n");
    watchkit::run_watch(&mut old);
    assert_eq!(old.tasks, Vec::<String>::new());
    assert_eq!(old.mark("runner", "seen"), format!("{failed}\n"));
}

#[test]
fn a_failed_release_gets_a_doctor_and_is_cut_again_in_its_own_lane_and_its_own_tmux_session() {
    let mut w = Made {
        results: [
            doc("READY - doctor · bin/release.sh's tag step fixed"),
            doc("READY - doctor · the network was down"),
        ]
        .into(),
        stop_at: 4,
        ..world()
    };
    w.alive(&["pr-watch-tests", "pr-watch-queue", "pr-watch-bugs"]);
    watching(&mut w, |w| {
        w.log = vec![
            ago(2, "  pushed abc1234 to main"),
            ago(
                1,
                "  release v1.80.0 failed (see /t/sessions/release-v1.80.0.log)",
            ),
            ago(1, "[bugs]   release v1.80.1 failed (see x)"),
        ];
    });
    assert_eq!(w.tasks, ["doctor", "doctor"]);
    assert_eq!(
        w.started,
        ["pr-watch-release-again LANE= /usr/sbin/taskpolicy -c utility caffeinate -i /t/board-window/target/release/prw-dev run release again"],
        "the second waits for the first"
    );
    assert!(w.prompts[0].contains("the runner's release v1.80.0 failed"));
    assert_eq!(
        without(&w.said, "is on it"),
        ["watchdog: the runner release v1.80.0 failed: bin/release.sh's tag step fixed; cut again", "watchdog: the bug runner release v1.80.1 failed: the network was down; a cut runs already"]
    );
    let mut bugs = Made {
        results: [doc("READY - doctor · ok")].into(),
        log: vec![ago(1, "[bugs]   release v1.80.1 failed (see x)")],
        ..world()
    };
    bugs.alive(&["pr-watch-tests", "pr-watch-bugs"]);
    watchkit::look_once(&mut bugs);
    assert_eq!(bugs.started, ["pr-watch-release-again LANE=bugs /usr/sbin/taskpolicy -c utility caffeinate -i /t/board-window/target/release/prw-dev run release again"]);
}

#[test]
fn a_scan_stopped_release_starts_no_doctor_and_no_release_again() {
    let mut w = Made {
        log: vec![ago(
            1,
            "  release v1.443.0 stopped by the scan of its files: STOP: found token (see /t/sessions/release-v1.443.0-failed-1539.log)",
        )],
        ..world()
    };
    w.alive(&["pr-watch-tests", "pr-watch-queue"]);
    watchkit::look_once(&mut w);
    assert!(w.tasks.is_empty(), "{:?}", w.tasks);
    assert!(w.started.is_empty(), "{:?}", w.started);

    let mut plain = Made {
        results: [doc("READY - doctor · fixed")].into(),
        log: vec![ago(1, "  release v1.443.0 failed (see /t/sessions/x.log)")],
        ..world()
    };
    plain.alive(&["pr-watch-tests", "pr-watch-queue"]);
    watchkit::look_once(&mut plain);
    assert_eq!(plain.tasks, ["doctor"]);
    assert_eq!(plain.started.len(), 1);
}

#[test]
fn a_scan_stopped_release_holds_the_watchdog_cut_even_after_main_moves() {
    let mut w = Made {
        unreleased: true,
        tag_at: 0,
        fix_at: Some(0),
        ..world()
    };
    w.holds.as_mut().unwrap().paused.insert(
        "release".into(),
        prw_dev::control::holds::Pause {
            at: "2026-12-19T10:00:00".into(),
            why: "STOP: found token".into(),
            by_scan: false,
        },
    );
    w.alive(&["pr-watch-tests", "pr-watch-queue"]);
    watchkit::look_once(&mut w);
    assert!(
        !w.started.iter().any(|s| s.contains("release")),
        "{:?}",
        w.started
    );
    assert_eq!(
        w.holds
            .as_ref()
            .unwrap()
            .paused
            .get("release")
            .map(|p| p.why.as_str()),
        Some("STOP: found token")
    );
}

#[test]
fn a_third_workers_failed_release_is_cut_again_as_worker_3() {
    let mut w = Made {
        results: [doc("READY - doctor · ok")].into(),
        log: vec![ago(1, "[bugs 3]   release v1.80.1 failed (see x)")],
        ..world()
    };
    w.set("sessions.json", r#"{"bugs":{"workers":3}}"#);
    w.alive(&["pr-watch-tests", "pr-watch-bugs", "pr-watch-bugs-3"]);
    watchkit::look_once(&mut w);
    assert_eq!(w.started, ["pr-watch-release-again LANE=bugs WORKER=3 /usr/sbin/taskpolicy -c utility caffeinate -i /t/board-window/target/release/prw-dev run release again"]);
}

#[test]
fn a_worker_over_the_count_is_watched_while_it_runs() {
    let mut w = world();
    w.set("sessions.json", r#"{"bugs":{"workers":2}}"#);
    w.alive(&["pr-watch-tests", "pr-watch-bugs-3"]);
    w.pane("pr-watch-bugs-3", "100");
    watchkit::look_once(&mut w);
    assert!(
        w.file(".watchdog-up").contains("pr-watch-bugs-3"),
        "still on its item: still watched"
    );
}

#[test]
fn a_release_doctors_commit_is_pushed_before_any_new_cut() {
    let mut w = Made {
        results: [doc(
            "READY 69faa9160000000000000000000000000000abcd doctor · picture fixed",
        )]
        .into(),
        log: vec![ago(1, "  release v1.80.0 failed (see x)")],
        ..world()
    };
    w.alive(&["pr-watch-tests", "pr-watch-queue"]);
    watchkit::look_once(&mut w);
    assert_eq!(w.started, ["pr-watch-release-again LANE= /usr/sbin/taskpolicy -c utility caffeinate -i /t/board-window/target/release/prw-dev run release again --push 69faa9160000000000000000000000000000abcd"]);
    assert!(w.said.contains(&"watchdog: the runner release v1.80.0 failed: picture fixed; the doctor's 69faa91 pushed, cut again".to_string()));
}

fn hung() -> Made {
    let mut w = world();
    w.alive(&["pr-watch-tests", "pr-watch-bugs"]);
    w.pane("pr-watch-bugs", "100");
    w.procs = vec![
        proc(
            "100",
            "1",
            600,
            "/t/board-window/target/release/prw-dev run loop",
        ),
        proc(
            "101",
            "100",
            600,
            "/t/board-window/target/release/prw-dev run loop",
        ),
        proc(
            "102",
            "101",
            240,
            "/t/board-window/target/release/prw-dev run ship 3cf1224abcdef /x/answer Fix x",
        ),
    ];
    w.log = vec![
        ago(600, "[bugs] start: Old bug."),
        ago(590, "[bugs]   build session: READY d0828dd1 Old bug."),
        ago(
            590,
            "[bugs]   d0828dd parses (the tests job tests its release)",
        ),
        ago(589, "[bugs]   pushed d0828dd to main"),
        ago(585, "[bugs]   released v1.80.0"),
        ago(250, "[bugs] start: Fix x."),
        ago(241, "[bugs]   build session: READY 3cf1224abcdef Fix x."),
    ];
    put_standing(
        &mut w,
        "standing-bugs-ship.json",
        &worker_standing("bugs", Stage::Check, 240, 102),
    );
    w
}

fn later(w: &mut Made) {
    w.procs
        .iter_mut()
        .filter(|p| p.pid == "102")
        .for_each(|p| p.secs += 1);
}

fn gone(w: &mut Made) {
    w.procs.retain(|p| p.pid != "102");
}

#[test]
fn a_check_at_4_h_is_stuck_and_one_doctor_ends_its_hung_process() {
    let mut w = Made {
        results: [doc(
            "READY - doctor · ended the hung parse check (pid 102); the bug runner ships it again",
        )
        .then(gone)]
        .into(),
        ..hung()
    };
    assert!(watchkit::look_once(&mut w));
    assert_eq!(w.tasks, ["doctor"]);
    assert!(w.prompts[0]
        .contains("the bug runner's Check is stuck: it runs 4 h awake (usually under 1 min)"));
    assert!(w.prompts[0]
        .contains("102 · 240 min · /t/board-window/target/release/prw-dev run ship 3cf1224abcdef"));
    assert_eq!(
        w.said,
        [
            "watchdog: the bug runner Check stuck 4 h (usually under 1 min): a doctor session is on it",
            "watchdog: the bug runner Check unstuck (it ran 4 h): ended the hung parse check (pid 102); the bug runner ships it again"
        ]
    );
    assert_eq!(w.killed, Vec::<String>::new());
}

#[test]
fn a_check_past_its_time_while_a_ticket_session_waits_for_the_mac_gets_no_doctor_and_is_stuck_again_after(
) {
    let mut w = Made {
        yields: true,
        ..hung()
    };
    assert!(!watchkit::look_once(&mut w), "a hold is no hang");
    assert!(w.tasks.is_empty() && w.said.is_empty());
    let mut after = hung();
    assert!(watchkit::look_once(&mut after));
    assert_eq!(after.tasks, ["doctor"]);
}

#[test]
fn still_stuck_after_its_doctor_the_lane_restarts_its_build_shipped_first_and_its_stop_kept() {
    let mut w = Made {
        results: [doc("READY - doctor · found nothing to end").then(later)].into(),
        ..hung()
    };
    w.holds.as_mut().unwrap().stopped.insert(
        "bugs".into(),
        Stop {
            at: "2026-10-09T21:04:00".into(),
            why: String::new(),
            by_you: true,
        },
    );
    watchkit::look_once(&mut w);
    assert_eq!(w.killed, ["pr-watch-bugs"]);
    assert_eq!(w.started, ["pr-watch-bugs FIRST=3cf1224abcdef"]);
    assert!(
        w.holds.as_ref().unwrap().stopped.contains_key("bugs"),
        "the maintainer asked it to stop after its item: it still does"
    );
    assert_eq!(w.said.last().unwrap(), "watchdog: the bug runner Check unstuck (it ran 4 h): found nothing to end; the bug runner restarted");
    later(&mut w);
    watchkit::look_once(&mut w);
    assert_eq!(
        w.tasks,
        ["doctor"],
        "one doctor only, though ps's time moves"
    );
}

#[test]
fn a_doctor_saying_not_stuck_and_ending_nothing_leaves_the_lane_running_though_it_still_reads_stuck(
) {
    let mut w = Made {
        results: [
            doc("READY - doctor · the build is not stuck; it started a minute ago").then(later),
        ]
        .into(),
        ..hung()
    };
    watchkit::look_once(&mut w);
    assert!(w.killed.is_empty() && w.started.is_empty());
}

#[test]
fn a_doctor_saying_not_stuck_keeps_the_stuck_key_so_a_second_look_starts_no_doctor() {
    let mut w = Made {
        results: [
            doc("READY - doctor · the build is not stuck; it started a minute ago").then(later),
        ]
        .into(),
        ..hung()
    };
    watchkit::look_once(&mut w);
    let seen = w.files.get(".watchdog-stuck").cloned().unwrap_or_default();
    assert!(
        seen.lines().any(|line| line.starts_with("bugs Check ")),
        "expected stuck key kept in .watchdog-stuck, got: {seen:?}"
    );
    watchkit::look_once(&mut w);
    assert_eq!(w.tasks.len(), 1);
}

#[test]
fn a_doctor_saying_not_stuck_gives_back_its_try() {
    let mut w = Made {
        results: [
            doc("READY - doctor · the build is not stuck; it started a minute ago").then(later),
        ]
        .into(),
        ..hung()
    };
    watchkit::look_once(&mut w);
    let tries = w.files.get("lane-bugs.json").cloned().unwrap_or_default();
    assert!(
        !tries.contains(&NOW.to_string()),
        "expected not-stuck doctor try to be given back, got: {tries:?}"
    );
}

#[test]
fn a_fourth_hang_in_12_h_is_left_for_the_maintainer_said_once() {
    let mut w = hung();
    w.set_mark(
        "bugs",
        "tries",
        &format!(
            "{}\n{}\n{}\n{}\n",
            NOW - 60,
            NOW - 30,
            NOW - 10,
            NOW - 50000
        ),
    );
    watchkit::look_once(&mut w);
    watchkit::look_once(&mut w);
    assert_eq!(w.tasks, Vec::<String>::new());
    assert_eq!(w.said, ["watchdog: the bug runner Check stuck 4 h (usually under 1 min): left for the maintainer (the 4th in 12 h)"]);
}

#[test]
fn a_release_within_its_usual_time_is_not_stuck() {
    let mut w = hung();
    w.procs[2] = proc(
        "102",
        "101",
        5,
        "/t/board-window/target/release/prw-dev run ship 3cf1224abcdef",
    );
    w.log.extend([
        ago(4, "[bugs]   3cf1224 parses"),
        ago(2, "[bugs]   pushed 3cf1224 to main"),
    ]);
    put_standing(
        &mut w,
        "standing-bugs-ship.json",
        &worker_standing("bugs", Stage::Release, 2, 102),
    );
    assert!(!watchkit::look_once(&mut w));
    assert!(w.tasks.is_empty() && w.said.is_empty());
}

#[test]
fn the_usage_limit_stopping_the_doctor_is_no_try_and_the_same_stop_comes_again_once_the_limit_resets(
) {
    let resets = Doc {
        limited: true,
        wait: LimitWait {
            seconds: 1500,
            again: "again at 20:51 (the limit resets 20:50)".into(),
        },
        ..doc("")
    };
    let mut w = Made {
        log: vec![ago(1, "stopping: x")],
        results: [resets, doc("FAILED doctor · cannot")].into(),
        ..world()
    };
    put_standing(
        &mut w,
        "standing-queue.json",
        &stop_standing("queue", StandingStop::Error, 1),
    );
    assert!(watchkit::look_once(&mut w));
    assert_eq!(w.napped, Vec::<u64>::new());
    assert_eq!(w.tasks, ["doctor"]);
    assert_eq!(
        without(&w.said, "is on it"),
        [
            "watchdog: the runner stopped (stopping: x): the usage limit stopped the doctor: again at 20:51 (the limit resets 20:50)"
        ]
    );
    assert_eq!(w.mark("runner", "tries").trim(), "");

    w.now = NOW + 60;
    w.wrote.clear();
    assert!(!watchkit::look_once(&mut w));
    assert_eq!(w.tasks, ["doctor"]);
    assert_eq!(without(&w.said, "is on it").len(), 1);
    assert_eq!(w.mark("runner", "tries").trim(), "");
    assert!(
        w.wrote.iter().any(|name| name == ".watchdog-up"),
        "heartbeat written during wait: {:?}",
        w.wrote
    );

    w.now = NOW + 1500;
    assert!(watchkit::look_once(&mut w));
    assert_eq!(w.tasks, ["doctor", "doctor"]);
    assert_eq!(
        without(&w.said, "is on it"),
        [
            "watchdog: the runner stopped (stopping: x): the usage limit stopped the doctor: again at 20:51 (the limit resets 20:50)",
            "watchdog: the runner stopped (stopping: x): left for the maintainer (FAILED doctor · cannot)"
        ]
    );
    assert_eq!(w.mark("runner", "tries"), format!("{}\n", NOW + 1500));
}

#[test]
fn a_doctor_waiting_on_the_usage_limit_holds_no_other_lane() {
    let resets = Doc {
        limited: true,
        wait: LimitWait {
            seconds: 1500,
            again: "again at 20:51 (the limit resets 20:50)".into(),
        },
        ..doc("")
    };
    let mut w = Made {
        log: vec![
            ago(3, "[tools] start: First item."),
            ago(2, "[tools]   build session: READY x"),
            ago(1, "stopping: x"),
        ],
        results: [resets, doc("READY - doctor · settled it")].into(),
        ..world()
    };
    put_standing(
        &mut w,
        "standing-queue.json",
        &stop_standing("queue", StandingStop::Error, 1),
    );
    w.alive(&["pr-watch-tools-runner", "pr-watch-tests"]);
    w.set(
        ".watchdog-up",
        "pr-watch-queue\npr-watch-tools-runner\npr-watch-tests\n",
    );
    assert!(watchkit::look_once(&mut w));
    assert_eq!(w.napped, Vec::<u64>::new());
    assert_eq!(w.tasks, ["doctor"]);

    w.now = NOW + 60;
    w.alive(&["pr-watch-tests"]);
    assert!(
        watchkit::look_once(&mut w),
        "the look goes on past the runner that waits for its doctor"
    );
    assert_eq!(w.tasks, ["doctor"]);
    assert_eq!(names(&w.started), ["pr-watch-tools-runner"]);

    w.now = NOW + 1500;
    w.alive(&["pr-watch-tools-runner", "pr-watch-tests"]);
    assert!(watchkit::look_once(&mut w));
    assert_eq!(w.tasks, ["doctor", "doctor"]);
}

#[test]
fn a_paused_doctor_starts_no_session_counts_no_try_and_comes_after_resume() {
    let mut w = Made {
        results: [doc("READY - doctor · settled it")].into(),
        stop_at: 3,
        ..world()
    };
    w.holds.as_mut().unwrap().paused.insert(
        "doctor".into(),
        prw_dev::control::holds::Pause {
            at: "2026-11-12T10:00:00".into(),
            why: String::new(),
            by_scan: false,
        },
    );
    watching(&mut w, |w| {
        w.log = vec![ago(1, "stopping: x")];
        put_standing(
            w,
            "standing-queue.json",
            &stop_standing("queue", StandingStop::Error, 1),
        );
    });
    assert!(
        w.tasks.is_empty(),
        "no doctor session while Doctors is paused"
    );
    assert_eq!(w.mark("runner", "tries"), "", "no try counted");
    assert!(w.said.is_empty(), "{:?}", w.said);
    w.holds.as_mut().unwrap().paused.clear();
    pass(&mut w);
    assert_eq!(
        w.tasks,
        ["doctor"],
        "the same stop gets its doctor after Resume"
    );
    assert_eq!(w.mark("runner", "tries"), format!("{NOW}\n"));
}

#[test]
fn a_paused_doctor_holds_no_other_lane() {
    let mut w = Made {
        log: vec![
            ago(3, "[tools] start: First item."),
            ago(2, "[tools]   build session: READY x"),
            ago(1, "stopping: x"),
        ],
        ..world()
    };
    put_standing(
        &mut w,
        "standing-queue.json",
        &stop_standing("queue", StandingStop::Error, 1),
    );
    w.holds.as_mut().unwrap().paused.insert(
        "doctor".into(),
        prw_dev::control::holds::Pause {
            at: "2026-11-12T10:00:00".into(),
            why: String::new(),
            by_scan: false,
        },
    );
    w.alive(&["pr-watch-tests"]);
    w.set(
        ".watchdog-up",
        "pr-watch-queue\npr-watch-tools-runner\npr-watch-tests\n",
    );
    assert!(
        watchkit::look_once(&mut w),
        "the look goes on past the runner that waits for its doctor"
    );
    assert!(w.tasks.is_empty(), "no doctor while paused");
    assert_eq!(names(&w.started), ["pr-watch-tools-runner"]);
    w.holds.as_mut().unwrap().paused.clear();
    w.results = [doc("READY - doctor · settled it")].into();
    watchkit::look_once(&mut w);
    assert_eq!(
        w.tasks,
        ["doctor"],
        "the runner's stop gets its doctor after Resume"
    );
}

#[test]
fn the_login_failing_stops_the_doctor_with_no_try_and_the_same_stop_comes_again() {
    let mut w = Made {
        results: [
            Doc {
                login: true,
                ..doc("")
            },
            doc("FAILED doctor · cannot"),
        ]
        .into(),
        stop_at: 4,
        ..world()
    };
    watching(&mut w, |w| {
        w.log = vec![ago(1, "stopping: x")];
        put_standing(
            w,
            "standing-queue.json",
            &stop_standing("queue", StandingStop::Error, 1),
        );
    });
    assert_eq!(w.tasks, ["doctor", "doctor"]);
    assert_eq!(
        without(&w.said, "is on it"),
        [
            "watchdog: the runner stopped (stopping: x): the login failed in the doctor: again once it works",
            "watchdog: the runner stopped (stopping: x): left for the maintainer (FAILED doctor · cannot)"
        ]
    );
    assert_eq!(
        w.mark("runner", "tries"),
        format!("{NOW}\n"),
        "the first try was given back"
    );
}

#[test]
fn a_lane_that_stopped_while_the_login_fails_gets_no_doctor_and_starts_again_to_wait_for_the_login()
{
    let mut w = Made {
        stop_at: 3,
        ..world()
    };
    w.set("login-failed", "17:32\n1000\n");
    watching(&mut w, |w| {
        w.log = vec![ago(1, "stopping: the build session did not finish")];
        put_standing(
            w,
            "standing-queue.json",
            &stop_standing("queue", StandingStop::Error, 1),
        );
    });
    assert_eq!(w.tasks, Vec::<String>::new());
    assert_eq!(w.started, ["pr-watch-queue FIRST="]);
    assert_eq!(w.said, ["watchdog: the runner stopped (stopping: the build session did not finish): the login fails, no doctor; started again, it waits for the login"]);
    assert_eq!(w.mark("runner", "tries"), "");
}

#[test]
fn a_limit_that_resets_more_than_30_min_away_brings_the_doctor_again_in_30_min() {
    let far = Doc {
        limited: true,
        wait: LimitWait {
            seconds: 3 * 3600,
            again: "again at 23:51 (the limit resets 23:50)".into(),
        },
        ..doc("")
    };
    let mut w = Made {
        log: vec![ago(1, "stopping: x")],
        results: [far, doc("FAILED doctor · cannot")].into(),
        ..world()
    };
    put_standing(
        &mut w,
        "standing-queue.json",
        &stop_standing("queue", StandingStop::Error, 1),
    );
    assert!(watchkit::look_once(&mut w));
    assert_eq!(w.napped, Vec::<u64>::new());
    assert_eq!(w.tasks, ["doctor"]);
    assert!(w.said.contains(&"watchdog: the runner stopped (stopping: x): the usage limit stopped the doctor: again in 30 min".to_string()));

    w.now = NOW + 1799;
    assert!(!watchkit::look_once(&mut w));
    assert_eq!(w.tasks, ["doctor"]);

    w.now = NOW + 1800;
    assert!(watchkit::look_once(&mut w));
    assert_eq!(w.tasks, ["doctor", "doctor"]);
}

#[test]
fn a_limit_with_zero_wait_lets_the_next_look_start_the_doctor_at_once() {
    let now_wait = Doc {
        limited: true,
        wait: LimitWait {
            seconds: 0,
            again: "again now".into(),
        },
        ..doc("")
    };
    let mut w = Made {
        log: vec![ago(1, "stopping: x")],
        results: [now_wait, doc("FAILED doctor · cannot")].into(),
        ..world()
    };
    put_standing(
        &mut w,
        "standing-queue.json",
        &stop_standing("queue", StandingStop::Error, 1),
    );
    assert!(watchkit::look_once(&mut w));
    assert_eq!(w.napped, Vec::<u64>::new());
    assert_eq!(w.tasks, ["doctor"]);

    assert!(watchkit::look_once(&mut w));
    assert_eq!(w.tasks, ["doctor", "doctor"]);
}

#[test]
fn a_ship_waits_for_the_ship_lock_while_its_holder_runs_and_is_stuck_when_the_holder_is_gone() {
    let pushing = |waiting: bool| {
        let mut w = hung();
        w.pane("pr-watch-queue", "700");
        w.procs[2] = proc(
            "102",
            "101",
            60,
            "/t/board-window/target/release/prw-dev run ship 3cf1224abcdef",
        );
        w.procs.extend([
            proc(
                "700",
                "1",
                600,
                "/t/board-window/target/release/prw-dev run loop",
            ),
            proc(
                "777",
                "700",
                60,
                "/t/board-window/target/release/prw-dev run ship abc7777",
            ),
        ]);
        w.log.extend([
            ago(59, "[bugs]   3cf1224 passes cargo"),
            ago(1, "  abc7777 passes cargo"),
        ]);
        let mut s = worker_standing("bugs", Stage::Push, 59, 102);
        if waiting {
            s.set_wait(WaitWhy::Lock, None, NOW - 59 * 60);
        }
        put_standing(&mut w, "standing-bugs-ship.json", &s);
        w
    };
    let mut w = pushing(true);
    w.set(".ship.lock/pid", "777\n");
    w.alive(&["pr-watch-tests", "pr-watch-bugs", "pr-watch-queue"]);
    assert!(
        !watchkit::look_once(&mut w),
        "the feature runner's turn: the bug runner waits"
    );
    let mut stray = pushing(true);
    stray.set(".ship.lock/pid", "999\n");
    stray.procs.push(proc(
        "999",
        "1",
        60,
        "/t/board-window/target/release/prw-dev run release",
    ));
    assert!(!watchkit::look_once(&mut stray), "the release cut's turn");
    let mut gone = Made {
        results: [doc("READY - doctor · ended the cut")].into(),
        ..pushing(false)
    };
    gone.set(".ship.lock/pid", "999\n");
    gone.set(".ship.lock/for", "a doctor: release again\n");
    assert!(watchkit::look_once(&mut gone));
    assert!(gone.prompts[0]
        .contains("The ship lock (state/.ship.lock) is held by 999 · a process that is gone"));
}

#[test]
fn a_ship_waiting_on_the_merge_train_lock_is_not_stuck_while_its_holder_runs() {
    let waiting = |held: bool| {
        let mut w = hung();
        w.pane("pr-watch-queue", "700");
        w.procs.extend([
            proc(
                "700",
                "1",
                600,
                "/t/board-window/target/release/prw-dev run loop",
            ),
            proc(
                "777",
                "700",
                60,
                "/t/board-window/target/release/prw-dev run ship abc7777",
            ),
        ]);
        w.log.extend([
            ago(240, "[bugs]   3cf1224 parses"),
            ago(240, "[bugs]   3cf1224 waits for the merge train"),
            ago(1, "  abc7777 runs cargo"),
        ]);
        let mut s = worker_standing("bugs", Stage::Check, 240, 102);
        if held {
            s.set_wait(WaitWhy::MergeTrain, None, NOW - 240 * 60);
        }
        put_standing(&mut w, "standing-bugs-ship.json", &s);
        w
    };
    let mut w = waiting(true);
    w.set(".train.lock/pid", "777\n");
    w.alive(&["pr-watch-tests", "pr-watch-bugs", "pr-watch-queue"]);
    assert!(
        !watchkit::look_once(&mut w),
        "another lane holds the merge train lock: not stuck"
    );
    let mut gone = Made {
        results: [doc("READY - doctor · cleared stale train lock")].into(),
        ..waiting(false)
    };
    gone.set(".train.lock/pid", "999\n");
    assert!(
        watchkit::look_once(&mut gone),
        "merge train lock holder is dead: stuck"
    );
}

#[test]
fn a_check_in_line_for_the_tools_runners_or_the_cuts_cargo_lock_is_not_stuck() {
    let mut w = hung();
    w.pane("pr-watch-queue", "700");
    w.pane("pr-watch-tools-runner", "800");
    w.procs.extend([
        proc(
            "700",
            "1",
            600,
            "/t/board-window/target/release/prw-dev run loop",
        ),
        proc(
            "800",
            "1",
            600,
            "/t/board-window/target/release/prw-dev run loop",
        ),
        proc("888", "800", 60, "cargo nextest run"),
    ]);
    w.alive(&[
        "pr-watch-tests",
        "pr-watch-bugs",
        "pr-watch-queue",
        "pr-watch-tools-runner",
    ]);
    w.log.extend([ago(239, "[bugs]   3cf1224 runs cargo"), ago(238, "[bugs]   waits for the tools runner's devboard window tests (since 04:17), then runs cargo tests of 3cf1224")]);
    w.cargo = vec!["888".into()];
    let mut s = worker_standing("bugs", Stage::Check, 239, 102);
    s.set_check(CheckKind::Cargo, NOW - 239 * 60);
    s.set_wait(WaitWhy::CargoSlot, None, NOW - 238 * 60);
    put_standing(&mut w, "standing-bugs-ship.json", &s);
    assert!(
        !watchkit::look_once(&mut w),
        "the tools runner holds the cargo lock"
    );
    w.procs.push(proc(
        "999",
        "1",
        60,
        "/t/board-window/target/release/prw-dev run release",
    ));
    w.log.push(ago(237, "[bugs]   waits for the runner's release suite of 3f14e1f (since 04:17), then runs cargo tests of 3cf1224"));
    w.cargo = vec!["999".into()];
    assert!(!watchkit::look_once(&mut w), "the cut holds the cargo lock");
}

#[test]
fn a_ship_waiting_in_line_for_the_other_runners_cargo_tests_is_not_stuck() {
    let mut w = hung();
    w.pane("pr-watch-queue", "700");
    w.procs.extend([
        proc(
            "700",
            "1",
            600,
            "/t/board-window/target/release/prw-dev run loop",
        ),
        proc("777", "700", 60, "cargo nextest run"),
    ]);
    w.log.extend([
        ago(239, "[bugs]   3cf1224 runs cargo"),
        ago(
            238,
            "[bugs]   waits for the feature runner's cargo tests, then its own",
        ),
    ]);
    w.cargo = vec!["777".into()];
    let mut s = worker_standing("bugs", Stage::Check, 239, 102);
    s.set_check(CheckKind::Cargo, NOW - 239 * 60);
    s.set_wait(WaitWhy::CargoSlot, None, NOW - 238 * 60);
    put_standing(&mut w, "standing-bugs-ship.json", &s);
    assert!(
        !watchkit::look_once(&mut w),
        "the feature runner holds the cargo tests lock"
    );
    w.cargo = vec![];
    s.waits = None;
    put_standing(&mut w, "standing-bugs-ship.json", &s);
    assert!(
        !watchkit::look_once(&mut w),
        "the lock just freed: its turn comes"
    );
    w.now += 2 * 3600;
    s.at = w.now;
    put_standing(&mut w, "standing-bugs-ship.json", &s);
    w.results = [doc("READY - doctor · ended it")].into();
    assert!(watchkit::look_once(&mut w), "nobody held it for 2 h: stuck");
}

#[test]
fn a_hung_push_is_stuck_while_another_lane_holds_a_cargo_slot() {
    let mut w = hung();
    w.pane("pr-watch-queue", "700");
    w.procs.extend([
        proc(
            "700",
            "1",
            600,
            "/t/board-window/target/release/prw-dev run loop",
        ),
        proc("777", "700", 60, "cargo nextest run"),
    ]);
    w.log.push(ago(238, "[bugs]   3cf1224 passes cargo"));
    w.cargo = vec!["777".into()];
    put_standing(
        &mut w,
        "standing-bugs-ship.json",
        &worker_standing("bugs", Stage::Push, 238, 102),
    );
    w.results = [doc("READY - doctor · ended it")].into();
    assert!(
        watchkit::look_once(&mut w),
        "its push waits for no cargo: another lane's slot is no sign of life"
    );
}

#[test]
fn the_same_commit_hanging_again_in_a_new_ship_gets_a_doctor_again() {
    let mut w = Made {
        results: [
            doc("READY - doctor · ended it").then(gone),
            doc("READY - doctor · ended it again"),
        ]
        .into(),
        ..hung()
    };
    watchkit::look_once(&mut w);
    w.procs.push(proc(
        "103",
        "101",
        240,
        "/t/board-window/target/release/prw-dev run ship 3cf1224abcdef /x/answer Fix x",
    ));
    put_standing(
        &mut w,
        "standing-bugs-ship.json",
        &worker_standing("bugs", Stage::Check, 240, 103),
    );
    let pids = w.file(".watchdog-pids") + "103 0\n";
    w.set(".watchdog-pids", &pids);
    watchkit::look_once(&mut w);
    assert_eq!(w.tasks, ["doctor", "doctor"]);
}

#[test]
fn a_step_run_by_hand_holds_the_doctor_back_until_it_ends() {
    let mut w = Made {
        results: [doc("READY - doctor · ok")].into(),
        stop_at: 5,
        hand: |w| w.looks < 3,
        ..world()
    };
    watching(&mut w, |w| {
        w.log = vec![ago(1, "stopping: x")];
        put_standing(
            w,
            "standing-queue.json",
            &stop_standing("queue", StandingStop::Error, 1),
        );
    });
    assert_eq!(w.tasks, ["doctor"]);
    assert_eq!(w.looks, 5);
}

#[test]
fn a_lane_gone_with_no_word_starts_again_once_one_lane_a_look_and_one_turned_off_or_stopped_with_its_reason_is_left(
) {
    let mut w = Made {
        log: vec![
            ago(2, "[tools] start: First item."),
            ago(1, "[tools]   build session: READY x"),
        ],
        ..world()
    };
    w.alive(&[]);
    w.set(
        ".watchdog-up",
        "pr-watch-tools-runner\npr-watch-tests\npr-watch-errors\n",
    );
    w.holds
        .as_mut()
        .unwrap()
        .waiting
        .insert("errors".into(), OFF.into());
    watchkit::look_once(&mut w);
    assert_eq!(names(&w.started), ["pr-watch-tools-runner"]);
    assert_eq!(w.said, ["watchdog: the tools runner stopped with no word of its own (last: build session: READY x): started it again"]);
    watchkit::look_once(&mut w);
    watchkit::look_once(&mut w);
    assert_eq!(
        names(&w.started),
        ["pr-watch-tools-runner", "pr-watch-tests"]
    );
    let mut left = Made {
        log: vec![ago(1, "[tools] stopped (STOP-tools file)")],
        ..world()
    };
    put_standing(
        &mut left,
        "standing-tools.json",
        &stop_standing("tools", StandingStop::ByYou, 1),
    );
    left.set(".watchdog-up", "pr-watch-tools-runner\n");
    watchkit::look_once(&mut left);
    assert!(left.started.is_empty() && left.tasks.is_empty());
    let mut stopped = Made {
        log: vec![
            ago(5, "start: x"),
            ago(4, "stopped (STOP file)"),
            ago(2, "  pushed abc1234 to main"),
        ],
        ..world()
    };
    put_standing(
        &mut stopped,
        "standing-queue.json",
        &stop_standing("queue", StandingStop::ByYou, 4),
    );
    stopped.set(".watchdog-up", "pr-watch-queue\n");
    watchkit::look_once(&mut stopped);
    assert!(stopped.started.is_empty() && stopped.tasks.is_empty());
}

fn stop_by_you() -> Stop {
    Stop {
        at: "2026-10-09T21:04:00".into(),
        why: String::new(),
        by_you: true,
    }
}

fn gone_with_no_word() -> Made {
    let mut w = Made {
        log: vec![
            ago(2, "[tools] start: First item."),
            ago(1, "[tools]   build session: READY x"),
        ],
        ..world()
    };
    w.alive(&[]);
    w.set(".watchdog-up", "pr-watch-tools-runner\n");
    w
}

#[test]
fn a_runner_gone_with_no_word_starts_again_and_keeps_the_stop_you_set_on_it() {
    let mut w = gone_with_no_word();
    w.holds
        .as_mut()
        .unwrap()
        .stopped
        .insert("tools".into(), stop_by_you());
    watchkit::look_once(&mut w);
    assert_eq!(names(&w.started), ["pr-watch-tools-runner"]);
    assert_eq!(
        w.holds.as_ref().unwrap().stopped.get("tools"),
        Some(&stop_by_you()),
        "the maintainer asked it to stop after its item: it still does"
    );
}

#[test]
fn a_runner_gone_with_no_word_and_no_stop_starts_again_with_no_stop() {
    let mut w = gone_with_no_word();
    watchkit::look_once(&mut w);
    assert_eq!(names(&w.started), ["pr-watch-tools-runner"]);
    assert!(w.holds.as_ref().unwrap().stopped.is_empty());
}

#[test]
fn a_runner_its_doctor_cured_starts_again_and_keeps_the_stop_you_set_on_it() {
    let mut w = Made {
        results: [doc("READY 1234567890abc doctor · rebased it onto main")].into(),
        stop_at: 3,
        ..world()
    };
    w.holds
        .as_mut()
        .unwrap()
        .stopped
        .insert("app".into(), stop_by_you());
    watching(&mut w, |w| {
        w.log = vec![ago(1, "stopping: the build session did not finish")];
        put_standing(
            w,
            "standing-queue.json",
            &stop_standing("queue", StandingStop::Error, 1),
        );
    });
    assert_eq!(w.started, ["pr-watch-queue FIRST=1234567890abc"]);
    assert_eq!(
        w.holds.as_ref().unwrap().stopped.get("app"),
        Some(&stop_by_you()),
        "the maintainer asked it to stop after its item: it still does"
    );
}

#[test]
fn the_tests_job_gone_starts_again_at_one_look_though_never_seen_up_and_one_turned_off_stays_off() {
    let mut w = world();
    w.alive(&[]);
    assert!(watchkit::look_once(&mut w));
    assert_eq!(w.started, ["pr-watch-tests loop"]);
    assert_eq!(
        w.said,
        ["watchdog: the tests job stopped with no word of its own: started it again"]
    );
    assert!(
        w.tasks.is_empty(),
        "no doctor for a loop that only needs starting"
    );
    let mut off = world();
    off.alive(&[]);
    off.holds
        .as_mut()
        .unwrap()
        .waiting
        .insert("suite".into(), OFF.into());
    watchkit::look_once(&mut off);
    assert_eq!(off.started, Vec::<String>::new());
}

#[test]
fn a_tools_runner_gone_while_it_waited_for_an_item_starts_again() {
    let mut w = Made {
        log: vec![
            ago(9, "[tools] stopping: x"),
            ago(5, "[tools] the tools' queue is empty: waiting for an item"),
        ],
        ..world()
    };
    w.set(".watchdog-up", "pr-watch-tools-runner\n");
    w.set_mark("tools", "seen", "1\n");
    watchkit::look_once(&mut w);
    assert_eq!(names(&w.started), ["pr-watch-tools-runner"]);
}

#[test]
fn a_runner_gone_while_a_step_runs_by_hand_is_looked_at_again_once_it_ended() {
    let mut w = Made {
        log: vec![
            ago(2, "start: x"),
            ago(1, "  build session: READY abc1234 x"),
        ],
        hand: |_| true,
        ..world()
    };
    w.set(".watchdog-up", "pr-watch-queue\n");
    watchkit::look_once(&mut w);
    assert_eq!(w.started, Vec::<String>::new());
    w.hand = |_| false;
    watchkit::look_once(&mut w);
    assert_eq!(names(&w.started), ["pr-watch-queue"]);
}

#[test]
fn the_watchdogs_code_changing_starts_the_watchdog_again() {
    let mut w = Made {
        stop_at: 5,
        ..world()
    };
    watching(&mut w, |w| w.code = "v2".into());
    assert_eq!((w.looks, w.restarts), (1, 1));
    assert_eq!(
        w.said,
        ["watchdog: its code changed: it starts again on the new files"]
    );
}

#[test]
fn stop_ends_the_watch_and_starts_nothing() {
    let mut w = Made {
        stop_at: 1,
        ..world()
    };
    watching(&mut w, |w| {
        w.log = vec![ago(1, "stopping: x")];
        put_standing(
            w,
            "standing-queue.json",
            &stop_standing("queue", StandingStop::Error, 1),
        );
    });
    assert!(w.tasks.is_empty() && w.started.is_empty());
}

#[test]
fn the_doctors_task_is_nodes_but_for_where_the_commands_run() {
    let task = Doctor::prompt(
        "/t",
        "/t/state/queue.log",
        "the runner stopped; its last word: \"stopping: x\"",
        &["a".to_string(), "b".to_string()],
    );
    let node = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/watchdog/doctor-prompt.txt"),
    )
    .unwrap();
    assert_eq!(task, node);
    assert!(task.contains(
        "Read /t/../docs/development/dev-tools.md, the commands' code (/t/board-window/src/)"
    ));
    assert!(task.contains("skills-prw/prw-diagnose/SKILL.md"));
    assert!(task.ends_with("or FAILED doctor · <why, for the maintainer>."));
}

fn building(minutes: i64) -> Made {
    let mut w = world();
    w.alive(&["pr-watch-tests", "pr-watch-queue"]);
    w.pane("pr-watch-queue", "100");
    w.procs = vec![
        proc(
            "100",
            "1",
            600,
            "/t/board-window/target/release/prw-dev run loop",
        ),
        proc(
            "101",
            "100",
            600,
            "/t/board-window/target/release/prw-dev run loop",
        ),
        proc(
            "102",
            "101",
            minutes.cast_unsigned(),
            "/t/board-window/target/release/prw-dev run live /t/sessions/1-build.txt build",
        ),
        proc(
            "103",
            "101",
            minutes.cast_unsigned(),
            "claude -p # Who does what",
        ),
    ];
    w.log = vec![
        ago(400, "start: A."),
        ago(394, "  build session: READY abc1234 A."),
        ago(minutes, "start: B."),
    ];
    put_standing(
        &mut w,
        "standing-queue.json",
        &worker_standing("queue", Stage::Build, minutes, 101),
    );
    w
}

const ANSWER: &str = "/t/sessions/1-build.txt";

fn live(began: i64, last: i64, words: &str) -> String {
    format!(
        "{}\n{}\n",
        step(began, "start  build session"),
        step(last, words)
    )
}

#[test]
fn a_build_whose_sessions_steps_go_on_is_no_hang_though_its_lane_wrote_no_line_for_18_min_and_its_steps_stopped_it_is(
) {
    let mut w = building(18);
    w.steps.insert(ANSWER.into(), live(18, 1, "agent  Review"));
    assert!(!watchkit::look_once(&mut w));
    assert!(w.tasks.is_empty() && w.said.is_empty());
    let mut hung = Made {
        results: [doc("READY - doctor · ended the hung test")].into(),
        ..building(18)
    };
    hung.steps
        .insert(ANSWER.into(), live(18, 18, "agent  Review"));
    assert!(watchkit::look_once(&mut hung));
    assert!(hung.prompts[0].contains("the runner's Build is stuck: it runs 18 min awake (usually 6 min), no new line or step from it"));
}

#[test]
fn an_antigravity_session_whose_steps_stopped_is_ended_with_no_doctor() {
    let mut w = building(18);
    w.procs[3] = proc("103", "101", 18, "agy -p # Who does what");
    w.steps.insert(ANSWER.into(), live(18, 18, "run    tests"));
    assert!(watchkit::look_once(&mut w));
    assert_eq!(w.tasks, Vec::<String>::new());
    assert_eq!(w.ended, ["103"]);
    assert_eq!(
        w.said,
        ["watchdog: the runner Build Antigravity session stuck: ended, it goes on with the next source"]
    );
}

#[test]
fn a_hung_antigravity_fix_session_is_ended_with_no_doctor() {
    let answer = "/t/s/fix-1.txt";
    let mut w = Made {
        log: vec![
            ago(90, "[tools] start: Fix A"),
            ago(1, "[tools] start: Other worker item"),
        ],
        procs: vec![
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
        ],
        ..world()
    };
    w.alive(&["pr-watch-tools-runner"]);
    w.pane("pr-watch-tools-runner", "100");
    w.mtimes
        .insert(format!("{answer}.live"), (NOW - 65 * 60) * 1000);
    put_standing(
        &mut w,
        "standing-tools.json",
        &worker_standing("tools", Stage::Fix, 70, 101),
    );
    assert!(watchkit::look_once(&mut w));
    assert_eq!(w.tasks, Vec::<String>::new());
    assert_eq!(w.ended, ["103"]);
    assert_eq!(
        w.said,
        ["watchdog: the tools runner Fix Antigravity session stuck: ended, it goes on with the next source"]
    );
}

#[test]
fn a_build_whose_steps_went_on_after_its_doctor_gets_a_doctor_again_when_they_stop_again_and_never_a_restart(
) {
    let helps = || {
        doc("READY - doctor · ended the hung test")
            .then(|w| drop(w.steps.insert(ANSWER.into(), live(40, 0, "run    tests"))))
    };
    let mut w = Made {
        results: [helps(), helps()].into(),
        ..building(40)
    };
    w.steps.insert(ANSWER.into(), live(40, 20, "run    tests"));
    assert!(watchkit::look_once(&mut w));
    assert!(w.prompts[0].contains(&format!(
        "no new line or step from it since {}.",
        hm_ago(20)
    )));
    assert!(!watchkit::look_once(&mut w), "its steps go on");
    w.steps.insert(ANSWER.into(), live(40, 20, "run    tests"));
    assert!(watchkit::look_once(&mut w));
    assert_eq!(w.tasks, ["doctor", "doctor"]);
    assert_eq!(w.killed, Vec::<String>::new());
}

fn suite(minutes: i64) -> Made {
    let mut w = world();
    w.pane("pr-watch-tests", "100");
    w.log = vec![
        ago(
            minutes + 348,
            "tests v1.79.0: the full suite, beside the builds",
        ),
        ago(minutes + 333, "  suite abc1234: ALL CHECKS PASSED · 15 min"),
        ago(minutes + 332, "tests v1.79.0: passed"),
        ago(minutes, "tests v1.80.0: the full suite, beside the builds"),
    ];
    put_standing(
        &mut w,
        "standing-tests.json",
        &worker_standing("tests", Stage::Suite, minutes, 0),
    );
    w
}

#[test]
fn the_macs_sleep_is_noted_at_each_look_and_a_suite_52_min_old_that_slept_48_of_them_gets_no_doctor(
) {
    let notes = format!("{} 600\n{} 600\n", NOW - 53 * 60, NOW - 49 * 60);
    let mut slept = Made {
        asleep: Some(600 + 48 * 60),
        ..suite(52)
    };
    slept.set(".mac-sleep", &notes);
    assert!(!watchkit::look_once(&mut slept));
    assert_eq!(
        slept.file(".mac-sleep"),
        format!("{notes}{NOW} {}\n", 600 + 48 * 60)
    );
    let mut awake = Made {
        asleep: Some(600),
        results: [doc("READY - doctor · ended the hung test")].into(),
        ..suite(52)
    };
    awake.set(".mac-sleep", &notes);
    assert!(watchkit::look_once(&mut awake));
    assert_eq!(awake.tasks, ["doctor"]);
    assert_eq!(
        awake.file(".mac-sleep"),
        format!("{} 600\n{NOW} 600\n", NOW - 53 * 60)
    );
    let known = format!("{notes}{} {}\n", NOW - 60, 600 + 48 * 60);
    let mut unread = Made {
        asleep: None,
        ..suite(52)
    };
    unread.set(".mac-sleep", &known);
    assert!(!watchkit::look_once(&mut unread));
    assert_eq!(unread.file(".mac-sleep"), known);
}

#[test]
fn a_suite_slowed_by_47_min_of_dark_wake_gets_no_doctor_and_the_same_47_min_awake_it_does() {
    let looks = |dark: bool| {
        let mut w = Made {
            asleep: Some(600),
            mode: Mode { dark },
            results: [doc("READY - doctor · ended the hung test")].into(),
            ..suite(52)
        };
        w.set(".mac-sleep", &format!("{} 600\n", NOW - 53 * 60));
        for minutes in (0..=47).rev() {
            w.now = NOW - minutes * 60;
            watchkit::look_once(&mut w);
        }
        w
    };
    let dark = looks(true);
    assert_eq!(dark.tasks, Vec::<String>::new());
    assert!(dark
        .file(".mac-sleep")
        .ends_with(&format!("\n{NOW} {}\n", 600 + 47 * 60)));
    assert_eq!(dark.file(".mac-dark"), format!("{NOW} 600 {}\n", 47 * 60));
    let awake = looks(false);
    assert_eq!(awake.tasks, ["doctor"]);
    assert_eq!(awake.file(".mac-dark"), format!("{NOW} 600 0\n"));
}

#[test]
fn a_suite_that_hangs_50_min_after_6_h_asleep_is_stuck_for_its_50_min_awake_in_its_line_and_its_prompt(
) {
    let mut w = Made {
        asleep: Some(600 + 360 * 60),
        results: [doc("READY - doctor · ended the hung test")].into(),
        ..suite(410)
    };
    w.set(
        ".mac-sleep",
        &format!(
            "{} 600\n{} 600\n{} {}\n",
            NOW - 411 * 60,
            NOW - 405 * 60,
            NOW - 45 * 60,
            600 + 360 * 60
        ),
    );
    assert!(watchkit::look_once(&mut w));
    assert!(w.prompts[0]
        .contains("the tests job's suite is stuck: it runs 50 min awake (usually 15 min)"));
    assert!(w.said.contains(
        &"watchdog: the tests job suite stuck 50 min (usually 15 min): a doctor session is on it"
            .to_string()
    ));
}

#[test]
fn a_release_not_checked_out_ends_its_run_so_no_suite_is_stuck_and_no_doctor_comes() {
    let mut w = suite(60);
    w.log.push(ago(48, "tests v1.80.0: no checkout, trying again: fatal: Unable to create 'x/index.lock': File exists."));
    put_standing(
        &mut w,
        "standing-tests.json",
        &worker_standing("tests", Stage::Idle, 48, 0),
    );
    assert!(!watchkit::look_once(&mut w));
    assert_eq!(w.tasks, Vec::<String>::new());
}

#[test]
fn every_claude_session_silent_as_long_as_the_stuck_one_is_said_once_with_no_doctor_until_one_moves_again(
) {
    let mut w = Made {
        claude: (NOW - 250 * 60).to_f64(),
        ..hung()
    };
    assert!(!watchkit::look_once(&mut w));
    assert!(!watchkit::look_once(&mut w));
    assert_eq!(w.tasks, Vec::<String>::new());
    assert_eq!(
        w.said
            .iter()
            .filter(|line| line.starts_with("watchdog: no session is answering, waiting"))
            .count(),
        1
    );
    w.claude = (NOW - 60).to_f64();
    w.results = [doc("READY - doctor · found nothing")].into();
    assert!(watchkit::look_once(&mut w));
    assert_eq!(w.tasks, ["doctor"]);
}

#[test]
fn unreleased_commits_are_cut_when_the_tag_is_1_h_old_not_at_30_min_and_not_twice_in_an_hour() {
    let run = |tag_age: i64, unreleased: bool| {
        let mut w = Made {
            stop_at: 2,
            tag_at: NOW - tag_age,
            unreleased,
            ..world()
        };
        w.set(".release-kind", "minor\n");
        watchkit::run_watch(&mut w);
        w
    };
    assert!(run(1800, true).started.is_empty(), "30 min old");
    assert!(run(3600, false).started.is_empty(), "nothing after the tag");
    assert_eq!(run(24 * 3600, true).started.len(), 1, "none today yet");
    let mut w = run(3600, true);
    assert_eq!(
        w.started,
        ["pr-watch-release-again LANE= /usr/sbin/taskpolicy -c utility caffeinate -i /t/board-window/target/release/prw-dev run release"]
    );
    assert_eq!(
        w.said.last().unwrap(),
        "watchdog: unreleased commits on main: release cut"
    );
    w.tmux.remove("pr-watch-release-again");
    pass(&mut w);
    assert_eq!(w.started.len(), 1);
    w.now = NOW + 3600;
    pass(&mut w);
    assert_eq!(w.started.len(), 2);
}

#[test]
fn a_release_that_failed_and_is_tagged_on_origin_since_gets_no_doctor_and_no_cut() {
    let mut w = Made {
        stop_at: 4,
        tagged: vec!["v1.80.0".into()],
        ..world()
    };
    w.alive(&["pr-watch-tests", "pr-watch-queue"]);
    watching(&mut w, |w| {
        w.log = vec![ago(1, "  release v1.80.0 failed (see x)")];
    });
    assert!(w.tasks.is_empty() && w.started.is_empty());
    assert_eq!(
        without(&w.said, "is on it"),
        ["watchdog: the runner release v1.80.0 failed, since released"]
    );
}

#[test]
fn after_stop_the_watchdog_starts_no_daily_job() {
    let mut stopped = Made {
        stop_at: 1,
        tag_at: NOW - 3600,
        ..world()
    };
    stopped.files.clear();
    watchkit::run_watch(&mut stopped);
    assert_eq!(stopped.started, Vec::<String>::new());
}

#[test]
fn a_daily_look_that_fails_is_one_line_never_the_watchdogs_end() {
    let mut w = Made {
        fails: Fails {
            start: true,
            ..Fails::default()
        },
        ..world()
    };
    w.files.remove(".watchdog-finder");
    pass(&mut w);
    assert_eq!(w.said, ["watchdog: daily look failed (tmux is gone)"]);
}

#[test]
fn the_watchdog_starts_workers_up_to_the_count_and_leaves_the_rest() {
    let mut three = world();
    three.set("sessions.json", r#"{"bugs":{"workers":3}}"#);
    three.set(".watchdog-up", "pr-watch-bugs-3\n");
    watchkit::look_once(&mut three);
    assert_eq!(
        names(&three.started),
        ["pr-watch-bugs-3"],
        "a gone third worker starts again"
    );
    let mut two = world();
    two.set("sessions.json", r#"{"bugs":{"workers":2}}"#);
    two.set(".watchdog-up", "pr-watch-bugs-3\n");
    watchkit::look_once(&mut two);
    assert!(two.started.is_empty(), "over the count: not watched");
    let mut two = world();
    two.set("sessions.json", r#"{"refactor":{"workers":2}}"#);
    two.set(".watchdog-up", "pr-watch-refactor-2\n");
    watchkit::look_once(&mut two);
    assert_eq!(
        names(&two.started),
        ["pr-watch-refactor-2"],
        "two workers: a gone one starts again"
    );
    let mut one = world();
    one.set(".watchdog-up", "pr-watch-refactor-2\n");
    one.set("sessions.json", r#"{"refactor":{"workers":1}}"#);
    watchkit::look_once(&mut one);
    assert!(one.started.is_empty() && one.tasks.is_empty() && one.said.is_empty());
}

#[test]
fn the_refactor_finder_pass_starts_in_a_session_of_its_own_once_a_day() {
    let mut w = world();
    w.set(".watchdog-finder", &format!("{}\n", NOW - 25 * 3600));
    pass(&mut w);
    assert_eq!(w.started, ["pr-watch-finder LANE=refactor /usr/sbin/taskpolicy -c utility caffeinate -i /t/board-window/target/release/prw-dev run refactor-find"]);
    assert_eq!(w.file(".watchdog-finder"), format!("{NOW}\n"));
    pass(&mut w);
    assert_eq!(w.started.len(), 1);
}

#[test]
fn the_optimizer_pass_starts_in_a_session_of_its_own_once_a_day() {
    let mut w = world();
    w.set(".watchdog-optimizer", &format!("{}\n", NOW - 25 * 3600));
    pass(&mut w);
    assert_eq!(
        w.started,
        ["pr-watch-optimizer LANE=tools /usr/sbin/taskpolicy -c utility caffeinate -i /t/board-window/target/release/prw-dev run optimizer"]
    );
    assert_eq!(w.file(".watchdog-optimizer"), format!("{NOW}\n"));
    pass(&mut w);
    assert_eq!(w.started.len(), 1);
}

#[test]
fn the_lanes_it_saw_running_are_kept_and_a_planned_restart_is_left_to_start_itself() {
    let mut w = Made {
        log: vec![ago(2, "[bugs] start: x")],
        ..world()
    };
    w.alive(&["pr-watch-tests", "pr-watch-bugs"]);
    watchkit::look_once(&mut w);
    assert_eq!(w.file(".watchdog-up"), "pr-watch-bugs\npr-watch-tests\n");
    w.alive(&["pr-watch-tests"]);
    w.set(".restart-pr-watch-bugs", "");
    assert!(!watchkit::look_once(&mut w), "the restart starts it itself");
    assert_eq!(w.started, Vec::<String>::new());
    w.files.remove(".restart-pr-watch-bugs");
    assert!(watchkit::look_once(&mut w));
    assert_eq!(names(&w.started), ["pr-watch-bugs"]);
}

#[test]
fn a_step_by_hand_is_the_program_s_and_a_loop_s_own_ship_is_none() {
    let hand = regex::Regex::new(prw_dev::watchdog::lane::HAND).unwrap();
    for line in [
        "/t/dev/board-window/target/release/prw-dev run push abc1234",
        "/t/dev/board-window/target/release/prw-dev run fix",
        "/t/dev/board-window/target/release/prw-dev run park",
    ] {
        assert!(hand.is_match(line), "{line}");
    }
    for line in [
        "/t/dev/board-window/target/release/prw-dev run ship abc1234",
        "/t/dev/board-window/target/release/prw-dev run loop",
        "/w/target/debug/prw-dev run push abc1234",
        "/bin/bash /t/dev/run-queue.sh ship abc1234",
        "claude -p /t/dev/board-window/target/release/prw-dev run push abc1234",
    ] {
        assert!(!hand.is_match(line), "{line}");
    }
}

#[test]
fn a_loop_left_for_the_maintainer_is_said_once_until_it_runs_again() {
    let left = |w: &Made| {
        w.said
            .iter()
            .filter(|line| line.contains("left for the maintainer"))
            .count()
    };
    let mut w = world();
    w.alive(&[]);
    w.set_mark(
        "tests",
        "tries",
        &format!("{}\n{}\n{}\n{}\n", NOW - 60, NOW - 30, NOW - 10, NOW - 50),
    );
    for _ in 0..3 {
        watchkit::look_once(&mut w);
    }
    assert_eq!(left(&w), 1);
    w.alive(&["pr-watch-tests"]);
    watchkit::look_once(&mut w);
    w.alive(&[]);
    watchkit::look_once(&mut w);
    watchkit::look_once(&mut w);
    assert_eq!(left(&w), 2);
}

#[test]
fn a_refused_spawn_backs_off_10_min_and_gives_its_try_back() {
    let mut w = Made {
        log: vec![
            ago(9, "[tools] stopping: x"),
            ago(5, "[tools] the tools' queue is empty: waiting for an item"),
        ],
        ..world()
    };
    w.fails.spawn = true;
    w.set(".watchdog-up", "pr-watch-tools-runner\n");
    w.set_mark("tools", "seen", "1\n");
    watchkit::look_once(&mut w);
    watchkit::look_once(&mut w);
    assert_eq!(w.started, Vec::<String>::new());
    assert_eq!(w.mark("tools", "tries"), "");
    assert_eq!(
        w.said,
        ["watchdog: the Mac refused a new process (os error 35): no restarts for 10 min"]
    );
    w.now += 601;
    watchkit::look_once(&mut w);
    assert_eq!(names(&w.started), ["pr-watch-tools-runner"]);
}

#[test]
fn a_lane_gone_after_its_own_word_of_a_signal_says_so_and_starts_again() {
    let mut w = Made {
        log: vec![
            ago(2, "[tools]   build session: READY x"),
            ago(
                1,
                "[tools] ended by SIGTERM from outside: its build session 321 ended too",
            ),
        ],
        ..world()
    };
    w.alive(&[]);
    w.set(".watchdog-up", "pr-watch-tools-runner\n");
    watchkit::look_once(&mut w);
    assert_eq!(names(&w.started), ["pr-watch-tools-runner"]);
    assert_eq!(
        w.said,
        ["watchdog: the tools runner ended by SIGTERM from outside: its build session 321 ended too: started it again"]
    );
}

#[test]
fn a_stop_in_the_same_minute_as_first_marks_or_release_still_gets_a_doctor() {
    let mut first = Made {
        log: vec![ago(0, "start: X.")],
        results: [doc("READY - doctor · settled")].into(),
        stop_at: 3,
        ..world()
    };
    let active = Standing::new("queue", "queue", Stage::Build, NOW);
    put_standing(&mut first, "standing-queue.json", &active);
    watching(&mut first, |w| {
        w.log.push(ago(0, "stopping: boom"));
        put_standing(
            w,
            "standing-queue.json",
            &stop_standing("queue", StandingStop::Error, 0),
        );
    });
    assert_eq!(first.tasks, ["doctor"]);
    assert_eq!(first.started, ["pr-watch-queue FIRST="]);

    let release_line = ago(0, "  release v1.0.0 failed (see x)");
    let mut released = Made {
        log: vec![release_line.clone(), ago(0, "stopping: boom")],
        results: [doc("READY - doctor · settled")].into(),
        ..world()
    };
    released.set_mark("runner", "seen", &format!("{release_line}\n"));
    put_standing(
        &mut released,
        "standing-queue.json",
        &stop_standing("queue", StandingStop::Error, 0),
    );
    assert!(watchkit::look_once(&mut released));
    assert_eq!(released.tasks, ["doctor"]);
    assert_eq!(released.started, ["pr-watch-queue FIRST="]);
}

#[test]
fn a_synthesized_stop_on_empty_log_or_after_started_fires_only_once() {
    let mut empty = Made {
        results: [doc(""), doc("")].into(),
        ..world()
    };
    put_standing(
        &mut empty,
        "standing-queue.json",
        &stop_standing("queue", StandingStop::Error, 1),
    );
    assert!(watchkit::look_once(&mut empty));
    assert_eq!(empty.tasks.len(), 1);
    assert!(!watchkit::look_once(&mut empty));
    assert_eq!(empty.tasks.len(), 1);

    let mut started = Made {
        log: vec![ago(5, "started: runner")],
        results: [doc(""), doc("")].into(),
        ..world()
    };
    put_standing(
        &mut started,
        "standing-queue.json",
        &stop_standing("queue", StandingStop::Error, 1),
    );
    assert!(watchkit::look_once(&mut started));
    assert_eq!(started.tasks.len(), 1);
    started.log.push(ago(1, "cleaned up"));
    assert!(!watchkit::look_once(&mut started));
    assert_eq!(started.tasks.len(), 1);
}

#[test]
fn a_dead_or_stale_ship_standing_does_not_set_the_waited_mark() {
    let mut w = world();
    w.alive(&["pr-watch-queue"]);
    w.pane("pr-watch-queue", "100");
    w.procs = vec![proc(
        "100",
        "1",
        600,
        "/t/board-window/target/release/prw-dev run loop",
    )];
    let mut runner = worker_standing("queue", Stage::Build, 1, 100);
    runner.at = NOW;
    put_standing(&mut w, "standing-queue.json", &runner);

    let mut ship = Standing::new("queue", "queue", Stage::Push, NOW - 60);
    ship.set_wait(prw_dev::standing::WaitWhy::Lock, None, NOW - 60);
    ship.pid = 999_999;
    ship.at = NOW - 30;
    put_standing(&mut w, "standing-queue-ship.json", &ship);
    watchkit::look_once(&mut w);
    assert_eq!(w.mark("runner", "waited"), "");

    w.procs.push(proc(
        "101",
        "100",
        1,
        "/t/board-window/target/release/prw-dev run ship abc1234",
    ));
    ship.pid = 101;
    ship.at = NOW - 120;
    put_standing(&mut w, "standing-queue-ship.json", &ship);
    watchkit::look_once(&mut w);
    assert_eq!(w.mark("runner", "waited"), "");

    ship.pid = 999_999;
    ship.at = NOW - 30;
    put_standing(&mut w, "standing-queue-ship.json", &ship);
    watchkit::look_once(&mut w);
    assert_eq!(w.mark("runner", "waited"), "");

    ship.pid = 101;
    put_standing(&mut w, "standing-queue-ship.json", &ship);
    watchkit::look_once(&mut w);
    assert_eq!(w.mark("runner", "waited"), format!("{NOW}\n"));
}

fn ups(w: &Made) -> usize {
    w.wrote
        .iter()
        .filter(|name| *name == ".watchdog-up")
        .count()
}

#[test]
fn a_high_process_count_holds_the_looks_back_but_the_heartbeat_still_beats_with_the_same_lanes() {
    let mut w = Made {
        stop_at: 2,
        processes: Some((70, 100)),
        ..world()
    };
    w.set(".process-high", "high");
    w.set(".watchdog-up", "pr-watch-queue\npr-watch-bugs\n");
    watchkit::run_watch(&mut w);
    assert_eq!(ups(&w), 1);
    assert_eq!(w.file(".watchdog-up"), "pr-watch-queue\npr-watch-bugs\n");
    assert!(w.started.is_empty() && w.tasks.is_empty());
}

#[test]
fn a_high_process_count_with_no_heartbeat_yet_writes_one() {
    let mut w = Made {
        stop_at: 2,
        processes: Some((70, 100)),
        ..world()
    };
    w.set(".process-high", "high");
    watchkit::run_watch(&mut w);
    assert_eq!(ups(&w), 1);
    assert!(w.files.contains_key(".watchdog-up"));
}

#[test]
fn a_process_count_back_to_calm_lets_the_looks_work_in_the_same_pass() {
    let mut w = Made {
        stop_at: 2,
        processes: Some((10, 100)),
        ..world()
    };
    w.set(".process-high", "high");
    watchkit::run_watch(&mut w);
    assert_eq!(w.file(".process-high"), "");
    assert!(w.file(".watchdog-up").contains("pr-watch-tests\n"));
}

#[test]
fn an_unread_holds_file_starts_no_dead_lane_and_starts_it_when_good_again() {
    let mut w = Made {
        holds: Err("state/holds.json does not parse: EOF; fix or delete it".into()),
        ..world()
    };
    w.alive(&[]);
    w.set(".watchdog-up", "pr-watch-bugs\n");
    assert!(!watchkit::look_once(&mut w));
    assert!(!watchkit::look_once(&mut w));
    assert_eq!(w.started, Vec::<String>::new());
    assert_eq!(
        w.said,
        ["watchdog: state/holds.json does not parse: EOF; fix or delete it: nothing is started until it is read again"]
    );

    w.holds = Ok(prw_dev::control::holds::Holds::default());
    assert!(watchkit::look_once(&mut w));
    assert_eq!(w.started, ["pr-watch-bugs FIRST="]);
    assert_eq!(w.said[1], "watchdog: state/holds.json is read again");
}

#[test]
fn doctor_result_with_shell_metachars_in_sha_is_rejected() {
    for bad_sha in [
        "abc1234;touch",
        "abc1234$(id)",
        "abc123",
        "zzzzzzz",
        "abc1234; touch pwn",
    ] {
        let mut rel = Made {
            results: [doc(&format!("READY {bad_sha} doctor · fixed"))].into(),
            log: vec![ago(1, "  release v1.80.0 failed (see x)")],
            ..world()
        };
        rel.alive(&["pr-watch-tests", "pr-watch-queue"]);
        watchkit::look_once(&mut rel);
        assert!(
            rel.started.is_empty(),
            "release doctor bad sha {bad_sha:?} started: {:?}",
            rel.started
        );

        let mut down = Made {
            results: [doc(&format!("READY {bad_sha} doctor · fixed"))].into(),
            log: vec![ago(1, "stopping: the build session did not finish")],
            ..world()
        };
        down.alive(&["pr-watch-tests"]);
        down.set(".watchdog-up", "pr-watch-queue\n");
        put_standing(
            &mut down,
            "standing-queue.json",
            &stop_standing("queue", StandingStop::Error, 1),
        );
        watchkit::look_once(&mut down);
        assert_eq!(down.tasks, ["doctor"], "doctor should run for {bad_sha:?}");
        assert!(
            down.started.is_empty(),
            "down doctor bad sha {bad_sha:?} started: {:?}",
            down.started
        );
    }
}
