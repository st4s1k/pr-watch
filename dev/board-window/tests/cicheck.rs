use crate::common::fresh;
use prw_dev::cmds::systemsrun::COPY;
use prw_dev::error::Error;
use prw_dev::errors::runner::RunnerErrors;
use prw_dev::ship::cargo::{Cargo, Checks, BOARD_CRATES, GUARD_TESTS, RULES_TESTS};
use prw_dev::ship::cicheck::{
    CiCheck, CiOutcome, CiRunStatus, CiUnavailable, CiWorld, RunCancelled, FIND_POLL_SECS,
    FIND_SECS, OWN_BRANCHES, POLL_SECS, PUSH_TRIES, PUSH_WAIT_SECS, RUNNER_TRIES, RUNNER_WAIT_SECS,
    SHIP_BRANCH, TRAIN_BRANCH,
};
use prw_dev::ship::ciworld::RealCi;
use prw_dev::ship::underway::NotStarted;
use prw_dev::ship::world::Real;
use std::cell::{Cell, RefCell};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;

struct FakeCi {
    tree: Option<String>,
    refusals: Cell<u32>,
    runs: RefCell<Vec<Option<Vec<String>>>>,
    statuses: RefCell<Vec<CiRunStatus>>,
    stopped: bool,
    in_flight: bool,
    now: Cell<u64>,
    pushed: RefCell<Vec<(String, String)>>,
    recorded: RefCell<Vec<(String, String)>>,
    said: RefCell<Vec<String>>,
    slept: RefCell<Vec<u64>>,
    unavailable: RefCell<Option<CiUnavailable>>,
    cancelled: RefCell<Vec<String>>,
    reruns: RefCell<Vec<String>>,
    reruns_refused: bool,
}

impl FakeCi {
    fn new(tree: Option<&str>) -> Self {
        Self {
            tree: tree.map(String::from),
            refusals: Cell::new(0),
            runs: RefCell::new(vec![]),
            statuses: RefCell::new(vec![]),
            stopped: false,
            in_flight: false,
            now: Cell::new(1_000),
            pushed: RefCell::new(vec![]),
            recorded: RefCell::new(vec![]),
            said: RefCell::new(vec![]),
            slept: RefCell::new(vec![]),
            unavailable: RefCell::new(None),
            cancelled: RefCell::new(vec![]),
            reruns: RefCell::new(vec![]),
            reruns_refused: false,
        }
    }
}

impl CiWorld for FakeCi {
    fn tree_of(&self, _sha: &str) -> Option<String> {
        self.tree.clone()
    }
    fn push_ref(&self, sha: &str, branch: &str) -> Result<(), Error> {
        self.pushed
            .borrow_mut()
            .push((sha.to_string(), branch.to_string()));
        let left = self.refusals.get();
        self.refusals.set(left.saturating_sub(1));
        if left == 0 {
            Ok(())
        } else {
            let why = format!("! [remote rejected] {sha} (cannot lock ref)");
            Err(Error::Refused(why))
        }
    }
    fn cancel(&self, run_id: &str) {
        self.cancelled.borrow_mut().push(run_id.to_string());
    }
    fn rerun(&self, run_id: &str) -> bool {
        self.reruns.borrow_mut().push(run_id.to_string());
        !self.reruns_refused
    }
    fn list_runs(&self, _sha: &str, _branch: &str) -> Option<Vec<String>> {
        let mut runs = self.runs.borrow_mut();
        if runs.len() > 1 {
            runs.remove(0)
        } else {
            runs.first().cloned().unwrap_or(Some(vec![]))
        }
    }
    fn run_status(&self, _run_id: &str) -> CiRunStatus {
        let mut statuses = self.statuses.borrow_mut();
        if statuses.len() > 1 {
            statuses.remove(0)
        } else {
            statuses.first().cloned().unwrap_or(CiRunStatus::Running)
        }
    }
    fn record_checked(&self, sha: &str, tree: &str) -> bool {
        self.recorded
            .borrow_mut()
            .push((sha.to_string(), tree.to_string()));
        true
    }
    fn sleep(&self, seconds: u64) {
        self.slept.borrow_mut().push(seconds);
        self.now.set(self.now.get() + seconds);
    }
    fn now(&self) -> u64 {
        self.now.get()
    }
    fn stopped(&self) -> bool {
        self.stopped
    }
    fn say(&self, line: &str) {
        self.said.borrow_mut().push(line.to_string());
    }
    fn train_in_flight(&self) -> bool {
        self.in_flight
    }
    fn unavailable_streak(&self) -> u32 {
        self.unavailable.borrow().as_ref().map_or(0, |u| u.streak)
    }
    fn record_unavailable(&self, streak: u32, why: &str) {
        *self.unavailable.borrow_mut() = Some(CiUnavailable {
            streak,
            why: why.to_string(),
            time: jiff::Zoned::now().strftime("%Y-%m-%d %H:%M").to_string(),
        });
    }
    fn clear_unavailable(&self) {
        *self.unavailable.borrow_mut() = None;
    }
}

fn checked_until<W: CiWorld>(
    w: &W,
    sha: &str,
    stop: &dyn Fn() -> bool,
) -> Result<CiOutcome, RunCancelled> {
    CiCheck::finished(CiCheck::start(w, sha, stop), stop)
}

fn checked<W: CiWorld>(w: &W, sha: &str) -> CiOutcome {
    CiCheck::settled(checked_until(w, sha, &|| false))
}

#[test]
fn an_unavailable_ci_logs_why_and_a_train_in_flight_keeps_its_branch() {
    let w = FakeCi {
        in_flight: true,
        refusals: Cell::new(u32::MAX),
        ..FakeCi::new(Some("tree1"))
    };
    *w.runs.borrow_mut() = vec![Some(vec![])];
    assert!(matches!(
        checked(&w, "aaabbbccc"),
        CiOutcome::Unavailable(_)
    ));
    assert_eq!(w.pushed.borrow()[0].1, SHIP_BRANCH);
    let said = w.said.borrow().last().cloned().unwrap();
    assert!(
        said.contains("Linux CI unavailable: could not push ci/check/ship"),
        "{said}"
    );
    let now = jiff::Zoned::now();
    let log = [format!(
        "{} [refactor] {said}",
        now.strftime("%Y-%m-%d %H:%M")
    )];
    assert_eq!(
        prw_dev::reader::lanes::not_applied(&log, now.timestamp()),
        []
    );
}

#[test]
fn a_refused_push_is_tried_three_times_before_this_mac_checks() {
    for (refusals, tries) in [(0, 1), (1, 2), (2, 3)] {
        let w = FakeCi {
            refusals: Cell::new(refusals),
            ..FakeCi::new(Some("tree1"))
        };
        *w.runs.borrow_mut() = vec![Some(vec![]), Some(vec!["10".into()])];
        *w.statuses.borrow_mut() = vec![CiRunStatus::Green];
        let out = checked(&w, "aaabbbccc");
        assert!(matches!(out, CiOutcome::Green { .. }), "{refusals} {out:?}");
        assert_eq!(w.pushed.borrow().len(), tries);
        assert_eq!(*w.slept.borrow(), vec![PUSH_WAIT_SECS; tries - 1]);
    }

    let w = FakeCi {
        refusals: Cell::new(3),
        ..FakeCi::new(Some("tree1"))
    };
    assert_eq!(
        checked(&w, "aaabbbccc"),
        CiOutcome::Unavailable(
            "could not push ci/check/train: ! [remote rejected] aaabbbccc (cannot lock ref)".into()
        )
    );
    assert_eq!(w.pushed.borrow().len(), 3);
    assert_eq!(*w.slept.borrow(), [PUSH_WAIT_SECS; 2]);
}

#[test]
fn ci_unavailable_reports_error_on_second_consecutive_and_resets_on_green_or_red() {
    let w = FakeCi {
        refusals: Cell::new(u32::MAX),
        ..FakeCi::new(Some("tree1"))
    };
    *w.runs.borrow_mut() = vec![Some(vec![])];
    let errors_now = |w: &FakeCi| {
        let data = serde_json::json!({ "ci_unavailable": *w.unavailable.borrow() });
        RunnerErrors::of(&data, &jiff::Zoned::now())
    };

    assert!(matches!(checked(&w, "aaa1111"), CiOutcome::Unavailable(_)));
    assert_eq!(w.unavailable_streak(), 1);
    assert_eq!(errors_now(&w), Vec::<serde_json::Value>::new());

    assert!(matches!(checked(&w, "bbb2222"), CiOutcome::Unavailable(_)));
    assert_eq!(w.unavailable_streak(), 2);
    let rows = errors_now(&w);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(
        rows[0]["message"]
            .as_str()
            .unwrap_or("")
            .contains("Linux CI unavailable (2x): could not push ci/check/train"),
        "{rows:?}"
    );

    w.refusals.set(0);
    *w.runs.borrow_mut() = vec![Some(vec![]), Some(vec!["10".into()])];
    *w.statuses.borrow_mut() = vec![CiRunStatus::Green];
    assert!(matches!(checked(&w, "ccc3333"), CiOutcome::Green { .. }));
    assert_eq!(w.unavailable_streak(), 0);
    assert_eq!(errors_now(&w), Vec::<serde_json::Value>::new());

    w.refusals.set(u32::MAX);
    *w.runs.borrow_mut() = vec![Some(vec![])];
    assert!(matches!(checked(&w, "ddd4444"), CiOutcome::Unavailable(_)));
    assert!(matches!(checked(&w, "eee5555"), CiOutcome::Unavailable(_)));
    let again = errors_now(&w);
    assert_eq!(again.len(), 1);
    assert_eq!(again[0]["id"], rows[0]["id"]);

    w.refusals.set(0);
    *w.runs.borrow_mut() = vec![Some(vec![]), Some(vec!["20".into()])];
    *w.statuses.borrow_mut() = vec![CiRunStatus::Red {
        bad: vec!["x".into()],
        log: "/t/ci.log".into(),
    }];
    assert!(matches!(checked(&w, "fff6666"), CiOutcome::Red { .. }));
    assert_eq!(w.unavailable_streak(), 0);
    assert_eq!(errors_now(&w), Vec::<serde_json::Value>::new());
}

#[test]
fn ci_check_pushes_to_train_branch_polls_records_checked_and_keeps_ref() {
    let w = FakeCi::new(Some("tree123"));
    *w.runs.borrow_mut() = vec![Some(vec![]), Some(vec![]), Some(vec!["20".into()])];
    *w.statuses.borrow_mut() = vec![CiRunStatus::Running, CiRunStatus::Green];
    let out = checked(&w, "abcdef1234567");
    assert_eq!(
        out,
        CiOutcome::Green {
            tree: "tree123".into()
        }
    );
    assert_eq!(
        w.pushed.borrow().as_slice(),
        [("abcdef1234567".into(), TRAIN_BRANCH.into())]
    );
    assert_eq!(TRAIN_BRANCH, "ci/check/train");
    assert_eq!(
        w.recorded.borrow().as_slice(),
        [("abcdef1234567".into(), "tree123".into())]
    );
    assert_eq!(w.slept.borrow().as_slice(), [FIND_POLL_SECS, POLL_SECS]);
}

