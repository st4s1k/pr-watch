use crate::queueworld;
use crate::shipkit;
use num_traits::ToPrimitive;
use prw_dev::error::Error;
use prw_dev::ship::docs::Docs;
use prw_dev::ship::freeze::Freeze;
use prw_dev::ship::lane::Lane;
use prw_dev::ship::macwait::{MacWait, POLL};
use prw_dev::ship::release::{ReleaseCut, RECUTS};
use prw_dev::ship::suite::Suite;
use prw_dev::ship::world::Real;
use shipkit::{kit, log, Kit};
use std::fs;
use std::path::Path;

const FAILED: &str = "  release v1.3.0 failed (see /t/sessions/release-v1.3.0-failed-1146.log)";

#[test]
fn next_version_is_the_minor_for_an_added_else_the_patch_and_the_kind_wins() {
    assert_eq!(
        ReleaseCut::next_version("v1.2.3", &log("**Added**\n\n- New.\n"), ""),
        "v1.3.0"
    );
    assert_eq!(
        ReleaseCut::next_version("v1.2.3", &log("**Fixed**\n\n- A bug.\n"), ""),
        "v1.2.4"
    );
    assert_eq!(
        ReleaseCut::next_version("v1.9.10", &log("**Fixed**\n"), ""),
        "v1.9.11"
    );
    assert_eq!(
        ReleaseCut::next_version("v1.2.3", &log("**Added**\n"), "patch"),
        "v1.2.4"
    );
    assert_eq!(
        ReleaseCut::next_version("v1.2.3", &log("**Fixed**\n"), "minor"),
        "v1.3.0"
    );
}

#[test]
fn next_version_is_nothing_with_no_unreleased_section_and_counts_from_zero_with_no_tag() {
    assert_eq!(
        ReleaseCut::next_version("v1.2.3", "# Changelog\n\n## v1.2.3\n\n**Added**\n", ""),
        ""
    );
    assert_eq!(ReleaseCut::next_version("v1.2.3", "", ""), "");
    assert_eq!(
        ReleaseCut::next_version("v1.2.3", "## v1.2.3\n", "minor"),
        ""
    );
    assert_eq!(
        ReleaseCut::next_version("", &log("**Added**\n"), ""),
        "v0.1.0"
    );
}

#[test]
fn a_cut_is_fetched_cut_and_said() {
    let mut w = kit();
    ReleaseCut::cut(&mut w);
    assert_eq!(w.steps, ["fetch", "suite at main0", "cut v1.3.0 at main0"]);
    assert_eq!(told(&w), ["  released v1.3.0"]);
}

#[test]
fn a_failed_cut_with_main_in_place_is_not_cut_again_and_names_the_kept_log() {
    let mut w = kit();
    w.cuts = vec![false];
    ReleaseCut::cut(&mut w);
    assert_eq!(
        w.steps,
        [
            "fetch",
            "suite at main0",
            "cut v1.3.0 at main0",
            "keep the log of v1.3.0",
            "fetch"
        ]
    );
    assert_eq!(told(&w), [FAILED]);

    let mut none = kit();
    none.changelog = "## v1.2.3\n".into();
    ReleaseCut::cut(&mut none);
    assert_eq!(none.steps, ["fetch"]);
    assert_eq!(told(&none), ["  nothing to release: CHANGELOG.md has no Unreleased section (it ships with the next release)"]);
}

#[test]
fn only_dev_and_tests_changed_so_nothing_is_cut_and_the_kind_is_dropped() {
    let mut w = kit();
    w.kind = "minor".into();
    w.shipped_files = vec![];
    ReleaseCut::cut(&mut w);
    assert_eq!(w.steps, ["fetch"]);
    assert_eq!(
        told(&w),
        ["  nothing to release: no file the app ships changed"]
    );
    assert_eq!(w.kind, "");
}

#[test]
fn a_cut_that_works_clears_the_kind_and_a_failed_one_keeps_it() {
    let mut w = kit();
    w.kind = "patch".into();
    ReleaseCut::cut(&mut w);
    assert_eq!(w.said.last().map(String::as_str), Some("  released v1.2.4"));
    assert_eq!(w.kind, "");

    let mut failed = kit();
    failed.kind = "minor".into();
    failed.cuts = vec![false];
    ReleaseCut::cut(&mut failed);
    assert_eq!(failed.kind, "minor");
}

#[test]
fn a_failed_cut_whose_tag_is_out_spends_the_kind() {
    let mut w = kit();
    w.kind = "minor".into();
    w.cuts = vec![false];
    w.tag_out = true;
    ReleaseCut::cut(&mut w);
    assert_eq!(w.kind, "");
    assert_eq!(told(&w), [FAILED]);
}

#[test]
fn main_moved_once_so_the_cut_runs_again_at_the_new_head() {
    let mut w = kit();
    w.heads = vec!["main0".into(), "main1abcdef".into()];
    w.cuts = vec![false];
    w.changelog = log("**Added**\n");
    w.changelogs = vec![("main0".into(), log("**Fixed**\n"))];
    ReleaseCut::cut(&mut w);
    assert_eq!(
        w.steps,
        [
            "fetch",
            "suite at main0",
            "cut v1.2.4 at main0",
            "keep the log of v1.2.4",
            "fetch",
            "suite at main1abcdef",
            "cut v1.3.0 at main1abcdef"
        ]
    );
    assert_eq!(
        told(&w),
        [
            "  main moved during the cut: cut again at main1ab",
            "  released v1.3.0"
        ]
    );
}

