use crate::common::fresh;
use prw_dev::error::Error;
use prw_dev::errors::runner::RunnerErrors;
use prw_dev::githubrun::COPY;
use prw_dev::ship::cargo::{Cargo, Checks, BOARD_CRATES};
use prw_dev::ship::cicheck::{
    CiCheck, CiOutcome, CiRunStatus, CiUnavailable, CiWorld, RunCancelled, FIND_POLL_SECS,
    FIND_SECS, OWN_BRANCHES, POLL_SECS, PUSH_TRIES, PUSH_WAIT_SECS, RUNNER_TRIES, RUNNER_WAIT_SECS,
    SHIP_BRANCH, TRAIN_BRANCH, WAIT_SECS,
};
use prw_dev::ship::ciworld::RealCi;
use prw_dev::ship::underway::NotStarted;
use prw_dev::ship::world::Real;
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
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
    let dev = " -p prw-app -p prw-window --features dev";
    let dev_clippy = "clippy -p prw-app -p prw-window --all-targets --features dev";
    let board_clippy = "clippy --manifest-path dev/board-window/Cargo.toml --all-targets";
    for (kind, reader, flags) in [
        ("lint", job(&linux, "lint"), "clippy --all-targets"),
        ("lint", job(&linux, "lint"), dev_clippy),
        ("lint", job(&linux, "guard"), " -p codeguard"),
        (
            "windows-lint",
            job(&linux, "windows-lint"),
            "clippy --target x86_64-pc-windows-msvc --lib --bins",
        ),
        (
            "windows-lint",
            job(&linux, "windows-lint"),
            "clippy --target x86_64-pc-windows-msvc --all-targets",
        ),
        ("dev", job(&linux, "dev"), board_clippy),
        ("dev", job(&linux, "dev"), dev),
        (
            "linux",
            job(&linux, "linux"),
            "-p ticket-workflow -p pr-watch -p prw-host",
        ),
        (
            "linux",
            job(&linux, "linux"),
            "--workspace --exclude ticket-workflow --exclude pr-watch --exclude prw-host --exclude codeguard",
        ),
        ("board", job(&linux, "board"), "build -p prw-host\n"),
        (
            "board",
            job(&linux, "board"),
            " --manifest-path dev/board-window/Cargo.toml",
        ),
        ("windows", &rust, "clippy --lib --bins"),
        ("windows", &rust, "clippy --all-targets"),
        ("macos", &rust, "clippy --lib --bins"),
        ("macos", &rust, "clippy --all-targets"),
        ("macos", &rust, dev),
    ] {
        let kept = kept_commands(kind);
        assert!(reader.contains(flags), "no job of {kind} runs {flags}");
        assert!(
            kept.contains(flags),
            "{kind} is kept without {flags}: {kept}"
        );
    }
}

fn packages(command: &str) -> BTreeSet<&str> {
    let words: Vec<&str> = command.split_whitespace().collect();
    words
        .windows(2)
        .filter(|pair| pair[0] == "-p")
        .map(|pair| pair[1])
        .collect()
}

struct TestRun<'a> {
    settings: String,
    packages: BTreeSet<&'a str>,
    picks_tests: bool,
}

impl<'a> TestRun<'a> {
    fn all_in(jobs: &'a str) -> Vec<Self> {
        let runs: Vec<Self> = jobs
            .lines()
            .filter(|line| line.contains("nextest run") && !line.contains("--no-run"))
            .map(|line| {
                let dir = line
                    .split_once("--manifest-path ")
                    .and_then(|(_, rest)| rest.split_once("Cargo.toml"))
                    .map_or("", |(dir, _)| dir);
                Self {
                    settings: format!("{dir}.config/nextest.toml"),
                    packages: packages(line),
                    picks_tests: line.contains(" -E "),
                }
            })
            .collect();
        assert!(!runs.is_empty(), "no test runs in {jobs}");
        runs
    }

    fn is_asked_for_by(&self, filter: &str) -> bool {
        self.packages.is_empty()
            || filter == "'all()'"
            || filter == "\"all()\""
            || self
                .packages
                .iter()
                .any(|package| filter.contains(&format!("package({package})")))
    }

