mod clash;
mod pictures;
mod process;
mod queueby;
mod release;
mod world;

use crate::common::traced;
use crate::queueworld;
use crate::shipkit;
use prw_dev::ship::cargo::{Cargo, Checks};
use prw_dev::ship::devchecks::DevEnd;
use prw_dev::ship::flight::Flight;
use prw_dev::ship::lane::Lane;
use prw_dev::ship::macwait::{MacWait, POLL};
use prw_dev::ship::parsed::Parsed;
use prw_dev::ship::sessionend::SessionEnd;
use prw_dev::ship::shipenv::ShipEnv;
use prw_dev::ship::shipped::Shipped;
use prw_dev::ship::shipping::Shipping;
use prw_dev::ship::train::TrainResult;
use prw_dev::ship::world::Real;
use prw_dev::ship::wrong::{Failing, Wrong};
use prw_dev::ship::{Commit, ItemText, ShipRelease, ShipWorld};
use serde_json::json;
use shipkit::{ended, kit, FakeShipTrain, Kit};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::Duration;

const SHA: &str = "abc1234def";
const TITLE: &str = "First item.";
const RUST_FILE: &str = "crates/prw/src/lib.rs";
const GUARD: &str = "nextest run --no-fail-fast -p codeguard";
const APP_TEST: &str = "nextest run --no-fail-fast -E not package(=codeguard)";

fn lane(name: &str) -> Lane {
    Lane::of(name, "", "", "")
}

fn changed(files: &[(&str, &str)]) -> Kit {
    let mut w = kit();
    w.changed = files.iter().map(|(path, _)| path.to_string()).collect();
    w.files = files
        .iter()
        .map(|(path, text)| (path.to_string(), text.to_string()))
        .collect();
    w
}

fn cargo_fails(runs: &[&[&str]]) -> Kit {
    let mut w = changed(&[(RUST_FILE, "fn main() {}\n")]);
    w.cargos = runs
        .iter()
        .map(|bad| bad.iter().map(std::string::ToString::to_string).collect())
        .collect();
    w
}

fn said(w: &Kit, line: &str) -> bool {
    w.said.iter().any(|l| l == line)
}

#[test]
fn a_clean_commit_is_pushed_and_marked_done() {
    let mut w = changed(&[("run.sh", "echo hi\n")]);
    assert_eq!(
        shipkit::ship(&mut w, &lane(""), SHA, TITLE),
        Shipped::Shipped
    );
    let steps = [
        "flight app First item.",
        "fetch",
        "parse run.sh",
        "close joins",
        "enter",
        "fetch",
        "hold",
        "fetch",
        "push abc1234def",
        "shipped abc1234def",
        "flight app First item. pushed",
        "let go",
        "leave",
        "done app First item. abc1234def",
        "flight app none",
        "open joins",
    ];
    assert_eq!(w.steps, steps);
    assert_eq!(
        w.said,
        [
            "  abc1234 parses (the tests job tests its release)",
            "  pushed abc1234 to main"
        ]
    );
    assert_eq!(
        w.written,
        [("/t/sessions/syntax-abc1234.log".to_string(), String::new())]
    );
    assert_eq!(w.flights, []);
}

#[test]
fn a_failing_cargo_check_gets_one_fix_session_and_the_fixed_sha_ships() {
    let mut w = cargo_fails(&[&["test: prw::jobs a_job_fails"]]);
    w.ends = vec![ended("READY fixed00 fix", "sonnet")];
    assert_eq!(
        shipkit::ship(&mut w, &lane("bugs"), SHA, TITLE),
        Shipped::Shipped
    );
    assert_eq!(
        w.steps_of("cargo"),
        [
            "cargo quick abc1234def",
            "cargo quick fixed00",
            "cargo rest fixed00"
        ]
    );
    let at = |step: &str| {
        w.steps
            .iter()
            .position(|s| s == step)
            .unwrap_or_else(|| panic!("no step {step}: {:?}", w.steps))
    };
    assert!(at("cargo quick abc1234def") < at("fix session on abc1234def"));
    assert!(
        at("fix session on abc1234def") < at("push fixed00")
            && at("push fixed00") < at("done bugs First item. fixed00")
    );
    assert!(
        said(
            &w,
            "  abc1234 fails cargo: test: prw::jobs a_job_fails (log: /t/sessions/cargo.log)"
        ) && said(&w, "  fixed00 passes cargo"),
        "{:?}",
        w.said
    );
    let [prompt] = w.prompts.as_slice() else {
        panic!("one fix session: {:?}", w.prompts)
    };
    assert!(prompt.starts_with("Cargo fails on commit abc1234def (test: prw::jobs a_job_fails; log: /t/sessions/cargo.log). You are a fresh pr-watch session"), "{prompt}");
    assert!(prompt.contains("The commit is checked out in ../pr-watch-work/bugfix: fix the code or the test there and amend the commit there;"), "{prompt}");
    assert!(
        prompt.contains("Do not touch ../pr-watch-work/bugs: the next item is being built in it"),
        "{prompt}"
    );
    assert!(
        prompt.ends_with(
            "End with exactly one last line: READY <full commit sha> fix, or FAILED fix · <why>."
        ),
        "{prompt}"
    );
}

#[test]
fn a_new_part_in_the_check_gets_a_session_then_the_check_again() {
    let mut w = changed(&[(RUST_FILE, "fn main() {}\n")]);
    w.joined = Some("Pass a repeat too.".into());
    w.texts = vec![
        Some("The words at the start.".into()),
        Some("The words with the new part.".into()),
    ];
    w.ends = vec![ended("READY fixed00 fix", "sonnet")];
    assert_eq!(
        shipkit::ship(&mut w, &lane("bugs"), SHA, TITLE),
        Shipped::Shipped
    );
    let at = |step: &str| {
        w.steps
            .iter()
            .position(|s| s == step)
            .unwrap_or_else(|| panic!("no step {step}: {:?}", w.steps))
    };
    assert!(
        at(&format!("fix session on {SHA}")) < at("cargo quick fixed00")
            && at("cargo quick fixed00") < at("cargo rest fixed00")
            && at("cargo rest fixed00") < at("push fixed00")
    );
    let [prompt] = w.prompts.as_slice() else {
        panic!("one session: {:?}", w.prompts)
    };
    assert!(prompt.contains("Pass a repeat too."), "{prompt}");
    assert!(w.dropped_joined);
    assert!(
        at("cargo rest fixed00") < at("close joins")
            && at("close joins") < at("push fixed00")
            && at("push fixed00") < at("open joins"),
        "{:?}",
        w.steps
    );
}

#[test]
fn a_full_disk_waits_for_room_and_checks_again_with_no_fix_session() {
    let mut w = cargo_fails(&[&["disk full"]]);
    assert_eq!(
        shipkit::ship(&mut w, &lane("bugs"), SHA, TITLE),
        Shipped::Shipped
    );
    assert_eq!(
        w.steps_of("cargo"),
        [
            "cargo quick abc1234def",
            "cargo quick abc1234def",
            "cargo rest abc1234def"
        ]
    );
    assert!(w.prompts.is_empty(), "{:?}", w.prompts);
    assert!(
        said(
            &w,
            "  abc1234 waits, disk full, main disk 3 GB free: checked again when there is room"
        ),
        "{:?}",
        w.said
    );
    assert_eq!(w.slept, [120]);
}

const FULL_CARGO: &str = r#"#!/bin/sh
if [ "$1" = "nextest" ]; then
  echo "        FAIL [   0.9s] ( 3/9) prw::jobs a_job_fails"
  echo "          ld: write() failed, errno=28 (No space left on device) for 'x'"
  exit 100
fi
echo ok
"#;

#[test]
fn a_log_with_the_linkers_errno_28_line_is_a_full_disk_not_a_failing_test() {
    let dir = temp("full");
    let (cargo, log) = (dir.join("cargo"), dir.join("sessions/cargo-abc1234.log"));
    program(&cargo, FULL_CARGO);
    let mut flakes = vec![];
    let bad = Cargo {
        root: &dir,
        log: &log,
        program: &cargo,
    }
    .run(
        &Checks {
            app: true,
            ..Default::default()
        },
        &mut |run| run(),
        &mut |tests| flakes.extend_from_slice(tests),
    );
    assert_eq!(bad, ["disk full"]);
    assert_eq!(flakes, Vec::<String>::new());
}

#[test]
fn a_devboard_commit_runs_its_fmt_and_clippy_and_the_guard_for_src() {
    let src = "dev/board-window/src/ship/cargo.rs";
    assert_eq!(
        cargo_steps(&[src]),
        [
            "cargo quick dev/board-window abc1234def",
            "cargo rest dev/board-window abc1234def"
        ]
    );
    assert_eq!(
        cargo_steps(&[src, RUST_FILE]),
        [
            "cargo quick dev/board-window abc1234def",
            "cargo rest dev/board-window abc1234def"
        ],
        "an app Rust file in the commit runs the whole check"
    );
    assert_eq!(
        cargo_steps(&["dev/board-window/tests/ship.rs"]),
        [
            "cargo quick dev/board-window abc1234def",
            "cargo rest dev/board-window abc1234def"
        ]
    );
    assert_eq!(
        cargo_steps(&["dev/board-window/tests/x.rs"]),
        [
            "cargo quick dev/board-window abc1234def",
            "cargo rest dev/board-window abc1234def"
        ]
    );
    assert_eq!(
        cargo_steps(&["dev/other/src/z.rs"]),
        ["cargo quick abc1234def"]
    );
    assert_eq!(cargo_steps(&["dev/scripts/x.sh"]), Vec::<String>::new());
}

#[test]
fn the_ticket_boards_crate_runs_only_its_own_fmt_and_clippy() {
    assert_eq!(
        cargo_steps(&["dev/ticketboard/crates/ticketboard/src/y.rs"]),
        [
            "cargo quick dev/ticketboard/crates/ticketboard abc1234def",
            "cargo rest dev/ticketboard/crates/ticketboard abc1234def"
        ]
    );
    assert_eq!(
        cargo_steps(&["dev/ticketboard/crates/ticketboard/Cargo.toml"]),
        [
            "cargo quick dev/ticketboard/crates/ticketboard abc1234def",
            "cargo rest dev/ticketboard/crates/ticketboard abc1234def"
        ]
    );
}

#[test]
fn an_app_or_doc_commit_runs_none_of_the_devboards_steps() {
    assert_eq!(
        cargo_steps(&[RUST_FILE]),
        ["cargo quick abc1234def", "cargo rest abc1234def"]
    );
    assert_eq!(cargo_steps(&["docs/x.md"]), Vec::<String>::new());
}

#[test]
fn a_devboard_fmt_failures_fix_session_is_told_to_check_that_crate() {
    let mut w = changed(&[("dev/board-window/src/x.rs", "fn main() {}\n")]);
    w.cargos = vec![vec!["fmt".to_string()]];
    w.ends = vec![ended("READY fixed00 fix", "sonnet")];
    assert_eq!(
        shipkit::ship(&mut w, &lane("tools"), SHA, TITLE),
        Shipped::Shipped
    );
    let prompt = &w.prompts[0];
    for step in [
        "cargo fmt --manifest-path dev/board-window/Cargo.toml --check",
        "{TOOLS}/board-window/target/release/prw-dev run lints dev/board-window",
    ] {
        assert!(prompt.contains(step), "{prompt}");
    }
    assert!(!prompt.contains("at the root run"), "{prompt}");
}

fn cargo_steps(files: &[&str]) -> Vec<String> {
    let files: Vec<(&str, &str)> = files.iter().map(|path| (*path, "fn main() {}\n")).collect();
    let mut w = changed(&files);
    assert_eq!(
        shipkit::ship(&mut w, &lane("tools"), SHA, TITLE),
        Shipped::Shipped
    );
    w.steps_of("cargo")
        .iter()
        .map(std::string::ToString::to_string)
        .collect()
}

#[test]
fn a_failing_devboard_fmt_stops_before_clippy() {
    let dir = temp("devfmt");
    let (cargo, log, calls) = (
        dir.join("cargo"),
        dir.join("sessions/cargo-abc1234.log"),
        dir.join("calls.txt"),
    );
    program(
        &cargo,
        "#!/bin/sh\necho \"$*\" >> \"${0%/*}/calls.txt\"\nif [ \"$1\" = fmt ]; then exit 1; fi\necho ok\n",
    );
    let bad = Cargo {
        root: &dir,
        log: &log,
        program: &cargo,
    }
    .run(
        &Checks {
            guard: true,
            crates: vec!["dev/board-window"],
            ..Default::default()
        },
        &mut |run| run(),
        &mut |_| {},
    );
    assert_eq!(bad, ["fmt"]);
    assert_eq!(
        fs::read_to_string(&calls)
            .unwrap()
            .lines()
            .collect::<Vec<_>>(),
        ["fmt --manifest-path dev/board-window/Cargo.toml --check"]
    );
}

#[test]
fn the_guard_alone_runs_its_tests_under_the_lock() {
    let dir = temp("guard");
    let (cargo, log, calls) = (
        dir.join("cargo"),
        dir.join("sessions/cargo-abc1234.log"),
        dir.join("calls.txt"),
    );
    program(
        &cargo,
        "#!/bin/sh\necho \"$*\" >> \"${0%/*}/calls.txt\"\necho ok\n",
    );
    let mut locked = 0;
    let bad = Cargo {
        root: &dir,
        log: &log,
        program: &cargo,
    }
    .run(
        &Checks {
            guard: true,
            ..Default::default()
        },
        &mut |run| {
            locked += 1;
            run()
        },
        &mut |_| {},
    );
    assert_eq!((bad, locked), (Vec::<String>::new(), 1));
    assert_eq!(
        fs::read_to_string(&calls)
            .unwrap()
            .lines()
            .collect::<Vec<_>>(),
        [GUARD]
    );
}

#[test]
fn still_failing_after_the_fix_parks_with_the_checks_words() {
    let mut w = cargo_fails(&[&["clippy"], &["clippy"], &["clippy"]]);
    w.ends = vec![
        ended("READY fixed01 fix", "sonnet"),
        ended("READY fixed02 fix", "opus"),
    ];
    assert_eq!(
        shipkit::ship(&mut w, &lane(""), SHA, TITLE),
        Shipped::Parked
    );
    assert_eq!(
        w.steps_of("fix session").len() + w.steps_of("retry session").len(),
        2
    );
    assert_eq!(w.steps_of("retry session"), ["retry session on fixed01"]);
    assert_eq!(w.steps_of("park"), ["park First item. · its cargo check still fails after a fix session (clippy; log /t/sessions/cargo.log) · fixed02"]);
    assert_eq!(w.steps_of("push"), Vec::<&str>::new());
    assert_eq!(w.steps.last().unwrap(), "flight app none");

    let mut opus = cargo_fails(&[&["clippy"], &["clippy"]]);
    opus.ends = vec![ended("READY fixed01 fix", "claude-opus-5-5")];
    assert_eq!(
        shipkit::ship(&mut opus, &lane(""), SHA, TITLE),
        Shipped::Parked
    );
    assert_eq!(
        opus.prompts.len(),
        1,
        "the first ran on Opus: no more session"
    );
    assert!(opus.steps_of("park")[0].ends_with("· fixed01"));
}