#[test]
fn main_moves_every_time_so_the_cut_runs_again_three_times_at_most() {
    let mut w = kit();
    w.heads = ["main0", "main1", "main2", "main3", "main4"]
        .map(String::from)
        .to_vec();
    w.cuts = vec![false; 4];
    ReleaseCut::cut(&mut w);
    assert_eq!(w.steps_of("cut ").len(), RECUTS + 1);
    let again = |sha: &str| format!("  main moved during the cut: cut again at {sha}");
    assert_eq!(
        told(&w),
        [
            again("main1"),
            again("main2"),
            again("main3"),
            FAILED.to_string()
        ]
    );
}

#[test]
fn a_ticket_session_waits_for_the_mac_so_no_cut_starts_and_the_hold_is_said_once() {
    let since = jiff::civil::date(2026, 10, 21)
        .at(13, 17, 0, 0)
        .to_zoned(jiff::tz::TimeZone::system())
        .unwrap()
        .timestamp()
        .as_second();
    let waits = MacWait {
        pid: 4242,
        since: since.to_f64(),
        folder: "/w/ABC-101".into(),
        key: Some("ABC-101".into()),
    };
    let mut w = kit();
    w.macs = vec![Ok(vec![waits.clone()]), Ok(vec![waits]), Ok(vec![])];
    ReleaseCut::cut(&mut w);
    assert_eq!(w.steps, ["fetch", "suite at main0", "cut v1.3.0 at main0"]);
    assert_eq!(w.slept, [POLL, POLL]);
    assert_eq!(
        told(&w),
        [
            "  holds: ABC-101 waits for the Mac since 13:17",
            "  goes on: no ticket waits",
            "  released v1.3.0"
        ]
    );

    let mut failed = kit();
    failed.macs = vec![Err("prw is not found".into())];
    ReleaseCut::cut(&mut failed);
    assert_eq!(
        told(&failed),
        [
            "  mac-waits: prw is not found: the runners go on as before",
            "  released v1.3.0"
        ]
    );
}

#[test]
fn release_again_holds_the_lock_as_release_again_and_lets_go() {
    let mut w = kit();
    ReleaseCut::again(&mut w);
    assert_eq!(
        w.steps,
        [
            "fetch",
            "suite at main0",
            "hold",
            "cut v1.3.0 at main0",
            "let go"
        ]
    );
    assert_eq!(
        w.holds,
        [(
            "release again".to_string(),
            "releases main again".to_string()
        )]
    );
}

#[test]
fn release_does_not_hold_the_lock_while_waiting_on_mac_suite_or_docs() {
    let waits = MacWait {
        pid: 4242,
        since: None,
        folder: "/w/ABC-101".into(),
        key: Some("ABC-101".into()),
    };
    let mut w = unswept();
    w.macs = vec![Ok(vec![waits]), Ok(vec![])];
    ReleaseCut::again(&mut w);
    assert_eq!(w.slept, [POLL]);
    assert_eq!(
        w.steps,
        [
            "fetch",
            "suite at main0",
            "docs sweep at main0",
            "hold",
            "cut v1.3.0 at main0",
            "let go",
        ]
    );

    let mut red = kit();
    red.suites = vec![Suite::Red {
        log: "/tmp/s.log".into(),
        failed: vec!["x".into()],
    }];
    ReleaseCut::left(&mut red);
    assert!(red.holds.is_empty(), "{:?}", red.holds);
    assert!(
        red.said.iter().any(|l| l.contains("release waits:")),
        "{:?}",
        red.said
    );
}

#[test]
fn hand_done_of_bugs_or_app_cuts_at_once_while_tools_does_not() {
    let mut bugs = kit();
    bugs.changelog = log("**Fixed**\n\n- A bug.\n");
    ReleaseCut::after_hand_done(&mut bugs, "bugs");
    assert_eq!(told(&bugs), ["  released v1.2.4"]);
    assert_eq!(
        bugs.steps,
        [
            "fetch",
            "suite at main0",
            "hold",
            "cut v1.2.4 at main0",
            "let go",
        ]
    );

    let mut held = kit();
    held.lists("bugs", Some(&["a"]), Some(&["a"]));
    ReleaseCut::after_hand_done(&mut held, "bugs");
    assert_eq!(held.holds, []);
    assert_eq!(
        told(&held),
        ["  release waits for 1 bug queued at the last release"]
    );

    let mut tools = kit();
    ReleaseCut::after_hand_done(&mut tools, "tools");
    assert!(tools.steps.is_empty() && tools.said.is_empty());
}

#[test]
fn ships_is_false_for_tests_dev_and_plugins_and_true_for_crates_bin_and_skills() {
    for path in [
        "tests/looks/a.png",
        "dev/b.ts",
        "plugins/x/y.md",
        "docs/development/architecture.md",
        "docs/development/dev-tools.md",
        "ARCHITECTURE.md",
        "WORK.md",
        "BUILDING.md",
        "DECISIONS.md",
        ".github/workflows/ci.yml",
        "unknown.txt",
    ] {
        assert!(!ReleaseCut::ships(path), "{path}");
    }
    for path in [
        "crates/prw/src/main.rs",
        "bin/release.sh",
        "skills-prw/pr-fix/SKILL.md",
        "README.md",
        "Cargo.toml",
        "dashboard/a.js",
        "changelog/v1.2.3.md",
    ] {
        assert!(ReleaseCut::ships(path), "{path}");
    }
    assert!(!ReleaseCut::ships("Cargo.toml.bak"));
}