#[test]
fn ci_check_surfaces_red_failures_and_falls_back_on_unavailable() {
    let red = FakeCi::new(Some("tree999"));
    *red.runs.borrow_mut() = vec![Some(vec![]), Some(vec!["55".into()])];
    *red.statuses.borrow_mut() = vec![CiRunStatus::Red {
        bad: vec!["prw::x y::z".into()],
        log: "/t/ci.log".into(),
    }];
    assert_eq!(
        checked(&red, "1122334455"),
        CiOutcome::Red {
            bad: vec!["prw::x y::z".into()],
            log: "/t/ci.log".into(),
        }
    );
    assert_eq!(
        red.pushed.borrow().as_slice(),
        [("1122334455".into(), TRAIN_BRANCH.into())]
    );
    assert!(red.recorded.borrow().is_empty());

    let push_fail = FakeCi {
        refusals: Cell::new(u32::MAX),
        ..FakeCi::new(Some("tree1"))
    };
    *push_fail.runs.borrow_mut() = vec![Some(vec![])];
    assert!(matches!(
        checked(&push_fail, "aaabbbccc"),
        CiOutcome::Unavailable(_)
    ));

    let timeout = FakeCi::new(Some("tree2"));
    *timeout.runs.borrow_mut() = vec![Some(vec![])];
    assert!(matches!(
        checked(&timeout, "deadbeef123"),
        CiOutcome::Unavailable(_)
    ));
    assert!(timeout.now.get() >= 1_000 + FIND_SECS);
}

#[test]
fn an_own_check_never_sleeps_looks_at_its_pace_and_records_its_green() {
    let w = FakeCi::new(Some("tree123"));
    *w.runs.borrow_mut() = vec![Some(vec![]), Some(vec!["20".into()])];
    *w.statuses.borrow_mut() = vec![CiRunStatus::Running, CiRunStatus::Green];
    let mut run = CiCheck::own_start(&w, "abcdef1234567", OWN_BRANCHES[0]).unwrap();
    assert_eq!(CiCheck::own_look(&w, &mut run), None);
    assert_eq!(CiCheck::own_look(&w, &mut run), None, "too early to look");
    w.now.set(w.now.get() + POLL_SECS);
    assert_eq!(
        CiCheck::own_look(&w, &mut run),
        Some(CiOutcome::Green {
            tree: "tree123".into()
        })
    );
    assert!(w.slept.borrow().is_empty());
    assert_eq!(
        w.pushed.borrow().as_slice(),
        [("abcdef1234567".into(), "ci/check/own-1".into())]
    );
    assert_eq!(
        w.recorded.borrow().as_slice(),
        [("abcdef1234567".into(), "tree123".into())]
    );
    assert_eq!(
        w.said.borrow().as_slice(),
        ["  abcdef1 is checked alone while it waits (ci/check/own-1)"]
    );
}

#[test]
fn an_own_check_the_cloud_does_not_run_counts_no_unavailable_ci() {
    let refused = FakeCi {
        refusals: Cell::new(u32::MAX),
        ..FakeCi::new(Some("tree1"))
    };
    let mut run = CiCheck::own_start(&refused, "aaabbbccc", OWN_BRANCHES[0]).unwrap();
    for _ in 1..PUSH_TRIES {
        assert_eq!(CiCheck::own_look(&refused, &mut run), None);
        assert_eq!(CiCheck::own_look(&refused, &mut run), None, "too early");
        refused.now.set(refused.now.get() + PUSH_WAIT_SECS);
    }
    assert!(matches!(
        CiCheck::own_look(&refused, &mut run),
        Some(CiOutcome::Unavailable(_))
    ));
    assert_eq!(refused.pushed.borrow().len(), 3);
    assert!(refused.slept.borrow().is_empty());

    let w = FakeCi::new(Some("tree1"));
    let mut run = CiCheck::own_start(&w, "aaabbbccc", OWN_BRANCHES[1]).unwrap();
    assert_eq!(CiCheck::own_look(&w, &mut run), None);
    w.now.set(w.now.get() + FIND_SECS);
    assert!(matches!(
        CiCheck::own_look(&w, &mut run),
        Some(CiOutcome::Unavailable(_))
    ));
    for one in [&refused, &w] {
        assert_eq!(one.unavailable_streak(), 0);
        assert!(!one.said.borrow().iter().any(|l| l.contains("this Mac")));
    }
}

#[test]
fn an_own_check_nobody_needs_any_more_is_cancelled_once() {
    let w = FakeCi::new(Some("tree1"));
    *w.runs.borrow_mut() = vec![Some(vec![]), Some(vec!["20".into()])];
    let mut run = CiCheck::own_start(&w, "aaabbbccc", OWN_BRANCHES[0]).unwrap();
    assert_eq!(CiCheck::own_look(&w, &mut run), None);
    run.cancel(&w);
    assert_eq!(w.cancelled.borrow().as_slice(), ["20"]);

    let unseen = FakeCi::new(Some("tree1"));
    *unseen.runs.borrow_mut() = vec![Some(vec!["10".into()])];
    let mut run = CiCheck::own_start(&unseen, "aaabbbccc", OWN_BRANCHES[0]).unwrap();
    run.cancel(&unseen);
    assert!(unseen.cancelled.borrow().is_empty(), "an old run stays");
}

#[test]
fn a_run_that_must_stop_is_cancelled_and_counts_as_nothing_checked() {
    let w = FakeCi::new(Some("tree1"));
    *w.runs.borrow_mut() = vec![Some(vec![]), Some(vec!["20".into()])];
    *w.statuses.borrow_mut() = vec![CiRunStatus::Running];
    assert_eq!(checked_until(&w, "aaabbbccc", &|| true), Err(RunCancelled));
    assert_eq!(w.cancelled.borrow().as_slice(), ["20"]);
    assert!(w.recorded.borrow().is_empty());
    assert!(w
        .said
        .borrow()
        .iter()
        .all(|line| !line.contains("unavailable")));
    assert_eq!(w.unavailable_streak(), 0);
    assert!(w.slept.borrow().is_empty());
}

#[test]
fn a_run_that_has_an_outcome_keeps_it_when_the_stop_comes_in_the_same_poll() {
    let w = FakeCi::new(Some("tree1"));
    *w.runs.borrow_mut() = vec![Some(vec![]), Some(vec!["20".into()])];
    *w.statuses.borrow_mut() = vec![CiRunStatus::Red {
        bad: vec!["t::x".into()],
        log: "/t/ci.log".into(),
    }];
    assert_eq!(
        checked_until(&w, "aaabbbccc", &|| true),
        Ok(CiOutcome::Red {
            bad: vec!["t::x".into()],
            log: "/t/ci.log".into(),
        })
    );
    assert!(w.cancelled.borrow().is_empty());
}

#[test]
fn a_run_that_never_stops_goes_to_its_end_and_a_cancel_that_finds_no_run_still_ends_the_look() {
    let w = FakeCi::new(Some("tree1"));
    *w.runs.borrow_mut() = vec![Some(vec![]), Some(vec!["20".into()])];
    *w.statuses.borrow_mut() = vec![CiRunStatus::Running, CiRunStatus::Green];
    let polls = Cell::new(0);
    let green = checked_until(&w, "aaabbbccc", &|| {
        polls.set(polls.get() + 1);
        false
    });
    assert_eq!(
        green,
        Ok(CiOutcome::Green {
            tree: "tree1".into()
        })
    );
    assert!(polls.get() >= 1);
    assert!(w.cancelled.borrow().is_empty());

    let lost = FakeCi::new(Some("tree1"));
    *lost.runs.borrow_mut() = vec![Some(vec![]), None];
    assert_eq!(
        checked_until(&lost, "aaabbbccc", &|| true),
        Err(RunCancelled)
    );
    assert!(lost.cancelled.borrow().is_empty());
    assert!(lost.slept.borrow().is_empty());
}

fn under_way(runs: Vec<Option<Vec<String>>>) -> FakeCi {
    let w = FakeCi::new(Some("tree1"));
    *w.runs.borrow_mut() = runs;
    *w.statuses.borrow_mut() = vec![CiRunStatus::Green];
    w
}

#[test]
fn a_run_left_alone_for_ten_minutes_still_gives_its_real_outcome_and_records_its_green() {
    let (none, there) = (Some(vec![]), Some(vec!["20".to_string()]));
    for (runs, slept) in [
        (vec![none.clone(), there.clone()], vec![]),
        (vec![none, None, there], vec![FIND_POLL_SECS]),
    ] {
        let w = under_way(runs);
        let run = CiCheck::start(&w, "aaabbbccc", &|| false).ok().unwrap();
        assert_eq!(w.pushed.borrow().len(), 1, "the cloud works from the start");
        w.now.set(w.now.get() + 600);
        assert_eq!(
            run.finish(&|| false),
            Ok(CiOutcome::Green {
                tree: "tree1".into()
            })
        );
        assert_eq!(*w.slept.borrow(), slept);
        assert_eq!(
            w.recorded.borrow().as_slice(),
            [("aaabbbccc".into(), "tree1".into())]
        );
    }
}

#[test]
fn a_cancelled_run_records_nothing_and_counts_no_unavailable_ci() {
    let w = under_way(vec![Some(vec![]), Some(vec!["20".into()])]);
    let run = CiCheck::start(&w, "aaabbbccc", &|| false).ok().unwrap();
    run.cancel();
    assert_eq!(w.cancelled.borrow().as_slice(), ["20"]);
    assert!(w.recorded.borrow().is_empty());
    assert_eq!(w.unavailable_streak(), 0);
}

fn pushed_again(statuses: Vec<CiRunStatus>) -> FakeCi {
    let w = under_way(vec![Some(vec!["20".into()])]);
    *w.statuses.borrow_mut() = statuses;
    w
}

fn stopped_run() -> CiRunStatus {
    CiRunStatus::Other("linux-check did not succeed".into())
}

fn green() -> CiOutcome {
    CiOutcome::Green {
        tree: "tree1".into(),
    }
}

#[test]
fn a_commit_whose_run_was_cancelled_gets_that_run_again_at_the_start() {
    let w = under_way(vec![Some(vec![]), Some(vec!["20".into()])]);
    let run = CiCheck::start(&w, "aaabbbccc", &|| false).ok().unwrap();
    run.cancel();
    assert_eq!(w.cancelled.borrow().as_slice(), ["20"]);

    *w.statuses.borrow_mut() = vec![stopped_run(), CiRunStatus::Running, CiRunStatus::Green];
    let run = CiCheck::start(&w, "aaabbbccc", &|| false).ok().unwrap();
    assert_eq!(
        w.reruns.borrow().as_slice(),
        ["20"],
        "the cloud works from the start"
    );
    assert_eq!(w.pushed.borrow().len(), 1, "a push would start nothing");
    assert_eq!(run.finish(&|| false), Ok(green()));
    assert_eq!(w.reruns.borrow().len(), 1);
    assert_eq!(*w.slept.borrow(), [POLL_SECS; 2]);
    assert_eq!(
        w.recorded.borrow().as_slice(),
        [("aaabbbccc".into(), "tree1".into())]
    );
}