#[test]
fn a_fix_session_with_no_ready_twice_parks() {
    let mut w = cargo_fails(&[&["fmt"]]);
    w.ends = vec![ended("", "sonnet"), ended("FAILED fix · could not", "opus")];
    assert_eq!(
        shipkit::ship(&mut w, &lane(""), SHA, TITLE),
        Shipped::Parked
    );
    assert_eq!(
        w.steps_of("fix tree").len(),
        2,
        "before each session: {:?}",
        w.steps
    );
    assert!(
        w.steps.contains(&"fix session on abc1234def".to_string())
            && w.steps.contains(&"retry session on abc1234def".to_string())
    );
    assert!(said(
        &w,
        "  the fix session did not finish: one more, on Opus, high"
    ));
    assert_eq!(w.steps_of("park"), ["park First item. · the fix session did not finish (FAILED fix · could not); log /t/sessions/cargo.log · abc1234"]);
    assert_eq!(
        w.steps_of("cargo").len(),
        1,
        "no check after a session that did not finish"
    );
}

#[test]
fn a_second_fix_prompt_holds_the_first_tries_fail_line() {
    let mut w = cargo_fails(&[&["fmt"]]);
    w.ends = vec![
        ended("FAILED fix · could not", "sonnet"),
        ended("FAILED fix · again", "opus"),
    ];
    shipkit::ship(&mut w, &lane(""), SHA, TITLE);
    assert!(
        !w.prompts[0].contains("Tried and dropped"),
        "{}",
        w.prompts[0]
    );
    assert!(
        w.prompts[1].contains("Tried and dropped: FAILED fix · could not"),
        "{}",
        w.prompts[1]
    );
}

#[test]
fn a_usage_limit_waits_and_never_parks() {
    let mut w = cargo_fails(&[&["fmt"], &["fmt"]]);
    let limited = SessionEnd {
        limited: true,
        limit_seconds: 900,
        limit_again: "again at 14:05".into(),
        ..ended("", "sonnet")
    };
    w.ends = vec![limited, ended("READY fixed00 fix", "sonnet")];
    assert_eq!(
        shipkit::ship(&mut w, &lane(""), SHA, TITLE),
        Shipped::Shipped
    );
    assert_eq!(w.slept, [900]);
    assert!(said(
        &w,
        "  the usage limit stopped the fix session: the check again at 14:05"
    ));
    assert_eq!(
        w.steps_of("fix session"),
        ["fix session on abc1234def", "fix session on abc1234def"]
    );
    assert!(w.steps_of("retry session").is_empty() && w.steps_of("park").is_empty());

    let mut credit = cargo_fails(&[&["fmt"], &["fmt"]]);
    credit.ends = vec![
        SessionEnd {
            auth: prw_dev::ship::sessionend::AuthEnd {
                credit: true,
                login: false,
            },
            ..ended("", "sonnet")
        },
        ended("READY fixed00 fix", "sonnet"),
    ];
    assert_eq!(
        shipkit::ship(&mut credit, &lane(""), SHA, TITLE),
        Shipped::Shipped
    );
    assert_eq!(credit.slept, [1800]);
    assert!(said(
        &credit,
        "  the fix session was cut off (the API credit): the check again in 30 min"
    ));
}

#[test]
fn a_login_cut_checks_again_with_no_wait_and_a_network_cut_parks() {
    let mut login = cargo_fails(&[&["fmt"], &["fmt"]]);
    login.ends = vec![
        SessionEnd {
            auth: prw_dev::ship::sessionend::AuthEnd {
                login: true,
                credit: false,
            },
            ..ended("", "sonnet")
        },
        ended("READY fixed00 fix", "sonnet"),
    ];
    assert_eq!(
        shipkit::ship(&mut login, &lane(""), SHA, TITLE),
        Shipped::Shipped
    );
    assert!(
        login.slept.is_empty(),
        "the login wait holds the next start: {:?}",
        login.slept
    );
    assert!(said(
        &login,
        "  the fix session was cut off (the login): the check again once it works"
    ));
    assert!(login.steps_of("retry session").is_empty() && login.steps_of("park").is_empty());

    let mut offline = cargo_fails(&[&["fmt"]]);
    offline.ends = vec![SessionEnd {
        offline: true,
        ..ended("", "sonnet")
    }];
    assert_eq!(
        shipkit::ship(&mut offline, &lane(""), SHA, TITLE),
        Shipped::Parked
    );
    assert_eq!(
        offline.prompts.len(),
        1,
        "no Opus retry for a session the network cut"
    );
    assert!(
        offline.steps_of("park")[0].contains("the fix session did not finish (no result line)"),
        "{:?}",
        offline.steps
    );
}

#[test]
fn a_park_that_finds_no_item_stops() {
    let mut w = cargo_fails(&[&["fmt"]]);
    w.ends = vec![ended("", "opus")];
    w.matches = |_| false;
    assert_eq!(
        shipkit::ship(&mut w, &lane(""), SHA, TITLE),
        Shipped::Stopping
    );
    assert_eq!(
        w.said.last().unwrap(),
        "  park: no queue item matches \"First item.\""
    );
    assert_eq!(w.steps.last().unwrap(), "let go");
}

#[test]
fn a_restart_with_no_title_takes_the_recorded_one_and_an_earlier_push_is_marked_first() {
    let mut w = kit();
    w.flights = vec![(
        "app".into(),
        Flight {
            titles: vec!["Recorded item.".into()],
            sha: "older00".into(),
            subject: w.subject.clone(),
            pushed: false,
            text: String::new(),
            ..Default::default()
        },
    )];
    assert_eq!(shipkit::ship(&mut w, &lane(""), SHA, ""), Shipped::Shipped);
    assert_eq!(w.steps_of("done"), ["done app Recorded item. abc1234def"]);

    let mut left = kit();
    left.flights = vec![(
        "app".into(),
        Flight {
            titles: vec!["Left item.".into()],
            sha: "older00".into(),
            subject: "Another subject".into(),
            pushed: true,
            text: String::new(),
            ..Default::default()
        },
    )];
    assert_eq!(
        shipkit::ship(&mut left, &lane(""), SHA, TITLE),
        Shipped::Shipped
    );
    assert_eq!(
        left.steps[0], "done app Left item. older00",
        "on main since an earlier ship: marked before anything else"
    );
    assert_eq!(left.steps_of("done").len(), 2);
}

#[test]
fn a_ticket_session_that_waits_for_the_mac_holds_the_check() {
    let waits = MacWait {
        pid: 4242,
        since: None,
        folder: "/w/abc-101".into(),
        key: Some("ABC-101".into()),
    };
    let mut w = changed(&[("run.sh", "echo hi\n")]);
    w.macs = vec![Ok(vec![waits.clone()]), Ok(vec![waits]), Ok(vec![])];
    assert_eq!(
        shipkit::ship(&mut w, &lane("testfix"), SHA, TITLE),
        Shipped::Shipped
    );
    assert_eq!(w.slept, [POLL, POLL]);
    assert_eq!(
        w.said[..3],
        [
            "  holds: ABC-101 waits for the Mac",
            "  goes on: no ticket waits",
            "  abc1234 parses (the tests job tests its release)"
        ]
    );
}

#[test]
fn an_item_parked_during_the_build_is_not_checked_or_pushed() {
    let mut w = changed(&[("run.sh", "echo hi\n")]);
    w.texts = vec![None];
    w.parked_as = Some("first-item".into());
    assert_eq!(
        shipkit::ship(&mut w, &lane(""), SHA, TITLE),
        Shipped::Parked
    );
    assert_eq!(
        w.steps,
        [
            "flight app First item.",
            "refs/parked/first-item abc1234def",
            "flight app none"
        ]
    );
    assert_eq!(w.said, ["  abc1234 not pushed: its item was parked during the build; its build is refs/parked/first-item"]);
}

#[test]
fn an_item_changed_since_the_build_began_joins_and_ships() {
    let mut w = kit();
    w.texts = vec![
        Some("The words at the start.".into()),
        Some("New words.".into()),
    ];
    w.ends = vec![ended("READY fixed00 fix", "sonnet")];
    assert_eq!(
        shipkit::ship(&mut w, &lane(""), SHA, TITLE),
        Shipped::Shipped
    );
    assert!(
        said(&w, "  abc1234 item words changed: joining changed lines"),
        "{:?}",
        w.said
    );
    assert!(
        !w.said
            .iter()
            .any(|l| l.contains("its item changed since the build began")),
        "{:?}",
        w.said
    );
    assert_eq!(w.steps_of("fix session"), ["fix session on abc1234def"]);
    assert_eq!(w.steps_of("push"), ["push fixed00"]);
    assert!(w.prompts[0].contains("- The words at the start."));
    assert!(w.prompts[0].contains("+ New words."));
}

#[test]
fn a_resumed_ship_keeps_its_record_and_judges_an_edit_by_the_recorded_text() {
    let mut w = kit();
    let record = Flight {
        titles: vec![TITLE.into()],
        sha: SHA.into(),
        subject: w.subject.clone(),
        pushed: false,
        text: "Old.".into(),
        ..Default::default()
    };
    w.flights = vec![("app".into(), record)];
    w.texts = vec![Some("New.".into())];
    w.ends = vec![ended("READY fixed00 fix", "sonnet")];
    assert_eq!(
        shipkit::ship(&mut w, &lane(""), SHA, TITLE),
        Shipped::Shipped
    );
    assert_eq!(w.steps_of("fix session"), ["fix session on abc1234def"]);
    assert_eq!(w.steps_of("push"), ["push fixed00"]);
    assert!(w.prompts[0].contains("- Old.") && w.prompts[0].contains("+ New."));
}

#[test]
fn an_item_done_with_this_commit_is_not_checked() {
    let mut w = changed(&[("run.sh", "echo hi\n")]);
    w.dones = vec![true];
    assert_eq!(
        shipkit::ship(&mut w, &lane(""), SHA, TITLE),
        Shipped::Shipped
    );
    assert!(w.steps.is_empty(), "{:?}", w.steps);
    assert_eq!(
        w.said,
        ["  abc1234 not checked: its item is done with this commit"]
    );
}

#[test]
fn the_item_ended_while_a_fix_session_waited() {
    let stopped = || {
        vec![SessionEnd {
            stopped: true,
            ..ended("", "opus")
        }]
    };
    let mut shipped = cargo_fails(&[&["fmt"]]);
    shipped.ends = stopped();
    shipped.dones = vec![false, true];
    assert_eq!(
        shipkit::ship(&mut shipped, &lane(""), SHA, TITLE),
        Shipped::Shipped
    );
    assert_eq!(
        shipped.said.last().unwrap(),
        "  abc1234 already shipped while it waited for a fix session"
    );
    assert!(shipped.steps_of("park").is_empty() && shipped.steps_of("push").is_empty());

    let mut gone = cargo_fails(&[&["fmt"]]);
    gone.ends = stopped();
    gone.texts = vec![
        Some("The item's words.".into()),
        Some("The item's words.".into()),
        None,
    ];
    assert_eq!(
        shipkit::ship(&mut gone, &lane(""), SHA, TITLE),
        Shipped::Held
    );
    assert_eq!(
        gone.said.last().unwrap(),
        "  abc1234 not shipped: its item was parked or dropped while it waited for a fix session"
    );
    assert!(gone.steps_of("park").is_empty() && gone.steps_of("push").is_empty());
}

#[test]
fn bugs_queued_hold_the_feature_runners_push() {
    let mut w = kit();
    w.bugs = Some(8);
    assert_eq!(shipkit::ship(&mut w, &lane(""), SHA, TITLE), Shipped::Held);
    assert_eq!(
        w.said.last().unwrap(),
        "  abc1234 not pushed: 8 bugs queued"
    );
    assert!(w.steps_of("push").is_empty() && w.steps_of("hold").is_empty());
    assert!(
        w.flights.iter().all(|(_, record)| !record.pushed) && w.flights.len() == 1,
        "{:?}",
        w.flights
    );
    for other in ["bugs", "testfix", "tools", "refactor"] {
        let mut w = kit();
        w.bugs = Some(8);
        assert_eq!(
            shipkit::ship(&mut w, &lane(other), SHA, TITLE),
            Shipped::Shipped,
            "{other}"
        );
        assert_eq!(w.steps_of("push"), ["push abc1234def"], "{other}");
    }
}

#[test]
fn a_bugs_lane_that_could_not_be_read_holds_the_feature_runners_push() {
    let mut w = kit();
    w.bugs = None;
    assert_eq!(shipkit::ship(&mut w, &lane(""), SHA, TITLE), Shipped::Held);
    assert_eq!(
        w.said.last().unwrap(),
        "  abc1234 not pushed: the bugs lane could not be read"
    );
    assert!(w.steps_of("push").is_empty(), "{:?}", w.steps);
    assert!(
        w.flights.len() == 1 && !w.flights[0].1.pushed,
        "{:?}",
        w.flights
    );
}

#[test]
fn a_push_that_cannot_land_is_unpushed() {
    let mut w = kit();
    w.ancestors = vec![true, false];
    w.replays = vec![String::new()];
    assert_eq!(
        shipkit::ship(&mut w, &lane(""), SHA, TITLE),
        Shipped::Unpushed
    );
    assert_eq!(
        w.steps[w.steps.len() - 3..],
        ["replay abc1234def", "leave", "open joins"]
    );
    assert!(
        w.steps_of("hold").is_empty()
            && w.steps_of("done").is_empty()
            && w.steps_of("push").is_empty()
    );
}

