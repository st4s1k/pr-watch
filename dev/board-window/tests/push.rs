use crate::queueworld;
use crate::shipkit;
use prw_dev::queue::Queue;
use prw_dev::session::limitwait::LimitWait;
use prw_dev::session::End;
use prw_dev::ship::cicheck::CiOutcome;
use prw_dev::ship::clock::Clock;
use prw_dev::ship::devchecks::DevEnd;
use prw_dev::ship::handpush::{Checkout, HandPush, Here, NoTurn};
use prw_dev::ship::lane::Lane;
use prw_dev::ship::push::Push;
use prw_dev::ship::shipenv::ShipEnv;
use prw_dev::ship::world::Real;
use prw_dev::ship::Replayed;
use serde_json::{json, Value};
use shipkit::{kit, Kit};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

#[test]
fn here_git_disables_terminal_prompt_and_strips_session_git_config() {
    let vars = [
        ("GIT_CONFIG_COUNT", "2"),
        ("GIT_CONFIG_KEY_0", "credential.helper"),
        ("GIT_CONFIG_VALUE_0", ""),
        ("GIT_CONFIG_KEY_1", "credential.helper"),
        ("GIT_CONFIG_VALUE_1", "!'/bin/prw' git-credential"),
        ("PRW_STATE_DIR", "/tmp/devchat"),
    ]
    .map(|(key, value)| (OsString::from(key), OsString::from(value)));

    let here = here_of(&std::env::temp_dir());
    let mut cmd = here.git_with(vars);
    let envs: HashMap<OsString, Option<OsString>> = cmd
        .get_envs()
        .map(|(k, v)| (k.to_os_string(), v.map(std::ffi::OsStr::to_os_string)))
        .collect();

    assert_eq!(
        envs.get(&OsString::from("GIT_TERMINAL_PROMPT")),
        Some(&Some(OsString::from("0")))
    );
    for key in [
        "GIT_CONFIG_COUNT",
        "GIT_CONFIG_KEY_0",
        "GIT_CONFIG_VALUE_0",
        "GIT_CONFIG_KEY_1",
        "GIT_CONFIG_VALUE_1",
        "PRW_STATE_DIR",
    ] {
        assert_eq!(
            envs.get(&OsString::from(key)),
            Some(&None),
            "expected {key} to be removed"
        );
    }

    let out = cmd
        .args(["hash-object", "--stdin"])
        .stdout(Stdio::piped())
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391"
    );
}

#[test]
fn here_git_without_a_list_still_disables_the_prompt_and_strips_count_and_state_dir() {
    let here = here_of(&std::env::temp_dir());
    let cmd = here.git();
    let envs: HashMap<OsString, Option<OsString>> = cmd
        .get_envs()
        .map(|(k, v)| (k.to_os_string(), v.map(std::ffi::OsStr::to_os_string)))
        .collect();

    assert_eq!(
        envs.get(&OsString::from("GIT_TERMINAL_PROMPT")),
        Some(&Some(OsString::from("0")))
    );
    for key in ["GIT_CONFIG_COUNT", "PRW_STATE_DIR"] {
        assert_eq!(
            envs.get(&OsString::from(key)),
            Some(&None),
            "expected {key} to be removed"
        );
    }
}

fn pushed(lane: &str, change: impl FnOnce(&mut Kit)) -> Kit {
    let mut w = kit();
    change(&mut w);
    assert_eq!(
        shipkit::push_and_note(&mut w, lane, "item", None).as_deref(),
        Some("item")
    );
    w
}

#[test]
fn main_did_not_move_pushed_and_its_bump_kept_under_the_lock() {
    let w = pushed("", |_| {});
    assert_eq!(
        w.steps,
        [
            "enter",
            "fetch",
            "hold",
            "fetch",
            "push item",
            "shipped item",
            "let go",
            "leave"
        ]
    );
    assert_eq!(w.said, ["  pushed item to main"]);
    assert_eq!(w.kind, "minor");
    assert_eq!(
        w.holds,
        [("push of item".to_string(), "pushes item".to_string())]
    );
    assert_eq!(
        w.doors,
        [("landing of item".to_string(), "lands item".to_string())]
    );
}

#[test]
fn the_lane_decides_the_bump_and_no_push_cuts() {
    assert_eq!(pushed("bugs", |_| {}).kind, "patch");
    assert_eq!(pushed("bugs", |w| w.kind = "minor".into()).kind, "minor");
    assert_eq!(pushed("", |w| w.kind = "patch".into()).kind, "minor");
    assert_eq!(pushed("refactor", |_| {}).kind, "");
    for lane in ["testfix", "tools"] {
        let w = pushed(lane, |w| w.kind = "patch".into());
        assert_eq!(w.kind, "patch", "{lane}");
        assert_eq!(w.said, ["  pushed item to main"], "{lane}");
    }
    for lane in ["", "bugs", "testfix", "tools", "refactor"] {
        let w = pushed(lane, |_| {});
        assert!(
            w.steps_of("cut").is_empty() && w.steps_of("suite").is_empty(),
            "{lane}: {:?}",
            w.steps
        );
    }
}

#[test]
fn a_part_before_the_last_keeps_a_patch_and_the_last_part_a_minor() {
    use prw_dev::ship::flight::Flight;
    let flight = Flight {
        titles: vec!["T".into()],
        sha: "item".into(),
        ..Flight::default()
    };

    let mut early = kit();
    early.flights.push(("app".into(), flight.clone()));
    early.not_last.push("T".into());
    assert_eq!(
        shipkit::push_and_note(&mut early, "", "item", Some("app")).as_deref(),
        Some("item")
    );
    assert_eq!(early.kind, "patch");

    let mut last = kit();
    last.flights.push(("app".into(), flight));
    assert_eq!(
        shipkit::push_and_note(&mut last, "", "item", Some("app")).as_deref(),
        Some("item")
    );
    assert_eq!(last.kind, "minor");

    let mut none = kit();
    assert_eq!(
        shipkit::push_and_note(&mut none, "", "item", Some("app")).as_deref(),
        Some("item")
    );
    assert_eq!(none.kind, "minor");

    let mut other = kit();
    other.flights.push((
        "app".into(),
        Flight {
            titles: vec!["T".into()],
            sha: "other".into(),
            subject: "Other item".into(),
            ..Flight::default()
        },
    ));
    other.not_last.push("T".into());
    assert_eq!(
        shipkit::push_and_note(&mut other, "", "item", Some("app")).as_deref(),
        Some("item")
    );
    assert_eq!(other.kind, "minor");

    let mut replayed = kit();
    replayed.ancestors = vec![false];
    replayed.subject = "T".into();
    replayed.flights.push((
        "app".into(),
        Flight {
            titles: vec!["T".into()],
            sha: "item".into(),
            subject: "T".into(),
            ..Flight::default()
        },
    ));
    replayed.not_last.push("T".into());
    assert_eq!(
        shipkit::push_and_note(&mut replayed, "", "item", Some("app")).as_deref(),
        Some("item'")
    );
    assert_eq!(replayed.kind, "patch");
}

#[test]
fn main_moved_replayed_and_that_sha_pushed() {
    let mut w = kit();
    w.ancestors = vec![false];
    assert_eq!(
        shipkit::push_and_note(&mut w, "tools", "item", None).as_deref(),
        Some("item'")
    );
    assert_eq!(
        w.steps,
        [
            "enter",
            "fetch",
            "replay item",
            "hold",
            "fetch",
            "push item'",
            "shipped item'",
            "let go",
            "leave"
        ]
    );
    assert_eq!(
        w.said,
        ["  item replayed over main: item'", "  pushed item' to main"]
    );
}

#[test]
fn a_replay_that_cannot_stops_nothing_pushed_lock_let_go() {
    let mut w = kit();
    w.ancestors = vec![false];
    w.replays = vec![String::new()];
    assert_eq!(shipkit::push_and_note(&mut w, "", "abcdef0123", None), None);
    assert_eq!(
        w.said.last().unwrap(),
        "  main moved under abcdef0: stopping (rebase by hand)"
    );
    assert!(
        w.steps_of("push").is_empty()
            && w.steps_of("cut").is_empty()
            && w.steps_of("shipped").is_empty(),
        "{:?}",
        w.steps
    );
    assert!(!w.locked && w.steps_of("hold").is_empty(), "{:?}", w.steps);
}

#[test]
fn main_moves_again_and_again_stops_at_the_third_replay() {
    let mut w = moved(&["crates/prw/src/help.rs"]);
    w.ancestors = vec![false; 4];
    assert_eq!(shipkit::push_and_note(&mut w, "tools", "item", None), None);
    assert_eq!(
        w.steps,
        [
            "enter",
            "fetch",
            "replay item",
            "cargo quick item'",
            "cargo rest item'",
            "fetch",
            "replay item'",
            "cargo quick item''",
            "cargo rest item''",
            "fetch",
            "replay item''",
            "cargo quick item'''",
            "cargo rest item'''",
            "leave"
        ]
    );
    assert!(
        !w.locked && w.steps_of("shipped").is_empty(),
        "{:?}",
        w.steps
    );
    assert_eq!(
        w.said.last().unwrap(),
        "  main moved under item''' again and again: stopping (rebase by hand)"
    );
}

#[test]
fn a_failed_push_waits_1_2_4_8_then_10_min_said_first_and_every_6th() {
    let mut w = kit();
    w.pushes = vec![false; 7];
    assert_eq!(
        shipkit::push_and_note(&mut w, "tools", "item", None).as_deref(),
        Some("item")
    );
    let refused = [
        "enter",
        "fetch",
        "hold",
        "fetch",
        "push item",
        "let go",
        "leave",
        "fetch",
    ];
    let landed = [
        "enter",
        "fetch",
        "hold",
        "fetch",
        "push item",
        "shipped item",
        "let go",
        "leave",
    ];
    assert_eq!(w.steps, [refused.repeat(7), landed.to_vec()].concat());
    assert_eq!(w.slept, [60, 120, 240, 480, 600, 600, 600]);
    let failed =
        |min: u32| format!("  push failed (GitHub not reachable?): trying again every {min} min");
    assert_eq!(
        w.said,
        [failed(1), failed(10), "  pushed item to main".to_string()]
    );
    assert_eq!(
        [1, 2, 3, 4, 5, 9].map(Push::wait),
        [60, 120, 240, 480, 600, 600]
    );
}

#[test]
fn main_moves_while_the_push_waits_replayed_again_then_pushed() {
    let mut w = kit();
    w.pushes = vec![false];
    w.ancestors = vec![true, true, false];
    assert_eq!(
        shipkit::push_and_note(&mut w, "tools", "item", None).as_deref(),
        Some("item'")
    );
    assert_eq!(
        w.steps,
        [
            "enter",
            "fetch",
            "hold",
            "fetch",
            "push item",
            "let go",
            "leave",
            "fetch",
            "enter",
            "fetch",
            "replay item",
            "hold",
            "fetch",
            "push item'",
            "shipped item'",
            "let go",
            "leave"
        ]
    );
    assert_eq!(
        w.said[1..],
        ["  item replayed over main: item'", "  pushed item' to main"]
    );
}

fn moved(files: &[&str]) -> Kit {
    let mut w = kit();
    w.ancestors = vec![false];
    w.changed = files.iter().map(std::string::ToString::to_string).collect();
    w
}

#[test]
fn main_moved_with_rust_and_the_replay_fails_clippy_nothing_pushed_and_said() {
    let mut w = moved(&["crates/prw/src/help.rs"]);
    w.cargos = vec![vec!["clippy".into()]];
    assert_eq!(shipkit::push_and_note(&mut w, "", "item", None), None);
    assert_eq!(
        w.steps,
        [
            "enter",
            "fetch",
            "replay item",
            "cargo quick item'",
            "leave"
        ]
    );
    assert_eq!(
        w.said.last().unwrap(),
        "  item' fails cargo: clippy (log: /t/sessions/cargo.log)"
    );
}

#[test]
fn main_moved_with_rust_and_clippy_passes_pushed() {
    let mut w = moved(&["Cargo.lock"]);
    assert_eq!(
        shipkit::push_and_note(&mut w, "tools", "item", None).as_deref(),
        Some("item'")
    );
    assert_eq!(
        w.steps,
        [
            "enter",
            "fetch",
            "replay item",
            "cargo quick item'",
            "cargo rest item'",
            "hold",
            "fetch",
            "push item'",
            "shipped item'",
            "let go",
            "leave"
        ]
    );
}

#[test]
fn main_moved_with_only_docs_pushed_and_cargo_never_called() {
    let mut w = moved(&["docs/a.md"]);
    assert_eq!(
        shipkit::push_and_note(&mut w, "tools", "item", None).as_deref(),
        Some("item'")
    );
    assert!(w.steps_of("cargo").is_empty(), "{:?}", w.steps);
}