#[test]
fn keep_failed_keeps_two_failed_logs_of_one_minute_under_two_names() {
    let sessions = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("releaselog-{}", std::process::id()))
        .join("sessions");
    let _ = fs::remove_dir_all(&sessions);
    fs::create_dir_all(&sessions).unwrap();
    let log = sessions.join("release-v1.3.0.log");
    let at = jiff::civil::date(2026, 10, 9)
        .at(11, 46, 0, 0)
        .to_zoned(jiff::tz::TimeZone::system())
        .unwrap()
        .timestamp();
    fs::write(&log, "main moved\n").unwrap();
    let kept = ReleaseCut::keep_failed(&log, at);
    assert_eq!(kept, sessions.join("release-v1.3.0-failed-1146.log"));
    fs::write(&log, "released\n").unwrap();
    assert_eq!(fs::read_to_string(&kept).unwrap(), "main moved\n");
    assert_eq!(
        ReleaseCut::keep_failed(&log, at),
        sessions.join("release-v1.3.0-failed-1146-2.log")
    );
    assert_eq!(ReleaseCut::keep_failed(&log, at), log);
}

const SCRIPT: &str = "#!/bin/sh\necho \"cut $1 on $(git rev-parse --abbrev-ref HEAD)\"\necho \"tests: $RELEASE_TESTS\"\necho \"incremental: $CARGO_INCREMENTAL lane: ${LANE-none} tools: ${PR_WATCH_TOOLS-none}\"\n[ \"$1\" != v9.9.9 ]\n";