#[test]
fn a_parser_timed_out_twice_stops_with_no_fix_session() {
    let mut w = changed(&[("run.sh", "echo hi\n")]);
    w.parses = vec![
        Parsed {
            timed_out: true,
            ..Parsed::default()
        },
        Parsed {
            timed_out: true,
            ..Parsed::default()
        },
    ];
    assert_eq!(
        shipkit::ship(&mut w, &lane(""), SHA, TITLE),
        Shipped::Stopping
    );
    assert_eq!(
        w.said,
        [
            "  the parse check timed out on run.sh: checking it once more",
            "  the parse check timed out on run.sh: stopping"
        ]
    );
    assert!(w.prompts.is_empty() && w.steps_of("push").is_empty() && w.steps_of("park").is_empty());

    let mut once = changed(&[("run.sh", "echo hi\n"), ("bad.sh", "if then (\n")]);
    once.parses = vec![
        Parsed {
            timed_out: true,
            ..Parsed::default()
        },
        Parsed {
            ok: true,
            ..Parsed::default()
        },
        Parsed {
            ok: false,
            said: "bad.sh: line 1: syntax error\n".into(),
            timed_out: false,
        },
    ];
    once.ends = vec![ended("", "opus")];
    assert_eq!(
        shipkit::ship(&mut once, &lane(""), SHA, TITLE),
        Shipped::Parked
    );
    assert!(
        once.prompts[0].starts_with(
            "Scripts of commit abc1234def do not parse (log: /t/sessions/syntax-abc1234.log)."
        ),
        "{}",
        once.prompts[0]
    );
    assert_eq!(once.written[0].1, "bad.sh: line 1: syntax error\n");
}

fn commit(sha: &str, subject: &str) -> Commit {
    Commit {
        sha: sha.into(),
        subject: subject.into(),
    }
}

#[test]
fn a_tests_batch_marks_every_commits_item() {
    let mut w = kit();
    w.commits = vec![
        commit("aaa1111", "Fix test one."),
        commit("kkk0000", "WORK.md: queued a thing"),
        commit("bbb2222", "Fix test two."),
    ];
    assert_eq!(
        shipkit::ship(&mut w, &lane("testfix"), SHA, "Fix test one."),
        Shipped::Shipped
    );
    assert_eq!(
        w.steps_of("done"),
        [
            "done tests Fix test one. abc1234def",
            "done tests Fix test two. abc1234def"
        ]
    );
    assert!(w.steps_of("cut").is_empty(), "a test fix only pushes");

    let mut feature = kit();
    feature.commits = w.commits.clone();
    assert_eq!(
        shipkit::ship(&mut feature, &lane(""), SHA, TITLE),
        Shipped::Shipped
    );
    assert_eq!(
        feature.steps_of("done"),
        ["done app First item. abc1234def"],
        "any other lane goes by its own title"
    );
}

#[test]
fn a_commit_no_item_names_parks_the_batch() {
    let mut w = kit();
    w.names = |subject| subject != "A stray commit";
    w.commits = vec![
        commit("aaa1111", "Fix test one."),
        commit("ccc3333", "A stray commit"),
        commit("bbb2222", "Fix test two."),
    ];
    assert_eq!(
        shipkit::ship(&mut w, &lane("testfix"), SHA, "Fix test one."),
        Shipped::Parked
    );
    let why = "no item of the queue names the commit \"A stray commit\": its tests cannot be run";
    assert_eq!(
        w.steps_of("park"),
        [
            format!("park Fix test one. · {why} · aaa1111"),
            format!("park A stray commit · {why} · ccc3333"),
            format!("park Fix test two. · {why} · bbb2222")
        ]
    );
    assert!(w.steps_of("push").is_empty() && w.steps_of("done").is_empty());
    assert_eq!(w.steps.last().unwrap(), "flight tests none");
}

#[test]
fn a_feature_that_changes_a_ui_file_needs_a_test_that_names_it() {
    const UI: &str = "dashboard/ui/chat/chat.js";
    const TEST: &str = "crates/prw/tests/testsuite/chat_look.rs";
    let mut none = changed(&[(UI, "export {}\n")]);
    assert_eq!(
        shipkit::covered_check(&mut none, "", SHA),
        ["no test file changed or added"]
    );
    assert_eq!(none.said, ["  abc1234 changes code and no test file"]);

    let mut other = changed(&[(UI, "export {}\n"), (TEST, "// draws sidechat.js\n")]);
    assert_eq!(
        shipkit::covered_check(&mut other, "", SHA),
        ["dashboard/ui/chat/chat.js (no changed test names it)"]
    );
    let mut named = changed(&[(UI, "export {}\n"), (TEST, "// draws ui/chat/chat.js\n")]);
    assert_eq!(
        shipkit::covered_check(&mut named, "", SHA),
        Vec::<String>::new()
    );
    assert_eq!(named.said, ["  abc1234 is covered by its own tests"]);
    for lane in ["bugs", "testfix", "tools", "refactor"] {
        assert!(
            shipkit::covered_check(&mut changed(&[(UI, "export {}\n")]), lane, SHA).is_empty(),
            "{lane}: only a feature is checked"
        );
    }

    let mut w = changed(&[(UI, "export {}\n")]);
    w.ends = vec![ended("", "opus")];
    assert_eq!(
        shipkit::ship(&mut w, &lane(""), SHA, TITLE),
        Shipped::Parked
    );
    assert!(w.prompts[0].starts_with("Commit abc1234def is not fully covered by its own tests (no test file changed or added). You are"), "{}", w.prompts[0]);
}

#[test]
fn a_bug_commit_is_refused_a_page_test() {
    const PAGE: &str = "crates/prw/tests/testsuite/chat_page.rs";
    let page = [
        (PAGE, concat!("use browser", "::open;\n")),
        (
            "crates/prw/tests/testsuite/browser_group.rs",
            concat!("// browser", ":: marks a page test\n"),
        ),
    ];
    assert_eq!(
        shipkit::covered_check(&mut changed(&page), "bugs", SHA),
        ["crates/prw/tests/testsuite/chat_page.rs (a page test in a bug or tools commit)"]
    );
    assert!(
        shipkit::covered_check(&mut changed(&page), "", SHA).is_empty(),
        "a feature may add one"
    );
    assert_eq!(
        shipkit::covered_check(&mut changed(&[(PAGE, "fn plain() {}\n")]), "bugs", SHA),
        Vec::<String>::new()
    );

    let mut w = changed(&page);
    w.ends = vec![ended("", "opus")];
    assert_eq!(
        shipkit::ship(&mut w, &lane("bugs"), SHA, TITLE),
        Shipped::Parked
    );
    assert!(w.prompts[0].starts_with("Commit abc1234def adds or changes a page test (crates/prw/tests/testsuite/chat_page.rs (a page test in a bug or tools commit))."), "{}", w.prompts[0]);
    assert_eq!(
        w.steps_of("cargo"),
        Vec::<&str>::new(),
        "covered runs before cargo on the shipped path"
    );
}

fn temp(name: &str) -> std::path::PathBuf {
    let dir =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("ship-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::canonicalize(dir).unwrap()
}

fn program(path: &Path, text: &str) {
    fs::write(path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

const CARGO: &str = r#"#!/bin/sh
echo "$*" >> "${0%/*}/calls.txt"
case "$*" in "nextest run --no-fail-fast -E not "*)
  echo "        FAIL [   0.9s] ( 3/9) prw::jobs a_job_fails"
  exit 100
;; esac
echo ok
"#;

const BOARD_CARGO: &str = r#"#!/bin/sh
echo "$*" >> "${0%/*}/calls.txt"
if [ "$*" = "nextest run --no-fail-fast --manifest-path dev/board-window/Cargo.toml" ]; then
  echo "        FAIL [   0.9s] ( 3/9) prw-dev::all run::a_note_shows"
  exit 100
fi
echo ok
"#;

#[test]
fn a_devboard_test_that_passes_alone_is_a_flake_and_the_step_passes() {
    let dir = temp("board-flake");
    let (cargo, log) = (dir.join("cargo"), dir.join("sessions/cargo-abc1234.log"));
    program(&cargo, BOARD_CARGO);
    let mut flakes = vec![];
    let bad = Cargo {
        root: &dir,
        log: &log,
        program: &cargo,
    }
    .run(
        &Checks {
            devboard: true,
            ..Default::default()
        },
        &mut |run| run(),
        &mut |tests| flakes.extend_from_slice(tests),
    );
    assert_eq!(bad, Vec::<String>::new());
    assert_eq!(
        flakes,
        ["FAIL prw-dev::all::run::a_note_shows: (no error line)"]
    );
    let calls = fs::read_to_string(dir.join("calls.txt")).unwrap();
    let again = "nextest run --no-fail-fast --test-threads 4 --manifest-path dev/board-window/Cargo.toml -E package(=prw-dev) & (test(=all::run::a_note_shows) | test(=run::a_note_shows))";
    assert!(calls.lines().any(|line| line == again), "{calls}");
    assert!(Cargo::alone_of("prw-dev::all::run::a_note_shows")
        .starts_with("cargo nextest run --manifest-path dev/board-window/Cargo.toml -E '"));
}

const PANIC_CARGO: &str = r#"#!/bin/sh
if [ "$*" = "nextest run --no-fail-fast --manifest-path dev/board-window/Cargo.toml" ]; then
  echo "        FAIL [   0.9s] ( 3/9) prw-dev::all run::a_note_shows"
  echo "  stderr ───"
  echo "    thread 'run::a_note_shows' panicked at tests/run.rs:1:1:"
  echo "    the note is gone"
  exit 100
fi
echo ok
"#;

#[test]
fn a_flake_carries_its_first_error_from_the_full_run() {
    let dir = temp("flake-error");
    let (cargo, log) = (dir.join("cargo"), dir.join("sessions/cargo-abc1234.log"));
    program(&cargo, PANIC_CARGO);
    let mut flakes = vec![];
    let bad = Cargo {
        root: &dir,
        log: &log,
        program: &cargo,
    }
    .run(
        &Checks {
            devboard: true,
            ..Default::default()
        },
        &mut |run| run(),
        &mut |tests| flakes.extend_from_slice(tests),
    );
    assert_eq!(bad, Vec::<String>::new());
    assert_eq!(
        flakes,
        ["FAIL prw-dev::all::run::a_note_shows: the note is gone"]
    );
}

#[test]
fn a_test_that_passes_alone_is_a_flake_and_the_step_passes() {
    let dir = temp("flake");
    let (cargo, log, calls) = (
        dir.join("cargo"),
        dir.join("sessions/cargo-abc1234.log"),
        dir.join("calls.txt"),
    );
    program(&cargo, CARGO);
    let (mut flakes, mut locked) = (vec![], 0);
    let bad = Cargo {
        root: &dir,
        log: &log,
        program: &cargo,
    }
    .run(
        &Checks {
            app: true,
            ..Default::default()
        },
        &mut |run| {
            locked += 1;
            assert_eq!(
                fs::read_to_string(&calls).unwrap(),
                "fmt --check\n",
                "only fmt runs before the slot is held"
            );
            run()
        },
        &mut |tests| flakes.extend_from_slice(tests),
    );
    assert_eq!(bad, Vec::<String>::new());
    assert_eq!(
        (flakes, locked),
        (
            vec!["FAIL prw::jobs::a_job_fails: (no error line)".to_string()],
            1
        )
    );
    let filter = "package(=prw) & (test(=jobs::a_job_fails) | test(=a_job_fails))";
    assert_eq!(Cargo::nextest_filter("prw::jobs::a_job_fails"), filter);
    let dev_test = format!(
        "nextest run --no-fail-fast -p prw-app -p prw-window --features dev -E {}",
        prw_dev::ship::packages::DEV_FILTER
    );
    let words = [
        "fmt --check",
        "clippy --all-targets --message-format=json",
        "clippy -p prw-app -p prw-window --all-targets --features dev --message-format=json",
        GUARD,
        APP_TEST,
        &format!("nextest run --no-fail-fast --test-threads 4 -E {filter}"),
        dev_test.as_str(),
    ];
    assert_eq!(
        fs::read_to_string(&calls)
            .unwrap()
            .lines()
            .collect::<Vec<_>>(),
        words
    );
    let said = fs::read_to_string(&log).unwrap();
    let lines: Vec<&str> = said.lines().collect();
    assert!(
        lines[0].starts_with("$ cargo fmt --check (")
            && lines[0].ends_with(')')
            && lines[0].len() == "$ cargo fmt --check (12:34:56)".len(),
        "{said}"
    );
    assert_eq!(
        lines
            .iter()
            .filter(|l| l.starts_with("took ") && l.ends_with('s'))
            .count(),
        6,
        "{said}"
    );
    assert!(
        said.contains(&format!(
            "rerunning 1 failed test(s) alone, 4 at a time (see {}.rerun)\n",
            log.display()
        )),
        "{said}"
    );

    assert_eq!(
        Cargo {
            root: &dir,
            log: &log,
            program: &dir.join("no-cargo")
        }
        .run(
            &Checks {
                app: true,
                ..Default::default()
            },
            &mut |run| run(),
            &mut |_| {}
        ),
        ["cargo missing"]
    );
}

const LOST_CARGO: &str = r#"#!/bin/sh
echo "$*" >> "${0%/*}/calls.txt"
case "$*" in "nextest run --no-fail-fast -E not "*)
  n=$(grep -c '^nextest run --no-fail-fast -E not ' "${0%/*}/calls.txt")
  if [ "$n" = 1 ] || [ -e "${0%/*}/always" ]; then
    echo "        FAIL [   0.0s] (1/9) prw-cards reviewrow::tests::x"
    echo "  error: [double-spawn] failed to exec: No such file or directory"
    exit 100
  fi
;; esac
echo ok
"#;

#[test]
fn a_run_that_lost_its_binary_runs_again_whole_and_names_no_flake() {
    let dir = temp("lost");
    let (cargo, log, calls) = (
        dir.join("cargo"),
        dir.join("sessions/cargo-abc1234.log"),
        dir.join("calls.txt"),
    );
    program(&cargo, LOST_CARGO);
    let mut flakes = vec![];
    let bad = Cargo {
        root: &dir,
        log: &log,
        program: &cargo,
    }
    .run(
        &Checks {
            app: true,
            ..Default::default()
        },
        &mut |run| run(),
        &mut |tests| flakes.extend_from_slice(tests),
    );
    assert_eq!((bad, flakes), (Vec::<String>::new(), Vec::<String>::new()));
    let ran = fs::read_to_string(&calls).unwrap();
    assert_eq!(ran.lines().filter(|l| *l == APP_TEST).count(), 2, "{ran}");

    fs::remove_file(&calls).unwrap();
    fs::write(dir.join("always"), "").unwrap();
    let mut flakes = vec![];
    let bad = Cargo {
        root: &dir,
        log: &log,
        program: &cargo,
    }
    .run(
        &Checks {
            app: true,
            ..Default::default()
        },
        &mut |run| run(),
        &mut |tests| flakes.extend_from_slice(tests),
    );
    assert_eq!(
        (bad, flakes),
        (vec!["test".to_string()], Vec::<String>::new())
    );
}

const STOPPED_CARGO: &str = r#"#!/bin/sh
echo "$*" >> "${0%/*}/calls.txt"
case "$*" in "nextest run --no-fail-fast -E not "*)
  n=$(grep -c '^nextest run --no-fail-fast -E not ' "${0%/*}/calls.txt")
  if [ "$n" = 1 ] || [ -e "${0%/*}/always" ]; then
    echo "  Cancelling due to signal: 1 tests still running"
    echo "     SIGTERM [   0.5s] ( 1/9) prw::testsuite newticket::the_x"
    exit 100
  fi