#[test]
fn a_commit_whose_run_still_goes_on_or_is_green_is_followed_and_not_started_again() {
    for statuses in [
        vec![CiRunStatus::Running, CiRunStatus::Green],
        vec![CiRunStatus::Green],
    ] {
        let w = pushed_again(statuses);
        assert_eq!(checked(&w, "aaabbbccc"), green());
        assert!(w.pushed.borrow().is_empty());
        assert!(w.reruns.borrow().is_empty());
        assert_eq!(w.recorded.borrow().len(), 1);
    }
}

#[test]
fn a_followed_run_that_ends_cancelled_runs_again_once() {
    let w = pushed_again(vec![
        CiRunStatus::Running,
        stopped_run(),
        CiRunStatus::Green,
    ]);
    assert_eq!(checked(&w, "aaabbbccc"), green());
    assert_eq!(w.reruns.borrow().as_slice(), ["20"]);

    let w = pushed_again(vec![CiRunStatus::Running, stopped_run()]);
    assert!(matches!(
        checked(&w, "aaabbbccc"),
        CiOutcome::Unavailable(_)
    ));
    assert_eq!(w.reruns.borrow().len(), 1);
}

#[test]
fn a_followed_run_that_ends_red_is_red_and_one_that_was_red_runs_again() {
    let red = CiRunStatus::Red {
        bad: vec!["t::x".into()],
        log: "/t/ci.log".into(),
    };
    let w = pushed_again(vec![CiRunStatus::Running, red.clone()]);
    assert!(matches!(checked(&w, "aaabbbccc"), CiOutcome::Red { .. }));
    assert!(w.reruns.borrow().is_empty());

    let w = pushed_again(vec![red, CiRunStatus::Green]);
    assert_eq!(checked(&w, "aaabbbccc"), green());
    assert_eq!(w.reruns.borrow().as_slice(), ["20"]);
}

#[test]
fn a_run_github_does_not_start_again_is_tried_three_times_before_this_mac_checks() {
    let w = FakeCi {
        reruns_refused: true,
        ..pushed_again(vec![stopped_run()])
    };
    assert_eq!(
        checked(&w, "aaabbbccc"),
        CiOutcome::Unavailable("GitHub did not start the run again".into())
    );
    assert_eq!(w.reruns.borrow().len(), 3);
    assert_eq!(*w.slept.borrow(), [PUSH_WAIT_SECS; 2]);
}

#[test]
fn a_start_makes_every_push_try_itself_and_a_stop_ends_it_between_two() {
    let refused = || FakeCi {
        refusals: Cell::new(u32::MAX),
        ..under_way(vec![Some(vec![])])
    };
    let w = refused();
    let Err(NotStarted::Unavailable(why)) = CiCheck::start(&w, "aaabbbccc", &|| false) else {
        panic!("a refused push starts nothing");
    };
    assert!(why.starts_with("could not push ci/check/train: "), "{why}");
    assert_eq!(w.pushed.borrow().len(), 3);
    assert_eq!(w.unavailable_streak(), 1);

    let w = refused();
    assert!(matches!(
        CiCheck::start(&w, "aaabbbccc", &|| true),
        Err(NotStarted::Cancelled)
    ));
    assert_eq!(w.pushed.borrow().len(), 1);
    assert_eq!(w.unavailable_streak(), 0);
}

#[test]
fn the_kept_build_pins_the_rust_version_for_every_check() {
    let kept = workflow(KEPT_BUILD);
    assert!(
        kept.contains(&format!("RUST_VERSION=\"{}\"\n", Cargo::RUST_VERSION)),
        "the kept build misses {}",
        Cargo::RUST_VERSION
    );
    assert!(
        kept.contains("--component rustfmt,clippy"),
        "rustup takes comma-separated components"
    );
    for name in ["linux-check.yml", "rust.yml", "kept-builds.yml"] {
        let text = workflow(name);
        assert!(
            text.contains("uses: ./.github/actions/kept-build\n"),
            "{name} gets Rust another way"
        );
        assert!(
            !text.contains("rustup") && !text.contains("RUSTFLAGS"),
            "{name} has a toolchain or flags of its own"
        );
    }
    assert!(
        workflow("rust.yml").contains("!ci/check/**"),
        "rust.yml must exclude ci/check/**"
    );
}

#[test]
fn only_main_keeps_built_dependencies_and_every_other_run_reads_them() {
    for name in ["linux-check.yml", "rust.yml"] {
        let text = workflow(name);
        assert!(
            !text.contains("actions/cache") && !text.contains("save:"),
            "{name} keeps a build"
        );
    }
    let saver = workflow("kept-builds.yml");
    assert!(
        saver.contains("    if: github.ref == 'refs/heads/main'\n"),
        "{saver}"
    );
    assert!(saver.contains("branches: [\"main\"]"), "{saver}");
    assert!(saver.contains("cancel-in-progress: false"), "{saver}");
    assert!(saver.contains("max-parallel: 3"), "{saver}");
    let kept = workflow(KEPT_BUILD);
    assert!(!kept.contains("actions/cache@"), "{kept}");
    let misses = "if: inputs.save == 'true' && steps.kept.outputs.cache-hit != 'true'\n";
    for name in [
        "Build dependencies",
        "Keep dependencies only",
        "Save dependencies",
    ] {
        let at = kept.find(&format!("    - name: {name}\n")).unwrap();
        let guard = kept[at..].lines().nth(1).unwrap();
        assert_eq!(guard.trim(), misses.trim(), "{name}");
    }
    assert!(
        !kept.contains("github.run_id"),
        "one kept build per set of dependencies, not one per run"
    );
}

#[test]
fn a_kept_build_is_built_with_the_flags_of_the_jobs_that_read_it() {
    let linux = workflow("linux-check.yml");
    let rust = workflow("rust.yml");
    let kept = workflow(KEPT_BUILD);
    let dev = " -p prw-app -p prw-window --features dev";
    let dev_clippy = "clippy -p prw-app -p prw-window --all-targets --features dev";
    let board_clippy = "clippy --manifest-path dev/board-window/Cargo.toml --all-targets";
    for (kind, reader, flags) in [
        ("lint", job(&linux, "lint"), "clippy --all-targets"),
        ("lint", job(&linux, "lint"), dev_clippy),
        ("lint", job(&linux, "lint"), " -p ticket-workflow"),
        ("lint", job(&linux, "lint"), " -p prw-ui --test all"),
        ("dev", job(&linux, "dev"), board_clippy),
        ("dev", job(&linux, "dev"), dev),
        ("linux", job(&linux, "linux"), "nextest run --no-run\n"),
        ("board", job(&linux, "board"), "build -p prw-host\n"),
        (
            "board",
            job(&linux, "board"),
            " --manifest-path dev/board-window/Cargo.toml",
        ),
        ("windows|macos", &rust, "clippy --lib --bins"),
        ("windows|macos", &rust, "clippy --all-targets"),
        ("windows|macos", &rust, dev),
    ] {
        let (_, arm) = kept.split_once(&format!("\n          {kind})\n")).unwrap();
        let (arm, _) = arm.split_once(";;").unwrap();
        assert!(reader.contains(flags), "no job of {kind} runs {flags}");
        assert!(arm.contains(flags), "{kind} is kept without {flags}: {arm}");
    }
}

#[test]
fn workflows_use_public_github_runners_and_the_check_starts_only_on_its_branches() {
    let workflows = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows");
    let linux = std::fs::read_to_string(workflows.join("linux-check.yml")).unwrap();
    let rust = std::fs::read_to_string(workflows.join("rust.yml")).unwrap();
    assert!(
        !rust.contains("self-hosted") && !rust.contains("private github.com"),
        "rust.yml still assumes private/self-hosted runners"
    );
    for runner in ["windows-latest", "ubuntu-latest", "macos-latest"] {
        assert!(rust.contains(runner), "rust.yml misses {runner}");
    }
    assert!(
        !rust.contains("if: runner.os != 'Windows'"),
        "rust.yml skips pinning RUST_VERSION on Windows"
    );
    assert!(
        rust.contains("PR_WATCH_TOOLS"),
        "rust.yml misses PR_WATCH_TOOLS"
    );
    assert!(
        linux.contains("branches: [\"ci/check/**\"]") && !linux.contains("- main"),
        "linux-check.yml must start only on ci/check/**"
    );
    assert!(
        linux.contains("git diff --name-only origin/main...HEAD"),
        "linux-check.yml must gate jobs by changed files against origin/main"
    );
}

fn job<'a>(workflow: &'a str, name: &str) -> &'a str {
    let (_, from) = workflow.split_once(&format!("\n  {name}:\n")).unwrap();
    let end = from
        .match_indices("\n  ")
        .find(|(at, _)| !from[at + 3..].starts_with([' ', '\n']))
        .map_or(from.len(), |(at, _)| at);
    &from[..end]
}

#[test]
fn the_jobs_of_the_check_run_every_cloud_step_and_every_part_of_the_tests() {
    let file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/linux-check.yml");
    let linux = std::fs::read_to_string(file).unwrap();
    let steps = Cargo::cloud_steps();
    for dir in ["dev/cargo-slot", "dev/ticketboard/crates/ticketboard"] {
        for step in [
            format!("cargo fmt --manifest-path {dir}/Cargo.toml --check"),
            format!("cargo nextest run --no-fail-fast --manifest-path {dir}/Cargo.toml"),
        ] {
            assert!(steps.contains(&step), "{step} not in {steps:?}");
        }
    }
    let linux_without_profile = linux.replace(" --profile ci", "");
    for step in steps {
        assert!(linux_without_profile.contains(&step), "no job runs {step}");
    }
    for (name, parts) in [("linux", "1, 2"), ("board", "1, 2")] {
        let held = job(&linux, name);
        let last = parts.split(", ").last().unwrap();
        assert!(held.contains(&format!("part: [{parts}]\n")), "{held}");
        assert!(
            held.contains(&format!(
                " --partition slice:${{{{ matrix.part }}}}/{last}\n"
            )),
            "{held}"
        );
    }
}

#[test]
fn no_job_of_the_check_has_a_condition_on_the_branch_name() {
    let linux = workflow("linux-check.yml");
    assert!(
        !linux.contains("github.ref_name"),
        "a job reads the branch name"
    );
    assert!(
        !linux.contains("ci/check/replay"),
        "the replay branch is back"
    );
}