#[test]
fn the_real_cut_runs_release_sh_in_the_release_folder_and_keeps_what_it_says() {
    use prw_dev::ship::World;
    use std::os::unix::fs::PermissionsExt;
    let queueworld::World {
        tmp,
        origin: _origin,
        clone,
        q,
    } = queueworld::world("release-cut");
    fs::create_dir_all(clone.join("bin")).unwrap();
    fs::write(clone.join("bin/release.sh"), SCRIPT).unwrap();
    fs::set_permissions(
        clone.join("bin/release.sh"),
        fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    queueworld::git(&clone, &["add", "-A"]);
    queueworld::git(&clone, &["commit", "-q", "-m", "the release script"]);
    queueworld::git(&clone, &["push", "-q", "origin", "main"]);
    let sha = queueworld::git(&clone, &["rev-parse", "HEAD"]);
    let tools = q.tools.clone();
    std::env::set_var("LANE", "bugs");
    std::env::set_var("PR_WATCH_TOOLS", &tools);
    std::env::set_var("HOME", tmp.join("home"));
    let mut w = Real::on(q, Lane::of("bugs", "", "", ""));
    w.work = tmp.join("work");
    fs::create_dir_all(&w.work).unwrap();

    w.hold("release again", "releases main again");
    assert!(w.cut("v1.3.0", &sha));
    assert_eq!(
        fs::read_to_string(tools.join("state/.ship.lock/for")).unwrap(),
        "the bug runner: release v1.3.0\n"
    );
    w.let_go();
    assert!(!tools.join("state/.ship.lock").exists());
    let said = fs::read_to_string(tools.join("sessions/release-v1.3.0.log")).unwrap();
    assert_eq!(said, format!("cut v1.3.0 on release-cut\ntests: test \"$(git rev-parse HEAD)\" = {sha}\nincremental: 0 lane: none tools: none\n"));
    assert_eq!(
        queueworld::git(&w.work.join("release"), &["rev-parse", "HEAD"]),
        sha
    );

    assert!(!w.cut("v9.9.9", &sha));
    let kept = w.keep_failed("v9.9.9");
    assert!(
        kept.contains("/sessions/release-v9.9.9-failed-") && Path::new(&kept).exists(),
        "{kept}"
    );
}

fn told(w: &Kit) -> Vec<&str> {
    w.said
        .iter()
        .map(String::as_str)
        .filter(|line| !line.starts_with("  release suite") && !line.starts_with("  suite passed"))
        .collect()
}

fn ids(list: &[&str]) -> Option<Vec<String>> {
    Some(list.iter().map(|id| id.to_string()).collect())
}

fn listed(w: &Kit, folder: &str) -> Option<Vec<String>> {
    w.freeze.get(folder).cloned()
}

#[test]
fn a_cut_waits_for_the_bugs_listed_at_the_last_release() {
    let mut w = kit();
    w.lists("bugs", Some(&["a", "b"]), Some(&["a", "c"]));
    ReleaseCut::cut(&mut w);
    assert_eq!(w.steps, ["fetch"]);
    assert_eq!(
        told(&w),
        ["  release waits for 1 bug queued at the last release"]
    );
    w.kind = "patch".into();
    ReleaseCut::cut(&mut w);
    assert_eq!(w.kind, "patch", "the kind stays kept while it waits");
}

#[test]
fn a_cut_with_its_listed_bugs_done_goes_out_and_lists_the_bugs_queued_now() {
    let mut w = kit();
    w.lists("bugs", Some(&["a"]), Some(&["c"]));
    ReleaseCut::cut(&mut w);
    assert_eq!(told(&w), ["  released v1.3.0"]);
    assert_eq!(listed(&w, "bugs"), ids(&["c"]));
}

#[test]
fn no_list_yet_takes_the_bugs_queued_now_and_holds_nothing() {
    let mut w = kit();
    w.lists("bugs", None, Some(&["a"]));
    ReleaseCut::cut(&mut w);
    assert_eq!(told(&w), ["  released v1.3.0"]);
    assert_eq!(listed(&w, "bugs"), ids(&["a"]));
}

#[test]
fn release_again_goes_past_the_list() {
    let mut w = kit();
    w.lists("bugs", Some(&["a"]), Some(&["a", "d"]));
    ReleaseCut::again(&mut w);
    assert_eq!(told(&w), ["  released v1.3.0"]);
    assert_eq!(listed(&w, "bugs"), ids(&["a", "d"]));
}

#[test]
fn bugs_held_by_a_pause_of_the_lane_do_not_hold_the_cut() {
    let mut w = kit();
    w.lists("bugs", Some(&["a", "b"]), Some(&["a", "b"]));
    w.by_hand
        .insert("bugs".into(), vec!["a".into(), "b".into()]);
    ReleaseCut::cut(&mut w);
    assert_eq!(told(&w), ["  released v1.3.0"]);
}

#[test]
fn only_the_bugs_above_the_pause_mark_hold_the_cut() {
    let mut w = kit();
    w.lists("bugs", Some(&["a", "b", "c"]), Some(&["a", "b", "c"]));
    w.by_hand
        .insert("bugs".into(), vec!["b".into(), "c".into()]);
    ReleaseCut::cut(&mut w);
    assert_eq!(
        told(&w),
        ["  release waits for 1 bug queued at the last release"]
    );
}

#[test]
fn a_gate_wait_is_no_pause_by_hand() {
    let mut w = kit();
    w.lists("bugs", Some(&["a"]), Some(&["a"]));
    w.gate = Some(600);
    ReleaseCut::cut(&mut w);
    assert_eq!(
        told(&w),
        ["  release waits for 1 bug queued at the last release"]
    );
}

#[test]
fn a_cut_does_not_wait_for_refactor_items() {
    let mut w = kit();
    w.lists("refactor", Some(&["a"]), Some(&["a", "b"]));
    w.bugs_now.insert("bugs".into(), vec!["x".into()]);
    ReleaseCut::cut(&mut w);
    assert_eq!(told(&w), ["  released v1.3.0"]);
    assert_eq!(
        listed(&w, "refactor"),
        ids(&["a"]),
        "the cut keeps no refactor list"
    );
    assert_eq!(listed(&w, "bugs"), ids(&["x"]));
}

#[test]
fn a_gate_wait_over_3_hours_releases_at_once() {
    const H3: i64 = 3 * 3600;
    let waiting = || {
        let mut w = kit();
        w.lists("bugs", Some(&["a"]), Some(&["a"]));
        w
    };
    let mut long = waiting();
    long.gate = Some(H3 + 60);
    ReleaseCut::cut(&mut long);
    assert_eq!(
        told(&long),
        [
            "  release goes out: the usage gate holds the builds for over 3 hours",
            "  released v1.3.0"
        ]
    );

    let mut short = waiting();
    (short.gate, short.seconds, short.tag_at) = (Some(600), 10 * H3, 10 * H3 - 2 * 3600);
    ReleaseCut::cut(&mut short);
    assert_eq!(
        told(&short),
        ["  release waits for 1 bug queued at the last release"]
    );

    let mut old = waiting();
    (old.gate, old.seconds, old.tag_at) = (Some(600), 10 * H3, 10 * H3 - H3);
    ReleaseCut::cut(&mut old);
    assert_eq!(told(&old), ["  release goes out: the usage gate holds the builds and the last release is 3 hours old", "  released v1.3.0"]);
}

#[test]
fn a_release_ignores_a_blocked_item_and_waits_only_for_buildable_ones() {
    let mut w = kit();
    w.lists("bugs", Some(&["a", "r"]), Some(&["a", "r"]));
    w.blocked.insert("bugs".into(), vec!["r".into()]);
    assert_eq!(
        Freeze::hold(&mut w, false),
        Some("  release waits for 1 bug queued at the last release".into())
    );
}

#[test]
fn a_release_goes_out_when_only_blocked_items_are_left() {
    let mut w = kit();
    w.lists("bugs", Some(&["r"]), Some(&["r"]));
    w.blocked.insert("bugs".into(), vec!["r".into()]);
    assert_eq!(Freeze::hold(&mut w, false), None);
    ReleaseCut::cut(&mut w);
    assert_eq!(told(&w), ["  released v1.3.0"]);
}

#[test]
fn reset_leaves_out_a_blocked_item_so_it_waits_for_the_next_release() {
    let mut w = kit();
    w.lists("bugs", None, Some(&["r"]));
    w.blocked.insert("bugs".into(), vec!["r".into()]);
    Freeze::reset(&mut w);
    assert_eq!(listed(&w, "bugs"), Some(vec![]));
    w.blocked.clear();
    assert_eq!(Freeze::hold(&mut w, false), None);
}

#[test]
fn the_gate_wait_is_read_from_the_gates_file() {
    use jiff::civil::date;
    use jiff::tz::TimeZone;
    use prw_dev::ship::freeze::Freeze;
    use serde_json::json;
    let now = date(2026, 11, 13)
        .at(11, 0, 0, 0)
        .to_zoned(TimeZone::system())
        .unwrap();
    let file = |goes_on: &str| json!({"since": "2026-11-13T09:50:00", "week_reset": "2026-11-16T07:00:00", "goes_on": goes_on, "next_look": "2026-11-13T11:01:00"});
    assert_eq!(
        Freeze::gate_wait_in(Some(&file("2026-11-13T14:01:00")), &now),
        Some(3 * 3600 + 60)
    );
    assert_eq!(
        Freeze::gate_wait_in(Some(&file("")), &now),
        Some(0),
        "no time: 0"
    );
    assert_eq!(Freeze::gate_wait_in(None, &now), None, "no file, no hold");
    let stale = json!({"week_reset": "2026-11-16T07:00:00", "goes_on": "", "next_look": "2026-11-13T10:50:00"});
    assert_eq!(
        Freeze::gate_wait_in(Some(&stale), &now),
        None,
        "nobody looked again: not known to hold"
    );
}

fn red(test: &str) -> Suite {
    Suite::Red {
        log: "/t/sessions/suite-main0.log".into(),
        failed: vec![format!("FAIL {test}: assertion failed")],
    }
}

#[test]
fn bugs_above_the_mark_hold_the_chain_and_no_suite_runs() {
    let mut w = kit();
    w.lists("bugs", Some(&["a"]), Some(&["a"]));
    ReleaseCut::cut(&mut w);
    assert!(w.steps_of("suite").is_empty(), "{:?}", w.steps);
    assert_eq!(w.steps_of("cut "), Vec::<&str>::new());

    let mut after = kit();
    after.lists("bugs", Some(&["a"]), Some(&["b"]));
    ReleaseCut::cut(&mut after);
    assert_eq!(after.steps_of("suite"), ["suite at main0"]);
    assert_eq!(after.steps_of("cut "), ["cut v1.3.0 at main0"]);
}

#[test]
fn a_green_suite_cuts_and_the_tag_follows_its_pass_line() {
    let mut w = kit();
    ReleaseCut::cut(&mut w);
    assert_eq!(
        w.trail,
        [
            "fetch",
            "said:   release suite on main0: the full suite on main's head",
            "suite at main0",
            "said:   suite passed on main0: release goes",
            "cut v1.3.0 at main0",
            "said:   released v1.3.0",
        ]
    );
}

#[test]
fn a_red_suite_cuts_nothing_queues_its_failures_and_the_suite_runs_again_once_they_are_done() {
    let mut w = kit();
    w.suites = vec![red("prw::a::b")];
    w.adds = vec!["bug-x".into()];
    w.freeze.insert("tests".into(), vec![]);
    ReleaseCut::cut(&mut w);
    assert_eq!(w.steps_of("queue "), ["queue 1 failures of main0 in tests"]);
    assert_eq!(w.steps_of("cut "), Vec::<&str>::new());
    assert_eq!(listed(&w, "tests"), ids(&["bug-x"]));
    assert_eq!(
        w.said.last().unwrap(),
        "  release waits: the suite on main0 is red: 1 failure, queued in the tests lane"
    );

    ReleaseCut::cut(&mut w);
    assert_eq!(w.steps_of("suite").len(), 1);
    assert_eq!(
        w.said.last().unwrap(),
        "  release waits for 1 tests-lane item of the red suite"
    );

    w.bugs_now.insert("tests".into(), vec![]);
    ReleaseCut::cut(&mut w);
    assert_eq!(w.steps_of("suite").len(), 2);
    assert!(
        w.said
            .contains(&"  release suite again on main0: the full suite on main's head".to_string()),
        "{:?}",
        w.said
    );
    assert_eq!(w.steps_of("cut "), ["cut v1.3.0 at main0"]);
    assert_eq!(listed(&w, "tests"), ids(&[]));
}

#[test]
fn a_red_suite_freezes_only_its_own_failures_not_unrelated_tests_items() {
    let mut w = kit();
    w.suites = vec![red("prw::a::b")];
    w.bugs_now
        .insert("tests".into(), vec!["item-unrelated".into()]);
    w.adds = vec!["bug-x".into()];
    w.freeze.insert("tests".into(), vec![]);
    ReleaseCut::cut(&mut w);
    assert_eq!(w.steps_of("cut "), Vec::<&str>::new());
    assert_eq!(listed(&w, "tests"), ids(&["bug-x"]));

    w.bugs_now
        .insert("tests".into(), vec!["item-unrelated".into()]);
    ReleaseCut::cut(&mut w);
    assert_eq!(w.steps_of("suite").len(), 2);
    assert_eq!(w.steps_of("cut "), ["cut v1.3.0 at main0"]);

    let mut again = kit();
    again.suites = vec![red("prw::a::b")];
    again.bugs_now.insert(
        "tests".into(),
        vec!["item-unrelated".into(), "bug-x".into()],
    );
    again.matched = vec!["bug-x".into()];
    again.freeze.insert("tests".into(), vec![]);
    ReleaseCut::cut(&mut again);
    assert_eq!(again.steps_of("cut "), Vec::<&str>::new());
    assert_eq!(listed(&again, "tests"), ids(&["bug-x"]));
}

#[test]
fn failed_matches_single_and_grouped_items_but_not_unrelated_text() {
    use prw_dev::testsjob::bugs::Failed;
    assert!(Failed::matches_text(
        "prw::a::b",
        "**prw::a::b fails on main abc1234.** *(S · bug)*"
    ));
    let grouped = Failed::file_item(
        "file.rs",
        &[
            Failed {
                test: "prw::suite::case_one".into(),
                error: "err".into(),
            },
            Failed {
                test: "prw::suite::case_two".into(),
                error: "err".into(),
            },
        ],
        "main abc1234",
        "2026-11-27 18:00",
    );
    assert!(Failed::matches_text("prw::suite::case_one", &grouped.text));
    assert!(!Failed::matches_text(
        "prw::a::b",
        "**Add a property test with the proptest crate.** *(S · test)*"
    ));
}

#[test]
fn a_test_parked_after_two_fixes_holds_the_release_names_the_maintainer_and_writes_its_topic_once()
{
    let mut w = kit();
    w.freeze.insert("tests".into(), vec!["bug-x".into()]);
    w.bugs_now.insert("tests".into(), vec![]);
    let text = "**prw::a::b fails on main abc1234.** *(S · bug)*\nRetry alone: the fix made no commit; log /t/sessions/a.txt\nParked: 2026-11-13 04:00 · built alone too, its build did not finish: no result line; log /t/sessions/b.txt; the maintainer decides\n";
    w.parked.insert(
        "bug-x".into(),
        ("prw::a::b fails on main abc1234.".into(), text.into()),
    );
    ReleaseCut::cut(&mut w);
    assert!(
        w.steps_of("suite").is_empty() && w.steps_of("cut ").is_empty(),
        "{:?}",
        w.steps
    );
    assert_eq!(w.said, ["  release waits on \"prw::a::b fails on main abc1234.\", parked: the maintainer decides (dev/topics/red-prw-a-b.md)"]);
    let (name, topic) = &w.topics[0];
    assert_eq!(name, "red-prw-a-b");
    for part in [
        "State: waiting, high (prw::a::b red after two fixes). Opened: ",
        "Test: `prw::a::b`",
        "- Retry alone: the fix made no commit",
        "- Parked: 2026-11-13 04:00",
        "/t/sessions/a.txt",
        "/t/sessions/b.txt",
    ] {
        assert!(topic.contains(part), "{part}: {topic}");
    }
    let first = topic.clone();
    ReleaseCut::cut(&mut w);
    assert_eq!(w.topics.len(), 1);
    assert_eq!(w.topics[0].1, first);
}

#[test]
fn a_suite_the_mac_slept_through_cuts_nothing_and_says_why() {
    let mut w = kit();
    w.kind = "minor".into();
    w.suites = vec![Suite::Stopped("the Mac slept during it".into())];
    ReleaseCut::cut(&mut w);
    assert_eq!(w.steps_of("cut "), Vec::<&str>::new());
    assert_eq!(w.said.last().unwrap(), "  release waits: the suite on main0 did not count (the Mac slept during it); the next cut runs it again");
    assert_eq!(w.kind, "minor");
}

#[test]
fn a_suite_that_yielded_to_a_job_session_waits_for_the_mac_and_runs_again() {
    let mut w = kit();
    w.suites = vec![
        Suite::Yielded("PRJ-1 waits for the Mac".into()),
        Suite::Green,
    ];
    w.macs = vec![
        Ok(vec![]),
        Ok(vec![MacWait {
            pid: 1,
            since: None,
            folder: "/w/a".into(),
            key: Some("PRJ-1".into()),
        }]),
        Ok(vec![]),
    ];
    ReleaseCut::cut(&mut w);
    assert_eq!(w.steps_of("suite"), ["suite at main0", "suite at main0"]);
    assert_eq!(w.steps_of("cut "), ["cut v1.3.0 at main0"]);
    assert_eq!(w.slept, [POLL]);
    assert!(w.said.iter().any(|s| s
        .contains("yielded (PRJ-1 waits for the Mac): waiting for the Mac, then running again")));
    assert!(!w
        .said
        .iter()
        .any(|s| s.contains("the next cut runs it again")));

    let mut moved = kit();
    moved.heads = vec!["main0".into(), "main1".into()];
    moved.suites = vec![
        Suite::Yielded("PRJ-1 waits for the Mac".into()),
        Suite::Green,
    ];
    ReleaseCut::cut(&mut moved);
    assert_eq!(
        moved.steps_of("suite"),
        ["suite at main0", "suite at main1"]
    );
    assert_eq!(moved.steps_of("cut "), ["cut v1.3.0 at main1"]);
}

#[test]
fn a_red_suite_of_page_tests_only_releases() {
    let mut w = kit();
    w.suites = vec![red("serve::a")];
    ReleaseCut::cut(&mut w);
    assert_eq!(w.steps_of("queue ").len(), 1);

    let mut pages = kit();
    pages.suites = vec![red("test_pages::a")];
    ReleaseCut::cut(&mut pages);
    assert_eq!(pages.steps_of("queue "), Vec::<&str>::new());
    assert_eq!(pages.steps_of("cut "), ["cut v1.3.0 at main0"]);

    let mut gallery = kit();
    gallery.suites = vec![red(
        "prw::testsuite::chrome::ui_kit::the_ui_kit_renders_clean_in_every_theme",
    )];
    ReleaseCut::cut(&mut gallery);
    assert_eq!(gallery.steps_of("queue "), Vec::<&str>::new());
    assert_eq!(gallery.steps_of("cut "), ["cut v1.3.0 at main0"]);
}

#[test]
fn two_lanes_pushed_since_the_last_release_get_one_suite() {
    use prw_dev::ship::push::Push;
    let mut w = kit();
    Push::and_note(&mut w, "", "item", None);
    Push::and_note(&mut w, "bugs", "item2", None);
    assert!(
        w.steps_of("suite").is_empty() && w.steps_of("cut ").is_empty(),
        "{:?}",
        w.steps
    );
    ReleaseCut::cut(&mut w);
    assert_eq!(w.steps_of("suite"), ["suite at main0"]);
    assert_eq!(w.steps_of("cut "), ["cut v1.3.0 at main0"]);
}

#[test]
fn the_real_world_reads_a_parked_item_and_never_overwrites_a_topic() {
    use prw_dev::ship::World;
    let queueworld::World {
        tmp: _tmp,
        origin: _origin,
        clone: _clone,
        q,
    } = queueworld::ready("release-topic");
    queueworld::put(
        &q,
        "parked",
        "tests",
        "bug-x",
        "prw::a::b fails on main abc1234.",
        serde_json::json!({"parked": {"at": "2026-11-13 04:00", "why": "the build did not finish; log /t/s.txt"}}),
        false,
    );
    let tools = q.tools.clone();
    let mut w = Real::on(q, Lane::of("testfix", "", "", ""));
    let (title, text) = w.parked_text("tests", "bug-x").unwrap();
    assert_eq!(title, "prw::a::b fails on main abc1234.");
    assert!(
        text.contains("Parked: 2026-11-13 04:00 · the build did not finish; log /t/s.txt"),
        "{text}"
    );
    assert_eq!(w.parked_text("tests", "no-such"), None);
    assert!(w.write_topic("red-prw-a-b", "first\n"));
    assert!(!w.write_topic("red-prw-a-b", "second\n"));
    assert_eq!(
        fs::read_to_string(tools.join("topics/red-prw-a-b.md")).unwrap(),
        "first\n"
    );
}

#[test]
fn a_red_suite_makes_its_new_fixes_high() {
    let mut w = kit();
    w.bugs_now.insert("tests".into(), vec!["old".into()]);
    w.adds = vec!["bug-new".into()];
    w.suites = vec![Suite::Red {
        log: "/t/s.log".into(),
        failed: vec!["prw::a::b".into()],
    }];
    ReleaseCut::cut(&mut w);
    assert_eq!(w.steps_of("high "), ["high tests bug-new"], "{:?}", w.steps);
}

#[test]
fn a_red_suite_marks_none_high_when_the_lane_could_not_be_read_before() {
    let mut w = kit();
    w.bugs_now.remove("tests");
    w.adds = vec!["bug-new".into()];
    w.suites = vec![Suite::Red {
        log: "/t/s.log".into(),
        failed: vec!["prw::a::b".into()],
    }];
    ReleaseCut::cut(&mut w);
    assert!(w.steps_of("high ").is_empty(), "{:?}", w.steps);
}

#[test]
fn the_watchdogs_look_at_the_chain_writes_no_list_and_says_nothing() {
    let mut w = kit();
    w.lists("bugs", Some(&["bug-a"]), Some(&["bug-a"]));
    assert!(ReleaseCut::waits(&mut w, true).is_some());
    assert_eq!(w.said, Vec::<String>::new());
    assert_eq!(listed(&w, "bugs"), ids(&["bug-a"]));

    let mut fresh = kit();
    fresh.lists("bugs", None, Some(&["bug-a"]));
    assert_eq!(ReleaseCut::waits(&mut fresh, true), None);
    assert!(!fresh.freeze.contains_key("bugs"));

    let mut parked = kit();
    parked.freeze.insert("tests".into(), vec!["bug-x".into()]);
    parked.bugs_now.insert("tests".into(), vec![]);
    parked.parked.insert(
        "bug-x".into(),
        ("prw::a::b fails".into(), "Parked: 2026-11-13\n".into()),
    );
    assert_eq!(
        ReleaseCut::waits(&mut parked, true).as_deref(),
        Some("  release waits on \"prw::a::b fails\", parked: the maintainer decides (dev/topics/red-prw-a-b.md)")
    );
    assert_eq!(parked.said, Vec::<String>::new());
    assert_eq!(parked.topics.len(), 1);
    assert_eq!(parked.topics[0].0, "red-prw-a-b");
    assert!(ReleaseCut::waits(&mut parked, true).is_some());
    assert_eq!(parked.topics.len(), 1, "the topic is written once");
}

fn unswept() -> Kit {
    let mut w = kit();
    w.swept_at = None;
    w.seconds = 10 * 3600;
    w
}

#[test]
fn a_green_suite_and_a_clean_docs_sweep_cut_the_tag() {
    let mut w = unswept();
    ReleaseCut::cut(&mut w);
    assert_eq!(
        w.steps,
        [
            "fetch",
            "suite at main0",
            "docs sweep at main0",
            "cut v1.3.0 at main0"
        ]
    );
    assert_eq!(
        w.said[w.said.len() - 2..],
        ["  docs sweep: no drift in an app page", "  released v1.3.0"]
    );
}

#[test]
fn docs_drift_in_an_app_page_cuts_nothing_and_says_it_waits() {
    let mut w = unswept();
    w.docs = vec![Ok(vec!["docs-sweep".into()])];
    ReleaseCut::cut(&mut w);
    assert!(w.steps_of("cut ").is_empty(), "{:?}", w.steps);
    assert_eq!(
        w.said.last().unwrap(),
        "  release waits for the docs item the sweep queued"
    );
    assert_eq!(listed(&w, "app"), ids(&["docs-sweep"]));
}

#[test]
fn the_next_cut_waits_2_h_for_the_docs_item_and_goes_at_3_h() {
    let mut w = unswept();
    w.docs = vec![Ok(vec!["docs-sweep".into()])];
    w.bugs_now.insert("app".into(), vec!["docs-sweep".into()]);
    ReleaseCut::cut(&mut w);
    let began = w.swept_at.unwrap();
    w.steps.clear();
    w.seconds = began + 2 * 3600;
    ReleaseCut::cut(&mut w);
    assert_eq!(w.steps_of("suite"), Vec::<&str>::new());
    assert_eq!(
        w.said.last().unwrap(),
        "  release waits for the docs item of the release's sweep"
    );
    w.seconds = began + 3 * 3600;
    ReleaseCut::cut(&mut w);
    assert!(
        w.said
            .contains(&"  release goes out: the docs item waited 3 hours".to_string()),
        "{:?}",
        w.said
    );
    assert_eq!(w.steps_of("cut "), ["cut v1.3.0 at main0"]);
    assert!(
        w.steps_of("docs sweep").is_empty(),
        "no second sweep: {:?}",
        w.steps
    );
}

#[test]
fn the_docs_item_done_lets_the_next_cut_go() {
    let mut w = unswept();
    w.docs = vec![Ok(vec!["docs-sweep".into()])];
    w.bugs_now.insert("app".into(), vec!["docs-sweep".into()]);
    ReleaseCut::cut(&mut w);
    w.bugs_now.insert("app".into(), vec![]);
    ReleaseCut::cut(&mut w);
    assert_eq!(w.steps_of("cut "), ["cut v1.3.0 at main0"]);
    assert_eq!(w.steps_of("docs sweep").len(), 1);
}

#[test]
fn a_failed_docs_sweep_cuts_the_tag() {
    let mut w = unswept();
    w.docs = vec![Err(Error::Failed("the session did not end READY".into()))];
    ReleaseCut::cut(&mut w);
    assert!(
        w.said.contains(
            &"  docs sweep failed (the session did not end READY): release goes".to_string()
        ),
        "{:?}",
        w.said
    );
    assert_eq!(w.steps_of("cut "), ["cut v1.3.0 at main0"]);
}

#[test]
fn a_docs_sweep_with_no_source_cuts_the_tag() {
    let mut w = unswept();
    w.docs = vec![Err(Error::Waits("no source has room".into()))];
    ReleaseCut::cut(&mut w);
    assert!(
        w.said
            .contains(&"  docs sweep not run (no source has room): release goes".to_string()),
        "{:?}",
        w.said
    );
    assert!(
        !w.said.iter().any(|l| l.contains("docs sweep failed")),
        "{:?}",
        w.said
    );
    assert_eq!(w.steps_of("cut "), ["cut v1.3.0 at main0"]);
    assert_eq!(w.steps_of("docs sweep").len(), 1);
    assert!(w.slept.is_empty(), "{:?}", w.slept);
}

#[test]
fn a_paused_docs_sweep_cuts_the_tag_and_runs_no_sweep() {
    let mut w = unswept();
    w.docs_stop = Some("its Pause is on".into());
    ReleaseCut::cut(&mut w);
    assert_eq!(w.steps_of("docs sweep"), Vec::<&str>::new());
    assert!(
        w.said
            .contains(&"  docs sweep not run (its Pause is on): release goes".to_string()),
        "{:?}",
        w.said
    );
    assert_eq!(w.steps_of("cut "), ["cut v1.3.0 at main0"]);
}

#[test]
fn a_sweep_begun_after_the_newest_tag_is_not_run_again() {
    let mut w = unswept();
    w.swept_at = Some(5 * 3600);
    ReleaseCut::cut(&mut w);
    assert_eq!(w.steps_of("docs sweep"), Vec::<&str>::new());
    assert_eq!(w.steps_of("cut "), ["cut v1.3.0 at main0"]);
}

#[test]
fn a_release_clears_the_docs_list() {
    let mut w = unswept();
    w.freeze.insert("app".into(), vec!["old".into()]);
    ReleaseCut::cut(&mut w);
    assert_eq!(listed(&w, "app"), ids(&[]));
}

#[test]
fn a_run_now_during_the_wait_does_not_move_the_3_hours() {
    let mut w = unswept();
    w.docs = vec![Ok(vec!["docs-sweep".into()])];
    w.bugs_now.insert("app".into(), vec!["docs-sweep".into()]);
    ReleaseCut::cut(&mut w);
    let queued = w.docs_wait_at.unwrap();
    w.swept_at = Some(queued + 2 * 3600);
    w.seconds = queued + 3 * 3600;
    w.steps.clear();
    ReleaseCut::cut(&mut w);
    assert_eq!(w.steps_of("cut "), ["cut v1.3.0 at main0"], "{:?}", w.said);
}

fn record(json: &str) -> serde_json::Map<String, serde_json::Value> {
    serde_json::from_str::<serde_json::Value>(json)
        .unwrap()
        .as_object()
        .cloned()
        .unwrap()
}

#[test]
fn a_waiting_app_page_makes_the_cut_wait_for_its_docs_item() {
    let now = vec!["docs-sweep".to_string(), "other".to_string()];
    let r = record(r#"{"queued": [], "waiting": ["README.md"], "failed": []}"#);
    assert_eq!(Docs::app_ids(&r, now).unwrap(), ["docs-sweep"]);
}

#[test]
fn an_app_page_that_did_not_queue_is_a_failed_sweep_not_no_drift() {
    let r =
        record(r#"{"queued": [], "waiting": [], "failed": [{"page": "README.md", "why": "x"}]}"#);
    assert!(Docs::app_ids(&r, vec![]).is_err());
}

#[test]
fn no_app_page_is_no_ids_and_no_error() {
    let r = record(r#"{"queued": ["docs/development/dev-tools.md"], "waiting": [], "failed": []}"#);
    assert_eq!(
        Docs::app_ids(&r, vec!["docs-sweep".to_string()]).unwrap(),
        Vec::<String>::new()
    );
}