;; esac
echo ok
"#;

#[test]
fn a_run_stopped_by_a_signal_runs_again_whole_and_names_no_flake() {
    let dir = temp("stopped");
    let (cargo, log, calls) = (
        dir.join("cargo"),
        dir.join("sessions/cargo-abc1234.log"),
        dir.join("calls.txt"),
    );
    program(&cargo, STOPPED_CARGO);
    let mut flakes = vec![];
    let bad = Cargo {
        root: &dir,
        log: &log,
        program: &cargo,
    }
    .run(
        &Checks {
            app: true,
            ..Default::default()
        },
        &mut |run| run(),
        &mut |tests| flakes.extend_from_slice(tests),
    );
    assert_eq!((bad, flakes), (Vec::<String>::new(), Vec::<String>::new()));
    let dev_test = format!(
        "nextest run --no-fail-fast -p prw-app -p prw-window --features dev -E {}",
        prw_dev::ship::packages::DEV_FILTER
    );
    let words = [
        "fmt --check",
        "clippy --all-targets --message-format=json",
        "clippy -p prw-app -p prw-window --all-targets --features dev --message-format=json",
        GUARD,
        APP_TEST,
        APP_TEST,
        dev_test.as_str(),
    ];
    assert_eq!(
        fs::read_to_string(&calls)
            .unwrap()
            .lines()
            .collect::<Vec<_>>(),
        words
    );

    fs::remove_file(&calls).unwrap();
    fs::write(dir.join("always"), "").unwrap();
    let mut flakes = vec![];
    let bad = Cargo {
        root: &dir,
        log: &log,
        program: &cargo,
    }
    .run(
        &Checks {
            app: true,
            ..Default::default()
        },
        &mut |run| run(),
        &mut |tests| flakes.extend_from_slice(tests),
    );
    assert_eq!(
        (bad, flakes),
        (vec!["test".to_string()], Vec::<String>::new())
    );
}

const PRW_DEV: &str = r#"#!/bin/sh
printf '%s\n' "$@" > "$CALLS"
end="$5"
over=""
while [ $# -gt 0 ]; do [ "$1" = --over ] && over="$2"; shift; done
if [ -e "$over" ]; then echo "over at the start" >> "$CALLS.seen"; else echo "no over file" >> "$CALLS.seen"; fi
echo "by=$QUEUE_BY loop=$PRW_SESSION_LOOP tools=$PR_WATCH_TOOLS" >> "$CALLS.seen"
printf '%s' '{"result":"READY fixed00 fix","answer":"/s/a.jsonl","limited":false,"offline":false,"login":false,"credit":false,"limitWait":{"seconds":1800,"again":"again in 30 min"},"model":"sonnet","stopped":false}' > "$end"
"#;

#[test]
fn a_fix_session_starts_prw_dev_and_its_end_is_read() {
    let queueworld::World { tmp, q, clone, .. } = queueworld::world("ship-session");
    let (bin, calls, tools) = (
        q.tools.join("board-window/target/release"),
        tmp.join("calls.txt"),
        q.tools.clone(),
    );
    fs::create_dir_all(&bin).unwrap();
    program(&bin.join("prw-dev"), PRW_DEV);
    std::env::set_var("PATH", "/usr/bin:/bin");
    std::env::set_var("HOME", &tmp);
    std::env::set_var("CALLS", &calls);
    std::env::remove_var("QUEUE_BY");
    let mut w = Real::on(q, lane("bugs"));
    w.loud = false;
    w.answer = "/s/answer".into();
    let end = w.fix_session("Fix it in {TOOLS}.\nNow.", true, SHA, "", None);
    assert_eq!(
        end,
        SessionEnd {
            limit_seconds: 1800,
            limit_again: "again in 30 min".into(),
            ..ended("READY fixed00 fix", "sonnet")
        }
    );
    let words = fs::read_to_string(&calls).unwrap();
    let words: Vec<&str> = words.split('\n').collect();
    assert_eq!(
        words[..4],
        ["run", "session", "fix", clone.to_str().unwrap()]
    );
    assert!(
        words[4].ends_with("/end.json")
            && words[9].ends_with("/over")
            && !Path::new(words[4]).exists(),
        "{words:?}"
    );
    assert_eq!(
        words[5..],
        [
            &format!("Fix it in {}.", tools.display()),
            "Now.",
            "--retry",
            "--over",
            words[9],
            "--started",
            "/s/answer",
            ""
        ]
    );
    let env = format!(
        "by= loop={} tools={}\n",
        std::process::id(),
        tools.display()
    );
    assert_eq!(
        fs::read_to_string(tmp.join("calls.txt.seen")).unwrap(),
        format!("no over file\n{env}")
    );

    std::env::set_var("QUEUE_BY", "the runner");
    w.answer = String::new();
    w.fix_session(
        "Fix it.",
        false,
        SHA,
        "A gone item.",
        Some("Its words at the start."),
    );
    assert_eq!(
        fs::read_to_string(tmp.join("calls.txt.seen")).unwrap(),
        format!("no over file\n{env}over at the start\n{env}")
    );
    let words = fs::read_to_string(&calls).unwrap();
    assert_eq!(
        words.split('\n').collect::<Vec<_>>()[5..],
        [
            "Fix it.",
            "--over",
            words.split('\n').nth(7).unwrap(),
            "--item",
            "A gone item.",
            ""
        ]
    );

    let cut = SessionEnd::of(
        &json!({"result": "", "model": "claude-opus-5-5", "limited": true, "stopped": true, "limitWait": {"seconds": 61.2, "again": "again at 14:05"}}),
    );
    assert_eq!(
        cut,
        SessionEnd {
            limited: true,
            stopped: true,
            limit_seconds: 62,
            limit_again: "again at 14:05".into(),
            ..ended("", "claude-opus-5-5")
        }
    );
}

#[test]
fn a_script_is_parsed_from_a_file_and_named_by_its_path() {
    let limit = Duration::from_secs(60);
    assert_eq!(
        Parsed::of_file("runner/ok.sh", "echo \"some words here\"\n", limit),
        Parsed {
            ok: true,
            said: String::new(),
            timed_out: false
        }
    );
    let bad = Parsed::of_file("runner/bad.sh", "if then (\n", limit);
    assert!(
        !bad.ok && !bad.timed_out && bad.said.starts_with("runner/bad.sh: line 1: syntax error"),
        "{bad:?}"
    );
}

#[test]
fn a_clean_ship_lands_on_a_real_origin() {
    let queueworld::World {
        tmp,
        origin,
        clone,
        q,
    } = queueworld::ready("ship-real");
    queueworld::passes_dev_checks(&clone);
    queueworld::put(
        &q,
        "queued",
        "tests",
        "fix-the-test",
        "Fix the test.",
        json!({}),
        true,
    );
    queueworld::git(&clone, &["checkout", "-q", "-b", "item"]);
    fs::write(clone.join("item.sh"), "echo fixed\n").unwrap();
    queueworld::git(&clone, &["add", "-A"]);
    queueworld::git(&clone, &["commit", "-q", "-m", "Fix the test"]);
    let sha = queueworld::git(&clone, &["rev-parse", "HEAD"]);
    queueworld::git(&clone, &["checkout", "-q", "main"]);
    let (tools, answer) = (q.tools.clone(), tmp.join("answer"));
    std::env::set_var("HOME", tmp.join("home"));
    std::env::set_var("PATH", "/usr/bin:/bin");
    fs::create_dir_all(tmp.join("work")).unwrap();
    let env = ShipEnv {
        lane: "testfix".into(),
        work: Some(tmp.join("work")),
        home: tmp.join("home"),
        coalesce: Some(0),
        ..ShipEnv::default()
    };

    assert_eq!(Shipping::main(&tools, &[]), 2);
    assert_eq!(Shipping::main(&tools, &vec!["x".to_string(); 4]), 2);
    assert!(!answer.exists());
    assert_eq!(
        Shipping::run(
            &tools,
            &[
                sha.clone(),
                answer.display().to_string(),
                "Fix the test.".to_string()
            ],
            &env
        ),
        0
    );

    assert_eq!(fs::read_to_string(&answer).unwrap(), "shipped\n");
    assert_eq!(queueworld::git(&origin, &["rev-parse", "main"]), sha);
    assert!(
        queueworld::files(&q, "tests").is_empty(),
        "the item left its queue"
    );
    let state = tools.join("state");
    assert!(!state.join(".ship.lock").exists() && !state.join("shipping-tests.json").exists());
    let log = queueworld::log(&q);
    let build = &sha[..7];
    assert!(
        log.contains(&format!(
            "  {build} parses (the tests job tests its release)\n"
        )),
        "{log}"
    );
    assert!(
        log.contains(&format!("  pushed {build} to main\n")),
        "{log}"
    );
    assert!(
        !log.contains("released") && !log.contains("nothing to release"),
        "{log}"
    );

    let w = Real::on_with(queueworld::queue_of(&clone), lane("testfix"), &env);
    assert!(
        w.item_done("Fix the test.", &sha),
        "done with this commit: a second ship checks nothing"
    );
    assert_eq!(w.item_text("Fix the test."), ItemText::Gone);
}

#[test]
fn a_ship_fills_the_app_state_folder_from_its_own_home() {
    let tmp = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("ship-own-home-{}", std::process::id()));
    let home = tmp.join("home");
    assert_ne!(std::env::var_os("HOME"), Some(home.clone().into()));
    let env = ShipEnv {
        home: home.clone(),
        ..ShipEnv::default()
    };
    let w = Real::on_with(queueworld::queue_of(&tmp), lane("testfix"), &env);

    assert_eq!(
        w.filled("state: {STATE_DIR}"),
        format!(
            "state: {}",
            home.join("Library/Application Support/PR Watch/state")
                .display()
        )
    );
}

#[test]
fn a_test_that_could_not_start_is_named_as_failed() {
    let log = "       XFAIL [   0.002s] (  77/1186) prw-dev::board an_opened_row\n        PASS [   5.9s] (  78/1186) prw-dev::board a_chart\n";
    assert_eq!(Cargo::failed_tests(log), ["prw-dev::board an_opened_row"]);
}

#[test]
fn each_failed_test_is_named_with_the_line_after_its_panic() {
    let log = [
        "        PASS [   0.082s] (170/316) prw::testsuite switch_app::ok",
        "        FAIL [   5.850s] (172/316) prw::testsuite status_sessions::the_x",
        "  stderr ───",
        "",
        "    thread 'status_sessions::the_x' (3) panicked at prw/tests/testsuite/status_sessions.rs:72:5:",
        "    assertion `left == right` failed",
        "        FAIL [   1.0s] (173/316) prw-core a::b",
        "    nothing here",
        "     TIMEOUT [  60.0s] (174/316) prw-core slow",
        "     Summary [ 197.9s] 925 tests run: 922 passed, 10 skipped",
        "        FAIL [   1.0s] (173/316) prw-core a::b",
        "    thread 'a::b' panicked at core/src/a.rs:1:1:",
        "    named again at the end, with its error",
        "        FAIL [   5.850s] (172/316) prw::testsuite status_sessions::the_x",
    ]
    .join("\n");
    let named = [
        "FAIL prw::testsuite::status_sessions::the_x: assertion `left == right` failed",
        "FAIL prw-core::a::b: named again at the end, with its error",
        "FAIL prw-core::slow: (no error line)",
    ];
    assert_eq!(Cargo::nextest_failures(&log), named);
    assert_eq!(
        Cargo::nextest_failures(
            "     Summary [ 1s] 9 tests run: 9 passed\n        PASS [ 1s] ( 1/9) a b\n"
        ),
        Vec::<String>::new()
    );
    assert_eq!(
        Cargo::alone_of("prw-core::t"),
        "cargo nextest run -E 'package(=prw-core) & (test(=t))'"
    );
}

#[test]
fn a_failure_with_no_panic_names_its_first_stderr_line_never_stdout() {
    let log = [
        "     TIMEOUT [  60.0s] (1/9) prw-core slow",
        "  stdout ───",
        "",
        "    running 1 test",
        "  stderr ───",
        "    Error: no socket",
        "        FAIL [ 0.1s] (2/9) prw-core quiet",
        "  stdout ───",
        "",
        "    running 1 test",
    ]
    .join("\n");
    assert_eq!(
        Cargo::nextest_failures(&log),
        [
            "FAIL prw-core::slow: Error: no socket",
            "FAIL prw-core::quiet: (no error line)"
        ]
    );
}

#[test]
fn a_binary_that_does_not_start_names_its_exec_error() {
    let log = [
        "        FAIL [ 0.009s] (1/9) prw-cards a::t",
        "  stderr ───",
        "    error: [double-spawn] failed to exec `x`, current_dir: `y`",
        "",
        "    Caused by:",
    ]
    .join("\n");
    assert_eq!(
        Cargo::nextest_failures(&log),
        ["FAIL prw-cards::a::t: error: [double-spawn] failed to exec `x`, current_dir: `y`"]
    );
}

#[test]
fn an_edit_of_a_later_item_on_a_resumed_record_joins_and_a_checked_record_skips_the_checks() {
    let mut w = kit();
    let record = Flight {
        titles: vec![TITLE.into(), "Second item.".into()],
        sha: SHA.into(),
        subject: w.subject.clone(),
        text: "T.".into(),
        checked: true,
        later: vec![("Second item.".into(), "Old.".into())],
        ..Default::default()
    };
    w.flights = vec![("app".into(), record)];
    w.texts = vec![
        Some("T.".into()),
        Some("T.".into()),
        Some("New.".into()),
        Some("T.".into()),
        Some("New.".into()),
    ];
    w.ends = vec![ended("READY fixed00 fix", "sonnet")];
    assert_eq!(
        shipkit::ship(&mut w, &lane(""), SHA, TITLE),
        Shipped::Shipped
    );
    assert_eq!(w.steps_of("fix session"), ["fix session on abc1234def"]);
    assert_eq!(w.steps_of("push"), ["push fixed00"]);
    assert!(w.prompts[0].contains("- Old.") && w.prompts[0].contains("+ New."));
    assert!(
        w.steps_of("syntax").is_empty() && w.steps_of("cargo").is_empty(),
        "{:?}",
        w.steps
    );
}