fn started_by(files: &[&str]) -> Vec<String> {
    let dir = std::env::temp_dir().join(format!(
        "prw-ci-changes-{}-{}",
        std::process::id(),
        files.len()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("files"), files.join("\n")).unwrap();
    let script = &run_blocks(job(&workflow("linux-check.yml"), "changes"))[0];
    let script = script.trim_start().trim_start_matches('|');
    let git = "git() { if [ \"$1\" = diff ]; then cat files; fi; }\n";
    let ran = std::process::Command::new("bash")
        .args(["-e", "-c", &format!("{git}{script}")])
        .current_dir(&dir)
        .env("GITHUB_OUTPUT", dir.join("out"))
        .status()
        .unwrap();
    assert!(ran.success());
    let out = std::fs::read_to_string(dir.join("out")).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    out.lines()
        .filter_map(|line| line.strip_suffix("=true"))
        .map(String::from)
        .collect()
}

#[test]
fn a_change_of_only_the_small_crates_starts_no_half_of_the_tests() {
    let slot = "dev/cargo-slot/src/call.rs";
    let board = "dev/ticketboard/crates/ticketboard/src/pace.rs";
    assert_eq!(started_by(&[slot]), ["small"]);
    assert_eq!(started_by(&[slot, board]), ["small"]);
    assert_eq!(
        started_by(&["dev/cargo-slot/Cargo.toml"]),
        ["board", "small"],
        "a board test reads the lint table of each manifest"
    );
    assert_eq!(
        started_by(&[slot, "dev/board-window/src/lib.rs"]),
        ["board", "small"]
    );
    for all in [
        "docs/a.md",
        ".github/workflows/linux-check.yml",
        ".github/actions/kept-build/action.yml",
    ] {
        assert_eq!(started_by(&[all]), ["linux", "board", "small"], "{all}");
    }
    assert_eq!(started_by(&[]), ["linux", "board", "small"]);
    let linux = workflow("linux-check.yml");
    let (head, _) = job(&linux, "dev").split_once("    steps:\n").unwrap();
    assert!(!head.contains("if:"), "the dev job always runs: {head}");
}

const HOST_CRATE: &str = "crates/host";

fn app_crates() -> Vec<String> {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut dirs = vec![];
    for parent in ["crates", "crates/features"] {
        for entry in std::fs::read_dir(repo.join(parent)).unwrap() {
            let path = entry.unwrap().path();
            if path.join("Cargo.toml").is_file() {
                let name = path.file_name().unwrap().to_str().unwrap();
                dirs.push(format!("{parent}/{name}"));
            }
        }
    }
    dirs.sort();
    dirs
}

#[test]
fn a_change_of_a_crate_the_board_builds_with_starts_the_boards_checks() {
    for dir in BOARD_CRATES.iter().chain(&[HOST_CRATE]) {
        assert_eq!(
            started_by(&[&format!("{dir}/src/lib.rs")]),
            ["linux", "board"],
            "{dir}"
        );
    }
}

#[test]
fn every_file_that_starts_the_boards_checks_also_counts_for_a_replay() {
    let mut paths = vec![
        ".github/workflows/linux-check.yml".to_string(),
        ".github/actions/kept-build/action.yml".to_string(),
        "Cargo.toml".to_string(),
        "Cargo.lock".to_string(),
    ];
    for dir in BOARD_CRATES.iter().chain(&[HOST_CRATE, "dev/board-window"]) {
        for file in ["src/lib.rs", "assets/a.ttf", "Cargo.toml"] {
            paths.push(format!("{dir}/{file}"));
        }
    }
    for path in &paths {
        assert!(started_by(&[path]).contains(&"board".to_string()), "{path}");
        let counted = Checks::of(std::slice::from_ref(path)).devboard
            || Checks::sets_up_ci(path)
            || ["Cargo.toml", "Cargo.lock"].contains(&path.as_str());
        assert!(counted, "{path}");
    }
}

#[test]
fn a_change_of_a_crate_the_board_does_not_build_with_starts_only_linux() {
    let others: Vec<String> = app_crates()
        .into_iter()
        .filter(|dir| dir != HOST_CRATE && !BOARD_CRATES.contains(&dir.as_str()))
        .collect();
    assert!(
        others.contains(&"crates/features/chat".to_string()),
        "{others:?}"
    );
    for dir in &others {
        assert_eq!(
            started_by(&[&format!("{dir}/src/lib.rs")]),
            ["linux"],
            "{dir}"
        );
    }
}

#[test]
fn a_change_of_the_nextest_settings_starts_linux_beside_the_checks_of_the_other_files() {
    let settings = ".config/nextest.toml";
    assert_eq!(
        started_by(&[settings, "dev/board-window/src/lib.rs"]),
        ["linux", "board"]
    );
    assert_eq!(started_by(&[settings]), ["linux"]);
}

#[test]
fn every_test_step_keeps_its_files_in_memory() {
    let file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/linux-check.yml");
    let linux = std::fs::read_to_string(file).unwrap();
    for (name, count) in [("dev", 3), ("linux", 1), ("board", 1)] {
        let steps: Vec<&str> = job(&linux, name)
            .split("\n\n")
            .filter(|step| step.contains("nextest run --no-fail-fast"))
            .collect();
        assert_eq!(steps.len(), count, "{steps:?}");
        for step in steps {
            assert!(step.contains("TMPDIR: /dev/shm\n"), "{step}");
        }
    }
}

#[test]
fn the_guard_tests_run_for_every_change_and_for_a_replay() {
    let file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/linux-check.yml");
    let linux = std::fs::read_to_string(file).unwrap();
    let lint = job(&linux, "lint");
    let (head, steps) = lint.split_once("    steps:\n").unwrap();
    assert!(!head.contains("if:"), "{head}");
    for filter in [GUARD_TESTS, RULES_TESTS] {
        let step = steps
            .split("\n\n")
            .find(|step| step.contains(&format!("-E '{filter}'")))
            .unwrap();
        assert!(step.contains("if: ${{ !cancelled() }}\n"), "{step}");
    }
}

struct FakeApi {
    home: PathBuf,
    seen: Arc<Mutex<Vec<String>>>,
}

impl FakeApi {
    fn start(name: &str, pages: &[(String, String)]) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(Vec::<String>::new()));
        let (pages, asked) = (pages.to_vec(), Arc::clone(&seen));
        thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).unwrap();
                let request = String::from_utf8_lossy(&buf[..n]).into_owned();
                let first = request.lines().next().unwrap_or("").to_string();
                let page = pages
                    .iter()
                    .find(|(path, _)| first.starts_with(&format!("GET /repos/{COPY}/{path} ")));
                asked.lock().unwrap().push(first);
                let (code, body) = page.map_or(("404 Not Found", ""), |(_, b)| ("200 OK", b));
                let head = format!("HTTP/1.1 {code}\r\nConnection: close\r\nContent-Length: ");
                let answer = format!("{head}{}\r\n\r\n{body}", body.len());
                stream.write_all(answer.as_bytes()).unwrap();
            }
        });
        let home = std::env::temp_dir().join(format!("prw-ci-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("dev")).unwrap();
        std::env::set_var("PRW_GITHUB_API", &base);
        std::env::set_var("PRW_SECURITY_COMMAND", "/usr/bin/true");
        std::env::set_var("PR_WATCH_DEV_HOME", home.join("home"));
        Self { home, seen }
    }

    fn status(&self, run_id: &str) -> CiRunStatus {
        let world = Real::at(&self.home.join("dev"), "");
        RealCi::from(&world, "abcdef1234567").run_status(run_id)
    }

    fn asked(&self) -> Vec<String> {
        self.seen.lock().unwrap().clone()
    }
}

impl Drop for FakeApi {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.home);
    }
}

fn jobs_page(run_id: &str, jobs: &serde_json::Value) -> (String, String) {
    (
        format!("actions/runs/{run_id}/jobs?per_page=100"),
        serde_json::json!({ "jobs": jobs }).to_string(),
    )
}

fn log_page(job_id: &str, log: &str) -> (String, String) {
    (format!("actions/jobs/{job_id}/logs"), log.to_string())
}

#[test]
fn a_failed_job_waits_for_the_jobs_that_still_run_and_cancels_none() {
    let jobs = serde_json::json!([
        {"id": 1, "name": "app 1", "status": "completed", "conclusion": "failure"},
        {"id": 2, "name": "app 2", "status": "in_progress", "conclusion": null},
    ]);
    let api = FakeApi::start("waits", &[jobs_page("42", &jobs), log_page("1", "")]);
    assert_eq!(api.status("42"), CiRunStatus::Running);
    assert_eq!(api.asked().len(), 1, "{:?}", api.asked());
}

#[test]
fn a_run_is_found_by_its_branch_and_cancelled_by_its_id() {
    let api = FakeApi::start("cancels", &[]);
    let world = Real::at(&api.home.join("dev"), "");
    let ci = RealCi::from(&world, "abcdef1234567");
    let _ = ci.list_runs("abcdef1234567", OWN_BRANCHES[0]);
    ci.cancel("42");
    let asked = api.asked();
    assert!(asked[0].contains("&branch=ci/check/own-1&"), "{asked:?}");
    let cancel = format!("POST /repos/{COPY}/actions/runs/42/cancel ");
    assert!(asked[1].starts_with(&cancel), "{asked:?}");
}

#[test]
fn a_red_run_names_the_failed_tests_of_every_failed_job_and_joins_their_logs() {
    let jobs = serde_json::json!([
        {"id": 1, "name": "app 1", "status": "completed", "conclusion": "failure"},
        {"id": 2, "name": "app 2", "status": "completed", "conclusion": "success"},
        {"id": 3, "name": "board 1", "status": "completed", "conclusion": "failure"},
        {"id": 4, "name": "lint", "status": "completed", "conclusion": "failure",
         "steps": [{"name": "Clippy", "conclusion": "failure"}]},
    ]);
    let at = "2026-12-17T11:08:52.0294524Z ";
    let app = format!(
        "{at}        FAIL [   0.007s] (  2/3430) prw::all a::b\n{at}     TIMEOUT [ 180.007s] (  3/3430) prw::all a::c\n{at}        FAIL [   0.007s] (  2/3430) prw::all a::b\n{at}error: test run failed\n"
    );
    let board = format!("{at}        FAIL [   0.007s] (2617/3430) prw-dev::all ship::x\n");
    let lint = format!(
        "{at}error: unused variable: `x`\n{at}  --> crates/ui/src/a.rs:3:5\n{at}        FAIL [   0.007s] ( 2/93) ticket-workflow::testsuite code::y\n{at}error: test run failed\n"
    );
    let api = FakeApi::start(
        "joins",
        &[
            jobs_page("42", &jobs),
            log_page("1", &app),
            log_page("3", &board),
            log_page("4", &lint),
        ],
    );
    let CiRunStatus::Red { bad, log } = api.status("42") else {
        panic!("not red");
    };
    assert_eq!(
        bad[..4],
        [
            "prw::all a::b",
            "prw::all a::c",
            "prw-dev::all ship::x",
            "ticket-workflow::testsuite code::y"
        ]
    );
    assert_eq!(bad.len(), 5, "{bad:?}");
    assert!(bad[4].contains("crates/ui/src/a.rs:3"), "{bad:?}");
    let joined = std::fs::read_to_string(log).unwrap();
    for part in [
        "== app 1 ==",
        "prw::all a::c",
        "== board 1 ==",
        "prw-dev::all ship::x",
        "== lint ==",
        "unused variable",
    ] {
        assert!(joined.contains(part), "{part}: {joined}");
    }
    assert!(!joined.contains("app 2"), "{joined}");
    assert_eq!(Cargo::failed_tests(&joined), bad[..4]);
}