#[test]
fn main_moved_with_devboard_rust_runs_its_free_steps() {
    let mut w = moved(&["dev/board-window/src/x.rs"]);
    assert_eq!(
        shipkit::push_and_note(&mut w, "tools", "item", None).as_deref(),
        Some("item'")
    );
    assert_eq!(w.steps_of("cargo"), ["cargo quick dev/board-window item'"]);
}

fn moved_over(main_gained: &str, own: &[&str]) -> Kit {
    let mut w = moved(&[]);
    w.changed_ranges = vec![
        ("item..item'".into(), vec![main_gained.into()]),
        (
            "origin/main...item'".into(),
            own.iter().map(|s| (*s).into()).collect(),
        ),
    ];
    w
}

struct ReplayCase {
    main_gained: &'static str,
    own: &'static [&'static str],
    expected: Option<&'static str>,
}

#[test]
fn a_replayed_build_is_checked_again_only_where_the_new_code_and_its_own_meet() {
    let cases = [
        ReplayCase {
            main_gained: "dev/board-window/src/x.rs",
            own: &["crates/window/src/a.rs"],
            expected: Some("cargo full item'"),
        },
        ReplayCase {
            main_gained: "dev/board-window/src/x.rs",
            own: &["crates/app/src/a.rs"],
            expected: Some("cargo full item'"),
        },
        ReplayCase {
            main_gained: "docs/a.md",
            own: &["crates/window/src/a.rs"],
            expected: None,
        },
        ReplayCase {
            main_gained: "dev/board-window/src/x.rs",
            own: &["crates/prw/src/help.rs"],
            expected: None,
        },
        ReplayCase {
            main_gained: "crates/prw/src/help.rs",
            own: &["dev/board-window/src/x.rs"],
            expected: None,
        },
        ReplayCase {
            main_gained: "crates/ui/src/a.rs",
            own: &["dev/board-window/src/x.rs"],
            expected: Some("cargo quick dev/board-window item'"),
        },
        ReplayCase {
            main_gained: "crates/window/src/a.rs",
            own: &["dev/board-window/src/x.rs"],
            expected: Some("cargo quick dev/board-window item'"),
        },
        ReplayCase {
            main_gained: "Cargo.toml",
            own: &["dev/board-window/src/x.rs"],
            expected: Some("cargo quick dev/board-window item'"),
        },
        ReplayCase {
            main_gained: "crates/codeguard/tests/code.rs",
            own: &["dev/board-window/src/x.rs"],
            expected: Some("cargo quick dev/board-window item'"),
        },
        ReplayCase {
            main_gained: "crates/codeguard/tests/rules.rs",
            own: &["dev/board-window/src/x.rs"],
            expected: Some("cargo quick dev/board-window item'"),
        },
        ReplayCase {
            main_gained: ".github/workflows/linux-check.yml",
            own: &["dev/board-window/src/x.rs"],
            expected: Some("cargo quick dev/board-window item'"),
        },
        ReplayCase {
            main_gained: ".github/actions/kept-build/action.yml",
            own: &["crates/prw/src/help.rs"],
            expected: Some("cargo full item'"),
        },
        ReplayCase {
            main_gained: "crates/ui/assets/fonts/a.ttf",
            own: &["dev/board-window/src/x.rs"],
            expected: Some("cargo quick dev/board-window item'"),
        },
        ReplayCase {
            main_gained: "dev/board-window/fixtures/a.json",
            own: &["dev/board-window/src/x.rs"],
            expected: Some("cargo quick dev/board-window item'"),
        },
        ReplayCase {
            main_gained: "crates/prw/src/b.rs",
            own: &["dev/board-window/src/x.rs", "crates/prw/src/help.rs"],
            expected: Some("cargo full dev/board-window item'"),
        },
        ReplayCase {
            main_gained: "dev/cargo-slot/src/b.rs",
            own: &["dev/cargo-slot/src/a.rs"],
            expected: Some("cargo quick dev/cargo-slot item'"),
        },
        ReplayCase {
            main_gained: "docs/a.md",
            own: &["crates/prw/src/help.rs"],
            expected: None,
        },
        ReplayCase {
            main_gained: "dev/board-window/src/x.rs",
            own: &["crates/ui/src/lib.rs"],
            expected: Some("cargo full dev/board-window item'"),
        },
    ];

    let mut wrong = Vec::new();
    for case in cases {
        let mut w = moved_over(case.main_gained, case.own);
        let head = shipkit::push_and_note(&mut w, "tools", "item", None);
        let got = w.steps_of("cargo");
        let want: Vec<String> = case
            .expected
            .into_iter()
            .flat_map(|s| {
                if s.starts_with("cargo full ") {
                    vec![
                        s.replacen("cargo full ", "cargo quick ", 1),
                        s.replacen("cargo full ", "cargo rest ", 1),
                    ]
                } else {
                    vec![s.to_string()]
                }
            })
            .collect();
        if head.as_deref() != Some("item'") || got != want {
            wrong.push(format!(
                "{} vs {:?}: head={head:?} got={got:?} want={want:?}",
                case.main_gained, case.own
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

const EVERY_CHECK_QUICK: &str =
    "cargo quick dev/board-window dev/ticketboard/crates/ticketboard dev/cargo-slot item'";
const EVERY_CHECK_REST: &str =
    "cargo rest dev/board-window dev/ticketboard/crates/ticketboard dev/cargo-slot item'";

#[test]
fn a_build_replayed_over_main_whose_new_files_git_could_not_list_gets_every_check() {
    let mut w = moved_over("docs/a.md", &["docs/b.md"]);
    w.unread_ranges = vec!["item..item'".into()];
    assert_eq!(
        shipkit::push_and_note(&mut w, "tools", "item", None).as_deref(),
        Some("item'")
    );
    assert_eq!(
        w.steps,
        [
            "enter",
            "fetch",
            "replay item",
            EVERY_CHECK_QUICK,
            EVERY_CHECK_REST,
            "hold",
            "fetch",
            "push item'",
            "shipped item'",
            "let go",
            "leave"
        ]
    );
}

#[test]
fn a_replayed_build_whose_own_files_git_could_not_list_gets_every_check() {
    let mut w = moved_over("docs/a.md", &["docs/b.md"]);
    w.unread_ranges = vec!["origin/main...item'".into()];
    assert_eq!(
        shipkit::push_and_note(&mut w, "tools", "item", None).as_deref(),
        Some("item'")
    );
    assert_eq!(
        w.steps_of("cargo"),
        [EVERY_CHECK_QUICK, EVERY_CHECK_REST],
        "{:?}",
        w.steps
    );
}

#[test]
fn a_replayed_build_whose_files_git_could_not_list_is_not_pushed_when_every_check_fails() {
    let mut w = moved_over("docs/a.md", &["docs/b.md"]);
    w.unread_ranges = vec!["item..item'".into()];
    w.cargos = vec![vec!["clippy".into()]];
    assert_eq!(shipkit::push_and_note(&mut w, "tools", "item", None), None);
    assert_eq!(w.steps_of("cargo"), [EVERY_CHECK_QUICK]);
    assert!(w.steps_of("push").is_empty(), "{:?}", w.steps);
}

#[test]
fn main_did_not_move_pushed_and_cargo_never_called() {
    let mut w = kit();
    w.changed = vec!["crates/prw/src/help.rs".into()];
    assert_eq!(
        shipkit::push_and_note(&mut w, "tools", "item", None).as_deref(),
        Some("item")
    );
    assert!(w.steps_of("cargo").is_empty(), "{:?}", w.steps);
}

#[test]
fn a_wrong_call_is_2() {
    let tools = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("push-wrong-{}", std::process::id()));
    let words = |n: usize| vec!["abc1234".to_string(); n];
    assert_eq!(prw_dev::ship::push::Push::main(&tools, &words(0)), 2);
    assert_eq!(prw_dev::ship::push::Push::main(&tools, &words(2)), 2);
    assert!(!tools.exists());
}

#[test]
fn a_real_push_over_a_moved_main() {
    let queueworld::World {
        tmp,
        origin,
        clone,
        q,
    } = queueworld::ready("push-real");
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
    let commit = |file: &str, subject: &str| {
        fs::write(clone.join(file), format!("{subject}\n")).unwrap();
        queueworld::git(&clone, &["add", "-A"]);
        queueworld::git(&clone, &["commit", "-q", "-m", subject]);
        queueworld::git(&clone, &["rev-parse", "HEAD"])
    };
    queueworld::git(&clone, &["checkout", "-q", "-b", "item"]);
    let sha = commit("item.txt", "Fix the test");
    queueworld::git(&clone, &["checkout", "-q", "main"]);
    let moved = commit("other.txt", "Another runner's item");
    queueworld::git(&clone, &["push", "-q", "origin", "main"]);
    let state = q.tools.join("state");
    let mut w = Real::on(q, Lane::of("testfix", "", "", ""));
    w.work = tmp.join("work");
    fs::create_dir_all(&w.work).unwrap();

    assert!(Push::and_mark(&w, &w, &w, &w, "testfix", "tests", &sha));

    let landed = queueworld::git(&origin, &["rev-parse", "main"]);
    assert_eq!(
        queueworld::git(&origin, &["log", "-1", "--format=%P %s", "main"]),
        format!("{moved} Fix the test")
    );
    assert_eq!(
        queueworld::git(&w.work.join("testfix-fix"), &["rev-parse", "HEAD"]),
        landed
    );
    let marks: Value =
        serde_json::from_str(&fs::read_to_string(state.join("lane-tests.json")).unwrap()).unwrap();
    assert_eq!(marks["shipped"], format!("{landed}\n"));
    assert!(
        queueworld::files(&w.q, "tests").is_empty(),
        "the item left its queue"
    );
    let done: Value = serde_json::from_str(&queueworld::git(
        &origin,
        &["show", "queue~1:done/tests/fix-the-test.json"],
    ))
    .unwrap();
    assert_eq!(done["done"], json!({"sha": &landed[..7]}));
    assert!(!state.join(".ship.lock").exists());
    let log = queueworld::log(&w.q);
    assert!(
        log.contains(&format!(
            "  {} replayed over main: {}\n",
            &sha[..7],
            &landed[..7]
        )),
        "{log}"
    );
    assert!(
        log.contains(&format!("  pushed {} to main\n", &landed[..7])),
        "{log}"
    );
    assert!(
        !log.contains("released") && !log.contains("nothing to release"),
        "a test fix only pushes: {log}"
    );
}

fn end(result: &str) -> End {
    End {
        result: result.into(),
        answer: String::new(),
        limited: false,
        offline: false,
        cutoff: prw_dev::session::end::Cutoff::default(),
        limit_wait: LimitWait::none(),
        model: "opus".into(),
        stopped: false,
        ..End::default()
    }
}

fn clashing(name: &str, files: &[(&str, &str, Option<&str>, &str)]) -> (Real, String, String) {
    let queueworld::World {
        tmp,
        origin: _origin,
        clone,
        q,
    } = queueworld::world(name);
    let commit = |texts: Vec<(&str, Option<&str>)>, subject: &str| {
        for (file, text) in texts {
            let path = clone.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            match text {
                Some(text) => fs::write(path, text).unwrap(),
                None => fs::remove_file(path).unwrap(),
            }
        }
        queueworld::git(&clone, &["add", "-A"]);
        queueworld::git(&clone, &["commit", "-q", "-m", subject]);
        queueworld::git(&clone, &["rev-parse", "HEAD"])
    };
    let fork = commit(files.iter().map(|f| (f.0, Some(f.1))).collect(), "The fork");
    queueworld::git(&clone, &["checkout", "-q", "-b", "item"]);
    let sha = commit(files.iter().map(|f| (f.0, f.2)).collect(), "The item");
    queueworld::git(&clone, &["checkout", "-q", "main"]);
    commit(
        files.iter().map(|f| (f.0, Some(f.3))).collect(),
        "Main changed the same files",
    );
    queueworld::git(&clone, &["push", "-q", "origin", "main"]);
    let mut w = Real::on(q, Lane::of("", "", "", ""));
    w.work = tmp.join("work");
    fs::create_dir_all(&w.work).unwrap();
    queueworld::git(
        &clone,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            &w.work.join("ship").display().to_string(),
            "origin/main",
        ],
    );
    (w, sha, fork)
}

#[test]
fn a_clash_is_settled_in_the_fix_folder_and_checked_out() {
    let (mut w, sha, fork) = clashing(
        "push-clash",
        &[("a.txt", "the fork's\n", Some("the item's\n"), "main's\n")],
    );
    let (ship, fix, clone) = (
        w.work.join("ship"),
        w.work.join("fix"),
        w.q.branch.repo.clone(),
    );
    let mut tasks = vec![];
    let mut settles = |task: &str, label: &str| {
        tasks.push(format!("{label}: {task}"));
        fs::write(fix.join("a.txt"), "both\n").unwrap();
        queueworld::git(&fix, &["add", "a.txt"]);
        queueworld::git_env(&fix, &["rebase", "--continue"], &[("GIT_EDITOR", "true")]);
        end(&format!(
            "READY {} rebase",
            queueworld::git(&fix, &["rev-parse", "HEAD"])
        ))
    };
    let moved = w.replay_with(&ship, &sha, "origin/main", "", &mut settles);
    assert_eq!(
        (moved.len(), &moved),
        (40, &queueworld::git(&ship, &["rev-parse", "HEAD"]))
    );
    queueworld::git(
        &clone,
        &["merge-base", "--is-ancestor", "origin/main", &moved],
    );
    assert_eq!(fs::read_to_string(ship.join("a.txt")).unwrap(), "both\n");
    let log = queueworld::log(&w.q);
    assert!(
        log.contains(&format!(
            "  {} clashes with main (a.txt): a short session settles it\n",
            &sha[..7]
        )),
        "{log}"
    );
    let task = format!("rebase: A rebase stopped with conflicts in ../pr-watch-work/fix: the queue item {sha} (commits {fork}..{sha}) is being moved onto origin/main ");
    assert!(tasks.len() == 1 && tasks[0].starts_with(&task), "{tasks:?}");

    fs::write(fix.join("left.txt"), "a doctor's\n").unwrap();
    let mut fails = |_: &str, _: &str| end("FAILED rebase · x");
    assert_eq!(
        w.replay_with(&ship, &sha, "origin/main", "", &mut fails),
        ""
    );
    let stopped = queueworld::git(&fix, &["rev-parse", "--git-path", "rebase-merge"]);
    assert!(
        !fix.join(&stopped).exists(),
        "no rebase is left there: {stopped}"
    );
    let kept = queueworld::git(
        &clone,
        &[
            "branch",
            "--list",
            "stopped/fix-*",
            "--format=%(refname:short)",
        ],
    );
    assert_eq!(
        queueworld::git(&clone, &["show", &format!("{kept}:left.txt")]),
        "a doctor's",
        "{kept}"
    );
    assert!(queueworld::log(&w.q).contains(&format!(
        "kept what the fix folder had uncommitted: branch {kept}\n"
    )));
}

#[test]
fn clash_opts_sets_stop_name_only_when_no_lock_is_held() {
    assert_eq!(Real::clash_opts("bugs", false).ends, "bugs");
    assert_eq!(Real::clash_opts("bugs", true).ends, "");
}

#[test]
fn end_cannot_start_is_true_for_stopped_and_waits_for_source_only() {
    assert!(End::stopped("x".to_string()).cannot_start());
    assert!(End::waits_for_source().cannot_start());
    assert!(!End::default().cannot_start());
    assert!(!end("FAILED x").cannot_start());
}

#[test]
fn stopped_rebase_session_counts_as_waits_for_source() {
    let (mut w, sha, _) = clashing(
        "push-clash-stopped",
        &[("a.txt", "the fork's\n", Some("the item's\n"), "main's\n")],
    );
    let ship = w.work.join("ship");
    let mut stopped = |_: &str, _: &str| End::stopped("stopped".into());
    assert_eq!(
        w.replay_or_wait(&ship, &sha, "origin/main", "", &mut stopped),
        Replayed::WaitsForSource
    );
}

#[test]
fn a_fix_folder_whose_work_cannot_be_kept_says_so_and_is_wiped_all_the_same() {
    let (mut w, sha, _) = clashing(
        "push-clash-unkept",
        &[("a.txt", "the fork's\n", Some("the item's\n"), "main's\n")],
    );
    let (ship, fix, clone) = (
        w.work.join("ship"),
        w.work.join("fix"),
        w.q.branch.repo.clone(),
    );
    let mut fails = |_: &str, _: &str| end("FAILED rebase · x");
    assert_eq!(
        w.replay_with(&ship, &sha, "origin/main", "", &mut fails),
        ""
    );
    queueworld::git(&clone, &["branch", "stopped"]);
    fs::write(fix.join("left.txt"), "a doctor's\n").unwrap();

    assert_eq!(
        w.replay_with(&ship, &sha, "origin/main", "", &mut fails),
        ""
    );

    let stopped = queueworld::git(&fix, &["rev-parse", "--git-path", "rebase-merge"]);
    assert!(
        !fix.join(&stopped).exists(),
        "no rebase is left there: {stopped}"
    );
    assert!(!fix.join("left.txt").exists(), "the fix folder is wiped");
    assert_eq!(
        queueworld::git(&clone, &["branch", "--list", "stopped/*"]),
        ""
    );
    let log = queueworld::log(&w.q);
    assert!(
        log.contains("could not keep what the fix folder had uncommitted ("),
        "{log}"
    );
    assert!(log.contains("): wiped all the same\n"), "{log}");
    assert!(
        !log.contains("kept what the fix folder had uncommitted"),
        "{log}"
    );
}

#[test]
fn a_picture_clash_goes_with_no_session() {
    let prior = std::env::var_os("GIT_EDITOR");
    std::env::set_var("GIT_EDITOR", "false");
    let files = [
        (
            "docs/p.png",
            "the fork's p\n",
            Some("the item's p\n"),
            "main's p\n",
        ),
        ("docs/q.png", "the fork's q\n", None, "main's q\n"),
        (
            "b.txt",
            "the fork's\n",
            Some("the item's\n"),
            "the fork's\n",
        ),
    ];
    let (mut w, sha, _fork) = clashing("push-pictures", &files);
    let ship = w.work.join("ship");
    let mut sessions = 0;
    let mut never = |_: &str, _: &str| {
        sessions += 1;
        end("")
    };
    let moved = w.replay_with(&ship, &sha, "origin/main", "", &mut never);
    assert_eq!(
        (moved.len(), &moved),
        (40, &queueworld::git(&ship, &["rev-parse", "HEAD"]))
    );
    assert_eq!(sessions, 0);
    queueworld::git(
        &w.q.branch.repo,
        &["merge-base", "--is-ancestor", "origin/main", &moved],
    );
    assert_eq!(
        fs::read_to_string(ship.join("docs/p.png")).unwrap(),
        "main's p\n"
    );
    assert!(
        !ship.join("docs/q.png").exists(),
        "the item deleted it: deleted"
    );
    assert_eq!(
        fs::read_to_string(ship.join("b.txt")).unwrap(),
        "the item's\n"
    );
    assert!(
        !queueworld::log(&w.q).contains("clashes"),
        "{}",
        queueworld::log(&w.q)
    );
    match prior {
        Some(value) => std::env::set_var("GIT_EDITOR", value),
        None => std::env::remove_var("GIT_EDITOR"),
    }
}

#[test]
fn a_replay_that_waits_for_a_source_lets_go_of_the_lock_and_takes_it_again_before_it_goes_on() {
    let mut w = kit();
    w.ancestors = vec![false, false];
    w.waits = vec![true];
    assert_eq!(
        shipkit::push_and_note(&mut w, "tools", "item", None).as_deref(),
        Some("item'")
    );
    let steps = [
        "enter",
        "fetch",
        "replay item",
        "leave",
        "wait for source",
        "enter",
        "fetch",
        "replay item",
        "hold",
        "fetch",
        "push item'",
        "shipped item'",
        "let go",
        "leave",
    ];
    assert_eq!(w.steps, steps);
    let words = [
        "  the rebase session cannot start now, the ship lock is free",
        "  a source has room, the ship lock is taken again",
        "  item replayed over main: item'",
        "  pushed item' to main",
    ];
    assert_eq!(w.said, words);
    assert!(!w.locked);
}

#[test]
fn main_moving_during_the_wait_is_replayed_again_and_that_sha_is_pushed() {
    let mut w = kit();
    w.ancestors = vec![false, false, false];
    w.waits = vec![true, true];
    w.replays = vec!["item-on-new-main".into()];
    assert_eq!(
        shipkit::push_and_note(&mut w, "tools", "item", None).as_deref(),
        Some("item-on-new-main")
    );
    assert_eq!(
        w.steps_of("replay"),
        ["replay item", "replay item", "replay item"]
    );
    assert_eq!(w.steps_of("push"), ["push item-on-new-main"]);
    assert_eq!(
        w.steps_of("wait for source").len(),
        2,
        "a wait is no replay: three replays still go after it"
    );
    let at = |step: &str| w.steps.iter().rposition(|s| s == step).unwrap();
    assert!(
        at("push item-on-new-main") > at("hold")
            && w.steps.iter().position(|s| s == "fetch").unwrap() < at("replay item"),
        "{:?}",
        w.steps
    );
}

#[test]
fn a_stop_during_the_wait_ends_the_push_with_no_lock_and_nothing_pushed() {
    let mut w = kit();
    w.ancestors = vec![false];
    w.waits = vec![true];
    w.rooms = vec![false];
    assert_eq!(shipkit::push_and_note(&mut w, "tools", "item", None), None);
    assert_eq!(
        w.steps,
        ["enter", "fetch", "replay item", "leave", "wait for source"]
    );
    assert!(
        !w.locked && w.steps_of("push").is_empty() && w.steps_of("shipped").is_empty(),
        "{:?}",
        w.steps
    );
    assert_eq!(
        w.said.last().unwrap(),
        "  stopped while it waited for a source: nothing pushed"
    );
}

#[test]
fn a_replay_that_ends_with_a_result_keeps_the_lock_as_before() {
    let mut w = kit();
    w.ancestors = vec![false];
    w.replays = vec![String::new()];
    assert_eq!(shipkit::push_and_note(&mut w, "tools", "item", None), None);
    assert_eq!(w.steps, ["enter", "fetch", "replay item", "leave"]);
    assert_eq!(w.steps_of("wait for source"), Vec::<&str>::new());
}

#[test]
fn a_free_check_of_an_app_commit_runs_the_guard_tests() {
    use prw_dev::ship::cargo::{Cargo, Checks};
    use std::os::unix::fs::PermissionsExt;
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("push-guard-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let (cargo, log) = (dir.join("cargo"), dir.join("cargo.log"));
    fs::write(
        &cargo,
        "#!/bin/sh\ncase \"$*\" in \"nextest run --no-fail-fast -p codeguard\") exit 100 ;; esac\n",
    )
    .unwrap();
    fs::set_permissions(&cargo, fs::Permissions::from_mode(0o755)).unwrap();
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
        &mut |_| {},
    );
    assert_eq!(bad, ["guard test"]);
}

#[test]
fn the_quick_steps_and_the_rest_make_each_call_of_a_full_run_once() {
    use prw_dev::ship::cargo::{Cargo, Checks};
    use prw_dev::ship::steps::Steps;
    use std::os::unix::fs::PermissionsExt;
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("push-steps-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let (cargo, calls) = (dir.join("cargo"), dir.join("calls"));
    fs::write(&cargo, "#!/bin/sh\necho \"$*\" >> \"${0%/*}/calls\"\n").unwrap();
    fs::set_permissions(&cargo, fs::Permissions::from_mode(0o755)).unwrap();
    let calls_of = |steps: Steps| -> Vec<String> {
        fs::write(&calls, "").unwrap();
        let bad = Cargo {
            root: &dir,
            log: &dir.join("cargo.log"),
            program: &cargo,
        }
        .run_only(
            steps,
            &Checks::of_changed(None),
            &mut |run| run(),
            &mut |_| {},
        );
        assert!(bad.is_empty(), "{bad:?}");
        let said = fs::read_to_string(&calls).unwrap();
        said.lines().map(str::to_string).collect()
    };
    let (quick, rest) = (calls_of(Steps::Quick), calls_of(Steps::Rest));
    let is_quick = |call: &String| {
        call.starts_with("fmt")
            || call.starts_with("clippy")
            || call.ends_with("-p codeguard")
            || call.contains("--manifest-path ")
    };
    assert!(quick.iter().all(is_quick), "{quick:?}");
    assert!(!rest.iter().any(is_quick), "{rest:?}");
    assert!(!quick.is_empty() && !rest.is_empty());
    let parts = [quick, rest].concat();
    let once: std::collections::BTreeSet<&String> = parts.iter().collect();
    assert_eq!(once.len(), parts.len(), "{parts:?}");
    assert_eq!(parts, calls_of(Steps::All));
}

#[test]
fn the_quick_check_keeps_a_log_of_its_own_beside_the_rests() {
    use prw_dev::ship::cargo::{CargoEnd, Checks, SlotWait};
    use prw_dev::ship::steps::Steps;
    use prw_dev::ship::ShipRelease;
    use std::os::unix::fs::PermissionsExt;
    let world = queueworld::ready("push-quick-log");
    let bin = world.tmp.join("cargo/bin");
    fs::create_dir_all(&bin).unwrap();
    fs::write(bin.join("cargo"), "#!/bin/sh\n").unwrap();
    fs::set_permissions(bin.join("cargo"), fs::Permissions::from_mode(0o755)).unwrap();
    std::env::set_var("CARGO_HOME", world.tmp.join("cargo"));
    std::env::set_var("HOME", world.tmp.join("home"));
    let env = ShipEnv {
        work: Some(world.tmp.join("work")),
        home: world.tmp.join("home"),
        ..ShipEnv::default()
    };
    let real = Real::on_with(
        queueworld::queue_of(&world.clone),
        HandPush::lane("item"),
        &env,
    );
    fs::write(world.clone.join("Cargo.toml"), "[workspace]\n").unwrap();
    queueworld::git(&world.clone, &["add", "Cargo.toml"]);
    queueworld::git(&world.clone, &["commit", "-q", "-m", "A workspace"]);
    let sha = queueworld::git(&world.clone, &["rev-parse", "HEAD"]);
    let checks = Checks::of(&["dev/board-window/src/a.rs".to_string()]);

    let (end, quick) = real
        .cargo_steps(&sha, &checks, Steps::Quick, SlotWait::Block)
        .unwrap();
    assert_eq!(end, CargoEnd::Ran(vec![]));
    let build = &sha[..7];
    let log = queueworld::log(&world.q);
    assert!(
        log.contains(&format!(
            "  {build} runs quick checks (fmt, clippy, guard + touched tests)"
        )),
        "{log}"
    );
    assert!(!log.contains("runs cargo tests"), "{log}");
    let (end, rest) = real
        .cargo_steps(&sha, &checks, Steps::Rest, SlotWait::Block)
        .unwrap();
    assert_eq!(end, CargoEnd::Ran(vec![]));

    assert!(
        quick.ends_with(&format!("sessions/quick-{}.log", &sha[..7])),
        "{quick}"
    );
    assert!(
        rest.ends_with(&format!("sessions/cargo-{}.log", &sha[..7])),
        "{rest}"
    );
    let (quick, rest) = (
        fs::read_to_string(quick).unwrap(),
        fs::read_to_string(rest).unwrap(),
    );
    assert!(
        quick.contains("$ cargo fmt ") && quick.contains("$ cargo clippy "),
        "{quick}"
    );
    assert!(
        !rest.contains("$ cargo fmt ") && !rest.contains("$ cargo clippy "),
        "{rest}"
    );
}

#[test]
fn a_hand_push_fetches_and_rebases_then_takes_its_turn_and_pushes() {
    let mut w = kit();
    assert_eq!(shipkit::hand_push(&mut w), 0);
    assert_eq!(
        w.steps,
        [
            "fetch",
            "head",
            "rebase",
            "head",
            "enter",
            "fetch",
            "hold",
            "push HEAD",
            "let go",
            "leave"
        ]
    );
    assert_eq!(
        w.holds,
        [("push to main".to_string(), "pushes to main".to_string())]
    );
    assert_eq!(
        w.doors,
        [("landing by hand".to_string(), "lands on main".to_string())]
    );
    assert_eq!(w.said, ["  pushed item to main"]);
}

#[test]
fn a_hand_push_that_clashes_pushes_nothing_and_names_the_files() {
    let mut w = kit();
    w.clashes = vec![vec!["a.rs".into(), "b.md".into()]];
    assert_eq!(shipkit::hand_push(&mut w), 1);
    assert_eq!(w.steps, ["fetch", "head", "rebase"]);
    assert_eq!(
        w.said,
        ["  the rebase on main clashes in a.rs, b.md: rebase undone, nothing pushed"]
    );
}

fn hand_push_moved(files: &[&str]) -> Kit {
    let mut w = kit();
    w.changed = files.iter().map(std::string::ToString::to_string).collect();
    w.here_heads = vec!["item".into(), "item'".into()];
    w
}

#[test]
fn a_hand_push_whose_rebased_commit_fails_cargo_pushes_nothing() {
    let mut w = hand_push_moved(&["crates/prw/src/help.rs"]);
    w.cargos = vec![vec![], vec!["test: prw::help a_test".into()]];
    assert_eq!(shipkit::hand_push(&mut w), 1);
    assert_eq!(
        w.steps,
        [
            "fetch",
            "head",
            "rebase",
            "head",
            "cargo quick item'",
            "cargo rest item'"
        ]
    );
    assert_eq!(
        w.said,
        [
            "  item' fails cargo: test: prw::help a_test (log: /t/sessions/cargo.log)",
            "  the full check did not pass: nothing pushed · log: /t/sessions/cargo.log"
        ]
    );
}

#[test]
fn a_hand_push_whose_quick_check_is_red_names_the_step_and_cancels_the_clouds_run() {
    let mut w = hand_push_of_code();
    w.ci_checks = vec![CiOutcome::Green {
        tree: "tree1".into(),
    }];
    w.cargos = vec![vec!["guard test: codeguard::all code::a_rule".into()]];
    assert_eq!(shipkit::hand_push(&mut w), 1);
    assert_eq!(
        w.steps,
        [
            "fetch",
            "head",
            "rebase",
            "head",
            "ci start",
            "cargo quick item",
            "ci cancel"
        ]
    );
    assert!(w.hand_pushed.is_empty(), "{:?}", w.hand_pushed);
    assert_eq!(
        w.said,
        [
            "  item fails cargo: guard test: codeguard::all code::a_rule (log: /t/sessions/cargo.log)",
            "  the quick check did not pass: nothing pushed · log: /t/sessions/cargo.log"
        ]
    );
}

#[test]
fn a_hand_push_whose_mac_has_no_cargo_stops_at_the_quick_check() {
    let mut w = hand_push_of_code();
    w.ci_checks = vec![CiOutcome::Green {
        tree: "tree1".into(),
    }];
    w.cargos = vec![vec!["cargo missing".into()]];
    assert_eq!(shipkit::hand_push(&mut w), 1);
    assert_eq!(w.steps_of("cargo"), ["cargo quick item"]);
    assert_eq!(w.steps_of("ci"), ["ci start", "ci cancel"]);
    assert_eq!(
        w.said,
        [
            "  cargo is not installed for item: stopping",
            "  the quick check did not pass: nothing pushed"
        ]
    );
}

#[test]
fn a_hand_push_whose_disk_is_full_at_the_quick_check_runs_it_again_when_there_is_room() {
    let mut w = hand_push_of_code();
    w.cargos = vec![vec!["disk full".into()]];
    w.ci_checks = vec![CiOutcome::Green {
        tree: "tree1".into(),
    }];
    assert_eq!(shipkit::hand_push(&mut w), 0);
    assert_eq!(
        w.steps_of("cargo"),
        ["cargo quick item", "cargo quick item"]
    );
    assert_eq!(w.hand_pushed, ["item"]);
}

#[test]
fn a_hand_push_of_a_dev_board_file_that_is_no_rust_starts_with_the_full_check() {
    let mut w = kit();
    w.changed = vec!["dev/board-window/tests/fixtures/a.txt".into()];
    assert_eq!(shipkit::hand_push(&mut w), 0);
    assert_eq!(w.ci_calls, ["item"]);
    assert_eq!(w.steps_of("cargo"), ["cargo quick item", "cargo rest item"]);
    assert_eq!(w.said, ["  pushed item to main"]);
}

#[test]
fn a_hand_push_whose_rebase_moved_only_docs_pushes_with_no_cargo() {
    let mut w = hand_push_moved(&["docs/a.md"]);
    assert_eq!(shipkit::hand_push(&mut w), 0);
    assert!(w.steps_of("cargo").is_empty(), "{:?}", w.steps);
    assert_eq!(w.steps_of("push HEAD").len(), 1);
}

fn hand_push_of_code() -> Kit {
    let mut w = kit();
    w.changed = vec!["crates/prw/src/help.rs".into()];
    w
}

#[test]
fn a_hand_push_of_code_with_no_green_check_and_no_cloud_runs_each_step_once_before_its_turn() {
    let mut w = hand_push_of_code();
    assert_eq!(shipkit::hand_push(&mut w), 0);
    assert_eq!(w.ci_calls, ["item"]);
    assert_eq!(
        w.steps,
        [
            "fetch",
            "head",
            "rebase",
            "head",
            "cargo quick item",
            "cargo rest item",
            "enter",
            "fetch",
            "hold",
            "push HEAD",
            "let go",
            "leave"
        ]
    );
    assert_eq!(w.hand_pushed, ["item"]);
}

#[test]
fn a_hand_push_whose_cloud_run_ends_with_no_answer_runs_the_rest_here() {
    let mut w = hand_push_of_code();
    w.ci_checks = vec![CiOutcome::Unavailable("off".into())];
    assert_eq!(shipkit::hand_push(&mut w), 0);
    assert_eq!(
        w.steps[4..8],
        [
            "ci start",
            "cargo quick item",
            "ci finish",
            "cargo rest item"
        ]
    );
    assert_eq!(w.hand_pushed, ["item"]);
}

fn hand_push_whose_main_moves_while_it_waits() -> Kit {
    let mut w = hand_push_of_code();
    w.ancestors = vec![false];
    w.here_heads = ["item", "item", "item", "item'"].map(String::from).to_vec();
    w
}

fn after_enter(w: &Kit) -> Vec<&str> {
    let at = w.steps.iter().position(|s| s == "enter").unwrap();
    w.steps[at + 1..].iter().map(String::as_str).collect()
}

#[test]
fn a_hand_push_whose_main_moved_by_code_is_checked_again_in_its_turn() {
    let mut w = hand_push_whose_main_moves_while_it_waits();
    assert_eq!(shipkit::hand_push(&mut w), 0);
    assert_eq!(
        after_enter(&w),
        [
            "fetch",
            "head",
            "rebase",
            "head",
            "cargo quick item'",
            "cargo rest item'",
            "hold",
            "push HEAD",
            "let go",
            "leave"
        ]
    );
    assert_eq!(
        w.steps_of("cargo quick"),
        ["cargo quick item", "cargo quick item'"]
    );
    assert_eq!(w.ci_calls, ["item", "item'"]);
    assert_eq!(w.hand_pushed, ["item'"]);
    assert_eq!(
        w.said,
        ["  item replayed over main: item'", "  pushed item' to main"]
    );
}

#[test]
fn a_hand_push_whose_main_moved_by_words_is_rebased_in_its_turn_and_not_checked_again() {
    let mut w = hand_push_whose_main_moves_while_it_waits();
    w.changed_ranges = vec![("item..item'".into(), vec!["docs/a.md".into()])];
    assert_eq!(shipkit::hand_push(&mut w), 0);
    assert_eq!(
        after_enter(&w),
        [
            "fetch",
            "head",
            "rebase",
            "head",
            "hold",
            "push HEAD",
            "let go",
            "leave"
        ]
    );
    assert_eq!(w.ci_calls, ["item"]);
    assert_eq!(w.hand_pushed, ["item'"]);
}

#[test]
fn a_hand_push_whose_check_in_its_turn_is_red_pushes_nothing() {
    let mut w = hand_push_whose_main_moves_while_it_waits();
    w.cargos = vec![vec![], vec![], vec!["clippy".into()]];
    assert_eq!(shipkit::hand_push(&mut w), 1);
    assert_eq!(
        after_enter(&w),
        [
            "fetch",
            "head",
            "rebase",
            "head",
            "cargo quick item'",
            "leave"
        ]
    );
    assert_eq!(
        w.said,
        [
            "  item replayed over main: item'",
            "  item' fails cargo: clippy (log: /t/sessions/cargo.log)",
            "  the full check did not pass: nothing pushed · log: /t/sessions/cargo.log"
        ]
    );
}

#[test]
fn a_hand_push_that_clashes_in_its_turn_pushes_nothing_and_names_the_files() {
    let mut w = hand_push_whose_main_moves_while_it_waits();
    w.clashes = vec![vec![], vec!["a.rs".into(), "b.md".into()]];
    assert_eq!(shipkit::hand_push(&mut w), 1);
    assert_eq!(after_enter(&w), ["fetch", "head", "rebase", "leave"]);
    assert_eq!(
        w.said,
        ["  the rebase on main clashes in a.rs, b.md: rebase undone, nothing pushed"]
    );
}

#[test]
fn a_hand_push_pushes_the_commit_it_checked_not_one_added_while_it_waited() {
    let mut w = hand_push_of_code();
    w.here_heads = vec!["item".into(), "item".into(), "later".into()];
    assert_eq!(shipkit::hand_push(&mut w), 0);
    assert_eq!(w.ci_calls, ["item"]);
    assert_eq!(w.hand_pushed, ["item"]);
    assert_eq!(w.said, ["  pushed item to main"]);
}

#[test]
fn a_hand_push_whose_folder_gained_a_commit_since_the_check_pushes_nothing_when_main_moved() {
    let mut w = hand_push_whose_main_moves_while_it_waits();
    w.here_heads = ["item", "item", "0123456789"].map(String::from).to_vec();
    assert_eq!(shipkit::hand_push(&mut w), 1);
    assert_eq!(after_enter(&w), ["fetch", "head", "leave"]);
    assert_eq!(
        w.said,
        ["  the folder has a new commit 0123456 since the check: nothing pushed, run hand-push again"]
    );
}

#[test]
fn a_hand_push_whose_folder_cannot_be_read_before_a_replay_pushes_nothing_and_names_no_commit() {
    let mut w = hand_push_whose_main_moves_while_it_waits();
    w.here_heads = ["item", "item", ""].map(String::from).to_vec();
    assert_eq!(shipkit::hand_push(&mut w), 1);
    assert_eq!(after_enter(&w), ["fetch", "head", "leave"]);
    assert_eq!(
        w.said,
        ["  git could not read the folder's commit: nothing pushed"]
    );
}

fn refused_line() -> String {
    format!("  the push to main failed: {}", shipkit::REFUSED)
}

const TRIES_AGAIN: &str = "  push failed (GitHub not reachable?): trying again every 1 min";

#[test]
fn a_hand_push_refused_because_main_moved_is_rebased_checked_and_pushed_at_once() {
    let mut w = hand_push_of_code();
    w.pushes = vec![false];
    w.ancestors = vec![true, false, false];
    w.here_heads = ["item", "item", "item", "item'"].map(String::from).to_vec();
    assert_eq!(shipkit::hand_push(&mut w), 0);
    assert_eq!(
        after_enter(&w),
        [
            "fetch",
            "hold",
            "push HEAD",
            "let go",
            "fetch",
            "head",
            "rebase",
            "head",
            "cargo quick item'",
            "cargo rest item'",
            "hold",
            "push HEAD",
            "let go",
            "leave"
        ]
    );
    assert_eq!(w.hand_pushed, ["item'"]);
    assert!(w.slept.is_empty(), "{:?}", w.slept);
    assert_eq!(
        w.said,
        [
            refused_line().as_str(),
            "  item replayed over main: item'",
            "  pushed item' to main"
        ]
    );
}

#[test]
fn a_hand_push_refused_twice_with_main_unmoved_waits_with_its_turn_let_go_then_pushes() {
    let mut w = kit();
    w.pushes = vec![false; 2];
    assert_eq!(shipkit::hand_push(&mut w), 0);
    let refused = [
        "enter",
        "fetch",
        "hold",
        "push HEAD",
        "let go",
        "fetch",
        "leave",
        "fetch",
    ];
    let landed = ["enter", "fetch", "hold", "push HEAD", "let go", "leave"];
    assert_eq!(w.steps[4..], [refused.repeat(2), landed.to_vec()].concat());
    assert_eq!(w.slept, [60, 120]);
    assert_eq!(w.hand_pushed, ["item"]);
    assert_eq!(
        w.said,
        [
            refused_line().as_str(),
            TRIES_AGAIN,
            refused_line().as_str(),
            "  pushed item to main"
        ]
    );
}

#[test]
fn a_hand_push_refused_five_times_stops_with_gits_words_and_pushes_nothing() {
    let mut w = kit();
    w.pushes = vec![false; 5];
    assert_eq!(shipkit::hand_push(&mut w), 1);
    assert_eq!(w.steps_of("push HEAD").len(), 5);
    assert_eq!(w.slept, [60, 120, 240, 480]);
    assert!(w.hand_pushed.is_empty(), "{:?}", w.hand_pushed);
    assert_eq!(w.steps.last().unwrap(), "leave");
    assert_eq!(
        w.said[w.said.len() - 2..],
        [
            refused_line(),
            "  refused 5 times: stopping, nothing pushed".to_string()
        ]
    );
}

#[test]
fn a_hand_push_whose_main_moves_again_and_again_stops_after_the_third_check() {
    let mut w = hand_push_of_code();
    w.pushes = vec![false; 4];
    w.ancestors = [vec![true], [false, false, true].repeat(3), vec![false; 2]].concat();
    w.here_heads = [
        "item", "item", "item", "item'", "item'", "item''", "item''", "item'''",
    ]
    .map(String::from)
    .to_vec();
    assert_eq!(shipkit::hand_push(&mut w), 1);
    assert_eq!(
        w.steps_of("cargo rest"),
        [
            "cargo rest item",
            "cargo rest item'",
            "cargo rest item''",
            "cargo rest item'''"
        ]
    );
    assert!(w.hand_pushed.is_empty(), "{:?}", w.hand_pushed);
    assert!(w.slept.is_empty(), "{:?}", w.slept);
    assert_eq!(
        w.said.last().unwrap(),
        "  main moved under item''' again and again: stopping (rebase by hand)"
    );
}

fn here_of(clone: &Path) -> Here {
    here_with(clone, &clone.join("dev"), Duration::from_secs(60))
}

fn here_with(clone: &Path, tools: &Path, limit: Duration) -> Here {
    let git = PathBuf::from("/usr/bin/git");
    Here {
        dir: clone.to_path_buf(),
        branch: Queue::new(tools, clone.to_path_buf(), git, limit).branch,
    }
}

fn hook_that_refuses(at: &Path, words: &str) {
    hook(at, &format!("echo '{words}' >&2\nexit 1"));
}

fn hook(at: &Path, script: &str) {
    use std::os::unix::fs::PermissionsExt;
    fs::create_dir_all(at.parent().unwrap()).unwrap();
    fs::write(at, format!("#!/bin/sh\n{script}\n")).unwrap();
    fs::set_permissions(at, fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn a_hand_push_a_remotes_hook_refuses_gives_the_hooks_words() {
    let queueworld::World { origin, clone, .. } = queueworld::ready("hand-push-remote-hook");
    hook_that_refuses(
        &origin.join("hooks/pre-receive"),
        "main is closed until noon",
    );
    queueworld::git(&clone, &["commit", "-q", "--allow-empty", "-m", "An item"]);
    let here = here_of(&clone);
    let why = here.push(&here.head()).unwrap_err().to_string();
    assert!(why.contains("main is closed until noon"), "{why}");
    assert!(why.contains("(pre-receive hook declined)"), "{why}");
    assert_eq!(why.lines().count(), 1, "{why}");
}

#[test]
fn a_hand_push_this_folders_hook_refuses_gives_the_hooks_words() {
    let queueworld::World { clone, .. } = queueworld::ready("hand-push-own-hook");
    hook_that_refuses(&clone.join(".git/hooks/pre-push"), "a name in the commit");
    queueworld::git(&clone, &["commit", "-q", "--allow-empty", "-m", "An item"]);
    let here = here_of(&clone);
    assert_eq!(
        here.push(&here.head()).unwrap_err().to_string(),
        "a name in the commit"
    );
}

#[test]
fn a_hand_push_to_a_remote_that_is_gone_gives_gits_last_fatal_line() {
    let queueworld::World {
        tmp, origin, clone, ..
    } = queueworld::ready("hand-push-no-remote");
    fs::rename(&origin, tmp.join("moved.git")).unwrap();
    let here = here_of(&clone);
    assert_eq!(
        here.push(&here.head()).unwrap_err().to_string(),
        "fatal: Could not read from remote repository."
    );
}

struct Between<'a> {
    state: PathBuf,
    slept: RefCell<Vec<u64>>,
    locked: RefCell<Vec<&'static str>>,
    happens: &'a dyn Fn(),
}

impl Clock for Between<'_> {
    fn sleep(&self, seconds: u64) {
        self.slept.borrow_mut().push(seconds);
        let held = LOCKS.into_iter().filter(|l| self.state.join(l).exists());
        self.locked.borrow_mut().extend(held);
        (self.happens)();
    }
    fn seconds(&self) -> i64 {
        0
    }
    fn tag_at(&self) -> Option<i64> {
        None
    }
    fn gate_wait(&self) -> Option<i64> {
        None
    }
}

const LOCKS: [&str; 2] = [".ship.lock", ".landing.lock"];

struct Landed {
    code: i32,
    slept: Vec<u64>,
    said: Vec<String>,
}

fn hand_pushed(world: &queueworld::World, here: &Here, happens: &dyn Fn()) -> Landed {
    queueworld::passes_dev_checks(&world.clone);
    let env = ShipEnv {
        work: Some(world.tmp.join("work")),
        home: world.tmp.join("home"),
        ..ShipEnv::default()
    };
    let real = Real::on_with(
        queueworld::queue_of(&world.clone),
        HandPush::lane(&here.head()),
        &env,
    );
    let state = world.q.tools.join("state");
    let between = Between {
        state: state.clone(),
        slept: RefCell::default(),
        locked: RefCell::default(),
        happens,
    };
    let code = HandPush::run(&between, &real, &real, here);
    assert!(between.locked.borrow().is_empty(), "{:?}", between.locked);
    for lock in LOCKS {
        assert!(!state.join(lock).exists(), "{lock} is left");
    }
    let said = real.said.borrow().clone();
    Landed {
        code,
        slept: between.slept.into_inner(),
        said,
    }
}

fn committed(dir: &Path, file: &str) -> String {
    fs::write(dir.join(file), format!("{file}\n")).unwrap();
    queueworld::git(dir, &["add", file]);
    queueworld::git(dir, &["commit", "-q", "-m", file]);
    queueworld::git(dir, &["rev-parse", "HEAD"])
}

#[test]
fn a_hand_push_with_no_answer_in_the_limit_names_it_lets_its_locks_go_and_tries_again() {
    let world = queueworld::ready("hand-push-hangs");
    let sha = committed(&world.clone, "item.md");
    let slow = world.clone.join(".git/hooks/pre-push");
    hook(&slow, "exec sleep 30");
    let here = here_with(&world.clone, &world.q.tools, Duration::from_secs(3));

    let landed = hand_pushed(&world, &here, &|| fs::remove_file(&slow).unwrap());

    assert_eq!(
        landed.said,
        [
            "  the push to main failed: fatal: no answer in 3 s".to_string(),
            TRIES_AGAIN.to_string(),
            format!("  pushed {} to main", &sha[..7])
        ]
    );
    assert_eq!((landed.code, landed.slept), (0, vec![60]));
    assert_eq!(queueworld::git(&world.origin, &["rev-parse", "main"]), sha);
}

#[test]
fn a_hand_push_whose_folder_and_main_both_moved_between_two_tries_pushes_nothing() {
    let world = queueworld::ready("hand-push-head-moved");
    committed(&world.clone, "item.md");
    let other = world.tmp.join("other");
    let at = other.to_str().unwrap();
    queueworld::git(
        &world.clone,
        &["worktree", "add", "-q", "--detach", at, "origin/main"],
    );
    let refuses = world.origin.join("hooks/pre-receive");
    hook_that_refuses(&refuses, "closed");
    let moved = RefCell::new((String::new(), String::new()));

    let landed = hand_pushed(&world, &here_of(&world.clone), &|| {
        fs::remove_file(&refuses).unwrap();
        let main = committed(&other, "other.md");
        queueworld::git(&other, &["push", "-q", "origin", "HEAD:main"]);
        *moved.borrow_mut() = (main, committed(&world.clone, "later.md"));
    });

    let (main, later) = moved.into_inner();
    assert_eq!(landed.code, 1);
    assert_eq!(
        landed.said.last().unwrap(),
        &format!(
            "  the folder has a new commit {} since the check: nothing pushed, run hand-push again",
            &later[..7]
        )
    );
    assert_eq!(queueworld::git(&world.origin, &["rev-parse", "main"]), main);
    assert_eq!(queueworld::git(&world.clone, &["rev-parse", "HEAD"]), later);
}

#[test]
fn a_hand_push_signs_in_as_the_app_and_takes_nothing_of_the_sessions_settings() {
    let queueworld::World {
        tmp, origin, clone, ..
    } = queueworld::ready("hand-push-sign-in");
    let seen = tmp.join("seen");
    hook(
        &clone.join(".git/hooks/pre-push"),
        &format!(
            "echo \"state=$PRW_STATE_DIR\" > '{0}'\ngit config --get-all credential.helper >> '{0}'",
            seen.display()
        ),
    );
    let sha = committed(&clone, "item.md");
    for (name, value) in [
        ("GIT_CONFIG_COUNT", "2"),
        ("GIT_CONFIG_KEY_0", "remote.origin.pushurl"),
        ("GIT_CONFIG_VALUE_0", "/nowhere"),
        ("GIT_CONFIG_KEY_1", "credential.helper"),
        ("GIT_CONFIG_VALUE_1", "the-sessions"),
        ("PRW_STATE_DIR", "/tmp/devchat"),
    ] {
        std::env::set_var(name, value);
    }
    let here = here_of(&clone);

    let pushed = here.push(&sha);

    for name in ["GIT_CONFIG_COUNT", "PRW_STATE_DIR"] {
        std::env::remove_var(name);
    }
    assert!(pushed.is_ok(), "{pushed:?}");
    assert_eq!(queueworld::git(&origin, &["rev-parse", "main"]), sha);
    let seen = fs::read_to_string(seen).unwrap();
    assert!(seen.starts_with("state=\n"), "{seen}");
    assert!(seen.ends_with("' git-credential\n"), "{seen}");
    assert!(!seen.contains("the-sessions"), "{seen}");
}

#[test]
fn a_hand_push_runs_cargo_in_a_folder_of_its_own() {
    let lane = HandPush::lane("0123456789abcdef");
    assert_eq!(lane.who, "a push by hand");
    assert_eq!(lane.fix, format!("hand-0123456-{}", std::process::id()));
    assert_eq!(lane.tag, "[hand] ");
}

#[test]
fn a_hand_push_whose_full_check_is_red_names_the_tests_and_pushes_nothing() {
    let mut w = hand_push_of_code();
    w.ci_checks = vec![CiOutcome::Red {
        bad: vec!["prw help::a_test".into()],
        log: "/t/ci.log".into(),
    }];
    assert_eq!(shipkit::hand_push(&mut w), 1);
    assert_eq!(
        w.steps,
        [
            "fetch",
            "head",
            "rebase",
            "head",
            "ci start",
            "cargo quick item",
            "ci finish"
        ]
    );
    assert_eq!(
        w.said,
        [
            "  item fails cargo: prw help::a_test (log: /t/ci.log)",
            "  the full check did not pass: nothing pushed · log: /t/ci.log"
        ]
    );
}

#[test]
fn a_hand_push_runs_its_quick_steps_here_while_the_cloud_checks() {
    let mut w = hand_push_of_code();
    w.ci_checks = vec![CiOutcome::Green {
        tree: "tree1".into(),
    }];
    assert_eq!(shipkit::hand_push(&mut w), 0);
    assert_eq!(w.ci_calls, ["item"]);
    assert_eq!(
        w.steps,
        [
            "fetch",
            "head",
            "rebase",
            "head",
            "ci start",
            "cargo quick item",
            "ci finish",
            "enter",
            "fetch",
            "hold",
            "push HEAD",
            "let go",
            "leave"
        ]
    );
}

#[test]
fn a_hand_push_of_a_head_that_is_green_already_runs_no_check() {
    let mut w = hand_push_of_code();
    w.cloud_checked = vec!["item".into()];
    assert_eq!(shipkit::hand_push(&mut w), 0);
    assert!(w.ci_calls.is_empty(), "{:?}", w.ci_calls);
    assert!(w.steps_of("cargo").is_empty(), "{:?}", w.steps);
}

#[test]
fn a_hand_push_of_words_only_runs_no_check() {
    let mut w = kit();
    w.changed = vec!["docs/a.md".into()];
    assert_eq!(shipkit::hand_push(&mut w), 0);
    assert!(w.ci_calls.is_empty(), "{:?}", w.ci_calls);
    assert!(w.steps_of("cargo").is_empty(), "{:?}", w.steps);
}

#[test]
fn a_rebased_hand_push_whose_old_head_was_green_and_whose_move_was_words_carries_the_green_over() {
    let mut w = hand_push_moved(&["docs/a.md"]);
    w.cloud_checked = vec!["item".into()];
    w.changed_ranges = vec![
        ("item..item'".into(), vec!["docs/a.md".into()]),
        (
            "origin/main...item'".into(),
            vec!["crates/prw/src/help.rs".into()],
        ),
    ];
    assert_eq!(shipkit::hand_push(&mut w), 0);
    assert!(w.ci_calls.is_empty(), "{:?}", w.ci_calls);
    assert!(w.steps_of("cargo").is_empty(), "{:?}", w.steps);
}

fn rebased_green_hand_push(unread: &str) -> Kit {
    let mut w = hand_push_moved(&[]);
    w.cloud_checked = vec!["item".into()];
    w.changed_ranges = vec![
        ("item..item'".into(), vec!["docs/a.md".into()]),
        (
            "origin/main...item'".into(),
            vec!["crates/prw/src/help.rs".into()],
        ),
    ];
    w.unread_ranges = vec![unread.into()];
    w
}

#[test]
fn a_rebased_hand_push_whose_own_files_git_could_not_list_carries_no_green_and_gets_every_check() {
    let mut w = rebased_green_hand_push("origin/main...item'");
    assert_eq!(shipkit::hand_push(&mut w), 0);
    assert_eq!(w.ci_calls, ["item'"]);
    assert_eq!(
        w.steps_of("cargo"),
        [EVERY_CHECK_QUICK, EVERY_CHECK_REST],
        "{:?}",
        w.steps
    );
    assert_eq!(w.steps_of("push HEAD").len(), 1);
}

#[test]
fn a_rebased_hand_push_whose_move_git_could_not_list_carries_no_green_and_checks_its_own_files() {
    let mut w = rebased_green_hand_push("item..item'");
    assert_eq!(shipkit::hand_push(&mut w), 0);
    assert_eq!(w.ci_calls, ["item'"]);
    assert_eq!(
        w.steps_of("cargo"),
        ["cargo quick item'", "cargo rest item'"],
        "{:?}",
        w.steps
    );
}

#[test]
fn the_doctors_push_of_code_with_no_green_check_checks_it_even_when_main_did_not_move() {
    let mut w = hand_push_of_code();
    assert!(shipkit::push_and_mark(&mut w, "", "app", "item"));
    assert_eq!(w.ci_calls, ["item"]);
    assert_eq!(w.steps_of("cargo"), ["cargo quick item", "cargo rest item"]);
    let steps = &w.steps;
    let at = |what: &str| steps.iter().position(|s| s == what).unwrap();
    assert!(at("cargo quick item") < at("cargo rest item"), "{steps:?}");
    assert!(at("cargo rest item") < at("hold"), "{steps:?}");
}

#[test]
fn the_doctors_push_whose_check_is_red_pushes_nothing() {
    let mut w = hand_push_of_code();
    w.ci_checks = vec![CiOutcome::Red {
        bad: vec!["prw help::a_test".into()],
        log: "/t/ci.log".into(),
    }];
    assert!(!shipkit::push_and_mark(&mut w, "", "app", "item"));
    assert!(w.steps_of("push").is_empty(), "{:?}", w.steps);
}

#[test]
fn a_replay_over_code_asks_the_full_check_of_the_moved_sha_and_a_red_names_its_tests() {
    let mut w = moved(&["crates/prw/src/help.rs"]);
    w.ci_checks = vec![CiOutcome::Red {
        bad: vec!["prw help::a_test".into()],
        log: "/t/ci.log".into(),
    }];
    let Err(Some(broke)) = shipkit::push_land(&mut w, "", "item", None) else {
        panic!("a red check must come back as Broke");
    };
    assert_eq!(
        (broke.sha.as_str(), broke.bad),
        ("item'", vec!["prw help::a_test".to_string()])
    );
    assert_eq!(w.ci_calls, ["item'"]);
    assert_eq!(w.steps_of("cargo"), ["cargo quick item'"], "{:?}", w.steps);
    assert!(w.steps_of("push").is_empty(), "{:?}", w.steps);
}

#[test]
fn a_replay_over_code_with_a_green_cloud_check_pushes_and_runs_no_cargo() {
    let mut w = moved(&["crates/prw/src/help.rs"]);
    w.ci_checks = vec![CiOutcome::Green {
        tree: "tree1".into(),
    }];
    assert_eq!(
        shipkit::push_and_note(&mut w, "tools", "item", None).as_deref(),
        Some("item'")
    );
    assert_eq!(w.ci_calls, ["item'"]);
    assert_eq!(w.steps_of("cargo"), ["cargo quick item'"], "{:?}", w.steps);
}

#[test]
fn a_replay_over_code_that_the_cloud_checked_already_asks_nothing() {
    let mut w = moved(&["crates/prw/src/help.rs"]);
    w.cloud_checked = vec!["item'".into()];
    assert_eq!(
        shipkit::push_and_note(&mut w, "tools", "item", None).as_deref(),
        Some("item'")
    );
    assert!(w.ci_calls.is_empty(), "{:?}", w.ci_calls);
    assert!(w.steps_of("cargo").is_empty(), "{:?}", w.steps);
}

#[test]
fn a_replay_over_code_with_no_cloud_runs_the_full_cargo_here_once() {
    let mut w = moved(&["crates/prw/src/help.rs"]);
    assert_eq!(
        shipkit::push_and_note(&mut w, "tools", "item", None).as_deref(),
        Some("item'")
    );
    assert_eq!(w.ci_calls, ["item'"]);
    assert_eq!(
        w.steps_of("cargo"),
        ["cargo quick item'", "cargo rest item'"]
    );
}

#[test]
fn a_hand_push_runs_the_dev_checks_again_only_when_main_moved_its_own_files() {
    let mut w = hand_push_whose_main_moves_while_it_waits();
    w.changed_ranges = vec![("item..item'".into(), vec!["docs/a.md".into()])];
    assert_eq!(shipkit::hand_push(&mut w), 0);
    assert_eq!(w.dev_runs, ["strings item"]);

    let mut w = hand_push_whose_main_moves_while_it_waits();
    w.dev_ends = vec![DevEnd::Passed, shipkit::dev_red("strings")];
    assert_eq!(shipkit::hand_push(&mut w), 1);
    assert_eq!(w.dev_runs, ["strings item", "strings item'"]);
    assert!(w.hand_pushed.is_empty(), "{:?}", w.hand_pushed);
    assert_eq!(
        w.said,
        [
            "  item replayed over main: item'",
            "  item' fails the dev checks: strings (log: /t/sessions/dev.log)",
            "  the dev check did not pass: nothing pushed · log: /t/sessions/dev.log"
        ]
    );
}

#[test]
fn a_hand_push_that_fails_the_dev_checks_starts_no_other_check() {
    let mut w = hand_push_of_code();
    w.dev_ends = vec![shipkit::dev_red("strings")];
    assert_eq!(shipkit::hand_push(&mut w), 1);
    assert!(w.steps_of("cargo").is_empty() && w.ci_calls.is_empty());
}

#[test]
fn the_doctors_push_of_a_private_word_puts_nothing_on_main() {
    let mut w = kit();
    w.dev_ends = vec![shipkit::dev_red("strings")];
    assert!(!shipkit::push_and_mark(&mut w, "", "app", "item"));
    assert_eq!(w.steps_of("push"), Vec::<&str>::new());
}

#[test]
fn a_hand_push_searches_the_commit_and_not_the_edits_beside_it() {
    let world = queueworld::ready("hand-push-private-word");
    queueworld::searches_for(&world, "zorblax");
    let note = world.clone.join("docs/note.md");
    fs::create_dir_all(note.parent().unwrap()).unwrap();
    fs::write(&note, "Zorblax pays\n").unwrap();
    queueworld::git(&world.clone, &["add", "docs"]);
    queueworld::git(&world.clone, &["commit", "-q", "-m", "A note"]);
    fs::write(&note, "Somebody pays\n").unwrap();
    let main = queueworld::git(&world.origin, &["rev-parse", "main"]);
    let here = here_of(&world.clone);
    let env = ShipEnv {
        work: Some(world.tmp.join("work")),
        home: world.tmp.join("home"),
        ..ShipEnv::default()
    };
    let real = Real::on_with(
        queueworld::queue_of(&world.clone),
        HandPush::lane(&here.head()),
        &env,
    );

    assert_eq!(HandPush::run(&real, &real, &real, &here), 1);

    assert_eq!(queueworld::git(&world.origin, &["rev-parse", "main"]), main);
    let said = real.said.borrow().join("\n");
    assert!(
        said.contains("fails the dev checks: strings (log: "),
        "{said}"
    );
    assert!(
        said.contains("  the dev check did not pass: nothing pushed · log: "),
        "{said}"
    );
    assert!(!said.to_lowercase().contains("zorblax"), "{said}");
}

#[test]
fn a_hand_push_rebases_over_an_uncommitted_edit() {
    let queueworld::World {
        tmp, origin, clone, ..
    } = queueworld::ready("hand-push-edit");
    let commit = |dir: &std::path::Path, file: &str, subject: &str| {
        fs::write(dir.join(file), format!("{subject}\n")).unwrap();
        queueworld::git(dir, &["add", "-A"]);
        queueworld::git(dir, &["commit", "-q", "-m", subject]);
    };
    let other = tmp.join("other");
    let path = other.to_str().unwrap();
    queueworld::git(
        &clone,
        &["worktree", "add", "-q", "--detach", path, "origin/main"],
    );
    commit(&other, "other.txt", "Another runner's item");
    queueworld::git(&other, &["push", "-q", "origin", "HEAD:main"]);
    let moved = queueworld::git(&other, &["rev-parse", "HEAD"]);
    commit(&clone, "item.txt", "The item by hand");
    fs::write(clone.join("item.txt"), "not committed\n").unwrap();
    queueworld::git(&clone, &["fetch", "-q"]);

    let here = here_of(&clone);
    assert!(here.rebase().is_ok());
    here.push(&here.head()).unwrap();

    assert_eq!(
        queueworld::git(&origin, &["log", "-1", "--format=%P %s", "main"]),
        format!("{moved} The item by hand")
    );
    assert_eq!(
        queueworld::git(&origin, &["show", "main:item.txt"]),
        "The item by hand"
    );
    assert_eq!(
        queueworld::git(&clone, &["status", "--porcelain", "item.txt"]),
        "M item.txt"
    );
}

#[test]
fn a_hand_push_puts_the_given_commit_on_main_not_a_later_head() {
    let queueworld::World { origin, clone, .. } = queueworld::ready("hand-push-later-head");
    let commit = |subject: &str| {
        fs::write(clone.join("item.txt"), format!("{subject}\n")).unwrap();
        queueworld::git(&clone, &["add", "-A"]);
        queueworld::git(&clone, &["commit", "-q", "-m", subject]);
        queueworld::git(&clone, &["rev-parse", "HEAD"])
    };
    let checked = commit("The commit that was checked");
    let later = commit("A commit added while the push waited");

    let here = here_of(&clone);
    here.push(&checked).unwrap();

    assert_eq!(queueworld::git(&origin, &["rev-parse", "main"]), checked);
    assert_eq!(here.head(), later);
}

#[test]
fn a_hand_push_with_no_commit_to_name_leaves_main_where_it_was() {
    let queueworld::World { origin, clone, .. } = queueworld::ready("hand-push-no-commit");
    queueworld::git(&origin, &["config", "receive.denyDeleteCurrent", "ignore"]);
    let main = queueworld::git(&origin, &["rev-parse", "main"]);

    let here = here_of(&clone);
    assert!(here.push("").is_err());

    assert_eq!(
        queueworld::git(
            &origin,
            &["for-each-ref", "--format=%(objectname)", "refs/heads/main"]
        ),
        main
    );
}

#[test]
fn a_hand_push_merges_changelog_lines_added_on_main_and_on_the_branch() {
    let queueworld::World { tmp, clone, .. } = queueworld::ready("hand-push-changelog");
    let tools = tmp.join("tools");
    fs::create_dir_all(tools.join("runner")).unwrap();
    fs::copy(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../runner/changelog.attributes"),
        tools.join("runner/changelog.attributes"),
    )
    .unwrap();
    let program = tools.join("board-window/target/release/prw-dev");
    fs::create_dir_all(program.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_prw-dev"), &program).unwrap();
    let changelog = |dir: &std::path::Path, top: &str, subject: &str| {
        let was = fs::read_to_string(dir.join("CHANGELOG.md")).unwrap_or_default();
        let text = if was.is_empty() {
            top.to_string()
        } else {
            was.replacen("## Unreleased\n\n", &format!("## Unreleased\n\n{top}"), 1)
        };
        fs::write(dir.join("CHANGELOG.md"), text).unwrap();
        queueworld::git(dir, &["add", "-A"]);
        queueworld::git(dir, &["commit", "-q", "-m", subject]);
    };
    changelog(
        &clone,
        "# Changelog\n\n## Unreleased\n\n### Older\n\n- **Fixed** Older.\n\n## 2026-12\n\n- one\n",
        "base",
    );
    queueworld::git(&clone, &["push", "-q", "origin", "HEAD:main"]);
    let other = tmp.join("other");
    queueworld::git(
        &clone,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            other.to_str().unwrap(),
            "origin/main",
        ],
    );
    let main_line = "### Main's change\n\n- **Added** Main's line.\n\n";
    changelog(&other, main_line, "Main's change");
    queueworld::git(&other, &["push", "-q", "origin", "HEAD:main"]);
    let moved = queueworld::git(&other, &["rev-parse", "HEAD"]);
    let item_line = "### The item by hand\n\n- **Added** The item's line.\n\n";
    changelog(&clone, item_line, "The item by hand");
    queueworld::git(&clone, &["fetch", "-q"]);

    let here = here_with(&clone, &tools, Duration::from_secs(60));
    assert_eq!(here.rebase(), Ok(()));

    assert_eq!(
        queueworld::git(&clone, &["log", "-1", "--format=%P %s"]),
        format!("{moved} The item by hand")
    );
    let merged = fs::read_to_string(clone.join("CHANGELOG.md")).unwrap();
    assert!(merged.contains(main_line), "{merged}");
    assert!(merged.contains(item_line), "{merged}");
    assert!(
        merged.contains("### Older\n\n- **Fixed** Older.\n\n## 2026-12\n\n- one\n"),
        "{merged}"
    );
    assert!(!merged.contains("<<<<<<<"), "{merged}");
    assert_eq!(queueworld::git(&clone, &["status", "--porcelain"]), "");
}

#[test]
fn a_second_hand_push_of_one_folder_gets_no_turn_until_the_first_ends() {
    let queueworld::World { clone, .. } = queueworld::ready("hand-push-same-folder");
    let first = here_of(&clone).turn().unwrap();

    let refused = here_of(&clone).turn().err().unwrap();
    assert_eq!(refused, NoTurn::Busy);
    assert_eq!(
        refused.to_string(),
        "another push by hand runs in this folder"
    );

    drop(first);
    assert!(here_of(&clone).turn().is_ok());
}

#[test]
fn hand_pushes_of_two_worktrees_each_get_their_turn() {
    let queueworld::World { tmp, clone, .. } = queueworld::ready("hand-push-two-worktrees");
    let other = tmp.join("other");
    let path = other.to_str().unwrap();
    queueworld::git(&clone, &["worktree", "add", "-q", "--detach", path]);

    let first = here_of(&clone).turn();
    let second = here_of(&other).turn();

    assert!(first.is_ok());
    assert!(second.is_ok());
}

#[test]
fn a_hand_push_where_git_reads_no_commit_says_so_and_leaves_no_lock() {
    let dir = std::env::temp_dir().join(format!("hand-push-unread-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();

    let refused = here_of(&dir).turn().err().unwrap();
    assert_eq!(refused, NoTurn::Unreadable(dir.clone()));
    assert_eq!(
        refused.to_string(),
        format!("git cannot read {}", dir.display())
    );
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
    assert!(!Path::new("hand-push.lock").exists());
    assert!(!Path::new("hand-push.lock.flock").exists());

    queueworld::git(&dir, &["init", "-q"]);
    assert_eq!(
        here_of(&dir).turn().err(),
        Some(NoTurn::Unreadable(dir.clone()))
    );
    assert!(!dir.join(".git/hand-push.lock").exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_turn_of_a_hand_push_leaves_the_work_tree_clean() {
    let queueworld::World { clone, .. } = queueworld::ready("hand-push-turn-clean");
    let before = queueworld::git(&clone, &["status", "--porcelain"]);

    let turn = here_of(&clone).turn();

    assert!(turn.is_ok());
    assert!(clone.join(".git/hand-push.lock").exists());
    assert_eq!(before, "");
    assert_eq!(queueworld::git(&clone, &["status", "--porcelain"]), "");
}

#[test]
fn push_land_holds_ship_lock_only_for_final_push_and_retries_if_main_moved() {
    let mut w = kit();
    w.ancestors = vec![false, true, false, false, true, true];
    w.changed = vec!["crates/prw/src/help.rs".into()];
    assert_eq!(
        shipkit::push_and_note(&mut w, "", "item", None).as_deref(),
        Some("item''")
    );
    assert_eq!(
        w.steps,
        [
            "enter",
            "fetch",
            "replay item",
            "cargo quick item'",
            "cargo rest item'",
            "hold",
            "fetch",
            "let go",
            "replay item'",
            "cargo quick item''",
            "cargo rest item''",
            "hold",
            "fetch",
            "push item''",
            "shipped item''",
            "let go",
            "leave",
        ]
    );
}

#[test]
fn a_replay_that_needs_no_check_is_not_one_of_the_three() {
    let mut w = moved(&["docs/a.md"]);
    w.ancestors = vec![false; 5];
    assert_eq!(
        shipkit::push_and_note(&mut w, "tools", "item", None).as_deref(),
        Some("item'''''")
    );
    assert_eq!(w.steps_of("replay").len(), 5);
}

#[test]
fn a_landing_whose_push_fails_lets_the_others_land_while_it_waits() {
    let mut w = kit();
    w.pushes = vec![false];
    assert_eq!(
        shipkit::push_and_note(&mut w, "", "item", None).as_deref(),
        Some("item")
    );
    assert_eq!(
        w.steps,
        [
            "enter",
            "fetch",
            "hold",
            "fetch",
            "push item",
            "let go",
            "leave",
            "fetch",
            "enter",
            "fetch",
            "hold",
            "fetch",
            "push item",
            "shipped item",
            "let go",
            "leave"
        ]
    );
}

#[test]
fn the_doctors_push_is_a_landing_too() {
    let mut w = kit();
    assert!(shipkit::push_and_mark(&mut w, "", "app", "item"));
    assert_eq!(w.steps[..2], ["enter", "fetch"]);
    assert_eq!(w.steps_of("leave").len(), 1);
}

#[test]
fn a_hand_push_with_busy_cargo_slot_skips_clippy_and_guard_while_fmt_still_runs() {
    use prw_dev::ship::cargo::{Cargo, CargoEnd, Checks, SlotWait};
    use prw_dev::ship::steps::Steps;
    use prw_dev::ship::ShipRelease;
    use std::os::unix::fs::PermissionsExt;
    let world = queueworld::ready("push-quick-skip-busy");
    let cargo_home = world.tmp.join("cargo");
    let bin = cargo_home.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let calls = world.tmp.join("calls");
    let fail_fmt = world.tmp.join("fail-fmt");
    fs::write(
        bin.join("cargo"),
        format!(
            "#!/bin/sh\necho \"$*\" >> '{}'\nif [ -f '{}' ] && [ \"$1\" = fmt ]; then exit 1; fi\n",
            calls.display(),
            fail_fmt.display()
        ),
    )
    .unwrap();
    fs::set_permissions(bin.join("cargo"), fs::Permissions::from_mode(0o755)).unwrap();
    std::env::set_var("CARGO_HOME", &cargo_home);
    std::env::set_var("HOME", world.tmp.join("home"));
    let env = ShipEnv {
        work: Some(world.tmp.join("work")),
        home: world.tmp.join("home"),
        ..ShipEnv::default()
    };
    let mut real = Real::on_with(
        queueworld::queue_of(&world.clone),
        HandPush::lane("item"),
        &env,
    );
    real.cargo = cargo_home.clone();
    fs::write(world.clone.join("Cargo.toml"), "[workspace]\n").unwrap();
    queueworld::git(&world.clone, &["add", "Cargo.toml"]);
    queueworld::git(&world.clone, &["commit", "-q", "-m", "A workspace"]);
    let sha = queueworld::git(&world.clone, &["rev-parse", "HEAD"]);
    let checks = Checks::of(&["dev/board-window/src/a.rs".to_string()]);

    let slot = Cargo::slots_in(&cargo_home)[0].clone();
    fs::create_dir_all(&slot).unwrap();
    fs::write(slot.join("pid"), format!("{}\n", std::process::id())).unwrap();
    let trace_path = world.tmp.join("trace.log");

    let (end, _) =
        tracing::subscriber::with_default(prw_core::trace::subscriber(&trace_path), || {
            real.cargo_steps(&sha, &checks, Steps::Quick, SlotWait::SkipIfBusy)
                .unwrap()
        });
    assert_eq!(end, CargoEnd::Skipped);
    let ran = fs::read_to_string(&calls).unwrap();
    assert!(
        ran.contains("fmt --manifest-path dev/board-window/Cargo.toml --check"),
        "{ran}"
    );
    assert!(
        !ran.contains("clippy") && !ran.contains("codeguard"),
        "{ran}"
    );
    let build = &sha[..7];
    assert!(
        real.said.borrow().iter().any(|line| {
            line == &format!("  {build} skips quick checks (cargo slots busy, cloud check runs)")
        }),
        "{:?}",
        real.said.borrow()
    );
    let wait_spans: Vec<String> = fs::read_to_string(&trace_path)
        .unwrap_or_default()
        .lines()
        .filter_map(prw_core::trace::Line::parse)
        .filter(|line| line.name == "wait")
        .filter_map(|line| line.fields.get("for")?.as_str().map(String::from))
        .collect();
    assert!(wait_spans.is_empty(), "{wait_spans:?}");

    fs::write(&fail_fmt, "").unwrap();
    let (end, _) = real
        .cargo_steps(&sha, &checks, Steps::Quick, SlotWait::SkipIfBusy)
        .unwrap();
    assert_eq!(end, CargoEnd::Ran(vec!["fmt".to_string()]));
    let _ = fs::remove_dir_all(&slot);
}

#[test]
fn try_take_slot_skips_immediately_under_process_pressure_without_wait_span() {
    use prw_dev::cmds::devhome::DevHome;
    use prw_dev::ship::cargo::Cargo;
    let world = queueworld::ready("push-try-slot-pressure");
    let cargo_home = world.tmp.join("cargo");
    fs::create_dir_all(&cargo_home).unwrap();
    let mut real = Real::on_with(
        queueworld::queue_of(&world.clone),
        HandPush::lane("item"),
        &ShipEnv {
            work: Some(world.tmp.join("work")),
            home: world.tmp.join("home"),
            ..ShipEnv::default()
        },
    );
    real.cargo = cargo_home.clone();
    let state = DevHome::of(&real.q.tools).join("state");
    fs::create_dir_all(&state).unwrap();
    fs::write(state.join(".process-high"), "high\n").unwrap();
    fs::write(state.join(".watchdog-up"), "").unwrap();
    let trace_path = world.tmp.join("trace.log");
    let lock = Cargo::slots_in(&cargo_home)[0].clone();
    let slot = tracing::subscriber::with_default(prw_core::trace::subscriber(&trace_path), || {
        real.try_take_slot(&lock, "cargo of item", "runs cargo of item")
    });
    assert!(slot.is_none());
    let wait_spans: Vec<String> = fs::read_to_string(&trace_path)
        .unwrap_or_default()
        .lines()
        .filter_map(prw_core::trace::Line::parse)
        .filter(|line| line.name == "wait")
        .filter_map(|line| line.fields.get("for")?.as_str().map(String::from))
        .collect();
    assert!(wait_spans.is_empty(), "{wait_spans:?}");
}

#[test]
fn a_hand_push_with_busy_cargo_slot_and_green_cloud_lands_without_waiting() {
    let mut w = hand_push_of_code();
    w.busy_slots = 1;
    w.ci_checks = vec![CiOutcome::Green {
        tree: "tree1".into(),
    }];
    assert_eq!(shipkit::hand_push(&mut w), 0);
    assert_eq!(
        w.steps,
        [
            "fetch",
            "head",
            "rebase",
            "head",
            "ci start",
            "cargo quick item",
            "ci finish",
            "enter",
            "fetch",
            "hold",
            "push HEAD",
            "let go",
            "leave"
        ]
    );
    assert_eq!(w.hand_pushed, ["item"]);
}

#[test]
fn a_hand_push_with_busy_cargo_slot_and_unavailable_cloud_falls_back_to_all_steps() {
    let mut w = hand_push_of_code();
    w.busy_slots = 1;
    w.ci_checks = vec![CiOutcome::Unavailable("off".into())];
    assert_eq!(shipkit::hand_push(&mut w), 0);
    assert_eq!(
        w.steps[4..8],
        [
            "ci start",
            "cargo quick item",
            "ci finish",
            "cargo full item"
        ]
    );
    assert_eq!(w.hand_pushed, ["item"]);
}

#[test]
fn a_hand_push_with_busy_cargo_slot_and_no_cloud_at_start_keeps_blocking_quick_and_rest() {
    let mut w = hand_push_of_code();
    w.busy_slots = 1;
    assert_eq!(shipkit::hand_push(&mut w), 0);
    assert_eq!(w.steps_of("cargo"), ["cargo quick item", "cargo rest item"]);
    assert_eq!(w.hand_pushed, ["item"]);
}

#[test]
fn a_hand_push_with_free_slots_runs_quick_and_cancels_cloud_on_red() {
    let mut w = hand_push_of_code();
    w.busy_slots = 0;
    w.ci_checks = vec![CiOutcome::Green {
        tree: "tree1".into(),
    }];
    w.cargos = vec![vec!["clippy".into()]];
    assert_eq!(shipkit::hand_push(&mut w), 1);
    assert_eq!(
        w.steps,
        [
            "fetch",
            "head",
            "rebase",
            "head",
            "ci start",
            "cargo quick item",
            "ci cancel"
        ]
    );
    assert!(w.hand_pushed.is_empty(), "{:?}", w.hand_pushed);
}

#[test]
fn a_change_to_a_dev_crate_alone_still_gets_the_guard_tests_in_the_quick_steps() {
    use prw_dev::ship::cargo::{Cargo, Checks};
    use prw_dev::ship::steps::Steps;
    use std::os::unix::fs::PermissionsExt;
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("push-dev-crate-guard-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let (cargo, calls) = (dir.join("cargo"), dir.join("calls"));
    fs::write(&cargo, "#!/bin/sh\necho \"$*\" >> \"${0%/*}/calls\"\n").unwrap();
    fs::set_permissions(&cargo, fs::Permissions::from_mode(0o755)).unwrap();
    fs::write(&calls, "").unwrap();
    let checks = Checks {
        crates: vec!["dev/cargo-slot"],
        ..Default::default()
    };
    let bad = Cargo {
        root: &dir,
        log: &dir.join("cargo.log"),
        program: &cargo,
    }
    .run_only(Steps::Quick, &checks, &mut |run| run(), &mut |_| {});
    assert!(bad.is_empty(), "{bad:?}");
    let said = fs::read_to_string(&calls).unwrap();
    assert!(
        said.lines().any(|call| call.ends_with("-p codeguard")),
        "{said}"
    );
}

#[test]
fn fully_checked_stops_before_ci_when_quick_fails() {
    let mut w = kit();
    w.ancestors = vec![false, true];
    w.changed = vec!["crates/prw/src/help.rs".into()];
    w.cargos = vec![vec!["clippy".into()]];
    w.ci_checks = vec![CiOutcome::Green {
        tree: "tree1".into(),
    }];
    let Err(Some(broke)) = shipkit::push_land(&mut w, "", "item", None) else {
        panic!("expected quick check failure");
    };
    assert_eq!(broke.bad, ["clippy"]);
    assert!(w.ci_calls.is_empty(), "{:?}", w.ci_calls);
    assert_eq!(w.steps_of("cargo"), ["cargo quick item'"]);
}

#[test]
fn quick_steps_run_touched_crates_skills_and_dev_crates_disjoint_from_rest() {
    use prw_dev::ship::cargo::{Cargo, Checks};
    use prw_dev::ship::steps::Steps;
    use std::os::unix::fs::PermissionsExt;

    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("push-quick-touched-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let (cargo, calls) = (dir.join("cargo"), dir.join("calls"));
    let meta = json!({
        "workspace_root": dir.display().to_string(),
        "packages": [
            {"name": "prw-pr", "manifest_path": dir.join("crates/features/pr/Cargo.toml").display().to_string(), "features": {}},
            {"name": "prw-ui", "manifest_path": dir.join("crates/ui/Cargo.toml").display().to_string(), "features": {}},
            {"name": "prw-window", "manifest_path": dir.join("crates/window/Cargo.toml").display().to_string(), "features": {"dev": ["dep:prw-dev"]}},
            {"name": "prw-guard", "manifest_path": dir.join("crates/features/guard/Cargo.toml").display().to_string(), "features": {}},
            {"name": "codeguard", "manifest_path": dir.join("crates/codeguard/Cargo.toml").display().to_string(), "features": {}}
        ]
    });
    fs::write(dir.join("meta.json"), meta.to_string()).unwrap();
    fs::write(
        &cargo,
        "#!/bin/sh\nif [ \"$1\" = metadata ]; then cat \"${0%/*}/meta.json\"; exit 0; fi\necho \"$*\" >> \"${0%/*}/calls\"\n",
    )
    .unwrap();
    fs::set_permissions(&cargo, fs::Permissions::from_mode(0o755)).unwrap();

    let old_cargo = std::env::var_os("CARGO");
    std::env::set_var("CARGO", &cargo);
    let run_steps = |steps: Steps, files: &[&str]| -> Vec<String> {
        fs::write(&calls, "").unwrap();
        let files: Vec<String> = files.iter().map(ToString::to_string).collect();
        let checks = Checks::of(&files);
        let bad = Cargo {
            root: &dir,
            log: &dir.join("cargo.log"),
            program: &cargo,
        }
        .run_only(steps, &checks, &mut |run| run(), &mut |_| {});
        assert!(bad.is_empty(), "{bad:?}");
        fs::read_to_string(&calls)
            .unwrap()
            .lines()
            .map(str::to_string)
            .collect()
    };

    let pr_and_ui = &["crates/features/pr/src/lib.rs", "crates/ui/src/kit.rs"];
    let quick = run_steps(Steps::Quick, pr_and_ui);
    let rest = run_steps(Steps::Rest, pr_and_ui);
    let all = run_steps(Steps::All, pr_and_ui);
    assert!(
        quick.iter().any(|c| c
            == "nextest run --no-fail-fast --no-tests=pass -p prw-pr -p prw-ui -E package(=prw-pr) | package(=prw-ui)"),
        "{quick:?}"
    );
    assert!(
        !quick.iter().any(|c| c.contains("rdeps(")),
        "quick must never run rdeps: {quick:?}"
    );
    assert!(
        !quick
            .iter()
            .any(|c| c.contains("--manifest-path dev/board-window/Cargo.toml")),
        "transitive devboard stays in rest: {quick:?}"
    );
    assert!(
        rest.iter()
            .any(|c| c.contains("--manifest-path dev/board-window/Cargo.toml")),
        "transitive devboard runs in rest: {rest:?}"
    );
    assert_eq!([quick.clone(), rest.clone()].concat(), all);
    let unique: std::collections::BTreeSet<&String> = quick.iter().chain(&rest).collect();
    assert_eq!(unique.len(), quick.len() + rest.len());

    let skills_quick = run_steps(Steps::Quick, &["skills-prw/pr-review/SKILL.md"]);
    let skills_rest = run_steps(Steps::Rest, &["skills-prw/pr-review/SKILL.md"]);
    assert!(
        skills_quick.iter().any(|c| c
            == "nextest run --no-fail-fast --no-tests=pass -p prw-guard -E package(=prw-guard)"),
        "{skills_quick:?}"
    );
    assert!(skills_rest.is_empty(), "{skills_rest:?}");

    for dev_dir in [
        "dev/board-window",
        "dev/ticketboard/crates/ticketboard",
        "dev/cargo-slot",
    ] {
        let file = format!("{dev_dir}/src/lib.rs");
        let dq = run_steps(Steps::Quick, &[&file]);
        let dr = run_steps(Steps::Rest, &[&file]);
        assert!(
            dq.iter().any(|c| c
                == &format!("nextest run --no-fail-fast --manifest-path {dev_dir}/Cargo.toml")),
            "{dev_dir}: {dq:?}"
        );
        assert!(dr.is_empty(), "{dev_dir}: {dr:?}");
    }

    let wide = run_steps(Steps::Quick, &["Cargo.lock"]);
    assert!(
        !wide.iter().any(|c| c.contains("not package(=codeguard)")),
        "wide diff must not run full workspace in quick: {wide:?}"
    );

    match old_cargo {
        Some(v) => std::env::set_var("CARGO", v),
        None => std::env::remove_var("CARGO"),
    }
}

#[test]
fn quick_touched_test_failure_blocks_ci_push_with_exact_test_name_across_shipping_train_and_own() {
    use prw_dev::ship::cargo::Checks;
    use prw_dev::ship::ownchecks::{Own, OwnReal};
    use prw_dev::ship::shipped::Shipped;
    use prw_dev::ship::train::{RedFail, TrainCheck};
    use prw_dev::ship::trainworld::TrainReal;
    use prw_dev::ship::wrong::Failing;

    let fail = "touched test: prw-pr::review a_failing_test";
    let checks = Checks::of(&["crates/features/pr/src/review.rs".to_string()]);

    let mut train_w = kit();
    train_w.cargos = vec![vec![fail.into()]];
    train_w.ci_checks = vec![CiOutcome::Green {
        tree: "tree1".into(),
    }];
    let train_red = shipkit::with_kit(&mut train_w, |c| {
        TrainReal::check_ci(c, c, c, "tip1", checks.clone(), &|| false)
    });
    assert_eq!(
        train_red,
        Ok(TrainCheck::Red {
            bad: vec![fail.into()],
            log: "/t/sessions/cargo.log".into(),
            failing: Failing::Cargo(checks.clone()),
        })
    );
    assert!(train_w.ci_calls.is_empty(), "{:?}", train_w.ci_calls);

    let mut own_w = kit();
    own_w.cargos = vec![vec![fail.into()]];
    let own_red = shipkit::with_kit(&mut own_w, |c| {
        OwnReal::quick_for_own(c, c, "car1", &checks)
    });
    assert_eq!(
        own_red,
        Err(Some(Own::Red(RedFail {
            bad: vec![fail.into()],
            log: "/t/sessions/cargo.log".into(),
            failing: Failing::Cargo(checks.clone()),
        })))
    );
    assert!(own_w.ci_calls.is_empty(), "{:?}", own_w.ci_calls);

    let mut ship_w = kit();
    ship_w.changed = vec!["crates/features/pr/src/review.rs".into()];
    ship_w.files = vec![(
        "crates/features/pr/src/review.rs".into(),
        "fn f() {}\n".into(),
    )];
    ship_w.cargos = vec![vec![fail.into()]];
    ship_w.ci_checks = vec![CiOutcome::Green {
        tree: "tree1".into(),
    }];
    assert_eq!(
        shipkit::ship(&mut ship_w, &Lane::by_hand("item"), "abc1234def", "Item"),
        Shipped::Held
    );
    assert!(ship_w.ci_calls.is_empty(), "{:?}", ship_w.ci_calls);
    assert!(
        ship_w.said.iter().any(|line| line.contains(fail)),
        "{:?}",
        ship_w.said
    );
}