#[test]
fn a_stopped_fix_session_on_empty_model_does_not_retry_on_opus() {
    let mut w = cargo_fails(&[&["fmt"]]);
    w.ends = vec![SessionEnd {
        stopped: true,
        ..ended("", "")
    }];
    w.texts = vec![
        Some("The item's words.".into()),
        Some("The item's words.".into()),
        None,
    ];
    assert_eq!(shipkit::ship(&mut w, &lane(""), SHA, TITLE), Shipped::Held);
    assert_eq!(w.prompts.len(), 1, "{:?}", w.steps);
    assert!(w.steps_of("retry session").is_empty(), "{:?}", w.steps);
    assert!(
        !said(
            &w,
            "  the fix session did not finish: one more, on Opus, high"
        ),
        "{:?}",
        w.said
    );
    assert_eq!(
        w.said.last().unwrap(),
        "  abc1234 not shipped: its item was parked or dropped while it waited for a fix session"
    );
}

#[test]
fn a_ship_of_a_word_that_is_no_commit_takes_no_lock_and_drops_its_record() {
    let mut w = changed(&[("run.sh", "echo hi\n")]);
    w.not_commits = vec!["/t/plan.md".into()];
    shipkit::flight_note_ship(&mut w, "bugs", "/t/plan.md", TITLE, None);
    w.steps.clear();
    assert_eq!(
        shipkit::ship(&mut w, &lane("bugs"), "/t/plan.md", TITLE),
        Shipped::Held
    );
    assert_eq!(shipkit::with_kit(&mut w, |c| c.flight("bugs")), None);
    assert!(w.holds.is_empty() && w.prompts.is_empty(), "{:?}", w.steps);
    assert_eq!(w.said, ["  /t/plan.md is not a commit: nothing shipped"]);
}

fn replay_steps(w: &Kit) -> usize {
    w.steps.iter().filter(|s| s.starts_with("replay ")).count()
}

fn at(w: &Kit, step: &str) -> usize {
    w.steps
        .iter()
        .position(|s| s == step)
        .unwrap_or_else(|| panic!("no step {step}: {:?}", w.steps))
}

#[test]
fn a_build_behind_main_is_rebased_before_its_first_cargo_step() {
    let mut w = cargo_fails(&[]);
    w.ancestors = vec![false];
    w.replays = vec!["moved00".into()];
    assert_eq!(
        shipkit::ship(&mut w, &lane("bugs"), SHA, TITLE),
        Shipped::Shipped
    );
    assert_eq!(
        w.steps_of("cargo"),
        ["cargo quick moved00", "cargo rest moved00"]
    );
    assert!(at(&w, "replay abc1234def") < at(&w, "cargo quick moved00"));
    assert!(
        said(&w, "  abc1234 rebased onto main: moved00"),
        "{:?}",
        w.said
    );
}

#[test]
fn a_failing_cargo_check_gets_a_fix_session_and_no_replay() {
    let mut w = cargo_fails(&[&["test: a"]]);
    w.ancestors = vec![false];
    w.replays = vec!["moved00".into()];
    w.ends = vec![ended("READY fixed00 fix", "sonnet")];
    assert_eq!(
        shipkit::ship(&mut w, &lane("bugs"), SHA, TITLE),
        Shipped::Shipped
    );
    assert_eq!(replay_steps(&w), 1);
    assert_eq!(
        w.steps_of("cargo"),
        [
            "cargo quick moved00",
            "cargo quick fixed00",
            "cargo rest fixed00"
        ]
    );
    assert!(at(&w, "fix session on moved00") < at(&w, "push fixed00"));
}

fn checked_as_it_is(w: &mut Kit, line: &str) {
    shipkit::ship(w, &lane("bugs"), SHA, TITLE);
    assert_eq!(
        w.steps_of("cargo"),
        ["cargo quick abc1234def", "cargo rest abc1234def"]
    );
    assert!(said(w, line), "{:?}", w.said);
    assert_eq!(
        w.steps.iter().filter(|s| *s == "hold").count(),
        w.steps.iter().filter(|s| *s == "let go").count()
    );
}

#[test]
fn a_rebase_that_clashes_is_checked_as_it_is() {
    let mut w = cargo_fails(&[]);
    w.ancestors = vec![false];
    w.replays = vec![String::new()];
    checked_as_it_is(
        &mut w,
        "  abc1234 did not rebase onto main: checked as it is",
    );
}

#[test]
fn a_rebase_that_waits_for_a_source_is_checked_as_it_is() {
    let mut w = cargo_fails(&[]);
    w.ancestors = vec![false];
    w.waits = vec![true];
    checked_as_it_is(
        &mut w,
        "  the rebase session cannot start now: checked as it is",
    );
}

#[test]
fn a_joined_part_clears_the_cargo_fix_count() {
    let mut w = cargo_fails(&[&["fmt"], &["fmt"], &[], &[], &["fmt"]]);
    w.joined = Some("Pass a repeat too.".into());
    w.ends = vec![
        ended("READY fixed01 fix", "sonnet"),
        ended("READY fixed02 fix", "opus"),
        ended("READY fixed03 fix", "sonnet"),
        ended("READY fixed04 fix", "sonnet"),
    ];
    assert_eq!(
        shipkit::ship(&mut w, &lane("bugs"), SHA, TITLE),
        Shipped::Shipped,
        "{:?}",
        w.said
    );
    assert_eq!(w.prompts.len(), 4, "{:?}", w.steps);
}

const EVERY_SUITE_CARGO: &str = r#"#!/bin/sh
fail() { echo "        FAIL [   0.9s] ( 3/9) $1"; exit 100; }
case "$*" in
  nextest*"--features dev"*) fail "prw-window::all dev_one" ;;
  nextest*"--manifest-path dev/board-window"*) fail "prw-dev::all board_one" ;;
  "nextest run --no-fail-fast -E not "*|"nextest run --no-fail-fast --test-threads"*) fail "prw::jobs app_one" ;;
esac
echo ok
"#;

const QUICK_CARGO: &str = r#"#!/bin/sh
echo "$*" >> "${0%/*}/calls.txt"
case "$*" in
  clippy*) echo "error: could not compile"; exit 101 ;;
  "nextest run --no-fail-fast -p codeguard"|"nextest run --no-fail-fast --test-threads"*) echo "        FAIL [   0.9s] ( 3/9) codeguard::all code::one"; exit 100 ;;
esac
echo ok
"#;

fn ran(name: &str, script: &str, checks: &Checks) -> (std::path::PathBuf, Vec<String>) {
    let dir = temp(name);
    let (cargo, log) = (dir.join("cargo"), dir.join("sessions/cargo-abc1234.log"));
    program(&cargo, script);
    let bad = Cargo {
        root: &dir,
        log: &log,
        program: &cargo,
    }
    .run(checks, &mut |run| run(), &mut |_| {});
    (dir, bad)
}

#[test]
fn a_slow_suite_stops_on_the_first_failure() {
    let checks = Checks {
        app: true,
        devboard: true,
        ..Default::default()
    };
    let (_, bad) = ran("everysuite", EVERY_SUITE_CARGO, &checks);
    let named = ["test: prw::jobs app_one"];
    assert_eq!(bad, named);
    let prompt = Wrong::cargo_failing(SHA, &bad, "log", &checks).fix_prompt("f", "d", None);
    assert!(prompt.contains(&named.join("; ")), "{prompt}");
}

#[test]
fn the_guard_tests_are_one_step_of_every_change_that_holds_code() {
    let calls = |name: &str, file: &str| -> Vec<String> {
        let script = "#!/bin/sh\necho \"$*\" >> \"${0%/*}/calls.txt\"\n";
        let (dir, bad) = ran(name, script, &Checks::of(&[file.to_string()]));
        assert_eq!(bad, Vec::<String>::new());
        let said = fs::read_to_string(dir.join("calls.txt")).unwrap_or_default();
        said.lines()
            .filter(|call| call.contains("codeguard"))
            .map(str::to_string)
            .collect()
    };
    assert_eq!(calls("guardapp", "Cargo.lock"), [GUARD, APP_TEST]);
    assert_eq!(calls("guarddev", "dev/board-window/src/x.rs"), [GUARD]);
    assert_eq!(calls("guarddocs", "docs/a.md"), Vec::<String>::new());
    let cloud = Cargo::cloud_steps();
    let in_cloud = cloud
        .iter()
        .filter(|step| **step == format!("cargo {GUARD}"));
    assert_eq!(in_cloud.count(), 1, "{cloud:?}");
}

const SMALL_CRATE_CARGO: &str = r#"#!/bin/sh
echo "$*" >> calls.txt
case "$*" in
  "nextest run --no-fail-fast --manifest-path dev/cargo-slot/Cargo.toml") echo "        FAIL [   0.9s] ( 3/9) prw-cargo-slot::wrapper a_slot"; exit 100 ;;
esac
echo ok
"#;

#[test]
fn a_small_crate_runs_its_own_tests_and_its_flake_runs_again_in_that_crate() {
    let checks = Checks {
        crates: vec!["dev/cargo-slot"],
        ..Default::default()
    };
    let (dir, bad) = ran("smallcrate", SMALL_CRATE_CARGO, &checks);
    assert_eq!(bad, Vec::<String>::new());
    let calls = fs::read_to_string(dir.join("calls.txt")).unwrap();
    let again = "nextest run --no-fail-fast --test-threads 4 --manifest-path dev/cargo-slot/Cargo.toml -E package(=prw-cargo-slot) & (test(=wrapper::a_slot) | test(=a_slot))";
    assert_eq!(calls.lines().last(), Some(again), "{calls}");
    for (test, dir) in [
        ("prw-cargo-slot::wrapper::a_slot", "dev/cargo-slot"),
        ("ticketboard::pace::a", "dev/ticketboard/crates/ticketboard"),
    ] {
        let alone = Cargo::alone_of(test);
        let start = format!("cargo nextest run --manifest-path {dir}/Cargo.toml -E '");
        assert!(alone.starts_with(&start), "{alone}");
    }
}

#[test]
fn a_clippy_failure_stops_before_guard_and_slow_suites() {
    let checks = Checks {
        guard: true,
        crates: vec!["dev/board-window"],
        devboard: true,
        ..Default::default()
    };
    let (dir, bad) = ran("quickfails", QUICK_CARGO, &checks);
    assert_eq!(bad, ["clippy"]);
    let calls = fs::read_to_string(dir.join("calls.txt")).unwrap();
    assert!(!calls.contains("nextest run"), "{calls}");
}

const FLAKY_GUARD_CARGO: &str = r#"#!/bin/sh
case "$*" in
  "nextest run --no-fail-fast -p codeguard") echo "        FAIL [   0.9s] ( 3/9) codeguard::all code::one"; exit 100 ;;
esac
echo ok
"#;

#[test]
fn a_guard_test_that_passes_alone_is_a_flake() {
    let dir = temp("guardflake");
    let (cargo, log) = (dir.join("cargo"), dir.join("sessions/cargo-abc1234.log"));
    program(&cargo, FLAKY_GUARD_CARGO);
    let mut flakes = vec![];
    let bad = Cargo {
        root: &dir,
        log: &log,
        program: &cargo,
    }
    .run(
        &Checks {
            guard: true,
            ..Default::default()
        },
        &mut |run| run(),
        &mut |tests| flakes.extend_from_slice(tests),
    );
    assert_eq!(bad, Vec::<String>::new());
    assert_eq!(flakes, ["FAIL codeguard::all::code::one: (no error line)"]);
}

#[test]
fn a_failing_fmt_takes_no_slot() {
    let dir = temp("fmtslot");
    let (cargo, log) = (dir.join("cargo"), dir.join("sessions/cargo-abc1234.log"));
    program(&cargo, "#!/bin/sh\n[ \"$1\" = fmt ] && exit 1\necho ok\n");
    let mut locked = 0;
    let bad = Cargo {
        root: &dir,
        log: &log,
        program: &cargo,
    }
    .run(
        &Checks {
            app: true,
            ..Default::default()
        },
        &mut |run| {
            locked += 1;
            run()
        },
        &mut |_| {},
    );
    assert_eq!((bad, locked), (vec!["fmt".to_string()], 0));
}

fn devboard_of(files: &[&str]) -> bool {
    let files: Vec<String> = files.iter().map(ToString::to_string).collect();
    Checks::of(&files).devboard
}

#[test]
fn a_change_the_devboard_uses_makes_the_check_build_and_test_it() {
    assert!(devboard_of(&["dev/board-window/src/markdown.rs"]));
    assert!(devboard_of(&["dev/board-window/Cargo.toml"]));
    assert!(!devboard_of(&["crates/features/chat/src/api.rs"]));
    assert!(devboard_of(&["crates/ui/src/lib.rs"]));
    assert!(devboard_of(&["crates/features/errors/Cargo.toml"]));
    assert!(devboard_of(&["crates/features/install/src/lib.rs"]));
    assert!(devboard_of(&["crates/features/settings/src/lib.rs"]));
    assert!(devboard_of(&["crates/features/updates/src/lib.rs"]));
    assert!(devboard_of(&["crates/features/writing/src/lib.rs"]));
    assert!(devboard_of(&["crates/ui/assets/fonts/a.ttf"]));
    assert!(devboard_of(&["dev/board-window/fixtures/a.json"]));
}

#[test]
fn a_change_to_the_types_crate_makes_the_check_build_the_devboard() {
    assert!(devboard_of(&["crates/types/src/statedir.rs"]));
}

#[test]
fn a_change_to_the_action_crate_makes_the_check_build_the_devboard() {
    assert!(devboard_of(&["crates/action/src/wire.rs"]));
}

#[test]
fn a_change_to_the_store_crate_makes_the_check_build_the_devboard() {
    assert!(devboard_of(&["crates/store/src/chat.rs"]));
}

#[test]
fn a_change_to_the_adapters_crate_makes_the_check_build_the_devboard() {
    assert!(devboard_of(&["crates/adapters/src/github.rs"]));
}

#[test]
fn a_change_the_devboard_does_not_use_leaves_its_tests_out() {
    assert!(!devboard_of(&["crates/window/src/lib.rs"]));
    assert!(!devboard_of(&["crates/features/jira/src/lib.rs"]));
    assert!(!devboard_of(&[
        "dev/ticketboard/crates/ticketboard/src/y.rs"
    ]));
    assert!(!devboard_of(&["dev/scripts/x.sh"]));
}