#[test]
fn real_ci_run_status_treats_skipped_gated_job_as_green() {
    let jobs = serde_json::json!([
        {"id": 1, "status": "completed", "conclusion": "success"},
        {"id": 2, "status": "completed", "conclusion": "success"},
        {"id": 3, "status": "completed", "conclusion": "skipped"},
    ]);
    let api = FakeApi::start("skipped", &[jobs_page("77", &jobs)]);
    assert_eq!(api.status("77"), CiRunStatus::Green);
}

#[test]
fn ci_check_records_ci_child_span_under_ship() {
    let w = FakeCi::new(Some("tree123"));
    *w.runs.borrow_mut() = vec![Some(vec![]), Some(vec!["20".into()])];
    *w.statuses.borrow_mut() = vec![CiRunStatus::Green];
    let (out, lines) = crate::common::traced("ci-span", || {
        let ship = tracing::info_span!(target: "prw_test", "ship", item = "Ci item");
        ship.in_scope(|| checked(&w, "abcdef1234567"))
    });
    assert_eq!(
        out,
        CiOutcome::Green {
            tree: "tree123".into()
        }
    );
    let [ci, ship] = lines.as_slice() else {
        panic!("{lines:?}")
    };
    assert_eq!((ci.name.as_str(), ship.name.as_str()), ("ci", "ship"));
    assert_eq!(ci.parent.as_ref(), Some(&ship.id));
    assert_eq!(ci.fields["sha"], "abcdef1");
    assert_eq!(ci.fields["result"], "green");
    assert_eq!(ci.fields["item"], "Ci item");
}

#[test]
fn the_release_workflow_stays_off_until_the_repo_variable_says_on() {
    let file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/release-dmg.yml");
    let text = std::fs::read_to_string(file).unwrap();
    let (_, jobs) = text.split_once("\njobs:\n").unwrap();
    let starts: Vec<usize> = jobs
        .lines()
        .enumerate()
        .filter(|(_, line)| {
            line.len() > 2 && line.starts_with("  ") && !line[2..].starts_with([' ', '#'])
        })
        .map(|(at, _)| at)
        .collect();
    assert!(starts.len() >= 3, "{starts:?}");
    let lines: Vec<&str> = jobs.lines().collect();
    for at in starts {
        assert_eq!(
            lines[at + 1].trim(),
            "if: vars.RELEASE_BUILDS == 'on'",
            "the job{} runs on every tag",
            lines[at]
        );
    }
}

#[test]
fn release_workflow_builds_windows_and_linux_with_checksums() {
    let workflows = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows");
    let release = std::fs::read_to_string(workflows.join("release-dmg.yml")).unwrap();
    let rust = std::fs::read_to_string(workflows.join("rust.yml")).unwrap();
    for expected in [
        "windows-latest",
        "ubuntu-latest",
        ".sha256",
        Cargo::RUST_VERSION,
        "--clobber",
        "PR-Watch-$TAG-windows-x86_64.zip",
        "PR-Watch-$TAG-linux-x86_64.tar.gz",
    ] {
        assert!(
            release.contains(expected),
            "release-dmg.yml misses {expected}"
        );
    }
    for expected in [
        "schedule:",
        "0 3 * * *",
        "prw-window --features dev",
        "if: ${{ !inputs.tests && (runner.os == 'Linux' || matrix.part == 2) }}",
    ] {
        assert!(rust.contains(expected), "rust.yml misses {expected}");
    }
}

fn workflow_jobs(text: &str) -> Vec<(&str, &str)> {
    let (_, jobs) = text.split_once("\njobs:\n").unwrap();
    let mut starts = vec![];
    let mut offset = 0;
    for line in jobs.split_inclusive('\n') {
        let stripped = line.trim_end_matches(['\r', '\n']);
        if stripped.len() > 2
            && stripped.starts_with("  ")
            && !stripped[2..].starts_with([' ', '#'])
        {
            if let Some(name) = stripped[2..].strip_suffix(':') {
                starts.push((name, offset + line.len()));
            }
        }
        offset += line.len();
    }
    starts
        .iter()
        .enumerate()
        .map(|(index, (name, body_start))| {
            let body_end = starts
                .get(index + 1)
                .map_or(jobs.len(), |(next_name, next_body)| {
                    *next_body - next_name.len() - 4
                });
            (*name, &jobs[*body_start..body_end])
        })
        .collect()
}

fn top_level_block<'a>(text: &'a str, header: &str) -> &'a str {
    let (_, rest) = text.split_once(&format!("\n{header}\n")).unwrap();
    let mut offset = 0;
    for line in rest.split_inclusive('\n') {
        let stripped = line.trim_end_matches(['\r', '\n']);
        if !stripped.is_empty() && !stripped.starts_with([' ', '#']) {
            return &rest[..offset];
        }
        offset += line.len();
    }
    rest
}

fn step_blocks(job_body: &str) -> Vec<&str> {
    let Some((_, steps)) = job_body.split_once("\n    steps:\n") else {
        return vec![];
    };
    let mut starts = vec![];
    let mut offset = 0;
    for line in steps.split_inclusive('\n') {
        if line.starts_with("      - ") {
            starts.push(offset);
        }
        offset += line.len();
    }
    starts
        .iter()
        .enumerate()
        .map(|(index, start)| {
            let end = starts.get(index + 1).copied().unwrap_or(steps.len());
            &steps[*start..end]
        })
        .collect()
}

fn is_build_job(body: &str) -> bool {
    body.contains("cargo") || body.contains("build-app.sh")
}

#[test]
fn release_workflow_top_level_permissions_are_read_only_and_only_attach_jobs_write() {
    let text = workflow("release-dmg.yml");
    let perms: Vec<&str> = top_level_block(&text, "permissions:")
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect();
    assert_eq!(perms, vec!["contents: read"]);

    let jobs = workflow_jobs(&text);
    let mut writers = vec![];
    for (name, body) in &jobs {
        if body.contains("contents: write") {
            assert!(
                !is_build_job(body),
                "build job {name} must not hold contents: write"
            );
            writers.push(*name);
        }
    }
    assert!(
        !writers.is_empty(),
        "expected at least one attach job with contents: write"
    );
}

#[test]
fn release_workflow_build_jobs_hold_no_token_and_do_not_persist_credentials() {
    let text = workflow("release-dmg.yml");
    let build_jobs: Vec<(&str, &str)> = workflow_jobs(&text)
        .into_iter()
        .filter(|(_, body)| is_build_job(body))
        .collect();
    assert_eq!(
        build_jobs.len(),
        3,
        "expected dmg, windows, linux build jobs"
    );

    for (name, body) in build_jobs {
        for forbidden in [
            "GH_TOKEN",
            "GH_ENTERPRISE_TOKEN",
            "github.token",
            "secrets.GITHUB_TOKEN",
        ] {
            assert!(
                !body.contains(forbidden),
                "build job {name} must not mention {forbidden}"
            );
        }
        let checkouts: Vec<&str> = step_blocks(body)
            .into_iter()
            .filter(|step| step.contains("actions/checkout@"))
            .collect();
        assert!(
            !checkouts.is_empty(),
            "build job {name} has no checkout step"
        );
        for step in checkouts {
            assert!(
                step.contains("persist-credentials: false"),
                "build job {name} checkout misses persist-credentials: false:\n{step}"
            );
        }
    }
}

#[test]
fn release_workflow_attach_jobs_run_no_repo_code_and_upload_every_asset() {
    let text = workflow("release-dmg.yml");
    let jobs = workflow_jobs(&text);
    let build_names: Vec<&str> = jobs
        .iter()
        .filter(|(_, body)| is_build_job(body))
        .map(|(name, _)| *name)
        .collect();
    let attach_jobs: Vec<(&str, &str)> = jobs
        .iter()
        .copied()
        .filter(|(_, body)| body.contains("contents: write"))
        .collect();
    assert!(!attach_jobs.is_empty(), "expected attach jobs");

    for (name, body) in &attach_jobs {
        for forbidden in ["actions/checkout", "cargo", "build-app.sh"] {
            assert!(
                !body.contains(forbidden),
                "attach job {name} must not run {forbidden}"
            );
        }
        let has_build_need = build_names.iter().any(|build| {
            body.contains(&format!("needs: {build}")) || body.contains(&format!("- {build}"))
        });
        assert!(has_build_need, "attach job {name} must need a build job");
        assert!(
            body.contains("actions/download-artifact@"),
            "attach job {name} must download build artifacts"
        );
        assert!(
            body.contains("--repo \"$GITHUB_REPOSITORY\""),
            "attach job {name} must pass --repo \"$GITHUB_REPOSITORY\" to gh"
        );
    }

    let combined: String = attach_jobs.iter().map(|(_, body)| *body).collect();
    for asset in [
        "PR-Watch-$TAG.dmg",
        "PR-Watch-$TAG.dmg.sha256",
        "PR-Watch-$TAG.zip",
        "PR-Watch-$TAG.zip.sha256",
        "PR-Watch-Plus-$TAG.dmg",
        "PR-Watch-Plus-$TAG.dmg.sha256",
        "PR-Watch-Plus-$TAG.zip",
        "PR-Watch-Plus-$TAG.zip.sha256",
        "PR-Watch-Dev-$TAG.dmg",
        "PR-Watch-Dev-$TAG.dmg.sha256",
        "PR-Watch-Dev-$TAG.zip",
        "PR-Watch-Dev-$TAG.zip.sha256",
        "pr-watch-$TAG",
        "pr-watch-$TAG.sha256",
        "pr-watch-$TAG.dSYM.zip",
        "ticket-workflow-$TAG",
        "ticket-workflow-$TAG.sha256",
        "ticket-workflow-$TAG.dSYM.zip",
        "PR-Watch-$TAG-windows-x86_64.zip",
        "PR-Watch-$TAG-windows-x86_64.zip.sha256",
        "pr-watch-$TAG-windows-x86_64.exe",
        "pr-watch-$TAG-windows-x86_64.exe.sha256",
        "ticket-workflow-$TAG-windows-x86_64.exe",
        "ticket-workflow-$TAG-windows-x86_64.exe.sha256",
        "PR-Watch-$TAG-linux-x86_64.tar.gz",
        "PR-Watch-$TAG-linux-x86_64.tar.gz.sha256",
        "pr-watch-$TAG-linux-x86_64",
        "pr-watch-$TAG-linux-x86_64.sha256",
        "ticket-workflow-$TAG-linux-x86_64",
        "ticket-workflow-$TAG-linux-x86_64.sha256",
    ] {
        assert!(
            combined.contains(&format!("\"dist/{asset}\"")),
            "attach jobs miss dist/{asset}"
        );
    }

    let sha_pos = combined
        .find("\"PR-Watch-$TAG.dmg.sha256\"")
        .expect("macos delete list");
    let dmg_pos = combined
        .find("\"PR-Watch-$TAG.dmg\"")
        .expect("macos delete list");
    assert!(
        sha_pos < dmg_pos,
        ".sha256 files must be deleted before their files"
    );
}