    fn set_up_builds(&self) -> Vec<String> {
        let file = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(&self.settings);
        let text = std::fs::read_to_string(file).unwrap();
        let tables: Vec<&str> = text.split("\n[").collect();
        let field = |table: &str, name: &str| -> Option<String> {
            table
                .lines()
                .find_map(|line| line.strip_prefix(&format!("{name} = ")))
                .map(String::from)
        };
        let asked: Vec<String> = tables
            .iter()
            .filter(|table| field(table, "filter").is_some_and(|by| self.is_asked_for_by(&by)))
            .filter_map(|table| field(table, "setup"))
            .collect();
        let builds: Vec<String> = tables
            .iter()
            .filter(|table| {
                let name = table
                    .strip_prefix("scripts.setup.")
                    .and_then(|rest| rest.split_once(']'))
                    .map(|(name, _)| name);
                name.is_some_and(|name| {
                    asked.iter().any(|setup| {
                        setup
                            .split(['[', ']', ',', ' ', '\'', '"'])
                            .any(|word| word == name)
                    })
                })
            })
            .filter_map(|table| field(table, "command"))
            .filter(|command| command.starts_with("\"cargo "))
            .collect();
        assert!(!builds.is_empty(), "{} builds nothing", self.settings);
        builds
    }
}

#[test]
fn a_kept_build_holds_what_the_set_up_of_the_app_tests_builds() {
    let linux = workflow("linux-check.yml");
    let rust = workflow("rust.yml");
    for (kind, reader) in [
        ("linux", job(&linux, "linux")),
        ("linux", &rust),
        ("windows", &rust),
        ("macos", &rust),
    ] {
        let kept = kept_commands(kind);
        let built: Vec<_> = kept
            .lines()
            .filter(|line| line.starts_with("cargo build "))
            .map(packages)
            .collect();
        for command in TestRun::all_in(reader)
            .iter()
            .flat_map(TestRun::set_up_builds)
        {
            assert!(
                built.contains(&packages(&command)),
                "{kind} is kept without the set-up {command}\n{kept}"
            );
        }
    }
}

#[test]
fn a_kind_kept_without_the_apps_programs_asks_only_for_the_small_test_programs() {
    let linux = workflow("linux-check.yml");
    for (kind, name) in [("lint", "guard"), ("dev", "dev"), ("board", "board")] {
        let runs = TestRun::all_in(job(&linux, name));
        let whole: Vec<_> = runs.iter().filter(|run| !run.picks_tests).collect();
        assert!(!whole.is_empty(), "{kind} runs no whole package");
        for run in whole {
            for command in run.set_up_builds() {
                assert_eq!(
                    packages(&command),
                    BTreeSet::from(["testprograms"]),
                    "{} builds more, so the arm {kind} of the kept build needs it",
                    run.settings
                );
            }
        }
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
        if step == "cargo nextest run --no-fail-fast -E 'not package(=codeguard)'" {
            continue;
        }
        assert!(linux_without_profile.contains(&step), "no job runs {step}");
    }
    let board = job(&linux, "board");
    assert!(board.contains("part: [1, 2]\n"), "{board}");
    assert!(
        board.contains(" --partition slice:${{ matrix.part }}/2\n"),
        "{board}"
    );
}