#[test]
fn the_devboard_tests_run_after_the_other_steps() {
    let dir = temp("devboardtest");
    let (cargo, log, calls) = (
        dir.join("cargo"),
        dir.join("sessions/cargo-abc1234.log"),
        dir.join("calls.txt"),
    );
    program(
        &cargo,
        "#!/bin/sh\necho \"$*\" >> \"${0%/*}/calls.txt\"\necho ok\n",
    );
    let bad = Cargo {
        root: &dir,
        log: &log,
        program: &cargo,
    }
    .run(
        &Checks {
            devboard: true,
            ..Default::default()
        },
        &mut |run| run(),
        &mut |_| {},
    );
    assert_eq!(bad, Vec::<String>::new());
    assert_eq!(
        fs::read_to_string(&calls)
            .unwrap()
            .lines()
            .collect::<Vec<_>>(),
        [
            "nextest run --no-fail-fast -p codeguard",
            "nextest run --no-fail-fast --manifest-path dev/board-window/Cargo.toml"
        ]
    );
}

#[test]
fn a_cargo_check_writes_its_lock_wait_as_a_child() {
    let dir = temp("lock-span");
    let (cargo, log) = (dir.join("cargo"), dir.join("sessions/cargo-abc1234.log"));
    program(&cargo, "#!/bin/sh\necho ok\n");
    let release = Real::at(&dir, "app");
    let (bad, lines) = traced("lock-span", || {
        let ship = tracing::info_span!(target: "prw_test", "ship", item = TITLE);
        ship.in_scope(|| {
            Cargo {
                root: &dir,
                log: &log,
                program: &cargo,
            }
            .run(
                &Checks {
                    app: true,
                    ..Default::default()
                },
                &mut |run| {
                    release.hold("cargo of abc1234", "runs cargo of abc1234");
                    let bad = run();
                    release.let_go();
                    bad
                },
                &mut |_| {},
            )
        })
    });
    assert_eq!(bad, Vec::<String>::new());
    let [wait, check, _ship] = lines.as_slice() else {
        panic!("{lines:?}")
    };
    assert_eq!((wait.name.as_str(), check.name.as_str()), ("wait", "cargo"));
    assert_eq!(wait.parent.as_ref(), Some(&check.id));
    assert!(wait.ms <= check.ms, "{} {}", wait.ms, check.ms);
    assert_eq!(wait.fields["for"], "ship-lock");
    assert_eq!(wait.fields["what"], "cargo of abc1234");
    assert_eq!(wait.fields["item"], TITLE);
    assert_eq!(check.fields["item"], TITLE);
    assert_eq!(check.fields["log"], "cargo-abc1234.log");
    assert_eq!(check.fields["result"], "pass");
    assert_eq!(check.fields["failed"], 0);
}

#[test]
fn a_ship_writes_its_span_with_its_result() {
    let mut w = changed(&[("run.sh", "echo hi\n")]);
    let (_, lines) = traced("ship-span", || shipkit::ship(&mut w, &lane(""), SHA, TITLE));
    let [ship] = lines.as_slice() else {
        panic!("{lines:?}")
    };
    assert_eq!(
        serde_json::Value::Object(ship.fields.clone()),
        json!({"lane": "app", "item": TITLE, "sha": SHA, "result": "shipped"})
    );
}

#[test]
fn fix_session_records_wait_fix_child_span_under_ship() {
    let dir = temp("wait-fix-span");
    let fake_prw_dev = dir.join("board-window/target/release/prw-dev");
    fs::create_dir_all(fake_prw_dev.parent().unwrap()).unwrap();
    program(
        &fake_prw_dev,
        "#!/bin/sh\nprintf '{\"ok\":true}' > \"$5\"\n",
    );
    let world = Real::at(&dir, "app");
    let (_, lines) = traced("wait-fix-span", || {
        let ship = tracing::info_span!(target: "prw_test", "ship", item = TITLE);
        ship.in_scope(|| world.fix_session("fix it", true, SHA, TITLE, None))
    });
    let [wait, ship] = lines.as_slice() else {
        panic!("{lines:?}")
    };
    assert_eq!((wait.name.as_str(), ship.name.as_str()), ("wait", "ship"));
    assert_eq!(wait.parent.as_ref(), Some(&ship.id));
    assert_eq!(wait.fields["for"], "fix");
    assert_eq!(wait.fields["sha"], "abc1234");
    assert_eq!(wait.fields["retry"], true);
    assert_eq!(wait.fields["item"], TITLE);
}

fn cloud_built(file: &str) -> Kit {
    let mut w = changed(&[(file, "fn main() {}\n")]);
    w.cloud_checked = vec![SHA.into()];
    w
}

#[test]
fn a_cloud_checked_build_skips_cargo_and_takes_no_slot_across_all_lanes() {
    for name in ["", "bugs", "refactor", "testfix", "tools"] {
        for file in [
            RUST_FILE,
            "crates/ui/src/lib.rs",
            "dev/ticketboard/crates/ticketboard/src/lib.rs",
            "dev/cargo-slot/src/call.rs",
        ] {
            let mut w = cloud_built(file);
            assert_eq!(
                shipkit::ship(&mut w, &lane(name), SHA, TITLE),
                Shipped::Shipped,
                "{name} {file}"
            );
            assert_eq!(w.steps_of("cargo"), Vec::<&str>::new(), "{name} {file}");
            assert_eq!(w.steps_of("ship at"), Vec::<&str>::new(), "{name} {file}");
            assert_eq!(w.steps_of("replay"), Vec::<&str>::new(), "{name} {file}");
            assert_eq!(w.steps_of("push"), ["push abc1234def"], "{name} {file}");
            assert!(
                said(
                    &w,
                    "  abc1234 passed its full check in the cloud: no cargo tests here"
                ),
                "{name} {file}: {:?}",
                w.said
            );
        }
    }
}

#[test]
fn a_build_not_cloud_checked_runs_its_first_cargo_check() {
    let mut w = changed(&[(RUST_FILE, "fn main() {}\n")]);
    shipkit::ship(&mut w, &lane("bugs"), SHA, TITLE);
    assert_eq!(
        w.steps_of("cargo"),
        ["cargo quick abc1234def", "cargo rest abc1234def"]
    );
}

#[test]
fn a_cloud_checked_build_still_replays_over_main_and_asks_the_full_check_of_the_moved_sha() {
    use prw_dev::ship::cicheck::CiOutcome;

    let mut w = cloud_built(RUST_FILE);
    w.ancestors = vec![false, true, true];
    w.ci_checks = vec![CiOutcome::Green {
        tree: "tree1".into(),
    }];
    shipkit::ship(&mut w, &lane("bugs"), SHA, TITLE);
    assert_eq!(w.ci_calls, ["abc1234def'"]);
    assert_eq!(
        w.steps_of("cargo"),
        ["cargo quick abc1234def'"],
        "{:?}",
        w.steps
    );
    assert_eq!(w.steps_of("replay"), ["replay abc1234def"]);
}

#[test]
fn off_mac_ci_green_ships_without_mac_cargo_and_red_enters_fix() {
    use prw_dev::ship::cicheck::CiOutcome;

    let train = FakeShipTrain {
        result: TrainResult::Conflict {
            why: String::new(),
            tip: None,
        },
        ..FakeShipTrain::no_ci()
    };

    let mut green = changed(&[(RUST_FILE, "fn main() {}\n")]);
    green.ci_checks = vec![CiOutcome::Green {
        tree: "tree1".into(),
    }];
    assert_eq!(
        shipkit::ship_with_train(&mut green, &train, &lane(""), SHA, TITLE),
        Shipped::Shipped
    );
    assert_eq!(green.ci_calls, [SHA]);
    assert_eq!(green.steps_of("cargo"), ["cargo quick abc1234def"]);
    assert_eq!(green.steps_of("push"), ["push abc1234def"]);
    assert!(said(
        &green,
        "  abc1234 passed Linux CI: no cargo tests here"
    ));

    let mut red = changed(&[(RUST_FILE, "fn main() {}\n")]);
    red.ci_checks = vec![
        CiOutcome::Red {
            bad: vec!["prw::a b::c".into()],
            log: "/t/ci.log".into(),
        },
        CiOutcome::Green {
            tree: "tree2".into(),
        },
    ];
    red.ends = vec![ended("READY fixed00 fix", "sonnet")];
    assert_eq!(
        shipkit::ship_with_train(&mut red, &train, &lane("bugs"), SHA, TITLE),
        Shipped::Shipped
    );
    assert_eq!(red.ci_calls, [SHA, "fixed00"]);
    assert_eq!(
        red.steps_of("cargo"),
        ["cargo quick abc1234def", "cargo quick fixed00"]
    );
    assert_eq!(red.steps_of("push"), ["push fixed00"]);
}

#[test]
fn a_resumed_cloud_checked_build_checks_its_fix_commit_with_cargo() {
    let mut w = cloud_built(RUST_FILE);
    let held = Flight {
        titles: vec![TITLE.into()],
        sha: SHA.into(),
        subject: w.subject.clone(),
        checked: true,
        ..Default::default()
    };
    w.flights = vec![(lane("bugs").folder, held)];
    w.joined = Some("Pass a repeat too.".into());
    w.ends = vec![ended("READY fixed00 fix", "sonnet")];
    assert_eq!(
        shipkit::ship(&mut w, &lane("bugs"), SHA, TITLE),
        Shipped::Shipped,
        "{:?}",
        w.said
    );
    assert_eq!(
        w.steps_of("cargo"),
        ["cargo quick fixed00", "cargo rest fixed00"],
        "{:?}",
        w.steps
    );
}

#[test]
fn doctest_runs_only_when_workspace_has_doctests() {
    let dir = temp("doctest-skip");
    let (cargo, log, calls) = (
        dir.join("cargo"),
        dir.join("sessions/cargo-doctest.log"),
        dir.join("calls.txt"),
    );
    program(
        &cargo,
        &format!(
            "#!/bin/sh\necho \"$*\" >> \"{}\"\necho ok\n",
            calls.display()
        ),
    );
    let checks = Checks {
        app: true,
        ..Default::default()
    };
    let bad = Cargo {
        root: &dir,
        log: &log,
        program: &cargo,
    }
    .run(&checks, &mut |run| run(), &mut |_| {});
    assert_eq!(bad, Vec::<String>::new());
    let without = fs::read_to_string(&calls).unwrap();
    assert!(
        !without.lines().any(|line| line == "test --doc"),
        "{without}"
    );

    fs::remove_file(&calls).unwrap();
    let lib = dir.join("crates/a/src/lib.rs");
    fs::create_dir_all(lib.parent().unwrap()).unwrap();
    fs::write(
        &lib,
        "/// ```\n/// assert_eq!(1, 1);\n/// ```\npub fn one() {}\n",
    )
    .unwrap();
    let bad = Cargo {
        root: &dir,
        log: &log,
        program: &cargo,
    }
    .run(&checks, &mut |run| run(), &mut |_| {});
    assert_eq!(bad, Vec::<String>::new());
    let with = fs::read_to_string(&calls).unwrap();
    assert!(with.lines().any(|line| line == "test --doc"), "{with}");
}

#[test]
fn cargo_stops_at_the_first_failing_step_inside_a_phase() {
    let dir = temp("stop-first-fail");
    let (cargo, log, calls) = (
        dir.join("cargo"),
        dir.join("sessions/cargo-stop.log"),
        dir.join("calls.txt"),
    );
    program(
        &cargo,
        &format!(
            "#!/bin/sh\necho \"$*\" >> \"{}\"\ncase \"$1\" in\n  clippy) echo 'error: bad'; exit 1 ;;\n  *) exit 0 ;;\nesac\n",
            calls.display()
        ),
    );
    let checks = Checks {
        app: true,
        ..Default::default()
    };
    let bad = Cargo {
        root: &dir,
        log: &log,
        program: &cargo,
    }
    .run(&checks, &mut |run| run(), &mut |_| {});
    assert_eq!(bad, vec!["clippy"]);
    let ran = fs::read_to_string(&calls).unwrap();
    let lines: Vec<&str> = ran.lines().collect();
    assert_eq!(lines.len(), 2, "expected only fmt and first clippy: {ran}");
    assert!(lines[0].starts_with("fmt"), "{ran}");
    assert!(lines[1].starts_with("clippy"), "{ran}");
}

#[test]
fn held_app_commit_via_train_still_runs_checks_on_resume_and_records_shipped() {
    let mut w = changed(&[(RUST_FILE, "fn main() {}\n")]);
    w.bugs = Some(1);
    let train = FakeShipTrain::shipping("pushed999");
    assert_eq!(
        shipkit::ship_with_train(&mut w, &train, &lane(""), SHA, TITLE),
        Shipped::Held
    );
    assert!(train.joined.borrow().is_empty());
    let record = shipkit::flight_record_of(&mut w, "app", SHA).expect("held flight kept");
    assert!(record.held && !record.checked);
    assert!(!shipkit::flight_is_checked(&mut w, "app", SHA));
    w.queued = vec![("app".into(), TITLE.into())];
    assert!(shipkit::flight_resumable(&mut w, "app").is_some());

    w.bugs = Some(0);
    assert_eq!(
        shipkit::ship_with_train(&mut w, &train, &lane(""), SHA, TITLE),
        Shipped::Shipped
    );
    assert_eq!(train.joined.borrow().as_slice(), [SHA]);
    assert_eq!(w.steps_of("cargo"), Vec::<&str>::new());
    assert_eq!(w.steps_of("shipped"), ["shipped pushed999"]);
}

#[test]
fn ship_via_train_clears_flight_when_parse_or_coverage_parks() {
    let mut bad_parse = changed(&[("bad.sh", "if then (\n")]);
    bad_parse.parses = vec![Parsed {
        ok: false,
        said: "bad.sh: line 1: syntax error\n".into(),
        timed_out: false,
    }];
    bad_parse.ends = vec![ended("", "opus")];
    let train = FakeShipTrain::shipping("pushed999");
    assert_eq!(
        shipkit::ship_with_train(&mut bad_parse, &train, &lane(""), SHA, TITLE),
        Shipped::Parked
    );
    assert!(bad_parse.flights.is_empty(), "{:?}", bad_parse.flights);

    let mut bad_cov = changed(&[("dashboard/ui/x.js", "export const x = 1;\n")]);
    bad_cov.ends = vec![ended("", "opus")];
    assert_eq!(
        shipkit::ship_with_train(&mut bad_cov, &train, &lane(""), SHA, TITLE),
        Shipped::Parked
    );
    assert!(bad_cov.flights.is_empty(), "{:?}", bad_cov.flights);
}

struct RecordingShipTrain<'a> {
    roles: &'a shipkit::Roles,
    result: prw_dev::ship::train::TrainResult,
}

impl prw_dev::ship::train::TrainLog for RecordingShipTrain<'_> {}