#[test]
fn release_workflow_has_no_cache_and_pins_every_action_by_commit() {
    let text = workflow("release-dmg.yml");
    assert!(
        !text.contains("actions/cache"),
        "release-dmg.yml must not use actions/cache"
    );
    let mut uses_count = 0;
    for line in text.lines() {
        let trimmed = line.trim();
        let Some(rest) = trimmed
            .strip_prefix("uses:")
            .or_else(|| trimmed.strip_prefix("- uses:"))
        else {
            continue;
        };
        uses_count += 1;
        let spec = rest.split('#').next().unwrap().trim();
        let (_, rev) = spec
            .split_once('@')
            .unwrap_or_else(|| panic!("uses line misses @sha: {line}"));
        assert!(
            rev.len() == 40
                && rev
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()),
            "uses line is not pinned to a 40-hex commit: {line}"
        );
    }
    assert!(uses_count > 0, "expected at least one uses: line");
}

#[test]
fn release_workflow_keeps_macos_signing_secrets_only_in_the_macos_build_job() {
    let text = workflow("release-dmg.yml");
    let jobs = workflow_jobs(&text);
    let secrets = [
        "MACOS_CERTIFICATE",
        "MACOS_CERTIFICATE_PASSWORD",
        "MACOS_SIGN_IDENTITY",
        "NOTARY_APPLE_ID",
        "NOTARY_PASSWORD",
        "NOTARY_TEAM_ID",
    ];
    let dmg = jobs
        .iter()
        .find(|(name, _)| *name == "dmg")
        .map(|(_, body)| *body)
        .expect("dmg job");
    assert!(
        dmg.contains("vars.MACOS_RUNNER || 'macos-latest'"),
        "dmg job must keep vars.MACOS_RUNNER"
    );
    for secret in secrets {
        assert!(
            dmg.contains(&format!("secrets.{secret}")),
            "dmg job misses secrets.{secret}"
        );
    }
    for (name, body) in &jobs {
        if *name == "dmg" {
            continue;
        }
        for secret in secrets {
            assert!(
                !body.contains(secret),
                "job {name} must not mention {secret}"
            );
        }
    }
}

const KEPT_BUILD: &str = "../actions/kept-build/action.yml";

fn workflow(name: &str) -> String {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.github/workflows")
        .join(name);
    std::fs::read_to_string(file).unwrap()
}

fn run_blocks(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut blocks = vec![];
    for (at, line) in lines.iter().enumerate() {
        let Some(rest) = line.trim_start().strip_prefix("run:") else {
            continue;
        };
        let indent = line.len() - line.trim_start().len();
        let mut block = rest.to_string();
        for next in &lines[at + 1..] {
            let deeper = next.len() - next.trim_start().len() > indent;
            if !next.trim().is_empty() && !deeper {
                break;
            }
            block.push('\n');
            block.push_str(next);
        }
        blocks.push(block);
    }
    blocks
}

fn step(text: &str, name: &str) -> String {
    let start = text
        .find(&format!("      - name: {name}"))
        .unwrap_or_else(|| panic!("no step {name}"));
    let rest = &text[start + 8..];
    let end = rest.find("\n      - ").map_or(rest.len(), |n| n + 1);
    text[start..start + 8 + end].to_string()
}

#[test]
fn the_windows_tests_end_after_sixty_seconds_but_the_three_long_tests_keep_their_own_limit() {
    let text = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.config/nextest.toml"),
    )
    .unwrap();
    let windows = text
        .find("platform = 'cfg(windows)'")
        .expect("a Windows override");
    assert!(
        text[windows..]
            .lines()
            .take(3)
            .any(|l| l == "slow-timeout = { period = \"30s\", terminate-after = 2 }"),
        "{text}"
    );
    for long in [
        "a_control_the_window_has_presses_and_sends_what_its_line_names",
        "=docs::docs_pictures",
        "=profile::profiles_all_seventeen_screens_over_long_lists",
    ] {
        assert!(
            text.find(long).unwrap() < windows,
            "{long} comes after the Windows override"
        );
    }
    assert!(
        text.contains("[[profile.default.overrides]]\nplatform"),
        "the Windows override is its own block"
    );
}

#[test]
fn ci_nextest_runs_use_the_ci_profile_with_its_stack_wrapper_and_grace_period() {
    for name in ["rust.yml", "linux-check.yml"] {
        let yaml = workflow(name);
        let mut checked = 0;
        for block in run_blocks(&yaml) {
            for line in block.lines() {
                if line.contains("nextest run") && !line.contains("--no-run") {
                    assert!(
                        line.contains("--profile ci"),
                        "{name} nextest run line lacks --profile ci: {line}"
                    );
                    checked += 1;
                }
            }
        }
        assert!(checked > 0, "{name} has no nextest run lines");
    }

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let config = std::fs::read_to_string(root.join(".config/nextest.toml")).unwrap();
    assert!(config.contains("\"wrapper-scripts\""), "{config}");
    let ci_section = config
        .split("[profile.ci]")
        .nth(1)
        .expect(".config/nextest.toml has [profile.ci]");
    assert!(ci_section.contains("grace-period"), "{ci_section}");
    assert!(ci_section.contains("run-wrapper"), "{ci_section}");
    assert!(ci_section.contains("cfg(unix)"), "{ci_section}");

    for rel in [
        "dev/board-window/.config/nextest.toml",
        "dev/cargo-slot/.config/nextest.toml",
        "dev/ticketboard/crates/ticketboard/.config/nextest.toml",
    ] {
        let sub = std::fs::read_to_string(root.join(rel))
            .unwrap_or_else(|why| panic!("read {rel}: {why}"));
        assert!(sub.contains("[profile.ci]"), "{rel} lacks [profile.ci]");
    }
}

#[test]
fn rust_yml_runs_one_system_and_the_chosen_tests_on_a_dispatch_and_all_of_it_otherwise() {
    let rust = workflow("rust.yml");
    let dispatch = rust.split("workflow_dispatch:").nth(1).unwrap();
    let inputs = dispatch.split("permissions:").next().unwrap();
    assert!(
        inputs.contains("inputs:")
            && inputs.contains("\n      system:")
            && inputs.contains("\n      tests:"),
        "{inputs}"
    );
    assert!(
        rust.contains("cron: \"0 3 * * *\"")
            && rust.contains("branches: [\"ci/**\", \"!ci/check/**\"]")
    );
    for block in run_blocks(&rust) {
        assert!(
            !block.contains("${{ inputs") && !block.contains("${{inputs"),
            "{block}"
        );
    }
    assert!(step(&rust, "Test").contains("TESTS: ${{ inputs.tests }}"));
    assert!(step(&rust, "Test").contains("-E \"$TESTS\""));
    let matrix = rust
        .split("matrix:")
        .nth(1)
        .unwrap()
        .split("defaults:")
        .next()
        .unwrap();
    for (system, rows) in [
        ("windows", vec!["windows"]),
        ("linux", vec!["linux"]),
        ("macos", vec!["macos-1", "macos-2"]),
    ] {
        for row in rows {
            assert_eq!(
                matrix.matches(&format!("\"name\":\"{row}\"")).count(),
                2,
                "{row}: its own row and the row of all three: {matrix}"
            );
        }
        assert!(
            matrix.contains(&format!("inputs.system == '{system}'")),
            "{matrix}"
        );
    }
    assert!(matrix.trim_end().ends_with("}}"), "{matrix}");
    assert!(
        !rust.contains("if: ${{ matrix"),
        "a job-level if cannot read the matrix"
    );
    for name in ["Format", "Clippy", "Doctests"] {
        assert!(
            step(&rust, name).contains("if: ${{ !inputs.tests && matrix.part != 2 }}"),
            "{name}"
        );
    }
    assert!(step(&rust, "Dev window tests").contains("!inputs.tests &&"));
    for name in ["Stubs and git", "Rust", "Test"] {
        assert!(
            !step(&rust, name).contains("if: ${{ !inputs"),
            "{name} must run on every run"
        );
    }
}

#[test]
fn rust_yml_dispatch_can_set_how_many_tests_run_at_once() {
    let rust = workflow("rust.yml");
    let header = rust.split("\nname: rust").next().unwrap();
    assert!(
        header.contains("threads"),
        "header comment must name threads: {header}"
    );

    let dispatch = rust.split("workflow_dispatch:").nth(1).unwrap();
    let inputs = dispatch.split("permissions:").next().unwrap();
    assert!(
        inputs.contains("\n      system:")
            && inputs.contains("\n      tests:")
            && inputs.contains("\n      threads:"),
        "{inputs}"
    );
    let threads_input = inputs.split("\n      threads:").nth(1).unwrap();
    assert!(
        threads_input.contains("default: \"\""),
        "threads input must default to empty string: {threads_input}"
    );

    for step_name in ["Test", "Dev window tests"] {
        let s = step(&rust, step_name);
        assert!(
            s.contains("THREADS: ${{ inputs.threads || (runner.os == 'macOS' && '8' || '') }}"),
            "{step_name} lacks THREADS env: {s}"
        );
        let mut nextest_lines = 0;
        for line in s.lines() {
            if line.contains("nextest run") {
                assert!(
                    line.contains("${THREADS:+--test-threads=$THREADS}"),
                    "{step_name} nextest line lacks ${{THREADS:+--test-threads=$THREADS}}: {line}"
                );
                nextest_lines += 1;
            }
        }
        assert!(
            nextest_lines > 0,
            "{step_name} has no nextest run lines: {s}"
        );
    }
}

#[test]
fn the_mac_suite_runs_in_two_halves_that_cover_the_whole_suite_once() {
    let rust = workflow("rust.yml");
    let matrix = rust
        .split("matrix:")
        .nth(1)
        .unwrap()
        .split("defaults:")
        .next()
        .unwrap();
    for part in [1, 2] {
        assert!(
            matrix.contains(&format!(
                "{{\"name\":\"macos-{part}\",\"os\":\"macos-latest\",\"part\":{part}}}"
            )),
            "{matrix}"
        );
    }
    assert!(!matrix.contains("\"name\":\"macos\""), "{matrix}");
    let test = step(&rust, "Test");
    assert!(
        test.contains("format('--partition slice:{0}/2', matrix.part)"),
        "{test}"
    );
    assert_eq!(
        test.matches("$PART").count(),
        2,
        "both runs take the partition: {test}"
    );
    for once in ["Format", "Clippy", "Doctests"] {
        assert!(
            step(&rust, once).contains("matrix.part != 2"),
            "{once} runs in the first half only"
        );
    }
    let dev = step(&rust, "Dev window tests");
    assert!(
        dev.contains("matrix.part == 2") && dev.contains("runner.os == 'Linux'"),
        "{dev}"
    );
    assert!(!dev.contains("matrix.part == 1"), "{dev}");
    assert_eq!(
        rust.matches("matrix.part != 2").count(),
        3,
        "fmt, Clippy and doctests are the first half's"
    );
}