#[test]
fn each_app_package_is_in_exactly_one_part_of_linux() {
    let linux = workflow("linux-check.yml");
    let held = job(&linux, "linux");
    let parts: Vec<&str> = held
        .lines()
        .filter_map(|line| line.trim().strip_prefix("packages: "))
        .collect();
    assert_eq!(parts.len(), 2, "expected two linux package parts: {held}");
    assert!(
        held.contains("cargo nextest run --no-run ${{ matrix.packages }}\n"),
        "{held}"
    );
    assert!(
        held.contains("cargo nextest run --no-fail-fast --profile ci ${{ matrix.packages }}\n"),
        "{held}"
    );

    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let out = std::process::Command::new(&cargo)
        .current_dir(&repo)
        .args(["metadata", "--no-deps", "--format-version", "1"])
        .output()
        .expect("cargo metadata runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let meta: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let all_members: BTreeSet<String> = meta["packages"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|pkg| pkg["name"].as_str().map(String::from))
        .collect();
    let expected: BTreeSet<String> = all_members
        .iter()
        .filter(|name| name.as_str() != "codeguard")
        .cloned()
        .collect();

    let mut seen = BTreeSet::new();
    for spec in &parts {
        let words: Vec<&str> = spec.split_whitespace().collect();
        let selected: BTreeSet<String> = if words.contains(&"--workspace") {
            let excluded: BTreeSet<&str> = words
                .windows(2)
                .filter(|pair| pair[0] == "--exclude")
                .map(|pair| pair[1])
                .collect();
            all_members
                .iter()
                .filter(|name| !excluded.contains(name.as_str()))
                .cloned()
                .collect()
        } else {
            words
                .windows(2)
                .filter(|pair| pair[0] == "-p")
                .map(|pair| pair[1].to_string())
                .collect()
        };
        assert!(!selected.is_empty(), "empty part: {spec}");
        let dupes: Vec<&String> = selected.intersection(&seen).collect();
        assert!(
            dupes.is_empty(),
            "duplicate packages across linux parts: {dupes:?}"
        );
        seen.extend(selected);
    }
    assert_eq!(
        seen, expected,
        "linux parts must cover every non-codeguard package"
    );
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
    let linux = workflow("linux-check.yml");
    let guard = job(&linux, "guard");
    let (guard_head, guard_steps) = guard.split_once("    steps:\n").unwrap();
    assert!(!guard_head.contains("if:"), "{guard_head}");
    assert_eq!(linux.matches(" -p codeguard").count(), 1, "{linux}");
    assert_eq!(linux.matches("name: Guard base\n").count(), 1, "{linux}");
    assert!(guard_steps.contains("name: Guard base\n"), "{guard_steps}");
    let guards: Vec<&str> = guard_steps
        .split("\n\n")
        .filter(|step| step.contains(" -p codeguard"))
        .collect();
    assert_eq!(guards.len(), 1, "{guards:?}");
    assert!(
        guards[0].contains("if: ${{ !cancelled() }}\n"),
        "{guards:?}"
    );

    let lint = job(&linux, "lint");
    let (_, lint_steps) = lint.split_once("    steps:\n").unwrap();
    assert!(
        lint_steps.contains("cargo clippy --lib --bins -- -D warnings\n"),
        "{lint_steps}"
    );
}

#[test]
fn a_change_of_the_board_alone_runs_dev_clippy_and_no_other_lint_step() {
    assert_eq!(started_by(&["dev/board-window/src/settle.rs"]), ["board"]);

    let linux = workflow("linux-check.yml");
    let lint = job(&linux, "lint");
    let (lint_head, lint_steps) = lint.split_once("    steps:\n").unwrap();
    assert!(
        lint_head.contains("needs.changes.outputs.linux == 'true'")
            && lint_head.contains("needs.changes.outputs.board == 'true'"),
        "lint job must start for linux or board: {lint_head}"
    );

    let step = |name: &str| {
        lint_steps
            .split("\n\n")
            .find(|block| block.contains(&format!("name: {name}\n")))
            .unwrap_or_else(|| panic!("missing step {name} in {lint_steps}"))
    };

    let dev_clippy = step("Dev clippy");
    assert!(
        dev_clippy.contains("needs.changes.outputs.linux == 'true'")
            && dev_clippy.contains("needs.changes.outputs.board == 'true'"),
        "Dev clippy must run for linux or board: {dev_clippy}"
    );

    for name in ["Format", "Shipped clippy", "Clippy"] {
        let block = step(name);
        assert!(
            block.contains("needs.changes.outputs.linux == 'true'"),
            "{name} must run for linux: {block}"
        );
        assert!(
            !block.contains("needs.changes.outputs.board"),
            "{name} must not run for board alone: {block}"
        );
    }
}

#[test]
fn every_job_asks_for_a_kept_build_kind_that_kept_builds_saves() {
    let saver = workflow("kept-builds.yml");
    let saved: BTreeSet<&str> = saver
        .lines()
        .filter_map(|line| {
            let rest = line.split_once("{kind: ")?.1;
            rest.split([',', '}']).next().map(str::trim)
        })
        .collect();
    assert!(!saved.is_empty(), "{saver}");

    let linux = workflow("linux-check.yml");
    let (_, jobs_section) = linux.split_once("\njobs:\n").unwrap();
    let job_names: Vec<&str> = jobs_section
        .lines()
        .filter_map(|line| {
            let rest = line.strip_prefix("  ")?;
            if rest.starts_with(' ') || rest.is_empty() {
                return None;
            }
            rest.strip_suffix(':')
        })
        .collect();

    let mut checked = 0;
    for name in job_names {
        let body = job(&linux, name);
        let kind = if let Some((_, after)) = body.split_once("uses: ./.github/actions/kept-build\n")
        {
            after
                .lines()
                .find_map(|line| line.trim().strip_prefix("kind:"))
                .map(|raw| raw.trim().replace("${{ github.job }}", name))
        } else if body.contains("- *rust\n") {
            Some(name.to_string())
        } else {
            None
        };
        if let Some(kind) = kind {
            assert!(
                saved.contains(kind.as_str()),
                "job `{name}` asks for kept build kind `{kind}`, not in {saved:?}"
            );
            checked += 1;
        }
    }
    assert!(checked >= 6, "checked only {checked} jobs");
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
fn a_run_of_linux_test_on_the_same_commit_is_never_the_train_s_or_a_ship_s() {
    let runs = serde_json::json!({ "workflow_runs": [
        {"id": 7, "head_branch": "ci/check/linux-test-tools-x-1a2b3c4d"},
        {"id": 8, "head_branch": TRAIN_BRANCH},
    ]});
    let page = |branch: &str| {
        let asked = format!("head_sha=abcdef1234567&branch={branch}&per_page=20");
        (
            format!("actions/workflows/linux-check.yml/runs?{asked}"),
            runs.to_string(),
        )
    };
    let api = FakeApi::start("twin", &[page(TRAIN_BRANCH), page(SHIP_BRANCH)]);
    let world = Real::at(&api.home.join("dev"), "");
    let ci = RealCi::from(&world, "abcdef1234567");
    let found = |branch: &str| ci.list_runs("abcdef1234567", branch);
    assert_eq!(found(TRAIN_BRANCH), Some(vec!["8".to_string()]));
    assert_eq!(found(SHIP_BRANCH), Some(vec![]));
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
        "{at}error: unused variable: `x`\n{at}  --> crates/ui/src/a.rs:3:5\n{at}        FAIL [   0.007s] ( 2/93) codeguard::all code::y\n{at}error: test run failed\n"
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
            "codeguard::all code::y"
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
fn rust_yml_runs_each_night_and_tests_the_dev_window() {
    let rust = workflow("rust.yml");
    for expected in [
        "schedule:",
        "0 3 * * *",
        "prw-window --features dev",
        "if: ${{ !inputs.tests && (runner.os == 'Linux' || matrix.part == 2) }}",
    ] {
        assert!(rust.contains(expected), "rust.yml misses {expected}");
    }
}

const RELEASE_BUILD: &str = "release-build.yml";

fn top_level_keys(text: &str, header: &str) -> Vec<String> {
    let (_, block) = text.split_once(&format!("\n{header}:\n")).unwrap();
    block
        .lines()
        .take_while(|line| line.is_empty() || line.starts_with(' '))
        .filter_map(|line| line.strip_prefix("  "))
        .filter(|line| !line.starts_with([' ', '#']))
        .map(String::from)
        .collect()
}

#[test]
fn the_release_build_starts_by_a_call_only() {
    let text = workflow(RELEASE_BUILD);
    assert_eq!(top_level_keys(&text, "on"), ["workflow_dispatch:"]);
}

#[test]
fn the_release_build_reads_its_inputs_through_env() {
    for block in run_blocks(&workflow(RELEASE_BUILD)) {
        assert!(
            !block.contains("${{ inputs") && !block.contains("${{inputs"),
            "{block}"
        );
    }
}

#[test]
fn the_release_build_can_only_read_and_names_no_token() {
    let text = workflow(RELEASE_BUILD);
    assert_eq!(top_level_keys(&text, "permissions"), ["contents: read"]);
    assert_eq!(
        text.matches("permissions:").count(),
        1,
        "a job asks for more"
    );
    for token in ["GH_TOKEN", "GITHUB_TOKEN", "github.token", "secrets."] {
        assert!(!text.contains(token), "{token}");
    }
}

#[test]
fn the_release_build_checks_out_without_credentials() {
    let text = workflow(RELEASE_BUILD);
    let checkouts: Vec<&str> = text
        .split("\n      - ")
        .filter(|step| step.contains("actions/checkout@"))
        .collect();
    assert_ne!(checkouts.len(), 0);
    for step in checkouts {
        assert!(step.contains("persist-credentials: false"), "{step}");
    }
}

#[test]
fn the_release_build_pins_every_action_by_commit() {
    let text = workflow(RELEASE_BUILD);
    let actions: Vec<&str> = text
        .lines()
        .filter_map(|line| line.trim().trim_start_matches("- ").strip_prefix("uses: "))
        .collect();
    assert_eq!(actions.len(), text.matches("uses:").count(), "{actions:?}");
    assert_ne!(actions.len(), 0);
    for action in actions {
        let (_, rev) = action.split_once('@').expect(action);
        let commit = rev.split(' ').next().unwrap();
        assert!(
            commit.len() == 40 && commit.bytes().all(|b| b.is_ascii_hexdigit()),
            "{action} is not pinned by commit"
        );
    }
}

#[test]
fn the_release_build_uses_no_cache() {
    let text = workflow(RELEASE_BUILD);
    for cache in ["actions/cache", "kept-build", "rust-cache"] {
        assert!(!text.contains(cache), "{cache}");
    }
}

#[test]
fn the_release_build_uses_the_rust_of_the_checks() {
    let text = workflow(RELEASE_BUILD);
    let version = format!("  RUST_VERSION: \"{}\"\n", Cargo::RUST_VERSION);
    assert!(text.contains(&version), "{version}");
    assert!(text.contains("toolchain install \"$RUST_VERSION\""));
    for name in ["compile", "windows", "linux"] {
        let steps = job(&text, name);
        assert!(
            steps.contains("- &rust\n") || steps.contains("- *rust\n"),
            "{name} builds with the Rust of its runner"
        );
    }
}

#[test]
fn the_release_build_compiles_each_edition_for_each_cpu_once() {
    let text = workflow(RELEASE_BUILD);
    let rows: Vec<(&str, &str, &str)> = job(&text, "compile")
        .lines()
        .filter_map(|line| {
            let row = line.trim().strip_prefix("- { editions: ")?;
            let (editions, row) = row.split_once(", cpu: ")?;
            let (cpu, triple) = row.split_once(", triple: ")?;
            Some((editions, cpu, triple.strip_suffix(" }")?))
        })
        .collect();
    assert_eq!(rows.len(), 4, "{rows:?}");
    let mut compiled = vec![];
    for (editions, cpu, triple) in rows {
        for edition in editions.split(' ') {
            compiled.push((edition, cpu, triple));
        }
    }
    compiled.sort_unstable();
    assert_eq!(
        compiled,
        [
            ("dev", "arm64", "aarch64-apple-darwin"),
            ("dev", "x86_64", "x86_64-apple-darwin"),
            ("plus", "arm64", "aarch64-apple-darwin"),
            ("plus", "x86_64", "x86_64-apple-darwin"),
            ("reviews-only", "arm64", "aarch64-apple-darwin"),
            ("reviews-only", "x86_64", "x86_64-apple-darwin"),
        ]
    );
}

#[test]
fn the_release_build_packs_plain_then_plus_then_dev() {
    let text = workflow(RELEASE_BUILD);
    let pack = job(&text, "pack");
    assert!(pack.contains("needs: compile\n"), "{pack}");
    assert!(
        step(pack, "Pack").contains("for edition in reviews-only plus dev; do\n"),
        "a release carries the tools of the Plus build, which must come after the plain one"
    );
}

#[test]
fn the_release_build_uploads_what_pack_made_as_release_files() {
    let text = workflow(RELEASE_BUILD);
    assert_eq!(text.matches("name: release-files\n").count(), 1);
    let upload = step(job(&text, "pack"), "Upload");
    for expected in [
        "name: release-files\n",
        "path: dist/*-${{ inputs.version }}*\n",
        "if-no-files-found: error\n",
        "retention-days: 1\n",
        "compression-level: 0",
    ] {
        assert!(upload.contains(expected), "{expected} not in {upload}");
    }
}

#[test]
fn the_release_build_leaves_the_apps_symbols_from_the_dev_arm64_job_alone() {
    let text = workflow(RELEASE_BUILD);
    assert_eq!(text.matches("name: app-symbols\n").count(), 1);
    let compile = job(&text, "compile");
    let only_there = "if: matrix.editions == 'dev' && matrix.cpu == 'arm64'\n";
    let table = step(compile, "App symbols");
    assert!(table.contains(only_there), "{table}");
    assert!(
        table
            .contains("tar -C \"target/$TRIPLE/release\" -chf app-symbols.tar pr-watch-app.dSYM\n"),
        "{table}"
    );
    let upload = step(compile, "Upload app symbols");
    for expected in [
        only_there,
        "name: app-symbols\n",
        "path: app-symbols.tar\n",
        "if-no-files-found: error\n",
        "retention-days: 1\n",
    ] {
        assert!(upload.contains(expected), "{expected} not in {upload}");
    }
    let pack = job(&text, "pack");
    for symbols in ["app-symbols", "pr-watch-app.dSYM"] {
        assert!(
            !pack.contains(symbols),
            "release-files would hold {symbols}"
        );
    }
}

#[test]
fn the_release_build_makes_the_windows_and_linux_files_when_asked() {
    let text = workflow(RELEASE_BUILD);
    for (name, archive) in [
        ("windows", "windows-x86_64.zip"),
        ("linux", "linux-x86_64.tar.gz"),
    ] {
        let body = job(&text, name);
        for expected in [
            "if: inputs.others\n".to_string(),
            "prw-bundle --list".to_string(),
            format!("sha256sum \"PR-Watch-$VERSION-{archive}\""),
            format!("name: release-files-{name}\n"),
        ] {
            assert!(body.contains(&expected), "{name} misses {expected}");
        }
        assert!(
            !body.contains("git ls-files"),
            "{name} has its own file list"
        );
    }
}

const KEPT_BUILD: &str = "../actions/kept-build/action.yml";
const KEPT_BUILD_FILE: &str = ".github/actions/kept-build/action.yml";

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

const DEV_RUN: &str =
    "nextest run --no-fail-fast --profile ci -p prw-app -p prw-window --features dev -E";

#[test]
fn a_landing_runs_only_the_tests_the_dev_build_alone_has() {
    let filter = prw_dev::ship::packages::DEV_FILTER;
    let step = step(&workflow("linux-check.yml"), "Dev tests");
    assert!(
        step.contains(&format!("{DEV_RUN} '{filter}'")),
        "linux-check.yml does not name the filter word for word: {step}"
    );
}

#[test]
fn the_night_runs_every_window_test_in_the_dev_build() {
    let (app, _) = prw_dev::ship::packages::DEV_FILTER
        .split_once(" | (package(=prw-window) & ")
        .unwrap();
    let step = step(&workflow("rust.yml"), "Dev window tests");
    assert!(
        step.contains(&format!("{DEV_RUN} '{app} | package(=prw-window)'")),
        "rust.yml leaves out tests of the window: {step}"
    );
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

fn kept_commands(kind: &str) -> String {
    let ran = kept_build_step("Build dependencies", &std::env::temp_dir())
        .env("KIND", kind)
        .env(
            "BASH_FUNC_cargo%%",
            "() { echo \"cargo $*\"; env | grep _windows_msvc= || :; }",
        )
        .env(
            "BASH_FUNC_sudo%%",
            "() { [ \"$1\" != tee ] || cat > /dev/null; }",
        )
        .output()
        .unwrap();
    assert!(ran.status.success(), "no kept build of the kind {kind}");
    String::from_utf8(ran.stdout).unwrap()
}

#[test]
fn the_windows_lint_reads_a_kept_build_of_its_own_target_and_stand_ins() {
    let linux = workflow("linux-check.yml");
    let held = job(&linux, "windows-lint");
    assert!(held.contains("          kind: windows-lint\n"), "{held}");
    let row = "{kind: windows-lint, os: ubuntu-latest, target: x86_64-pc-windows-msvc}\n";
    let saver = workflow("kept-builds.yml");
    assert!(saver.contains(row), "{saver}");
    assert!(saver.contains("target: ${{ matrix.target }}\n"), "{saver}");
    let kept = kept_commands("windows-lint");
    for var in ["CC", "CXX", "AR"] {
        let name = format!("{var}_x86_64_pc_windows_msvc");
        let (_, value) = held.split_once(&format!("{name}: ")).unwrap();
        let value = value.lines().next().unwrap();
        assert!(kept.contains(&format!("{name}={value}\n")), "{kept}");
    }
    let archiver = run_blocks(held).remove(0);
    let archiver = archiver.lines().find(|line| line.contains("printf"));
    let action = workflow(KEPT_BUILD);
    assert!(action.contains(archiver.unwrap().trim()), "{action}");
    assert!(
        action.contains("cargo clean ${TARGET:+--target \"$TARGET\"} "),
        "the repo's crates of the target stay in the kept build: {action}"
    );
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
        let action = workflow(KEPT_BUILD);
        let mut all = vec![
            (
                "Cargo.lock",
                "[[package]]\nname = \"a\"\nsource = \"x\"\nchecksum = \"1\"\n",
            ),
            (KEPT_BUILD_FILE, action.as_str()),
        ];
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
fn a_change_of_what_is_built_changes_the_name_of_the_kept_build() {
    let action = workflow(KEPT_BUILD);
    let arm = "\n          linux)\n";
    assert!(action.contains(arm), "{action}");
    let more = action.replace(arm, &format!("{arm}            cargo build -p more\n"));
    let windows = action.replace('\n', "\r\n");
    let [one, same, crlf, other] = [
        ("built-a", &action),
        ("built-b", &action),
        ("built-c", &windows),
        ("built-d", &more),
    ]
    .map(|(name, text)| KeptTree::with(name, &[(KEPT_BUILD_FILE, text)]).key("linux"));
    assert_eq!(one, same);
    assert_eq!(one, crlf);
    assert_ne!(one, other);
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

const HOT_DEV_OPT2_CRATES: &[&str] = &[
    "ab_glyph",
    "ab_glyph_rasterizer",
    "egui",
    "emath",
    "epaint",
    "flate2",
    "fontique",
    "image",
    "naga",
    "png",
    "regex-automata",
    "resvg",
    "syn",
    "tiny-skia",
    "usvg",
    "wgpu-core",
    "zune-jpeg",
];

fn toml_section<'a>(text: &'a str, header: &str) -> Option<&'a str> {
    let needle = format!("\n[{header}]\n");
    let (_, rest) = text.split_once(&needle)?;
    let end = rest.find("\n[").unwrap_or(rest.len());
    Some(&rest[..end])
}

#[test]
fn dev_manifests_own_dependency_opt_levels_without_action_override() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for rel in ["Cargo.toml", "dev/board-window/Cargo.toml"] {
        let text = std::fs::read_to_string(root.join(rel)).unwrap();
        let dev = toml_section(&text, "profile.dev")
            .unwrap_or_else(|| panic!("{rel} lacks [profile.dev]"));
        assert!(
            dev.lines().any(|line| line.trim() == "debug = 0"),
            "{rel} [profile.dev] must keep debug = 0: {dev}"
        );
        let wildcard = toml_section(&text, "profile.dev.package.\"*\"")
            .unwrap_or_else(|| panic!("{rel} lacks [profile.dev.package.\"*\"]"));
        assert!(
            wildcard.lines().any(|line| line.trim() == "opt-level = 1"),
            "{rel} [profile.dev.package.\"*\"] must set opt-level = 1: {wildcard}"
        );
        for dep in HOT_DEV_OPT2_CRATES {
            let header = format!("profile.dev.package.{dep}");
            let block =
                toml_section(&text, &header).unwrap_or_else(|| panic!("{rel} lacks [{header}]"));
            assert!(
                block.lines().any(|line| line.trim() == "opt-level = 2"),
                "{rel} [{header}] must set opt-level = 2: {block}"
            );
        }
    }
    let kept = workflow(KEPT_BUILD);
    assert!(
        !kept.contains("profile.dev.package"),
        "kept-build action must not write duplicate profile.dev.package override"
    );
    assert!(
        !kept.contains("OPT_LEVEL"),
        "kept-build action must not keep stale OPT_LEVEL var"
    );
    assert!(
        !kept.contains("config.toml"),
        "kept-build action must not write $HOME/.cargo/config.toml"
    );
}

#[test]
fn a_change_to_dev_package_profile_changes_the_name_of_the_kept_build() {
    let base_root = "[profile.dev]\ndebug = 0\n\n[profile.dev.package.\"*\"]\nopt-level = 1\n\n[profile.dev.package.egui]\nopt-level = 2\n";
    let changed_root = base_root.replace("opt-level = 2", "opt-level = 3");
    let before = KeptTree::with("prof-root-a", &[("Cargo.toml", base_root)]);
    let after = KeptTree::with("prof-root-b", &[("Cargo.toml", &changed_root)]);
    assert_ne!(before.key("lint"), after.key("lint"));
    assert_ne!(before.key("board"), after.key("board"));

    let base_board = "[profile.dev]\ndebug = 0\n\n[profile.dev.package.\"*\"]\nopt-level = 1\n\n[profile.dev.package.egui]\nopt-level = 2\n";
    let changed_board = base_board.replace("opt-level = 2", "opt-level = 3");
    let before_board = KeptTree::with(
        "prof-board-a",
        &[
            ("Cargo.toml", base_root),
            ("dev/board-window/Cargo.toml", base_board),
        ],
    );
    let after_board = KeptTree::with(
        "prof-board-b",
        &[
            ("Cargo.toml", base_root),
            ("dev/board-window/Cargo.toml", &changed_board),
        ],
    );
    assert_eq!(before_board.key("lint"), after_board.key("lint"));
    assert_ne!(before_board.key("board"), after_board.key("board"));
    assert_ne!(before_board.key("dev"), after_board.key("dev"));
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

#[test]
fn real_ci_counts_awake_time_from_one_process_clock() {
    let world = Real::at(Path::new("/t/dev"), "");
    let first = RealCi::from(&world, "aaa1111").now();
    let second = RealCi::from(&world, "bbb2222").now();
    assert!(
        first < 3600,
        "RealCi::now returned wall-clock epoch time: {first}"
    );
    assert!(second >= first && second - first < 10, "{first} {second}");
}

#[test]
fn transient_poll_errors_before_awake_deadline_retry_and_reach_green() {
    let w = FakeCi {
        now: Cell::new(0),
        ..FakeCi::new(Some("tree1"))
    };
    *w.runs.borrow_mut() = vec![Some(vec![]), None, None, None, Some(vec!["20".into()])];
    *w.statuses.borrow_mut() = vec![
        CiRunStatus::Running,
        CiRunStatus::Running,
        CiRunStatus::Green,
    ];
    assert_eq!(checked(&w, "aaa1111"), green());
    assert_eq!(w.unavailable_streak(), 0);
    assert_eq!(
        *w.slept.borrow(),
        [
            FIND_POLL_SECS,
            FIND_POLL_SECS,
            FIND_POLL_SECS,
            POLL_SECS,
            POLL_SECS,
        ]
    );

    let find_late = FakeCi {
        now: Cell::new(0),
        ..FakeCi::new(Some("tree1"))
    };
    *find_late.runs.borrow_mut() = vec![Some(vec![]), None];
    assert_eq!(
        checked(&find_late, "bbb2222"),
        CiOutcome::Unavailable("linux-check run did not start".into())
    );
    assert!(find_late.now.get() >= FIND_SECS);

    let wait_late = FakeCi {
        now: Cell::new(0),
        ..FakeCi::new(Some("tree1"))
    };
    *wait_late.runs.borrow_mut() = vec![Some(vec![]), Some(vec!["20".into()])];
    *wait_late.statuses.borrow_mut() = vec![CiRunStatus::Running];
    assert_eq!(
        checked(&wait_late, "ccc3333"),
        CiOutcome::Unavailable("linux-check timed out".into())
    );
    assert!(wait_late.now.get() >= WAIT_SECS);
}