impl prw_dev::ship::ownchecks::OwnChecks for RecordingShipTrain<'_> {
    fn proven_on(
        &self,
        _main: &str,
        _stacked: &[prw_dev::ship::train::StackedCar],
    ) -> Option<prw_dev::ship::train::StackedCar> {
        None
    }
}

impl prw_dev::ship::train::TrainWorld for RecordingShipTrain<'_> {
    fn enqueue(&self, car: &prw_dev::ship::train::TrainCar) {
        self.roles
            .borrow_mut()
            .steps
            .push(format!("train enqueue {}", car.sha));
    }
    fn dequeue_batch(&self, _max: usize) -> Vec<prw_dev::ship::train::TrainCar> {
        vec![]
    }
    fn try_lead(&self) -> bool {
        true
    }
    fn release_lead(&self) {}
    fn write_result(&self, _id: &str, _result: &prw_dev::ship::train::TrainResult) {}
    fn read_result(&self, _id: &str) -> Option<prw_dev::ship::train::TrainResult> {
        Some(self.result.clone())
    }
    fn fetch_main(&self) -> String {
        String::new()
    }
    fn stack_car(&self, _base: &str, _car: &prw_dev::ship::train::TrainCar) -> Option<String> {
        None
    }
    fn check_tip(
        &self,
        _stacked: &[prw_dev::ship::train::StackedCar],
    ) -> Result<prw_dev::ship::train::TrainCheck, prw_dev::ship::cicheck::RunCancelled> {
        Ok(prw_dev::ship::train::TrainCheck::Green)
    }
    fn push_tip(
        &self,
        _stacked: &[prw_dev::ship::train::StackedCar],
    ) -> prw_dev::ship::train::Landed {
        prw_dev::ship::train::Landed::Refused
    }
    fn mark_shipped(&self, _stacked: &[prw_dev::ship::train::StackedCar], _sha: &str) {}
    fn sleep(&self, _seconds: u64) {}
    fn now(&self) -> i64 {
        0
    }
    fn stopped(&self) -> bool {
        false
    }
}

#[test]
fn ship_with_train_closes_joins_before_train_and_opens_after() {
    use prw_dev::ship::train::TrainResult;

    let mut w = changed(&[(RUST_FILE, "fn main() {}\n")]);
    let how = shipkit::with_kit(&mut w, |c| {
        let train = RecordingShipTrain {
            roles: c,
            result: TrainResult::Shipped {
                sha: "pushed999".into(),
            },
        };
        Shipping::new(c, c, c, c, c, c).ship_with_train(&train, &lane(""), SHA, TITLE)
    });
    assert_eq!(how, Shipped::Shipped);
    let at = |steps: &[String], step: &str| {
        steps
            .iter()
            .position(|s| s == step)
            .unwrap_or_else(|| panic!("no step {step}: {steps:?}"))
    };
    assert!(
        at(&w.steps, "close joins") < at(&w.steps, &format!("train enqueue {SHA}"))
            && at(&w.steps, &format!("train enqueue {SHA}")) < at(&w.steps, "open joins"),
        "{:?}",
        w.steps
    );

    let mut stop = changed(&[(RUST_FILE, "fn main() {}\n")]);
    let how = shipkit::with_kit(&mut stop, |c| {
        let train = RecordingShipTrain {
            roles: c,
            result: TrainResult::Stopping,
        };
        Shipping::new(c, c, c, c, c, c).ship_with_train(&train, &lane(""), SHA, TITLE)
    });
    assert_eq!(how, Shipped::Stopping);
    assert!(
        at(&stop.steps, "close joins") < at(&stop.steps, &format!("train enqueue {SHA}"))
            && at(&stop.steps, &format!("train enqueue {SHA}")) < at(&stop.steps, "open joins"),
        "{:?}",
        stop.steps
    );

    let mut red = changed(&[(RUST_FILE, "fn main() {}\n")]);
    red.ends = vec![ended("READY fixed00 fix", "sonnet")];
    let how = shipkit::with_kit(&mut red, |c| {
        let train = RecordingShipTrain {
            roles: c,
            result: TrainResult::Failed {
                sha: SHA.into(),
                bad: vec!["cargo".into()],
                log: String::new(),
                failing: Failing::Cargo(Checks::default()),
            },
        };
        Shipping::new(c, c, c, c, c, c).ship_with_train(&train, &lane(""), SHA, TITLE)
    });
    assert_eq!(how, Shipped::Shipped);
    assert!(
        at(&red.steps, "close joins") < at(&red.steps, &format!("train enqueue {SHA}"))
            && at(&red.steps, &format!("train enqueue {SHA}")) < at(&red.steps, "open joins")
            && at(&red.steps, "open joins") < at(&red.steps, &format!("fix session on {SHA}")),
        "{:?}",
        red.steps
    );
}

#[test]
fn ship_with_train_records_ship_tracing_span() {
    let mut w = changed(&[(RUST_FILE, "fn main() {}\n")]);
    let train = FakeShipTrain::shipping("pushed999");
    let (how, lines) = traced("ship-train-span", || {
        shipkit::ship_with_train(&mut w, &train, &lane(""), SHA, TITLE)
    });
    assert_eq!(how, Shipped::Shipped);
    let span = lines
        .iter()
        .find(|l| l.name == "ship")
        .unwrap_or_else(|| panic!("{lines:?}"));
    assert_eq!(span.fields["lane"], "app");
    assert_eq!(span.fields["item"], TITLE);
    assert_eq!(span.fields["sha"], SHA);
    assert_eq!(span.fields["result"], "shipped");
}

#[test]
fn a_commit_with_nothing_to_check_pushes_without_the_train() {
    let mut w = changed(&[(".github/FUNDING.yml", "github: x\n")]);
    let train = FakeShipTrain::shipping("pushed999");
    assert_eq!(
        shipkit::ship_with_train(&mut w, &train, &lane(""), SHA, TITLE),
        Shipped::Shipped
    );
    assert!(train.joined.borrow().is_empty());
    assert_eq!(w.steps_of("push"), ["push abc1234def"]);
}

#[test]
fn a_private_word_in_a_lanes_commit_gets_a_fix_session_that_is_never_told_the_word() {
    let mut w = changed(&[("docs/x.md", "Zorblax pays\n")]);
    w.dev_ends = vec![shipkit::dev_red("strings")];
    w.ends = vec![ended("READY fixed00 fix", "sonnet")];
    assert_eq!(
        shipkit::ship(&mut w, &lane("bugs"), SHA, TITLE),
        Shipped::Shipped
    );
    assert_eq!(w.dev_runs, ["strings abc1234def", "strings fixed00"]);
    let [prompt] = w.prompts.as_slice() else {
        panic!("one fix session: {:?}", w.prompts)
    };
    assert!(
        prompt.starts_with(
            "The dev checks fail on commit abc1234def (strings; log: /t/sessions/dev.log). Private words must leave the commit"
        ),
        "{prompt}"
    );
    let told = format!("{prompt}{}", w.said.join("\n"));
    assert!(!told.to_lowercase().contains("zorblax"), "{told}");
}

#[test]
fn a_commit_the_cloud_checked_still_gets_the_dev_checks() {
    let mut w = changed(&[(RUST_FILE, "fn main() {}\n")]);
    w.cloud_checked = vec![SHA.into()];
    assert_eq!(
        shipkit::ship(&mut w, &lane("bugs"), SHA, TITLE),
        Shipped::Shipped
    );
    assert_eq!(w.dev_runs, ["strings abc1234def"]);
    assert_eq!(w.steps_of("cargo"), Vec::<&str>::new());
}

#[test]
fn a_ship_whose_folder_cannot_be_put_at_the_commit_stops_and_blames_no_builder() {
    let mut w = changed(&[("docs/x.md", "Words\n")]);
    w.dev_ends = vec![DevEnd::NoFolder];
    assert_eq!(
        shipkit::ship(&mut w, &lane("bugs"), SHA, TITLE),
        Shipped::Stopping
    );
    assert!(w.prompts.is_empty() && w.steps_of("push").is_empty());
}

#[test]
fn a_commit_the_dev_checks_failed_in_the_train_is_not_told_that_cargo_fails() {
    let mut w = changed(&[(RUST_FILE, "fn main() {}\n")]);
    w.ends = vec![ended("READY fixed00 fix", "sonnet")];
    let train = FakeShipTrain {
        result: TrainResult::Failed {
            sha: SHA.into(),
            bad: vec!["types".into()],
            log: "/t/sessions/train-dev.log".into(),
            failing: Failing::Dev,
        },
        ..FakeShipTrain::shipping("")
    };
    shipkit::ship_with_train(&mut w, &train, &lane("bugs"), SHA, TITLE);
    let prompt = &w.prompts[0];
    assert!(
        prompt.starts_with(
            "The dev checks fail on commit abc1234def (types; log: /t/sessions/train-dev.log). This runs them again: `"
        ) && prompt.contains("run check --no-update types`"),
        "{prompt}"
    );
}

#[test]
fn a_car_sent_back_without_ci_checks_here_and_does_not_ask_ci_again() {
    let mut w = changed(&[(RUST_FILE, "fn main() {}\n")]);
    let train = FakeShipTrain::no_ci();
    assert_eq!(
        shipkit::ship_with_train(&mut w, &train, &lane(""), SHA, TITLE),
        Shipped::Shipped
    );
    assert_eq!(w.ci_calls, Vec::<String>::new());
    assert_eq!(
        w.steps_of("cargo"),
        ["cargo quick abc1234def", "cargo rest abc1234def"]
    );
    assert_eq!(w.steps_of("push"), ["push abc1234def"]);
}

#[test]
fn a_failed_train_push_reuses_the_check_of_its_tip() {
    let mut w = changed(&[(RUST_FILE, "fn main() {}\n")]);
    w.cloud_checked = vec!["tip5678".into()];
    let train = FakeShipTrain {
        result: prw_dev::ship::train::TrainResult::Conflict {
            why: "train push failed".into(),
            tip: Some("tip5678".into()),
        },
        ..FakeShipTrain::shipping("")
    };
    assert_eq!(
        shipkit::ship_with_train(&mut w, &train, &lane(""), SHA, TITLE),
        Shipped::Shipped
    );
    assert_eq!(w.steps_of("cargo"), Vec::<&str>::new());
    assert_eq!(w.steps_of("push"), ["push tip5678"]);
}

#[test]
fn item_changed_only_ids_or_whitespace_is_pushed_without_session() {
    let mut own = kit();
    own.texts = vec![
        Some("See commit (09b9e2c5e) and `733c6b7`.\n".into()),
        Some("See commit (deadbeef1) and `a1b2c3d`.\n".into()),
    ];
    assert_eq!(
        shipkit::ship(&mut own, &lane(""), SHA, TITLE),
        Shipped::Shipped
    );
    assert_eq!(own.steps_of("fix session"), Vec::<&str>::new());
    assert_eq!(own.steps_of("push"), ["push abc1234def"]);
    assert!(said(
        &own,
        "  abc1234 item changed only commit ids or whitespace: pushing"
    ));

    let mut space = kit();
    space.texts = vec![
        Some("Line one.\nLine two.\n".into()),
        Some("Line  one.\r\n\nLine two.   \r\n".into()),
    ];
    assert_eq!(
        shipkit::ship(&mut space, &lane(""), SHA, TITLE),
        Shipped::Shipped
    );
    assert_eq!(space.steps_of("fix session"), Vec::<&str>::new());
    assert_eq!(space.steps_of("push"), ["push abc1234def"]);

    let mut train_w = changed(&[(RUST_FILE, "fn main() {}\n")]);
    train_w.texts = vec![
        Some("See 09b9e2c5e and 733c6b7.\n".into()),
        Some("See deadbeef1 and a1b2c3d.\n".into()),
    ];
    let train = FakeShipTrain::shipping("pushed999");
    assert_eq!(
        shipkit::ship_with_train(&mut train_w, &train, &lane(""), SHA, TITLE),
        Shipped::Shipped
    );
    assert_eq!(train_w.steps_of("fix session"), Vec::<&str>::new());
    assert_eq!(train.joined.borrow().as_slice(), [SHA]);
}

#[test]
fn numbers_and_words_are_not_treated_as_commit_ids() {
    let mut digits = kit();
    digits.texts = vec![
        Some("Limit is 1234567.".into()),
        Some("Limit is 7654321.".into()),
    ];
    digits.ends = vec![ended("READY fixed00 fix", "sonnet")];
    assert_eq!(
        shipkit::ship(&mut digits, &lane(""), SHA, TITLE),
        Shipped::Shipped
    );
    assert_eq!(
        digits.steps_of("fix session"),
        ["fix session on abc1234def"]
    );

    let mut word = kit();
    word.texts = vec![
        Some("See 09b9e2c5e and defaced.".into()),
        Some("See 733c6b7a1 and changed.".into()),
    ];
    word.ends = vec![ended("READY fixed00 fix", "sonnet")];
    assert_eq!(
        shipkit::ship(&mut word, &lane(""), SHA, TITLE),
        Shipped::Shipped
    );
    assert_eq!(word.steps_of("fix session"), ["fix session on abc1234def"]);
}

#[test]
fn item_lines_changed_joins_exact_diff_and_keeps_flight() {
    let old = "Keep line.\nChange me.\nRemove me.\n";
    let new = "Keep line.\nChanged!\nAdd me.\n";
    let mut own = changed(&[(RUST_FILE, "fn main() {}\n")]);
    own.texts = vec![Some(old.into()), Some(new.into())];
    own.ends = vec![ended("READY fixed00 fix", "sonnet")];
    let train = FakeShipTrain::shipping("pushed999");
    assert_eq!(
        shipkit::ship_with_train(&mut own, &train, &lane(""), SHA, TITLE),
        Shipped::Shipped
    );
    assert!(train.joined.borrow().is_empty());
    assert_eq!(own.steps_of("fix session"), ["fix session on abc1234def"]);
    assert_eq!(
        own.steps_of("cargo"),
        ["cargo quick fixed00", "cargo rest fixed00"]
    );
    assert_eq!(own.steps_of("push"), ["push fixed00"]);
    assert!(own.prompts[0].contains("- Change me.\n- Remove me.\n+ Changed!\n+ Add me."));
    assert!(!own.prompts[0].contains("Keep line."));
    let cleared_before_push = own
        .steps
        .iter()
        .take_while(|s| !s.starts_with("push "))
        .any(|s| s == "flight app none");
    assert!(!cleared_before_push, "{:?}", own.steps);
}