#[test]
fn rust_yml_and_linux_check_run_only_the_dev_tests_the_test_step_does_not_run_by_one_filter() {
    let filter = prw_dev::ship::packages::DEV_FILTER;
    let rust = step(&workflow("rust.yml"), "Dev window tests");
    let linux = step(&workflow("linux-check.yml"), "Dev tests");
    for (name, text) in [("rust.yml", &rust), ("linux-check.yml", &linux)] {
        assert!(
            text.contains(&format!(
                "nextest run --no-fail-fast --profile ci -p prw-app -p prw-window --features dev -E '{filter}'"
            )),
            "{name} does not name the filter word for word: {text}"
        );
    }
    let modules = dev_only_window_modules();
    assert!(modules.contains(&"devchat".to_string()), "{modules:?}");
    let named: Vec<&str> = filter.split(['(', '|', ')']).collect();
    let missing: Vec<&String> = modules
        .iter()
        .filter(|module| !named.contains(&module.as_str()))
        .collect();
    assert!(
        missing.is_empty(),
        "no CI step runs the tests of these dev modules of crates/window/tests/all.rs: {missing:?}"
    );
}

fn dev_only_window_modules() -> Vec<String> {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/window/tests");
    let all = std::fs::read_to_string(tests.join("all.rs")).unwrap();
    let mut modules = vec![];
    let mut dev = false;
    let mut file = None;
    for line in all.lines() {
        if let Some(path) = line.strip_prefix("#[path = \"") {
            file = path.strip_suffix("\"]").map(String::from);
        } else if line.starts_with("#[") {
            dev |= line.contains("feature = \"dev\"") && !line.contains("not(feature = \"dev\")");
        } else {
            let file = file.take();
            let gated = std::mem::take(&mut dev);
            let Some(name) = line
                .strip_prefix("mod ")
                .and_then(|rest| rest.strip_suffix(';'))
            else {
                continue;
            };
            let file = file.unwrap_or_else(|| format!("{name}.rs"));
            if gated
                && std::fs::read_to_string(tests.join(file))
                    .unwrap()
                    .contains("#[test]")
            {
                modules.push(name.to_string());
            }
        }
    }
    modules
}

#[test]
fn the_test_timeout_the_failed_tests_line_says_is_the_workflow_s_limit() {
    let rust = workflow("rust.yml");
    assert!(
        rust.contains(&format!(
            "timeout-minutes: {}",
            prw_dev::cmds::brokentests::CUT_MINUTES
        )),
        "the line says `cut at N min` from brokentests::CUT_MINUTES"
    );
}

#[test]
fn the_cloud_hands_the_guard_tests_the_base_the_change_was_made_on() {
    let linux = workflow("linux-check.yml");
    assert!(
        linux.contains("git merge-base origin/main HEAD"),
        "the changes job finds the base"
    );
    assert!(
        linux.contains("base: ${{ steps.filter.outputs.base }}"),
        "the changes job hands the base over"
    );
    assert!(
        linux.contains("PRW_SHAPE_BASE=$BASE") && linux.contains("needs.changes.outputs.base"),
        "the guard tests get the base's sha, and fetch it"
    );
    assert!(
        linux.contains("git fetch --no-tags --depth=1 origin \"$BASE\""),
        "the base is fetched as one commit"
    );
}

#[test]
fn windows_lint_checks_the_shipped_code_and_every_target_for_the_windows_target_beside_the_other_jobs(
) {
    let linux = workflow("linux-check.yml");
    let held = job(&linux, "windows-lint");
    let target = "x86_64-pc-windows-msvc";
    assert!(held.contains("needs: changes\n"), "{held}");
    assert!(
        held.contains("if: needs.changes.outputs.linux == 'true'\n"),
        "{held}"
    );
    assert!(
        held.contains(&format!("target: {target}\n")),
        "the target is added by the kept build action: {held}"
    );
    assert!(
        held.contains(&format!(
            "cargo clippy --target {target} --lib --bins -- -D warnings\n"
        )),
        "{held}"
    );
    assert!(
        held.contains(&format!(
            "cargo clippy --target {target} --all-targets -- -D warnings -A clippy::unwrap_used -A clippy::expect_used\n"
        )),
        "{held}"
    );
    for var in ["CC", "CXX", "AR"] {
        assert!(
            held.contains(&format!("{var}_x86_64_pc_windows_msvc")),
            "no {var} for the target: {held}"
        );
    }
    let kept = workflow(KEPT_BUILD);
    assert!(
        kept.contains("rustup\" target add \"$TARGET\""),
        "the kept build action adds the target: {kept}"
    );
}

fn kept_build_step(name: &str, home: &Path) -> std::process::Command {
    let kept = workflow(KEPT_BUILD);
    let (_, step) = kept
        .split_once(&format!("\n    - name: {name}\n"))
        .unwrap_or_else(|| panic!("no step {name}"));
    let script = run_blocks(step).remove(0);
    let mut bash = std::process::Command::new("bash");
    bash.args(["--noprofile", "--norc", "-eo", "pipefail", "-c"])
        .arg(script.trim_start_matches([' ', '|']))
        .current_dir(home)
        .env("RUNNER_OS", "Linux")
        .env("HOME", home)
        .env("GITHUB_ENV", home.join("env"));
    bash
}

struct KeptTree {
    folder: PathBuf,
}