#[test]
fn item_edited_again_during_join_session_joins_once_more() {
    let mut w = kit();
    w.texts = vec![
        Some("First.".into()),
        Some("Second.".into()),
        Some("Third.".into()),
    ];
    w.ends = vec![
        ended("READY fixed01 fix", "sonnet"),
        ended("READY fixed02 fix", "sonnet"),
    ];
    assert_eq!(
        shipkit::ship(&mut w, &lane(""), SHA, TITLE),
        Shipped::Shipped
    );
    assert_eq!(
        w.steps_of("fix session"),
        ["fix session on abc1234def", "fix session on fixed01"]
    );
    assert_eq!(w.steps_of("push"), ["push fixed02"]);
    assert!(w.prompts[0].contains("- First.") && w.prompts[0].contains("+ Second."));
    assert!(w.prompts[1].contains("- Second.") && w.prompts[1].contains("+ Third."));
}

#[test]
fn hand_joined_part_and_edited_line_both_reach_prompt_once() {
    let mut w = kit();
    w.joined = Some("Also do X.".into());
    w.texts = vec![
        Some("Line 1\nLine 2\n".into()),
        Some("Line 1\nLine 2 edited\nNew part (2026-12-17 10:00): Also do X.\n".into()),
    ];
    w.ends = vec![ended("READY fixed00 fix", "sonnet")];
    assert_eq!(
        shipkit::ship(&mut w, &lane(""), SHA, TITLE),
        Shipped::Shipped
    );
    assert_eq!(w.steps_of("fix session"), ["fix session on abc1234def"]);
    assert_eq!(w.prompts[0].matches("Also do X.").count(), 1);
    assert!(w.prompts[0].contains("- Line 2"));
    assert!(w.prompts[0].contains("+ Line 2 edited"));
}

#[test]
fn gone_item_at_push_still_writes_item_changed_and_holds() {
    let mut w = kit();
    w.texts = vec![Some("Old.".into()), None];
    assert_eq!(shipkit::ship(&mut w, &lane(""), SHA, TITLE), Shipped::Held);
    assert_eq!(
        w.said.last().unwrap(),
        "  abc1234 not pushed: its item changed since the build began"
    );
    assert_eq!(w.flights, vec![]);
}

#[test]
fn push_cargo_sets_cargo_check_kind_and_restores_push_stage() {
    use prw_dev::ship::cicheck::CiOutcome;
    use prw_dev::standing::{self, CheckKind, Stage, Standing};

    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("push-stage-{}", std::process::id()));
    let _ = fs::create_dir_all(&dir);
    let path = dir.join("standing-queue-ship.json");
    Standing::new("queue", "queue", Stage::Check, standing::now_seconds())
        .write(&path)
        .unwrap();
    let _scope = standing::scope(path.clone(), true);

    let mut w = kit();
    w.changed = vec![RUST_FILE.into()];
    w.ancestors = vec![false, true];
    w.replays = vec!["moved012".into()];
    w.ci_checks = vec![CiOutcome::Unavailable("off".into())];
    assert_eq!(
        shipkit::push_land(&mut w, "", SHA, None).ok(),
        Some("moved012".into())
    );
    assert_eq!(
        w.standing_log,
        [
            ("cargo", Stage::Check, Some(CheckKind::Cargo)),
            ("cargo", Stage::Check, Some(CheckKind::Cargo)),
            ("push", Stage::Push, None),
        ]
    );
    let _ = fs::remove_dir_all(&dir);
}

const EVERY_CHECK: &str =
    "cargo dev/board-window dev/ticketboard/crates/ticketboard dev/cargo-slot abc1234def";
const UNREAD: &str = "  git could not list the files abc1234 changed: every check runs";

fn unread() -> Kit {
    let mut w = kit();
    w.unread_diffs = vec![SHA.into(), "fixed01".into()];
    w
}

#[test]
fn a_build_whose_changed_files_git_could_not_list_gets_every_check() {
    let mut w = unread();
    assert_eq!(
        shipkit::ship(&mut w, &lane(""), SHA, TITLE),
        Shipped::Shipped
    );
    assert_eq!(
        w.steps_of("cargo"),
        [
            EVERY_CHECK.replacen("cargo ", "cargo quick ", 1),
            EVERY_CHECK.replacen("cargo ", "cargo rest ", 1),
        ],
        "{:?}",
        w.steps
    );
    assert_eq!(
        w.said.iter().filter(|line| *line == UNREAD).count(),
        2,
        "{:?}",
        w.said
    );
    assert!(said(&w, "  abc1234 passes cargo"), "{:?}", w.said);
}

#[test]
fn a_build_whose_changed_files_git_could_not_list_is_not_pushed_when_its_check_fails() {
    let mut w = unread();
    w.cargos = vec![vec!["clippy".into()], vec!["clippy".into()]];
    w.ends = vec![ended("READY fixed01 fix", "claude-opus-5-5")];
    assert_eq!(
        shipkit::ship(&mut w, &lane(""), SHA, TITLE),
        Shipped::Parked
    );
    assert_eq!(
        w.steps_of("cargo"),
        [
            EVERY_CHECK.replacen("cargo ", "cargo quick ", 1),
            EVERY_CHECK
                .replacen("cargo ", "cargo quick ", 1)
                .replace("abc1234def", "fixed01"),
        ]
    );
    assert_eq!(w.steps_of("push"), Vec::<&str>::new());
}

#[test]
fn the_cargo_check_of_a_build_whose_changed_files_git_could_not_list_runs_cargo() {
    let mut w = unread();
    assert_eq!(
        shipkit::cargo_check(&mut w, SHA),
        Some((vec![], String::new()))
    );
    assert_eq!(w.steps_of("cargo"), [EVERY_CHECK]);
    assert!(said(&w, "  abc1234 runs cargo"), "{:?}", w.said);

    let mut red = unread();
    red.cargos = vec![vec!["clippy".into()]];
    let (bad, log) = shipkit::cargo_check(&mut red, SHA).expect("a check ran");
    assert_eq!(bad, ["clippy"]);
    assert_ne!(log, "");
}

#[test]
fn a_train_build_whose_changed_files_git_could_not_list_joins_the_train_and_says_so_once() {
    let mut w = unread();
    let train = FakeShipTrain::shipping("pushed999");
    assert_eq!(
        shipkit::ship_with_train(&mut w, &train, &lane(""), SHA, TITLE),
        Shipped::Shipped
    );
    assert_eq!(train.joined.borrow().as_slice(), [SHA], "{:?}", w.steps);
    assert_eq!(
        w.said.iter().filter(|line| *line == UNREAD).count(),
        1,
        "{:?}",
        w.said
    );
}

#[test]
fn every_check_is_the_app_the_guard_the_devboard_and_each_crate_with_no_crate_narrowing() {
    let every = Checks::of_changed(None);
    assert!(every.app && every.guard && every.devboard, "{every:?}");
    assert_eq!(
        every.crates,
        [
            "dev/board-window",
            "dev/ticketboard/crates/ticketboard",
            "dev/cargo-slot"
        ]
    );
    assert!(every.touched.is_empty());
    let files = vec![RUST_FILE.to_string()];
    assert_eq!(Checks::of_changed(Some(&files)), Checks::of(&files));
}

#[test]
fn unreadable_queue_does_not_end_stopped_fix_session() {
    let mut w = cargo_fails(&[&["fmt"]]);
    w.ends = vec![SessionEnd {
        stopped: true,
        ..ended("", "opus")
    }];
    w.texts = vec![Some("The item's words.".into()), None];
    w.unread_texts = vec![false, true];
    let outcome = shipkit::ship(&mut w, &lane(""), SHA, TITLE);
    assert_ne!(outcome, Shipped::Held, "{:?}", w.said);
    assert!(
        !w.said.iter().any(|l| l.contains("parked or dropped")),
        "{:?}",
        w.said
    );
}

#[test]
fn unreadable_queue_at_push_still_ships() {
    let mut w = kit();
    w.texts = vec![Some("The item's words.".into()), None];
    w.unread_texts = vec![false, true];
    assert_eq!(
        shipkit::ship(&mut w, &lane(""), SHA, TITLE),
        Shipped::Shipped
    );
    assert_eq!(w.steps_of("push"), ["push abc1234def"]);
    let line = format!("  the queue could not be read for \"{TITLE}\": taken as unchanged");
    assert_eq!(
        w.said.iter().filter(|l| **l == line).count(),
        1,
        "{:?}",
        w.said
    );
}

#[test]
fn gone_item_at_push_returns_held() {
    let mut w = kit();
    w.texts = vec![Some("The item's words.".into()), None];
    assert_eq!(shipkit::ship(&mut w, &lane(""), SHA, TITLE), Shipped::Held);
    assert!(w.steps_of("push").is_empty(), "{:?}", w.steps);
    assert!(
        said(
            &w,
            "  abc1234 not pushed: its item changed since the build began"
        ),
        "{:?}",
        w.said
    );
}

#[test]
fn real_item_text_distinguishes_gone_from_unreadable_and_duplicate() {
    let queueworld::World { tmp, clone, q, .. } = queueworld::ready("ship-item-text");
    let env = ShipEnv {
        lane: "testfix".into(),
        home: tmp.join("home"),
        ..ShipEnv::default()
    };
    let w = Real::on_with(queueworld::queue_of(&clone), lane("testfix"), &env);
    assert_eq!(w.item_text("Fix the test."), ItemText::Gone);

    queueworld::put(
        &q,
        "queued",
        "tests",
        "fix-the-test",
        "Fix the test.",
        json!({}),
        false,
    );
    assert!(matches!(
        w.item_text("Fix the test."),
        ItemText::Text(text) if text.contains("Words of Fix the test.")
    ));

    queueworld::put(
        &q,
        "queued",
        "tests",
        "fix-the-test-2",
        "Fix the test.",
        json!({}),
        false,
    );
    assert_eq!(w.item_text("Fix the test."), ItemText::Unreadable);

    fs::remove_file(q.pairs.root.join("tests/fix-the-test-2.json")).unwrap();
    fs::write(q.pairs.root.join("tests/fix-the-test.json"), "{broken").unwrap();
    assert_eq!(w.item_text("Fix the test."), ItemText::Unreadable);

    fs::remove_file(q.pairs.root.join("tests/fix-the-test.json")).unwrap();
    assert_eq!(w.item_text("Fix the test."), ItemText::Gone);
}

#[test]
fn non_hand_ship_drops_build_when_item_already_left_queue() {
    let mut w = cargo_fails(&[&["fmt"]]);
    w.texts = vec![None];
    assert_eq!(shipkit::ship(&mut w, &lane(""), SHA, TITLE), Shipped::Held);
    assert!(
        said(&w, "  abc1234 not pushed: its item already left the queue"),
        "{:?}",
        w.said
    );
    assert!(
        w.steps.contains(&"flight app none".to_string()),
        "{:?}",
        w.steps
    );
    assert!(
        w.steps_of("fix session").is_empty()
            && w.steps_of("park").is_empty()
            && w.steps_of("push").is_empty(),
        "{:?}",
        w.steps
    );

    let mut wt = cargo_fails(&[&["fmt"]]);
    wt.texts = vec![None];
    let train = FakeShipTrain::shipping("pushed999");
    assert_eq!(
        shipkit::ship_with_train(&mut wt, &train, &lane(""), SHA, TITLE),
        Shipped::Held
    );
    assert!(
        said(&wt, "  abc1234 not pushed: its item already left the queue"),
        "{:?}",
        wt.said
    );
    assert!(
        wt.steps.contains(&"flight app none".to_string()),
        "{:?}",
        wt.steps
    );
    assert!(
        wt.steps_of("fix session").is_empty()
            && wt.steps_of("park").is_empty()
            && wt.steps_of("push").is_empty(),
        "{:?}",
        wt.steps
    );
}

#[test]
fn non_hand_ship_does_not_drop_build_when_queue_unreadable() {
    let mut w = kit();
    w.texts = vec![None];
    w.unread_texts = vec![true];
    assert_eq!(
        shipkit::ship(&mut w, &lane(""), SHA, TITLE),
        Shipped::Shipped
    );
    assert!(
        !w.said.iter().any(|l| l.contains("already left the queue")),
        "{:?}",
        w.said
    );
}

#[test]
fn hand_ship_does_not_drop_build_when_item_left_queue() {
    let mut w = kit();
    w.texts = vec![None];
    assert_eq!(
        shipkit::ship(&mut w, &Lane::by_hand(SHA), SHA, TITLE),
        Shipped::Shipped
    );
    assert!(
        !w.said.iter().any(|l| l.contains("already left the queue")),
        "{:?}",
        w.said
    );
}

#[test]
fn unfinished_fix_session_returns_held_when_park_fails_and_item_left_queue() {
    let mut w = cargo_fails(&[&["fmt"]]);
    w.ends = vec![ended("FAILED fix", "opus")];
    w.matches = |_| false;
    w.texts = vec![
        Some("The item's words.".into()),
        Some("The item's words.".into()),
        None,
    ];
    assert_eq!(shipkit::ship(&mut w, &lane(""), SHA, TITLE), Shipped::Held);
    assert!(
        said(&w, "  abc1234 not parked: its item already left the queue"),
        "{:?}",
        w.said
    );
    assert!(
        w.steps.contains(&"flight app none".to_string()),
        "{:?}",
        w.steps
    );
}

#[test]
fn unfinished_fix_session_still_stops_when_park_fails_and_item_not_gone() {
    let mut w = cargo_fails(&[&["fmt"]]);
    w.ends = vec![ended("FAILED fix", "opus")];
    w.matches = |_| false;
    w.texts = vec![Some("The item's words.".into()), None];
    w.unread_texts = vec![false, true];
    assert_eq!(
        shipkit::ship(&mut w, &lane(""), SHA, TITLE),
        Shipped::Stopping
    );
}

#[test]
fn shipping_stops_before_ci_when_quick_fails() {
    let train = FakeShipTrain {
        result: TrainResult::Conflict {
            why: String::new(),
            tip: None,
        },
        ..FakeShipTrain::no_ci()
    };
    let mut w = cargo_fails(&[&["fmt"]]);
    w.ends = vec![ended("READY fixed00 fix", "sonnet")];
    w.ci_checks = vec![
        prw_dev::ship::cicheck::CiOutcome::Green {
            tree: "tree1".into(),
        },
        prw_dev::ship::cicheck::CiOutcome::Green {
            tree: "tree2".into(),
        },
    ];
    assert_eq!(
        shipkit::ship_with_train(&mut w, &train, &lane(""), SHA, TITLE),
        Shipped::Shipped
    );
    assert_eq!(w.ci_calls, ["fixed00"], "{:?}", w.ci_calls);
    assert_eq!(
        w.steps_of("cargo"),
        ["cargo quick abc1234def", "cargo quick fixed00"]
    );
}