impl KeptTree {
    fn with(name: &str, files: &[(&str, &str)]) -> Self {
        let folder = std::env::temp_dir().join(format!("prw-kept-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let tree = Self { folder };
        tree.git(&["init", "-q"]);
        let mut all = vec![(
            "Cargo.lock",
            "[[package]]\nname = \"a\"\nsource = \"x\"\nchecksum = \"1\"\n",
        )];
        all.extend_from_slice(files);
        for (file, text) in all {
            let at = tree.folder.join(file);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::write(at, text).unwrap();
            tree.git(&["add", file]);
        }
        tree
    }

    fn git(&self, args: &[&str]) {
        let done = std::process::Command::new("git")
            .args(args)
            .current_dir(&self.folder)
            .status()
            .unwrap();
        assert!(done.success(), "git {args:?}");
    }

    fn key(&self, kind: &str) -> String {
        let out = self.folder.join("out");
        let _ = std::fs::remove_file(&out);
        let done = kept_build_step("Name the kept build", &self.folder)
            .env("KIND", kind)
            .env("GITHUB_OUTPUT", &out)
            .status()
            .unwrap();
        assert!(done.success(), "the step failed");
        std::fs::read_to_string(out)
            .unwrap()
            .lines()
            .find_map(|line| line.strip_prefix("key=").map(str::to_string))
            .unwrap()
    }
}

impl Drop for KeptTree {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

const APP_TOML: &str = "[package]\nname = \"app\"\nversion = \"1.0.0\"\n\n# the crates\n[dependencies]\nserde = { version = \"1\" }\n\n[features]\ndefault = []\n";
const TESTKIT_TOML: &str = "[package]\nname = \"testkit\"\nversion = \"0.1.0\"\n\n[target.'cfg(windows)'.dependencies]\nwindows-sys = { version = \"0.61\", features = [\"Win32_System\"] }\n";

#[test]
fn a_feature_of_a_third_party_crate_changes_the_name_of_the_kept_build() {
    let before = KeptTree::with(
        "feature-a",
        &[
            ("crates/app/Cargo.toml", APP_TOML),
            ("crates/testkit/Cargo.toml", TESTKIT_TOML),
        ],
    );
    let more = TESTKIT_TOML.replace("\"Win32_System\"", "\"Win32_System\", \"Win32_Foundation\"");
    let after = KeptTree::with(
        "feature-b",
        &[
            ("crates/app/Cargo.toml", APP_TOML),
            ("crates/testkit/Cargo.toml", &more),
        ],
    );
    assert_ne!(before.key("lint"), after.key("lint"));
}

#[test]
fn a_new_version_of_the_package_keeps_the_name_of_the_kept_build() {
    let before = KeptTree::with(
        "version-a",
        &[
            ("crates/app/Cargo.toml", APP_TOML),
            ("Cargo.toml", "[workspace.package]\nversion = \"1.0.0\"\n"),
        ],
    );
    let after = KeptTree::with(
        "version-b",
        &[
            ("crates/app/Cargo.toml", &APP_TOML.replace("1.0.0", "1.0.1")),
            ("Cargo.toml", "[workspace.package]\nversion = \"1.0.1\"\n"),
        ],
    );
    assert_eq!(before.key("lint"), after.key("lint"));
}

#[test]
fn the_order_of_the_files_and_the_line_ends_do_not_change_the_name_of_the_kept_build() {
    let one = KeptTree::with(
        "order-a",
        &[
            ("crates/app/Cargo.toml", APP_TOML),
            ("crates/testkit/Cargo.toml", TESTKIT_TOML),
        ],
    );
    let other = KeptTree::with(
        "order-b",
        &[
            ("crates/testkit/Cargo.toml", TESTKIT_TOML),
            ("crates/app/Cargo.toml", APP_TOML),
        ],
    );
    assert_eq!(one.key("lint"), other.key("lint"));
    let windows = KeptTree::with(
        "order-c",
        &[
            ("crates/app/Cargo.toml", &APP_TOML.replace('\n', "\r\n")),
            (
                "crates/testkit/Cargo.toml",
                &TESTKIT_TOML.replace('\n', "\r\n"),
            ),
        ],
    );
    assert_eq!(one.key("lint"), windows.key("lint"));
}

#[test]
fn only_the_board_reads_the_dependencies_of_the_board() {
    let board = (
        "dev/board-window/Cargo.toml",
        "[dependencies]\negui = \"0.37\"\n",
    );
    let before = KeptTree::with("board-a", &[("crates/app/Cargo.toml", APP_TOML), board]);
    let after = KeptTree::with(
        "board-b",
        &[
            ("crates/app/Cargo.toml", APP_TOML),
            (
                "dev/board-window/Cargo.toml",
                "[dependencies]\negui = \"0.38\"\n",
            ),
        ],
    );
    assert_eq!(before.key("lint"), after.key("lint"));
    assert_ne!(before.key("board"), after.key("board"));
}

#[derive(Clone, Copy)]
enum Install {
    EndsAfterTheToolchain,
    Fails,
}

struct StandInRunner {
    folder: PathBuf,
}

impl StandInRunner {
    fn with(name: &str, install: Install) -> Self {
        let runner = Self {
            folder: fresh(&std::env::temp_dir(), "prw-toolchain", name),
        };
        let here = runner.folder.display();
        let install = match install {
            Install::EndsAfterTheToolchain => format!(
                "for _ in $(seq 100); do\n  [ -f '{here}/toolchain' ] && exit 0\n  sleep 0.1\ndone\necho 'no toolchain came beside the packages'\nexit 1"
            ),
            Install::Fails => "echo 'E: Unable to locate package gdb'\nexit 100".to_string(),
        };
        runner.program(
            "bin/sudo",
            "[ \"$1\" = rm ] && exit 0\nexec env -i PATH=\"$PATH\" \"$@\"",
        );
        runner.program(
            "bin/apt-get",
            &format!(
                "echo \"$* suspend=$NEEDRESTART_SUSPEND frontend=$DEBIAN_FRONTEND\" >> '{here}/apt'\n[ \"$1\" = install ] || exit 0\n{install}"
            ),
        );
        runner.program("bin/curl", "tar czf - -T /dev/null");
        runner.program(".cargo/bin/cargo", "exit 0");
        runner.program(
            ".cargo/bin/rustup",
            &format!("echo \"$*\" >> '{here}/rustup'\n[ \"$1\" != toolchain ] || touch '{here}/toolchain'"),
        );
        runner
    }

    fn program(&self, file: &str, script: &str) {
        let at = self.folder.join(file);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(&at, format!("#!/bin/sh\n{script}\n")).unwrap();
        std::fs::set_permissions(&at, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    }

    fn toolchain(&self, target: &str) -> std::process::Output {
        let path = format!(
            "{}:{}",
            self.folder.join("bin").display(),
            std::env::var("PATH").unwrap()
        );
        kept_build_step("Toolchain", &self.folder)
            .env("PATH", path)
            .env("TARGET", target)
            .env("RUST_VERSION", Cargo::RUST_VERSION)
            .env("GITHUB_PATH", self.folder.join("path"))
            .output()
            .unwrap()
    }

    fn apt_calls(&self) -> Vec<String> {
        let log = self.folder.join("apt");
        if !log.exists() {
            return vec![];
        }
        std::fs::read_to_string(log)
            .unwrap()
            .lines()
            .map(str::to_string)
            .collect()
    }
}

impl Drop for StandInRunner {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

#[test]
fn the_packages_install_while_the_toolchain_downloads() {
    let runner = StandInRunner::with("beside", Install::EndsAfterTheToolchain);
    let done = runner.toolchain("");
    assert!(done.status.success(), "{done:?}");
}

#[test]
fn a_failed_install_of_the_packages_fails_the_step_and_shows_why() {
    let runner = StandInRunner::with("fails", Install::Fails);
    let done = runner.toolchain("");
    assert_eq!(done.status.code(), Some(100), "{done:?}");
    let said = String::from_utf8_lossy(&done.stdout);
    assert!(said.contains("E: Unable to locate package gdb"), "{said}");
}

#[test]
fn the_install_asks_nothing_and_looks_for_no_service_to_restart() {
    let runner = StandInRunner::with("restart", Install::EndsAfterTheToolchain);
    runner.toolchain("");
    let calls = runner.apt_calls();
    let install = calls
        .iter()
        .find(|call| call.starts_with("install "))
        .unwrap_or_else(|| panic!("no install: {calls:?}"));
    assert!(
        install.ends_with(" suspend=1 frontend=noninteractive"),
        "{install}"
    );
}

#[test]
fn a_job_that_only_lints_for_another_target_installs_no_packages() {
    let runner = StandInRunner::with("target", Install::EndsAfterTheToolchain);
    let done = runner.toolchain("x86_64-pc-windows-msvc");
    assert!(done.status.success(), "{done:?}");
    assert_eq!(runner.apt_calls(), Vec::<String>::new());
    let rustup = std::fs::read_to_string(runner.folder.join("rustup")).unwrap();
    assert!(
        rustup.contains("target add x86_64-pc-windows-msvc\n"),
        "{rustup}"
    );
}

#[test]
fn the_saving_run_wakes_for_every_manifest() {
    let saver = workflow("kept-builds.yml");
    assert!(saver.contains("      - \"**/Cargo.toml\"\n"), "{saver}");
}

#[test]
fn ci_check_sets_linux_ci_check_without_wait_so_stuck_is_detected() {
    use jiff::{Timestamp, ToSpan};
    use prw_dev::reader::hang::Usual;
    use prw_dev::standing::{self, CheckKind, Stage, Standing, Verdict};

    struct RecordingCi {
        inner: FakeCi,
        path: PathBuf,
        seen: RefCell<Vec<Standing>>,
    }

    impl CiWorld for RecordingCi {
        fn tree_of(&self, sha: &str) -> Option<String> {
            self.inner.tree_of(sha)
        }
        fn push_ref(&self, sha: &str, branch: &str) -> Result<(), Error> {
            self.inner.push_ref(sha, branch)
        }
        fn list_runs(&self, sha: &str, branch: &str) -> Option<Vec<String>> {
            self.inner.list_runs(sha, branch)
        }
        fn run_status(&self, run_id: &str) -> CiRunStatus {
            self.inner.run_status(run_id)
        }
        fn cancel(&self, run_id: &str) {
            self.inner.cancel(run_id);
        }
        fn rerun(&self, run_id: &str) -> bool {
            self.inner.rerun(run_id)
        }
        fn record_checked(&self, sha: &str, tree: &str) -> bool {
            self.inner.record_checked(sha, tree)
        }
        fn sleep(&self, seconds: u64) {
            self.inner.sleep(seconds);
            if let Some(s) = Standing::read(&self.path) {
                self.seen.borrow_mut().push(s);
            }
        }
        fn now(&self) -> u64 {
            self.inner.now()
        }
        fn stopped(&self) -> bool {
            self.inner.stopped()
        }
        fn say(&self, line: &str) {
            self.inner.say(line);
        }
        fn train_in_flight(&self) -> bool {
            self.inner.train_in_flight()
        }
    }

    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("cicheck-standing-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("standing-queue-ship.json");
    Standing::new("queue", "queue", Stage::Push, standing::now_seconds())
        .write(&path)
        .unwrap();
    let _guard = standing::scope(path.clone(), false);

    let inner = FakeCi::new(Some("tree1"));
    *inner.runs.borrow_mut() = vec![Some(vec![]), Some(vec!["10".into()])];
    *inner.statuses.borrow_mut() = vec![CiRunStatus::Running, CiRunStatus::Green];
    let w = RecordingCi {
        inner,
        path: path.clone(),
        seen: RefCell::new(vec![]),
    };

    assert_eq!(
        checked(&w, "0123456789ab"),
        CiOutcome::Green {
            tree: "tree1".into()
        }
    );
    let during = w
        .seen
        .borrow()
        .first()
        .cloned()
        .expect("standing captured while polling Linux CI");
    assert_eq!(during.stage, Stage::Check);
    assert_eq!(during.check_kind, Some(CheckKind::LinuxCi));
    assert_eq!(during.waits, None);
    let usual = Usual::default();
    let t0 = Timestamp::from_second(during.since).unwrap();
    assert_eq!(
        during.judge(&usual, &[], None, true, t0 + 40.minutes()),
        Verdict::Runs
    );
    assert!(matches!(
        during.judge(&usual, &[], None, true, t0 + 180.minutes()),
        Verdict::Stuck { usual, .. } if (usual - 15.0).abs() < 0.01
    ));
}

fn setup_failure(step: &str, log: &str) -> CiRunStatus {
    let jobs = serde_json::json!([
        {"id": 1, "name": "board 2", "status": "completed", "conclusion": "failure",
         "steps": [
            {"name": "Set up job", "conclusion": "success"},
            {"name": step, "conclusion": "failure"},
            {"name": "Board nextest", "conclusion": "skipped"},
         ]},
    ]);
    let at = "2026-12-18T20:06:30.9554987Z ";
    let text = log
        .lines()
        .map(|l| format!("{at}{l}"))
        .collect::<Vec<_>>()
        .join("\n");
    FakeApi::start("setup", &[jobs_page("42", &jobs), log_page("1", &text)]).status("42")
}

#[test]
fn a_run_that_failed_reaching_github_before_any_test_is_a_runner_failure() {
    let shapes = [
        (
            "Rust",
            "curl: (7) Failed to connect to github.com port 443 after 39 ms: Could not connect to server\ntar: Error is not recoverable: exiting now\n##[error]Process completed with exit code 2.",
        ),
        (
            "Run actions/checkout@v4",
            "##[error]fatal: unable to access 'https://github.com/acme/widgets/': Failed to connect to github.com port 443 after 38 ms",
        ),
        (
            "Run actions/checkout@v4",
            "##[error]error: RPC failed; curl 56 GnuTLS recv error (-110): The TLS connection was non-properly terminated.\n##[error]fatal: protocol error: bad pack header",
        ),
        ("Rust", "error: no such command: `nextest`"),
    ];
    for (step, log) in shapes {
        let CiRunStatus::Runner { why, .. } = setup_failure(step, log) else {
            panic!("not a runner failure: {step}: {log}");
        };
        assert!(why.contains(step), "{why}");
    }
}

#[test]
fn a_failure_in_a_build_or_test_step_or_without_a_network_text_is_red() {
    for (step, log) in [
        (
            "Board nextest",
            "curl: (7) Failed to connect to github.com port 443",
        ),
        (
            "Board build",
            "error[E0425]: cannot find value `x` in this scope",
        ),
        ("Rust", "error: could not compile `acme-widgets`"),
        (
            "Run actions/checkout@v4",
            "##[error]fatal: reference is not a tree",
        ),
    ] {
        assert!(
            matches!(setup_failure(step, log), CiRunStatus::Red { .. }),
            "{step}: {log}"
        );
    }
}

#[test]
fn a_runner_failure_runs_the_same_check_again_after_a_wait() {
    let w = FakeCi::new(Some("tree1"));
    *w.runs.borrow_mut() = vec![Some(vec![]), Some(vec!["20".into()])];
    *w.statuses.borrow_mut() = vec![
        CiRunStatus::Runner {
            why: "step Rust: Failed to connect to github.com".into(),
            log: "/t/ci.log".into(),
        },
        CiRunStatus::Green,
    ];
    assert!(matches!(checked(&w, "aaa1111"), CiOutcome::Green { .. }));
    assert_eq!(*w.reruns.borrow(), ["20"]);
    let said = w.said.borrow();
    let lines: Vec<_> = said
        .iter()
        .filter(|l| l.contains("could not reach GitHub"))
        .collect();
    assert_eq!(lines.len(), 1, "{said:?}");
    assert_eq!(w.recorded.borrow().len(), 1);
}

#[test]
fn a_runner_failure_on_every_try_goes_back_red_naming_the_runner_reason() {
    let w = FakeCi::new(Some("tree1"));
    *w.runs.borrow_mut() = vec![Some(vec![]), Some(vec!["20".into()])];
    *w.statuses.borrow_mut() = vec![CiRunStatus::Runner {
        why: "step Rust: Failed to connect".into(),
        log: "/t/ci.log".into(),
    }];
    let CiOutcome::Red { bad, .. } = checked(&w, "bbb2222") else {
        panic!("not red");
    };
    assert_eq!(bad, ["runner failure, step Rust: Failed to connect"]);
    assert_eq!(w.reruns.borrow().len(), RUNNER_TRIES as usize);
    assert!(w.now.get() >= 1_000 + u64::from(RUNNER_TRIES) * RUNNER_WAIT_SECS);
}
