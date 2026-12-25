use crate::queueworld;
use crate::shipkit;
use num_traits::ToPrimitive;
use prw_dev::ship::git::CutEnd;
use prw_dev::ship::lane::Lane;
use prw_dev::ship::macwait::{MacWait, POLL};
use prw_dev::ship::queue::Topics;
use prw_dev::ship::release::{ReleaseCut, RECUTS};
use prw_dev::ship::suite::Suite;
use prw_dev::ship::world::Real;
use prw_dev::testsjob::bugs::Found;
use shipkit::{kit, log, Kit};
use std::fs;
use std::path::Path;

const CUT_SPENT: [&str; 5] = [
    "fetch",
    "suite at main0",
    "cut v1.3.0 at main0",
    "hold",
    "let go",
];
const LOCKED_RAISE: [&str; 4] = ["hold", "read kind", "write kind", "let go"];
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
fn a_failed_cut_with_main_in_place_is_not_cut_again_and_names_the_kept_log() {
    let mut w = kit();
    w.cuts = vec![CutEnd::Failed];
    shipkit::release_cut(&mut w);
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
    shipkit::release_cut(&mut none);
    assert_eq!(none.steps, ["fetch"]);
    assert_eq!(told(&none), ["  nothing to release: CHANGELOG.md has no Unreleased section (it ships with the next release)"]);
}

#[test]
fn only_dev_and_tests_changed_so_nothing_is_cut_and_the_kind_is_dropped() {
    let mut w = kit();
    w.kind = "minor".into();
    w.shipped_files = vec![];
    shipkit::release_cut(&mut w);
    assert_eq!(w.steps, ["fetch", "hold", "let go"]);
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
    shipkit::release_cut(&mut w);
    assert_eq!(w.said.last().map(String::as_str), Some("  released v1.2.4"));
    assert_eq!(w.kind, "");

    let mut failed = kit();
    failed.kind = "minor".into();
    failed.cuts = vec![CutEnd::Failed];
    shipkit::release_cut(&mut failed);
    assert_eq!(failed.kind, "minor");
}

#[test]
fn a_failed_cut_whose_tag_is_out_spends_the_kind() {
    let mut w = kit();
    w.kind = "minor".into();
    w.cuts = vec![CutEnd::Failed];
    w.tag_out = true;
    w.origin_tags = vec!["v1.3.0".into()];
    shipkit::release_cut(&mut w);
    assert_eq!(w.kind, "");
    assert_eq!(told(&w), [FAILED]);
}

#[test]
fn main_moved_by_dev_only_cuts_new_head_with_one_suite() {
    let mut w = kit();
    w.heads = vec!["main0".into(), "main1abcdef".into()];
    w.cuts = vec![CutEnd::Failed];
    w.changed = vec!["dev/a.rs".into()];
    w.kind = "patch".into();
    shipkit::release_cut(&mut w);
    assert_eq!(w.steps_of("suite"), ["suite at main0"]);
    assert_eq!(
        w.steps,
        [
            "fetch",
            "suite at main0",
            "cut v1.2.4 at main0",
            "keep the log of v1.2.4",
            "fetch",
            "cut v1.2.4 at main1abcdef",
            "hold",
            "let go"
        ]
    );
    assert_eq!(
        told(&w),
        [
            "  main moved during the cut: cut again at main1ab",
            "  released v1.2.4"
        ]
    );
}

#[test]
fn main_moved_by_shipped_file_cuts_passed_commit_with_one_suite() {
    let mut w = kit();
    w.heads = vec!["main0".into(), "main1abcdef".into()];
    w.cuts = vec![CutEnd::Failed];
    w.changed = vec!["crates/prw/src/lib.rs".into()];
    w.kind = "patch".into();
    shipkit::release_cut(&mut w);
    assert_eq!(w.steps_of("suite"), ["suite at main0"]);
    assert_eq!(
        w.steps,
        [
            "fetch",
            "suite at main0",
            "cut v1.2.4 at main0",
            "keep the log of v1.2.4",
            "fetch",
            "cut v1.2.4 at main0 (behind)",
            "hold",
            "let go"
        ]
    );
    assert_eq!(
        told(&w),
        [
            "  main moved during the cut: cut v1.2.4 at main0",
            "  released v1.2.4"
        ]
    );
}

#[test]
fn main_moved_by_files_git_could_not_list_cuts_passed_commit() {
    let mut w = kit();
    w.heads = vec!["main0".into(), "main1abcdef".into()];
    w.cuts = vec![CutEnd::Failed];
    w.changed = vec!["dev/a.rs".into()];
    w.unread_ranges = vec!["main0..main1abcdef".into()];
    w.kind = "patch".into();
    shipkit::release_cut(&mut w);
    assert_eq!(
        w.steps_of("cut "),
        ["cut v1.2.4 at main0", "cut v1.2.4 at main0 (behind)"]
    );
    assert_eq!(
        told(&w),
        [
            "  main moved during the cut: cut v1.2.4 at main0",
            "  released v1.2.4"
        ]
    );
}

#[test]
fn main_moves_every_time_so_the_cut_runs_again_three_times_at_most() {
    let mut w = kit();
    w.heads = ["main0", "main1", "main2", "main3", "main4"]
        .map(String::from)
        .to_vec();
    w.cuts = vec![CutEnd::Failed; 4];
    shipkit::release_cut(&mut w);
    assert_eq!(w.steps_of("suite").len(), 1);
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
    shipkit::release_cut(&mut w);
    assert_eq!(w.steps, CUT_SPENT);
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
    shipkit::release_cut(&mut failed);
    assert_eq!(
        told(&failed),
        [
            "  mac-waits: prw is not found: the runners go on as before",
            "  released v1.3.0"
        ]
    );
}

#[test]
fn release_again_and_left_hold_the_lock_only_to_spend_the_kind() {
    let mut again = kit();
    shipkit::release_again(&mut again);
    assert_eq!(again.steps, CUT_SPENT);
    assert_eq!(again.holds, [spend_hold()]);

    let mut left = kit();
    shipkit::release_left(&mut left);
    assert_eq!(left.steps, CUT_SPENT);
    assert_eq!(left.holds, [spend_hold()]);
}

#[test]
fn release_does_not_hold_the_lock_while_waiting_on_mac_suite() {
    let waits = MacWait {
        pid: 4242,
        since: None,
        folder: "/w/ABC-101".into(),
        key: Some("ABC-101".into()),
    };
    let mut w = kit();
    w.macs = vec![Ok(vec![waits]), Ok(vec![])];
    shipkit::release_again(&mut w);
    assert_eq!(w.slept, [POLL]);
    assert_eq!(w.steps, CUT_SPENT);

    let mut red = kit();
    red.suites = vec![Suite::Red {
        log: "/tmp/s.log".into(),
        failed: vec!["x".into()],
        found: Found::RerunRed,
    }];
    shipkit::release_left(&mut red);
    assert!(red.holds.is_empty(), "{:?}", red.holds);
    assert!(
        red.said.iter().any(|l| l.contains("release waits:")),
        "{:?}",
        red.said
    );
}

#[test]
fn hand_done_of_bugs_or_app_keeps_the_kind_and_cuts_nothing() {
    let mut bugs = kit();
    bugs.changelog = log("**Fixed**\n\n- A bug.\n");
    shipkit::release_after_hand_done(&mut bugs, "bugs");
    assert_eq!(bugs.kind, "patch");
    assert!(bugs.said.is_empty() && bugs.cut_takes == 0);

    let mut app = kit();
    app.kind = "patch".into();
    shipkit::release_after_hand_done(&mut app, "app");
    assert_eq!(app.kind, "minor");
    assert!(app.said.is_empty() && app.cut_takes == 0);

    let mut tools = kit();
    shipkit::release_after_hand_done(&mut tools, "tools");
    assert!(tools.steps.is_empty() && tools.said.is_empty() && tools.kind.is_empty());
}

fn spend_hold() -> (String, String) {
    (
        "spend of the release size".into(),
        "spends the release size".into(),
    )
}

#[test]
fn hand_done_raises_the_kind_under_the_ship_lock() {
    let mut w = kit();
    shipkit::release_after_hand_done(&mut w, "bugs");
    assert_eq!(w.steps, ["hold", "let go"]);
    assert_eq!(w.kind_trail, LOCKED_RAISE);
    assert_eq!(
        w.holds,
        [(
            "hand done in bugs".to_string(),
            "raises the release size".to_string()
        )]
    );
    assert_eq!(w.kind, "patch");
}

#[test]
fn hand_done_reads_the_kind_a_push_left_while_it_waited_for_the_lock() {
    let mut w = kit();
    w.kind_at_hold = Some("minor".into());
    shipkit::release_after_hand_done(&mut w, "bugs");
    assert_eq!(w.kind, "minor");
    assert_eq!(w.kind_trail, LOCKED_RAISE);
}

#[test]
fn hand_done_of_a_lane_with_no_bump_takes_no_lock() {
    let mut w = kit();
    w.kind = "patch".into();
    shipkit::release_after_hand_done(&mut w, "tools");
    assert!(w.steps.is_empty() && w.holds.is_empty(), "{:?}", w.steps);
    assert_eq!(w.kind, "patch");
}

#[test]
fn a_cut_spends_the_kind_under_the_ship_lock_and_keeps_one_a_push_left() {
    let mut w = kit();
    w.kind = "patch".into();
    shipkit::release_cut(&mut w);
    assert_eq!(
        w.steps,
        [
            "fetch",
            "suite at main0",
            "cut v1.2.4 at main0",
            "hold",
            "let go"
        ]
    );
    assert_eq!(
        w.kind_trail,
        ["read kind", "hold", "read kind", "write kind", "let go"]
    );
    assert_eq!(w.kind, "");

    let mut pushed = kit();
    pushed.kind = "patch".into();
    pushed.kind_at_hold = Some("minor".into());
    shipkit::release_cut(&mut pushed);
    assert_eq!(told(&pushed), ["  released v1.2.4"]);
    assert_eq!(pushed.kind, "minor");
    assert_eq!(
        pushed.kind_trail,
        ["read kind", "hold", "read kind", "let go"]
    );
}

#[test]
fn hand_done_and_a_cut_take_the_ship_lock_through_a_stop_now() {
    let mut w = kit();
    w.stopped = Some("12:00 now".into());
    shipkit::release_after_hand_done(&mut w, "bugs");
    assert_eq!(w.kind, "patch");
    assert_eq!(w.kind_trail, LOCKED_RAISE);

    let mut cut = kit();
    cut.stopped = Some("12:00 now".into());
    cut.kind = "patch".into();
    shipkit::release_cut(&mut cut);
    assert_eq!(told(&cut), ["  released v1.2.4"]);
    assert_eq!(cut.kind, "");
}

#[test]
fn the_real_lock_past_stop_ends_during_a_stop_now_and_takes_a_dead_holders_lock() {
    use prw_dev::cmds::devhome::DevHome;
    use prw_dev::ship::held::CutLock;
    use prw_dev::ship::release::ShipRelease;
    use std::sync::mpsc;
    use std::time::Duration;

    let queueworld::World { clone, .. } = queueworld::world("real-past-stop");
    let tools = clone.join("dev");
    let state = DevHome::of(&tools).join("state");
    let lock = state.join(".ship.lock");
    fs::create_dir_all(&lock).unwrap();
    fs::write(lock.join("pid"), "999999999\n").unwrap();
    fs::write(state.join("STOPPED"), "12:00 now\n").unwrap();
    let (done, ended) = mpsc::channel();
    let held = lock.clone();
    std::thread::spawn(move || {
        let w = Real::at(&tools, "");
        w.hold_past_stop("hand done in bugs", "raises the release size");
        let mine = fs::read_to_string(held.join("pid")).unwrap_or_default();
        w.let_go();
        done.send((mine, held.exists())).unwrap();
    });
    let (mine, left) = ended.recv_timeout(Duration::from_secs(20)).unwrap();
    assert_eq!(mine.trim(), std::process::id().to_string());
    assert!(!left);
}

#[test]
fn a_cut_while_another_runs_says_since_when_and_ends_at_once() {
    let mut w = kit();
    w.cut_since = Some("19:34".into());
    w.kind = "minor".into();
    shipkit::release_cut(&mut w);
    assert!(w.steps.is_empty(), "{:?}", w.steps);
    assert_eq!(told(&w), ["  a release already runs since 19:34"]);
    assert_eq!(w.kind, "minor");
    assert!(w.holds.is_empty() && w.cut_takes == 0);

    for cut in [
        shipkit::release_decided as fn(&mut Kit),
        shipkit::release_again,
        shipkit::release_left,
    ] {
        let mut other = kit();
        other.cut_since = Some("19:34".into());
        cut(&mut other);
        assert!(other.steps.is_empty(), "{:?}", other.steps);
        assert_eq!(told(&other), ["  a release already runs since 19:34"]);
    }
}

#[test]
fn two_cuts_at_once_run_one_suite_and_one_build() {
    let mut w = kit();
    w.second_cuts = 1;
    shipkit::release_cut(&mut w);
    assert_eq!(w.steps_of("suite").len(), 1);
    assert_eq!(w.steps_of("cut ").len(), 1);
    assert_eq!(
        told(&w),
        ["  a release already runs since 19:34", "  released v1.3.0"]
    );
    assert_eq!(w.cut_held, 0);
    assert_eq!(w.cut_takes, 1);
}

#[test]
fn the_cut_lock_is_let_go_after_a_cut_a_failed_cut_and_nothing_to_release() {
    let mut done = kit();
    shipkit::release_cut(&mut done);
    assert_eq!((done.cut_takes, done.cut_held), (1, 0));

    let mut failed = kit();
    failed.cuts = vec![CutEnd::Failed];
    shipkit::release_cut(&mut failed);
    assert_eq!((failed.cut_takes, failed.cut_held), (1, 0));

    let mut nothing = kit();
    nothing.shipped_files = vec![];
    shipkit::release_cut(&mut nothing);
    assert_eq!((nothing.cut_takes, nothing.cut_held), (1, 0));

    let mut no_section = kit();
    no_section.changelog = "## v1.2.3\n".into();
    shipkit::release_cut(&mut no_section);
    assert_eq!((no_section.cut_takes, no_section.cut_held), (1, 0));

    let mut waiting = kit();
    waiting.lists("bugs", Some(&["a"]), Some(&["a"]));
    shipkit::release_cut(&mut waiting);
    assert_eq!((waiting.cut_takes, waiting.cut_held), (1, 0));
}

#[test]
fn a_kind_a_landing_kept_while_the_cut_ran_is_still_there_after_it() {
    let mut w = kit();
    w.kind = "patch".into();
    w.landing_kind = Some("minor".into());
    shipkit::release_cut(&mut w);
    assert_eq!(told(&w), ["  released v1.2.4"]);
    assert_eq!(w.kind, "minor");

    let mut failed = kit();
    failed.kind = "patch".into();
    failed.landing_kind = Some("minor".into());
    failed.origin_tags = vec!["v1.2.4".into()];
    failed.cuts = vec![CutEnd::Failed];
    shipkit::release_cut(&mut failed);
    assert_eq!(failed.kind, "minor");
}

#[test]
fn a_failed_cut_with_a_local_tag_of_a_second_cut_keeps_the_kind() {
    let mut w = kit();
    w.kind = "minor".into();
    w.cuts = vec![CutEnd::Failed];
    w.tag_out = true;
    shipkit::release_cut(&mut w);
    assert_eq!(w.kind, "minor");
    assert_eq!(told(&w), [FAILED]);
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

const SCRIPT: &str = "#!/bin/sh\necho \"cut $* on $(git rev-parse --abbrev-ref HEAD)\"\necho \"tests: $RELEASE_TESTS\"\necho \"incremental: $CARGO_INCREMENTAL lane: ${LANE-none} tools: ${PR_WATCH_TOOLS-none} lock_for: ${SHIP_LOCK_FOR-none}\"\nif [ \"$1\" = v9.9.8 ]; then echo 'STOP: found token' >&2; exit 3; fi\n[ \"$1\" != v9.9.9 ]\n";

#[test]
fn the_real_cut_runs_release_sh_in_the_release_folder_and_keeps_what_it_says() {
    use prw_dev::ship::{Git, ShipRelease};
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
    std::env::set_var("CARGO_HOME", tmp.join("cargo"));
    let mut w = Real::on(q, Lane::of("bugs", "", "", ""));
    w.work = tmp.join("work");
    w.cargo = tmp.join("cargo");
    w.release_on_github = |_| false;
    fs::create_dir_all(&w.work).unwrap();

    assert_eq!(w.cut("v1.3.0", &sha, false), CutEnd::Released);
    assert!(!tools.join("state/.ship.lock").exists());
    let said = fs::read_to_string(tools.join("sessions/release-v1.3.0.log")).unwrap();
    let rel = w.work.join("release");
    let draw = format!(
        "{} run docs-pictures {} --version v1.3.0",
        tools.join("board-window/target/release/prw-dev").display(),
        rel.display()
    );
    assert_eq!(said, format!("cut v1.3.0 --at-head on release-cut\ntests: test \"$(git rev-parse HEAD)\" = {sha} && {draw}\nincremental: 0 lane: none tools: none lock_for: the runner's release v1.3.0\n"));
    assert_eq!(queueworld::git(&rel, &["rev-parse", "HEAD"]), sha);

    fs::write(rel.join("bin/release.sh"), format!("{SCRIPT}# staged\n")).unwrap();
    queueworld::git(&rel, &["add", "-A"]);
    assert_eq!(w.cut("v1.3.1", &sha, false), CutEnd::Released);
    assert_eq!(
        queueworld::git(&rel, &["status", "--porcelain"]),
        "",
        "a cut starts clean: what a failed cut left staged is dropped"
    );

    assert_eq!(
        w.cut("v9.9.8", &sha, false),
        CutEnd::ScanStopped("STOP: found token".into())
    );

    assert_eq!(w.cut("v9.9.9", &sha, false), CutEnd::Failed);
    let kept = w.keep_failed("v9.9.9");
    assert!(
        kept.contains("/sessions/release-v9.9.9-failed-") && Path::new(&kept).exists(),
        "{kept}"
    );
}

#[test]
fn a_scan_stop_while_main_moves_is_not_cut_again_and_pauses_the_release() {
    let mut w = kit();
    w.heads = vec!["main0".into(), "main1abcdef".into()];
    w.cuts = vec![CutEnd::ScanStopped("STOP: secret in DMG".into())];
    w.changed = vec!["crates/prw/src/lib.rs".into()];
    shipkit::release_cut(&mut w);
    assert_eq!(
        w.steps,
        [
            "fetch",
            "suite at main0",
            "cut v1.3.0 at main0",
            "keep the log of v1.3.0"
        ]
    );
    assert_eq!(
        told(&w),
        [
            "  release v1.3.0 stopped by the scan of its files: STOP: secret in DMG (see /t/sessions/release-v1.3.0-failed-1146.log)"
        ]
    );
    assert_eq!(w.release_pause, Some(("STOP: secret in DMG".into(), true)));
}

#[test]
fn hand_start_on_the_stopped_commit_builds_and_lifts_only_a_scan_pause() {
    let mut scan = kit();
    scan.heads = vec!["main0".into()];
    scan.release_pause = Some(("STOP: secret in DMG".into(), true));
    shipkit::release_left(&mut scan);
    assert_eq!(scan.steps, CUT_SPENT);
    assert_eq!(told(&scan), ["  released v1.3.0"]);
    assert_eq!(scan.release_pause, None);

    let mut hand = kit();
    hand.heads = vec!["main0".into()];
    hand.release_pause = Some(("waiting for a fix".into(), false));
    shipkit::release_left(&mut hand);
    assert_eq!(told(&hand), ["  released v1.3.0"]);
    assert_eq!(
        hand.release_pause,
        Some(("waiting for a fix".into(), false))
    );
}

#[test]
fn real_scan_pause_writes_holds_and_lifts_only_scan_set_pause() {
    use prw_dev::cmds::devhome::DevHome;
    use prw_dev::control::holds::{Holds, Kind};
    use prw_dev::reader::{holds as reader_holds, Kept};
    use prw_dev::ship::release::ScanStop;
    use prw_dev::ship::world::Real;

    let queueworld::World { clone, .. } = queueworld::world("real-scan-pause");
    let tools = clone.join("dev");
    let state = DevHome::of(&tools).join("state");
    fs::create_dir_all(&tools).unwrap();
    fs::create_dir_all(&state).unwrap();
    let w = Real::at(&tools, "");

    w.scan_pause("STOP: secret in DMG").unwrap();
    let got = Holds::read(&state).unwrap();
    let pause = got.paused.get("release").expect("scan pause saved");
    assert!(pause.by_scan);
    assert_eq!(pause.why, "STOP: secret in DMG");
    assert_eq!(
        pause.value(),
        serde_json::json!({"at": pause.at, "why": "STOP: secret in DMG", "by": "scan"})
    );
    let mut kept = Kept::default();
    let shown = reader_holds::read(&mut kept, &state);
    assert!(shown.jobs.contains_key("release"));
    assert_eq!(shown.job_why("release"), "STOP: secret in DMG");

    w.lift_scan_pause();
    assert!(!Holds::read(&state).unwrap().paused.contains_key("release"));

    Holds::set(
        &state,
        Kind::Paused,
        "release",
        &serde_json::json!({"at": "2026-12-19T10:00:00", "why": "by hand"}),
    )
    .unwrap();
    assert!(!Holds::read(&state).unwrap().paused["release"].by_scan);
    w.lift_scan_pause();
    assert_eq!(
        Holds::read(&state)
            .unwrap()
            .paused
            .get("release")
            .map(|p| p.why.as_str()),
        Some("by hand")
    );

    fs::write(state.join("holds.json"), "{ cut").unwrap();
    w.lift_scan_pause();
    assert_eq!(
        fs::read_to_string(state.join("holds.json")).unwrap(),
        "{ cut"
    );
}

#[test]
fn release_sh_exits_3_on_scan_stop_and_1_on_build_failure() {
    use std::os::unix::fs::PermissionsExt;
    use std::process::Command;

    let queueworld::World {
        tmp,
        origin: _origin,
        clone,
        q: _q,
    } = queueworld::world("release-sh-scan");
    let script_src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bin/release.sh");
    fs::create_dir_all(clone.join("bin")).unwrap();
    fs::copy(&script_src, clone.join("bin/release.sh")).unwrap();
    fs::set_permissions(
        clone.join("bin/release.sh"),
        fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    fs::write(
        clone.join("CHANGELOG.md"),
        "# Changelog\n\n## Unreleased\n\n### One fix\n\n- **Fixed** A thing.\n",
    )
    .unwrap();
    queueworld::git(&clone, &["add", "-A"]);
    queueworld::git(&clone, &["commit", "-q", "-m", "setup release"]);
    queueworld::git(&clone, &["tag", "-a", "v1.0.0", "-m", "v1.0.0"]);
    queueworld::git(&clone, &["push", "-q", "origin", "main", "v1.0.0"]);
    let base = queueworld::git(&clone, &["rev-parse", "HEAD"]);

    let stub = tmp.join("stub");
    fs::create_dir_all(&stub).unwrap();
    let prw_bundle = stub.join("prw-bundle");
    let build_app = "#!/bin/sh\n\
        [ \"${FAIL_BUILD:-0}\" = 1 ] && { echo \"build failed\" >&2; exit 1; }\n\
        v=\"\" out=\"\"\n\
        while [ $# -gt 0 ]; do case \"$1\" in --version) v=$2; shift ;; --out) out=$2; shift ;; esac; shift; done\n\
        for f in PR-Watch-$v.dmg PR-Watch-$v.dmg.sha256 PR-Watch-$v.zip PR-Watch-$v.zip.sha256 \
                 PR-Watch-Plus-$v.dmg PR-Watch-Plus-$v.dmg.sha256 PR-Watch-Plus-$v.zip PR-Watch-Plus-$v.zip.sha256 \
                 pr-watch-$v pr-watch-$v.sha256 ticket-workflow-$v ticket-workflow-$v.sha256 \
                 PR-Watch-Dev-$v.dmg PR-Watch-Dev-$v.dmg.sha256 PR-Watch-Dev-$v.zip PR-Watch-Dev-$v.zip.sha256; do\n\
          echo built > \"$out/$f\"\n\
        done\n";
    fs::write(&prw_bundle, build_app).unwrap();
    fs::set_permissions(&prw_bundle, fs::Permissions::from_mode(0o755)).unwrap();
    let prw_dev = stub.join("prw-dev");
    fs::write(
        &prw_dev,
        "#!/bin/sh\n[ \"$2\" != release-build ] || exit 3\nexit 0\n",
    )
    .unwrap();
    fs::set_permissions(&prw_dev, fs::Permissions::from_mode(0o755)).unwrap();
    let cargo = stub.join("cargo");
    fs::write(&cargo, "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(&cargo, fs::Permissions::from_mode(0o755)).unwrap();
    let scan = stub.join("scan");
    fs::write(&scan, "#!/bin/sh\necho 'STOP: found token'\nexit 1\n").unwrap();
    fs::set_permissions(&scan, fs::Permissions::from_mode(0o755)).unwrap();

    let run = |extra: &[(&str, &str)]| {
        let mut cmd = Command::new("bash");
        cmd.arg("bin/release.sh")
            .arg("v1.0.1")
            .current_dir(&clone)
            .env("PRW_DEV", &prw_dev)
            .env("PRW_BUNDLE", &prw_bundle)
            .env("CARGO", &cargo)
            .env("RELEASE_TESTS", "true")
            .env("PR_WATCH_LOCAL_REMOTES_ONLY", "1")
            .env("RELEASE_SCAN", &scan)
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@example.com")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@example.com");
        for (k, v) in extra {
            cmd.env(k, v);
        }
        cmd.output().unwrap()
    };

    let scanned = run(&[]);
    assert_eq!(scanned.status.code(), Some(3), "{scanned:?}");
    let stderr = String::from_utf8_lossy(&scanned.stderr);
    assert!(stderr.contains("STOP: found token"), "{stderr}");
    assert_eq!(queueworld::git(&clone, &["rev-parse", "HEAD"]), base);
    assert_eq!(queueworld::git(&clone, &["tag", "-l", "v1.0.1"]), "");

    let failed = run(&[("FAIL_BUILD", "1")]);
    assert_eq!(failed.status.code(), Some(1), "{failed:?}");
    assert_eq!(queueworld::git(&clone, &["rev-parse", "HEAD"]), base);
    assert_eq!(queueworld::git(&clone, &["tag", "-l", "v1.0.1"]), "");
}

#[test]
fn release_sh_ignores_unpushed_local_tag_and_cleans_up_when_killed_during_build() {
    use std::os::unix::fs::PermissionsExt;
    use std::process::Command;

    let queueworld::World {
        tmp,
        origin,
        clone,
        q: _q,
    } = queueworld::world("release-sh-kill");
    let script_src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bin/release.sh");
    fs::create_dir_all(clone.join("bin")).unwrap();
    fs::copy(&script_src, clone.join("bin/release.sh")).unwrap();
    fs::set_permissions(
        clone.join("bin/release.sh"),
        fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    let build_app = "#!/bin/sh\n\
        if [ -n \"${SIGNAL_FILE:-}\" ]; then\n\
          echo $$ > \"$SIGNAL_FILE\"\n\
          sleep 30 &\n\
          wait $!\n\
          exit 1\n\
        fi\n\
        v=\"\" out=\"\"\n\
        while [ $# -gt 0 ]; do case \"$1\" in --version) v=$2; shift ;; --out) out=$2; shift ;; esac; shift; done\n\
        for f in PR-Watch-$v.dmg PR-Watch-$v.dmg.sha256 PR-Watch-$v.zip PR-Watch-$v.zip.sha256 \
                 PR-Watch-Plus-$v.dmg PR-Watch-Plus-$v.dmg.sha256 PR-Watch-Plus-$v.zip PR-Watch-Plus-$v.zip.sha256 \
                 pr-watch-$v pr-watch-$v.sha256 ticket-workflow-$v ticket-workflow-$v.sha256 \
                 PR-Watch-Dev-$v.dmg PR-Watch-Dev-$v.dmg.sha256 PR-Watch-Dev-$v.zip PR-Watch-Dev-$v.zip.sha256; do\n\
          echo built > \"$out/$f\"\n\
        done\n";
    fs::write(
        clone.join("CHANGELOG.md"),
        "# Changelog\n\n## Unreleased\n\n### One fix\n\n- **Fixed** A thing.\n",
    )
    .unwrap();
    queueworld::git(&clone, &["add", "-A"]);
    queueworld::git(&clone, &["commit", "-q", "-m", "setup release"]);
    queueworld::git(&clone, &["tag", "-a", "v1.0.0", "-m", "v1.0.0"]);
    queueworld::git(&clone, &["push", "-q", "origin", "main", "v1.0.0"]);
    let base = queueworld::git(&clone, &["rev-parse", "HEAD"]);

    let stub = tmp.join("stub");
    fs::create_dir_all(&stub).unwrap();
    let prw_bundle = stub.join("prw-bundle");
    fs::write(&prw_bundle, build_app).unwrap();
    fs::set_permissions(&prw_bundle, fs::Permissions::from_mode(0o755)).unwrap();
    let prw_dev = stub.join("prw-dev");
    fs::write(
        &prw_dev,
        "#!/bin/sh\n[ \"$2\" != release-build ] || exit 3\nexit 0\n",
    )
    .unwrap();
    fs::set_permissions(&prw_dev, fs::Permissions::from_mode(0o755)).unwrap();
    let cargo = stub.join("cargo");
    fs::write(&cargo, "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(&cargo, fs::Permissions::from_mode(0o755)).unwrap();

    let signal_file = tmp.join("build.pid");
    let mut child = Command::new("bash")
        .arg("bin/release.sh")
        .arg("v1.0.1")
        .current_dir(&clone)
        .env("PRW_DEV", &prw_dev)
        .env("PRW_BUNDLE", &prw_bundle)
        .env("CARGO", &cargo)
        .env("RELEASE_TESTS", "true")
        .env("PR_WATCH_LOCAL_REMOTES_ONLY", "1")
        .env("RELEASE_SCAN", tmp.join("no-scan"))
        .env("SIGNAL_FILE", &signal_file)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .spawn()
        .unwrap();

    let mut build_pid = String::new();
    for _ in 0..250 {
        if let Ok(text) = fs::read_to_string(&signal_file) {
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                build_pid = trimmed.to_string();
                break;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(!build_pid.is_empty(), "build-app stub never started");

    let child_pid = child.id().to_string();
    let _ = Command::new("kill")
        .args(["-TERM", &child_pid, &build_pid])
        .status();
    let killed = child.wait().unwrap();
    assert!(!killed.success(), "killed release should fail");
    assert_eq!(queueworld::git(&clone, &["rev-parse", "HEAD"]), base);
    assert_eq!(queueworld::git(&clone, &["tag", "-l", "v1.0.1"]), "");
    assert!(!clone.join("changelog/v1.0.1.md").exists());
    assert_eq!(queueworld::git(&clone, &["status", "--porcelain"]), "");

    fs::write(clone.join("stale.txt"), "stale\n").unwrap();
    queueworld::git(&clone, &["add", "stale.txt"]);
    queueworld::git(&clone, &["commit", "-q", "-m", "stale unpushed"]);
    queueworld::git(&clone, &["tag", "-a", "v1.0.1", "-m", "stale"]);
    queueworld::git(&clone, &["reset", "-q", "--hard", &base]);

    let ok = Command::new("bash")
        .arg("bin/release.sh")
        .arg("v1.0.1")
        .current_dir(&clone)
        .env("PRW_DEV", &prw_dev)
        .env("PRW_BUNDLE", &prw_bundle)
        .env("CARGO", &cargo)
        .env("RELEASE_TESTS", "true")
        .env("PR_WATCH_LOCAL_REMOTES_ONLY", "1")
        .env("RELEASE_SCAN", tmp.join("no-scan"))
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .output()
        .unwrap();
    assert!(
        ok.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&ok.stdout),
        String::from_utf8_lossy(&ok.stderr)
    );
    assert_ne!(queueworld::git(&clone, &["rev-parse", "HEAD"]), base);
    assert_eq!(queueworld::git(&origin, &["tag", "-l", "v1.0.1"]), "v1.0.1");
}

#[test]
fn cut_resumes_draft_tag_without_bumping_version_even_with_unreleased_changes() {
    let mut w = kit();
    w.tag = "v1.2.3".into();
    w.draft_tags = vec!["v1.2.3".into()];
    w.kind = "minor".into();
    shipkit::release_cut(&mut w);
    assert_eq!(w.steps, ["fetch", "resume v1.2.3"]);
    assert_eq!(w.kind, "minor");
    assert_eq!(
        told(&w),
        ["  resuming draft release v1.2.3", "  released v1.2.3"]
    );

    let mut empty = kit();
    empty.tag = "v1.2.3".into();
    empty.draft_tags = vec!["v1.2.3".into()];
    empty.shipped_files = vec![];
    empty.changelog = "## v1.2.3\n".into();
    shipkit::release_cut(&mut empty);
    assert_eq!(empty.steps, ["fetch", "resume v1.2.3"]);
    assert_eq!(
        told(&empty),
        ["  resuming draft release v1.2.3", "  released v1.2.3"]
    );
}

#[test]
fn failed_cut_with_draft_tag_keeps_freeze_and_next_cut_resumes_draft() {
    let mut w = kit();
    w.lists("bugs", Some(&["b1"]), Some(&["b2"]));
    w.cuts = vec![CutEnd::Failed];
    w.tag_out = true;
    w.origin_tags = vec!["v1.3.0".into()];
    w.draft_tags = vec!["v1.3.0".into()];
    shipkit::release_cut(&mut w);
    assert_eq!(w.tag, "v1.3.0");
    assert_eq!(w.freeze.get("bugs").cloned(), Some(vec!["b1".to_string()]));
    assert_eq!(told(&w), [FAILED]);

    w.said.clear();
    w.steps.clear();
    shipkit::release_cut(&mut w);
    assert_eq!(w.steps, ["fetch", "resume v1.3.0"]);
    assert_eq!(w.draft_tags, Vec::<String>::new());
    assert_eq!(w.freeze.get("bugs").cloned(), Some(vec!["b2".to_string()]));
    assert_eq!(
        told(&w),
        ["  resuming draft release v1.3.0", "  released v1.3.0"]
    );
}

#[test]
fn release_sh_resume_uploads_and_publishes_existing_draft_without_retagging() {
    use std::os::unix::fs::PermissionsExt;
    use std::process::Command;

    let queueworld::World {
        tmp,
        origin,
        clone,
        q: _q,
    } = queueworld::world("release-sh-resume");
    let script_src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bin/release.sh");
    fs::create_dir_all(clone.join("bin")).unwrap();
    fs::copy(&script_src, clone.join("bin/release.sh")).unwrap();
    fs::set_permissions(
        clone.join("bin/release.sh"),
        fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    let build_app = "#!/bin/sh\n\
        v=\"\" out=\"\"\n\
        while [ $# -gt 0 ]; do case \"$1\" in --version) v=$2; shift ;; --out) out=$2; shift ;; esac; shift; done\n\
        for f in PR-Watch-$v.dmg PR-Watch-$v.dmg.sha256 PR-Watch-$v.zip PR-Watch-$v.zip.sha256 \
                 PR-Watch-Plus-$v.dmg PR-Watch-Plus-$v.dmg.sha256 PR-Watch-Plus-$v.zip PR-Watch-Plus-$v.zip.sha256 \
                 pr-watch-$v pr-watch-$v.sha256 ticket-workflow-$v ticket-workflow-$v.sha256 \
                 PR-Watch-Dev-$v.dmg PR-Watch-Dev-$v.dmg.sha256 PR-Watch-Dev-$v.zip PR-Watch-Dev-$v.zip.sha256; do\n\
          echo built > \"$out/$f\"\n\
        done\n";
    fs::create_dir_all(clone.join("changelog")).unwrap();
    fs::write(
        clone.join("changelog/v1.0.0.md"),
        "## v1.0.0 · 2026-12-20\n\n### One fix\n\n- **Fixed** Draft fix.\n",
    )
    .unwrap();
    fs::write(
        clone.join("CHANGELOG.md"),
        "# Changelog\n\n## 2026-12\n\n- [v1.0.0](changelog/v1.0.0.md) · 2026-12-20 · One fix\n",
    )
    .unwrap();
    queueworld::git(&clone, &["add", "-A"]);
    queueworld::git(&clone, &["commit", "-q", "-m", "Release v1.0.0"]);
    queueworld::git(&clone, &["tag", "-a", "v1.0.0", "-m", "Release v1.0.0"]);
    queueworld::git(&clone, &["push", "-q", "origin", "main", "v1.0.0"]);
    let head = queueworld::git(&clone, &["rev-parse", "HEAD"]);

    let stub = tmp.join("stub");
    fs::create_dir_all(&stub).unwrap();
    let prw_bundle = stub.join("prw-bundle");
    fs::write(&prw_bundle, build_app).unwrap();
    fs::set_permissions(&prw_bundle, fs::Permissions::from_mode(0o755)).unwrap();
    let api_log = tmp.join("api.log");
    let prw_dev = stub.join("prw-dev");
    fs::write(
        &prw_dev,
        format!(
            "#!/bin/sh\n\
             [ \"$1 $2\" = \"run github-release\" ] || exit 2\n\
             shift 2\n\
             echo \"$*\" >> \"{}\"\n\
             if [ \"$1\" = \"view\" ]; then\n\
               echo \"${{MOCK_VIEW:-v1.0.0 draft (0 files), missing 16 files: PR-Watch-v1.0.0.dmg}}\"\n\
             fi\n\
             exit 0\n",
            api_log.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&prw_dev, fs::Permissions::from_mode(0o755)).unwrap();
    let cargo = stub.join("cargo");
    fs::write(&cargo, "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(&cargo, fs::Permissions::from_mode(0o755)).unwrap();

    let out = Command::new("bash")
        .arg("bin/release.sh")
        .args(["v1.0.0", "--resume"])
        .current_dir(&clone)
        .env("PRW_DEV", &prw_dev)
        .env("PRW_BUNDLE", &prw_bundle)
        .env("CARGO", &cargo)
        .env("PR_WATCH_LOCAL_REMOTES_ONLY", "1")
        .env("RELEASE_SCAN", tmp.join("no-scan"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(queueworld::git(&clone, &["rev-parse", "HEAD"]), head);
    assert_eq!(queueworld::git(&origin, &["tag", "-l"]), "v1.0.0");
    let calls = fs::read_to_string(&api_log).unwrap();
    assert!(calls.contains("view v1.0.0"), "{calls}");
    assert!(!calls.contains("create "), "{calls}");
    let upload_line = calls
        .lines()
        .find(|line| line.starts_with("upload v1.0.0 --clobber"))
        .unwrap_or_else(|| panic!("no upload in:\n{calls}"));
    for asset in prw_dev::cmds::githubrelease::expected_assets("v1.0.0") {
        assert!(
            upload_line.contains(&asset),
            "missing {asset} in {upload_line}"
        );
    }
    assert!(calls.contains("edit v1.0.0 --draft=false"), "{calls}");

    fs::write(&api_log, "").unwrap();
    let already = Command::new("bash")
        .arg("bin/release.sh")
        .args(["v1.0.0", "--resume"])
        .current_dir(&clone)
        .env("PRW_DEV", &prw_dev)
        .env("CARGO", &cargo)
        .env("PR_WATCH_LOCAL_REMOTES_ONLY", "1")
        .env("RELEASE_SCAN", tmp.join("no-scan"))
        .env("MOCK_VIEW", "v1.0.0 published (16 files)")
        .output()
        .unwrap();
    assert!(already.status.success());
    let calls2 = fs::read_to_string(&api_log).unwrap();
    assert!(calls2.contains("view v1.0.0"), "{calls2}");
    assert!(!calls2.contains("upload "), "{calls2}");
    assert!(!calls2.contains("edit "), "{calls2}");
}

#[test]
fn release_sh_resume_does_not_create_on_view_error_creates_on_not_found_and_respects_dry_run() {
    use std::os::unix::fs::PermissionsExt;
    use std::process::Command;

    let queueworld::World {
        tmp,
        origin: _origin,
        clone,
        q: _q,
    } = queueworld::world("release-sh-resume-err");
    let script_src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bin/release.sh");
    fs::create_dir_all(clone.join("bin")).unwrap();
    fs::copy(&script_src, clone.join("bin/release.sh")).unwrap();
    fs::set_permissions(
        clone.join("bin/release.sh"),
        fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    let build_app = "#!/bin/sh\n\
        v=\"\" out=\"\"\n\
        while [ $# -gt 0 ]; do case \"$1\" in --version) v=$2; shift ;; --out) out=$2; shift ;; esac; shift; done\n\
        for f in PR-Watch-$v.dmg PR-Watch-$v.dmg.sha256 PR-Watch-$v.zip PR-Watch-$v.zip.sha256 \
                 PR-Watch-Plus-$v.dmg PR-Watch-Plus-$v.dmg.sha256 PR-Watch-Plus-$v.zip PR-Watch-Plus-$v.zip.sha256 \
                 pr-watch-$v pr-watch-$v.sha256 ticket-workflow-$v ticket-workflow-$v.sha256 \
                 PR-Watch-Dev-$v.dmg PR-Watch-Dev-$v.dmg.sha256 PR-Watch-Dev-$v.zip PR-Watch-Dev-$v.zip.sha256; do\n\
          echo built > \"$out/$f\"\n\
        done\n";
    fs::create_dir_all(clone.join("changelog")).unwrap();
    fs::write(
        clone.join("changelog/v1.0.0.md"),
        "## v1.0.0 · 2026-12-20\n\n### One fix\n\n- **Fixed** Draft fix.\n",
    )
    .unwrap();
    fs::write(
        clone.join("CHANGELOG.md"),
        "# Changelog\n\n## 2026-12\n\n- [v1.0.0](changelog/v1.0.0.md) · 2026-12-20 · One fix\n",
    )
    .unwrap();
    queueworld::git(&clone, &["add", "-A"]);
    queueworld::git(&clone, &["commit", "-q", "-m", "Release v1.0.0"]);
    queueworld::git(&clone, &["tag", "-a", "v1.0.0", "-m", "Release v1.0.0"]);
    queueworld::git(&clone, &["push", "-q", "origin", "main", "v1.0.0"]);

    let stub = tmp.join("stub");
    fs::create_dir_all(&stub).unwrap();
    let prw_bundle = stub.join("prw-bundle");
    fs::write(&prw_bundle, build_app).unwrap();
    fs::set_permissions(&prw_bundle, fs::Permissions::from_mode(0o755)).unwrap();
    let api_log = tmp.join("api.log");
    let prw_dev = stub.join("prw-dev");
    fs::write(
        &prw_dev,
        format!(
            "#!/bin/sh\n\
             [ \"$1 $2\" = \"run github-release\" ] || exit 2\n\
             shift 2\n\
             echo \"$*\" >> \"{}\"\n\
             if [ \"$1\" = \"view\" ]; then\n\
               if [ -n \"${{MOCK_VIEW_ONCE_FILE:-}}\" ] && [ ! -e \"$MOCK_VIEW_ONCE_FILE\" ]; then\n\
                 : > \"$MOCK_VIEW_ONCE_FILE\"\n\
                 echo \"connection refused\" >&2\n\
                 exit 1\n\
               fi\n\
               if [ -n \"${{MOCK_VIEW_ERR:-}}\" ]; then\n\
                 echo \"$MOCK_VIEW_ERR\" >&2\n\
                 exit 1\n\
               fi\n\
               echo \"${{MOCK_VIEW:-v1.0.0 draft (0 files), missing 16 files: PR-Watch-v1.0.0.dmg}}\"\n\
             fi\n\
             exit 0\n",
            api_log.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&prw_dev, fs::Permissions::from_mode(0o755)).unwrap();
    let cargo = stub.join("cargo");
    fs::write(&cargo, "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(&cargo, fs::Permissions::from_mode(0o755)).unwrap();

    let run = |args: &[&str], extra: &[(&str, &str)]| {
        fs::write(&api_log, "").unwrap();
        let mut cmd = Command::new("bash");
        cmd.arg("bin/release.sh")
            .args(args)
            .current_dir(&clone)
            .env("PRW_DEV", &prw_dev)
            .env("PRW_BUNDLE", &prw_bundle)
            .env("CARGO", &cargo)
            .env("PR_WATCH_LOCAL_REMOTES_ONLY", "1")
            .env("RELEASE_WAIT", "0")
            .env("RELEASE_SCAN", tmp.join("no-scan"));
        for (k, v) in extra {
            cmd.env(k, v);
        }
        cmd.output().unwrap()
    };

    let err_502 = run(
        &["v1.0.0", "--resume"],
        &[("MOCK_VIEW_ERR", "HTTP 502"), ("RELEASE_REACH", "true")],
    );
    assert!(!err_502.status.success(), "{err_502:?}");
    let calls_502 = fs::read_to_string(&api_log).unwrap();
    assert!(calls_502.contains("view v1.0.0"), "{calls_502}");
    assert!(!calls_502.contains("create "), "{calls_502}");
    assert!(!calls_502.contains("upload "), "{calls_502}");
    assert!(!calls_502.contains("edit "), "{calls_502}");

    let once_file = tmp.join("view-once");
    let reach_file = tmp.join("reach-once");
    let reach_cmd = format!(
        "if [ ! -e '{0}' ]; then : > '{0}'; exit 1; fi",
        reach_file.display()
    );
    let retried = run(
        &["v1.0.0", "--resume"],
        &[
            ("MOCK_VIEW_ONCE_FILE", once_file.to_str().unwrap()),
            ("RELEASE_REACH", &reach_cmd),
        ],
    );
    assert!(
        retried.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&retried.stdout),
        String::from_utf8_lossy(&retried.stderr)
    );
    let calls_retried = fs::read_to_string(&api_log).unwrap();
    assert_eq!(
        calls_retried
            .lines()
            .filter(|l| l.starts_with("view v1.0.0"))
            .count(),
        2,
        "{calls_retried}"
    );
    assert!(!calls_retried.contains("create "), "{calls_retried}");
    assert!(
        calls_retried.contains("upload v1.0.0 --clobber"),
        "{calls_retried}"
    );
    assert!(
        calls_retried.contains("edit v1.0.0 --draft=false"),
        "{calls_retried}"
    );

    let created = run(
        &["v1.0.0", "--resume"],
        &[("MOCK_VIEW_ERR", "release v1.0.0 not found")],
    );
    assert!(
        created.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&created.stdout),
        String::from_utf8_lossy(&created.stderr)
    );
    let calls_created = fs::read_to_string(&api_log).unwrap();
    assert!(calls_created.contains("create v1.0.0"), "{calls_created}");
    assert!(
        calls_created.contains("upload v1.0.0 --clobber"),
        "{calls_created}"
    );
    assert!(
        calls_created.contains("edit v1.0.0 --draft=false"),
        "{calls_created}"
    );

    let dry_draft = run(&["v1.0.0", "--resume", "--dry-run"], &[]);
    assert!(dry_draft.status.success(), "{dry_draft:?}");
    let dry_draft_out = String::from_utf8_lossy(&dry_draft.stdout);
    assert!(dry_draft_out.contains("dry run"), "{dry_draft_out}");
    let calls_dry1 = fs::read_to_string(&api_log).unwrap();
    assert!(!calls_dry1.contains("create "), "{calls_dry1}");
    assert!(!calls_dry1.contains("upload "), "{calls_dry1}");
    assert!(!calls_dry1.contains("edit "), "{calls_dry1}");

    let dry_missing = run(
        &["v1.0.0", "--resume", "--dry-run"],
        &[("MOCK_VIEW_ERR", "release v1.0.0 not found")],
    );
    assert!(dry_missing.status.success(), "{dry_missing:?}");
    let dry_missing_out = String::from_utf8_lossy(&dry_missing.stdout);
    assert!(dry_missing_out.contains("dry run"), "{dry_missing_out}");
    assert!(
        dry_missing_out.contains("github-release create"),
        "{dry_missing_out}"
    );
    let calls_dry2 = fs::read_to_string(&api_log).unwrap();
    assert!(!calls_dry2.contains("create "), "{calls_dry2}");
    assert!(!calls_dry2.contains("upload "), "{calls_dry2}");
    assert!(!calls_dry2.contains("edit "), "{calls_dry2}");
}

#[test]
fn unknown_release_state_holds_cut_without_bumping_and_keeps_freeze() {
    let mut w = kit();
    w.tag = "v1.2.3".into();
    w.kind = "minor".into();
    w.lists("bugs", Some(&["b1"]), Some(&["b2"]));
    w.release_state_errors
        .insert("v1.2.3".into(), "HTTP 502".into());
    shipkit::release_cut(&mut w);
    assert_eq!(w.steps, ["fetch"]);
    assert_eq!(w.kind, "minor");
    assert_eq!(w.freeze.get("bugs").cloned(), Some(vec!["b1".to_string()]));
    assert_eq!(
        told(&w),
        ["  cannot check release v1.2.3 on GitHub: HTTP 502"]
    );

    let mut cut_fail = kit();
    cut_fail.lists("bugs", Some(&["b1"]), Some(&["b2"]));
    cut_fail.cuts = vec![CutEnd::Failed];
    cut_fail.tag_out = true;
    cut_fail.origin_tags = vec!["v1.3.0".into()];
    cut_fail
        .release_state_errors
        .insert("v1.3.0".into(), "HTTP 502".into());
    shipkit::release_cut(&mut cut_fail);
    assert_eq!(cut_fail.tag, "v1.3.0");
    assert_eq!(
        cut_fail.freeze.get("bugs").cloned(),
        Some(vec!["b1".to_string()])
    );
    assert_eq!(told(&cut_fail), [FAILED]);
}

fn told(w: &Kit) -> Vec<&str> {
    w.said
        .iter()
        .map(String::as_str)
        .filter(|line| !line.starts_with("  release suite") && !line.starts_with("  suite passed"))
        .collect()
}

fn ids(list: &[&str]) -> Vec<String> {
    list.iter().map(std::string::ToString::to_string).collect()
}

fn listed(w: &Kit, folder: &str) -> Option<Vec<String>> {
    w.freeze.get(folder).cloned()
}

#[test]
fn a_frozen_tests_item_whose_test_passes_on_main_closes_and_runs_the_suite() {
    let mut w = kit();
    w.lists("tests", Some(&["first", "second"]), Some(&["second"]));
    w.queued_items.insert(
        "second".into(),
        (
            "prw-window::profile::all fails on main 9c477b1.".into(),
            "Alone: cargo nextest run -E 'package(=prw-window) & (test(=profile::all))'".into(),
        ),
    );
    w.passing_tests.push("prw-window::profile::all".into());
    shipkit::release_cut(&mut w);
    assert!(w
        .steps
        .iter()
        .any(|s| s == "done tests prw-window::profile::all fails on main 9c477b1. main0"));
    assert!(w.steps.iter().any(|s| s == "suite at main0"));
    assert_eq!(listed(&w, "tests"), Some(Vec::<String>::new()));
    assert!(told(&w).contains(&"  released v1.3.0"));
    assert!(told(&w)
        .iter()
        .any(|line| line.ends_with(": done (prw-window::profile::all fails on main 9c477b1.)")));
}

#[test]
fn a_frozen_tests_item_the_queue_did_not_mark_done_says_so_and_frees_the_release() {
    let mut w = kit();
    w.lists("tests", Some(&["first", "second"]), Some(&["second"]));
    w.queued_items.insert(
        "second".into(),
        (
            "prw-window::profile::all fails on main 9c477b1.".into(),
            "Alone: cargo nextest run -E 'package(=prw-window) & (test(=profile::all))'".into(),
        ),
    );
    w.passing_tests.push("prw-window::profile::all".into());
    w.done_whys = vec!["the queue folder did not take it (see queue.log)".into()];
    shipkit::release_cut(&mut w);
    assert!(w
        .steps
        .iter()
        .any(|s| s == "done tests prw-window::profile::all fails on main 9c477b1. main0"));
    assert!(told(&w)
        .iter()
        .any(|line| line
            .contains("not marked done: the queue folder did not take it (see queue.log)")));
    assert!(!told(&w)
        .iter()
        .any(|line| line.ends_with(": done (prw-window::profile::all fails on main 9c477b1.)")));
    assert_eq!(listed(&w, "tests"), Some(Vec::<String>::new()));
    assert!(w.steps.iter().any(|s| s == "suite at main0"));
}

#[test]
fn a_frozen_tests_item_whose_test_still_fails_holds_the_release() {
    let mut w = kit();
    w.lists("tests", Some(&["first", "second"]), Some(&["second"]));
    w.queued_items.insert(
        "second".into(),
        (
            "prw-window::profile::all fails on main 9c477b1.".into(),
            "Alone: cargo nextest run -E 'package(=prw-window) & (test(=profile::all))'".into(),
        ),
    );
    shipkit::release_cut(&mut w);
    assert_eq!(w.steps, ["fetch"]);
    assert_eq!(
        told(&w),
        ["  release waits for 1 tests-lane item of the red suite"]
    );
}

fn local(day: i8, hour: i8, minute: i8) -> i64 {
    jiff::civil::date(2026, 12, day)
        .at(hour, minute, 0, 0)
        .to_zoned(jiff::tz::TimeZone::system())
        .unwrap()
        .timestamp()
        .as_second()
}

fn released_at_0430() -> shipkit::Kit {
    let mut w = kit();
    (w.tag_at, w.seconds) = (Some(local(22, 4, 30)), local(22, 6, 0));
    w
}

#[test]
fn a_cut_waits_for_the_bugs_listed_at_the_last_release() {
    let mut w = released_at_0430();
    w.lists("bugs", Some(&["a", "b"]), Some(&["a", "c"]));
    shipkit::release_cut(&mut w);
    assert_eq!(w.steps, ["fetch"]);
    assert_eq!(
        told(&w),
        ["  release waits for 1 bug queued at the last release, until 16:30 at the latest"]
    );
    w.kind = "patch".into();
    shipkit::release_cut(&mut w);
    assert_eq!(w.kind, "patch", "the kind stays kept while it waits");
}

#[test]
fn a_cut_with_its_listed_bugs_done_goes_out_and_lists_the_bugs_queued_now() {
    let mut w = kit();
    w.lists("bugs", Some(&["a"]), Some(&["c"]));
    shipkit::release_cut(&mut w);
    assert_eq!(told(&w), ["  released v1.3.0"]);
    assert_eq!(listed(&w, "bugs"), Some(ids(&["c"])));
}

#[test]
fn a_bugs_lane_that_could_not_be_read_holds_the_release() {
    let mut w = kit();
    w.lists("bugs", Some(&["a"]), None);
    shipkit::release_cut(&mut w);
    assert!(
        w.steps_of("suite").is_empty() && w.steps_of("cut ").is_empty(),
        "{:?}",
        w.steps
    );
    assert_eq!(
        told(&w),
        ["  release waits: the bugs lane could not be read"]
    );
    assert_eq!(listed(&w, "bugs"), Some(ids(&["a"])));

    w.gate = Some(3 * 3600 + 60);
    shipkit::release_cut(&mut w);
    assert_eq!(
        w.steps_of("cut ").len(),
        1,
        "the 3-hour rule still lets it out"
    );
}

#[test]
fn a_bugs_lane_read_and_empty_lets_the_release_go() {
    let mut w = kit();
    w.lists("bugs", Some(&["a"]), Some(&[]));
    shipkit::release_cut(&mut w);
    assert_eq!(told(&w), ["  released v1.3.0"]);
}

#[test]
fn no_list_yet_takes_the_bugs_queued_now_and_holds_nothing() {
    let mut w = kit();
    w.lists("bugs", None, Some(&["a"]));
    shipkit::release_cut(&mut w);
    assert_eq!(told(&w), ["  released v1.3.0"]);
    assert_eq!(listed(&w, "bugs"), Some(ids(&["a"])));
}

#[test]
fn release_again_goes_past_the_list() {
    let mut w = kit();
    w.lists("bugs", Some(&["a"]), Some(&["a", "d"]));
    shipkit::release_again(&mut w);
    assert_eq!(told(&w), ["  released v1.3.0"]);
    assert_eq!(listed(&w, "bugs"), Some(ids(&["a", "d"])));
}

#[test]
fn bugs_held_by_a_pause_of_the_lane_do_not_hold_the_cut() {
    let mut w = kit();
    w.lists("bugs", Some(&["a", "b"]), Some(&["a", "b"]));
    w.by_hand
        .insert("bugs".into(), vec!["a".into(), "b".into()]);
    shipkit::release_cut(&mut w);
    assert_eq!(told(&w), ["  released v1.3.0"]);
}

#[test]
fn only_the_bugs_above_the_pause_mark_hold_the_cut() {
    let mut w = released_at_0430();
    w.lists("bugs", Some(&["a", "b", "c"]), Some(&["a", "b", "c"]));
    w.by_hand
        .insert("bugs".into(), vec!["b".into(), "c".into()]);
    shipkit::release_cut(&mut w);
    assert_eq!(
        told(&w),
        ["  release waits for 1 bug queued at the last release, until 16:30 at the latest"]
    );
}

#[test]
fn a_gate_wait_is_no_pause_by_hand() {
    let mut w = released_at_0430();
    w.lists("bugs", Some(&["a"]), Some(&["a"]));
    w.gate = Some(600);
    shipkit::release_cut(&mut w);
    assert_eq!(
        told(&w),
        ["  release waits for 1 bug queued at the last release, until 07:30 at the latest"]
    );
}

#[test]
fn a_cut_does_not_wait_for_refactor_items() {
    let mut w = kit();
    w.lists("refactor", Some(&["a"]), Some(&["a", "b"]));
    w.bugs_now.insert("bugs".into(), vec!["x".into()]);
    shipkit::release_cut(&mut w);
    assert_eq!(told(&w), ["  released v1.3.0"]);
    assert_eq!(
        listed(&w, "refactor"),
        Some(ids(&["a"])),
        "the cut keeps no refactor list"
    );
    assert_eq!(listed(&w, "bugs"), Some(ids(&["x"])));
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
    shipkit::release_cut(&mut long);
    assert_eq!(
        told(&long),
        [
            "  release goes out: the usage gate holds the builds for over 3 hours",
            "  released v1.3.0"
        ]
    );

    let mut short = waiting();
    (short.gate, short.seconds, short.tag_at) =
        (Some(600), local(22, 6, 30), Some(local(22, 4, 30)));
    shipkit::release_cut(&mut short);
    assert_eq!(
        told(&short),
        ["  release waits for 1 bug queued at the last release, until 07:30 at the latest"]
    );

    let mut old = waiting();
    (old.gate, old.seconds, old.tag_at) = (Some(600), 10 * H3, Some(10 * H3 - H3));
    shipkit::release_cut(&mut old);
    assert_eq!(told(&old), ["  release goes out: the usage gate holds the builds and the last release is 3 hours old", "  released v1.3.0"]);
}

fn one_listed_bug(seconds: i64, tag_at: Option<i64>) -> shipkit::Kit {
    let mut w = kit();
    (w.seconds, w.tag_at) = (seconds, tag_at);
    w.lists("bugs", Some(&["a"]), Some(&["a", "new"]));
    w
}

#[test]
fn listed_bugs_hold_a_release_until_the_last_one_is_12_hours_old() {
    let tag = Some(local(22, 4, 30));
    let mut young = one_listed_bug(local(22, 16, 29), tag);
    shipkit::release_cut(&mut young);
    assert_eq!(
        told(&young),
        ["  release waits for 1 bug queued at the last release, until 16:30 at the latest"]
    );
    assert_eq!(listed(&young, "bugs"), Some(ids(&["a"])));

    let mut old = one_listed_bug(local(22, 16, 30), tag);
    shipkit::release_cut(&mut old);
    assert_eq!(
        told(&old),
        [
            "  release goes out: the last release is 12 hours old, 1 bug of its list is left",
            "  released v1.3.0"
        ]
    );
    assert_eq!(listed(&old, "bugs"), Some(ids(&["a", "new"])));

    let mut three = one_listed_bug(local(22, 16, 30), tag);
    three.lists("bugs", Some(&["a", "b", "c"]), Some(&["a", "b", "c"]));
    assert_eq!(shipkit::freeze_hold(&mut three, false), None);
    assert_eq!(
        told(&three),
        ["  release goes out: the last release is 12 hours old, 3 bugs of its list are left"]
    );
}

#[test]
fn an_unread_bugs_lane_holds_a_release_no_longer_than_12_hours() {
    let mut w = one_listed_bug(local(22, 16, 30), Some(local(22, 4, 30)));
    w.lists("bugs", Some(&["a"]), None);
    assert_eq!(shipkit::freeze_hold(&mut w, false), None);
    assert_eq!(
        told(&w),
        ["  release goes out: the last release is 12 hours old, the bugs lane could not be read"]
    );
}

#[test]
fn a_look_at_a_wait_that_is_over_says_and_writes_nothing() {
    let mut w = one_listed_bug(local(22, 16, 30), Some(local(22, 4, 30)));
    assert_eq!(shipkit::freeze_hold(&mut w, true), None);
    assert_eq!(told(&w), Vec::<String>::new());
    assert_eq!(listed(&w, "bugs"), Some(ids(&["a"])));
}

#[test]
fn the_wait_for_listed_bugs_names_the_day_of_an_end_that_is_not_today() {
    let mut w = one_listed_bug(local(22, 17, 0), Some(local(22, 16, 30)));
    w.lists("bugs", Some(&["a", "b"]), Some(&["a", "b"]));
    assert_eq!(
        shipkit::freeze_hold(&mut w, true).as_deref(),
        Some("  release waits for 2 bugs queued at the last release, until 12-23 04:30 at the latest")
    );
}

#[test]
fn listed_bugs_hold_a_release_with_no_end_when_the_last_ones_time_is_not_known() {
    let mut w = one_listed_bug(local(22, 17, 0), None);
    assert_eq!(
        shipkit::freeze_hold(&mut w, false).as_deref(),
        Some("  release waits for 1 bug queued at the last release")
    );
}

#[test]
fn a_red_suite_holds_a_release_however_old_the_last_one_is() {
    let mut w = one_listed_bug(local(22, 17, 30), Some(local(22, 4, 30)));
    w.lists("tests", Some(&["t"]), Some(&["t"]));
    shipkit::release_cut(&mut w);
    assert_eq!(w.steps, ["fetch"]);
    assert_eq!(
        told(&w),
        [
            "  release goes out: the last release is 12 hours old, 1 bug of its list is left",
            "  release waits for 1 tests-lane item of the red suite"
        ]
    );
}

#[test]
fn a_release_ignores_a_blocked_item_and_waits_only_for_buildable_ones() {
    let mut w = released_at_0430();
    w.lists("bugs", Some(&["a", "r"]), Some(&["a", "r"]));
    w.blocked.insert("bugs".into(), vec!["r".into()]);
    assert_eq!(
        shipkit::freeze_hold(&mut w, false),
        Some(
            "  release waits for 1 bug queued at the last release, until 16:30 at the latest"
                .into()
        )
    );
}

#[test]
fn a_release_goes_out_when_only_blocked_items_are_left() {
    let mut w = kit();
    w.lists("bugs", Some(&["r"]), Some(&["r"]));
    w.blocked.insert("bugs".into(), vec!["r".into()]);
    assert_eq!(shipkit::freeze_hold(&mut w, false), None);
    shipkit::release_cut(&mut w);
    assert_eq!(told(&w), ["  released v1.3.0"]);
}

#[test]
fn reset_leaves_out_a_blocked_item_so_it_waits_for_the_next_release() {
    let mut w = kit();
    w.lists("bugs", None, Some(&["r"]));
    w.blocked.insert("bugs".into(), vec!["r".into()]);
    shipkit::freeze_reset(&mut w);
    assert_eq!(listed(&w, "bugs"), Some(vec![]));
    w.blocked.clear();
    assert_eq!(shipkit::freeze_hold(&mut w, false), None);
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
        found: Found::RerunRed,
    }
}

#[test]
fn bugs_above_the_mark_hold_the_chain_and_no_suite_runs() {
    let mut w = kit();
    w.lists("bugs", Some(&["a"]), Some(&["a"]));
    shipkit::release_cut(&mut w);
    assert!(w.steps_of("suite").is_empty(), "{:?}", w.steps);
    assert_eq!(w.steps_of("cut "), Vec::<&str>::new());

    let mut after = kit();
    after.lists("bugs", Some(&["a"]), Some(&["b"]));
    shipkit::release_cut(&mut after);
    assert_eq!(after.steps_of("suite"), ["suite at main0"]);
    assert_eq!(after.steps_of("cut "), ["cut v1.3.0 at main0"]);
}

#[test]
fn a_green_suite_cuts_and_the_tag_follows_its_pass_line() {
    let mut w = kit();
    shipkit::release_cut(&mut w);
    assert_eq!(
        w.trail,
        [
            "fetch",
            "said:   release suite on main0: the full suite on main's head",
            "suite at main0",
            "said:   suite passed on main0: release goes",
            "cut v1.3.0 at main0",
            "hold",
            "let go",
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
    shipkit::release_cut(&mut w);
    assert_eq!(
        w.steps_of("queue "),
        ["queue 1 failures of main0 in tests, RerunRed"]
    );
    assert_eq!(w.steps_of("cut "), Vec::<&str>::new());
    assert_eq!(listed(&w, "tests"), Some(ids(&["bug-x"])));
    assert_eq!(
        w.said.last().unwrap(),
        "  release waits: the suite on main0 is red: 1 failure, queued in the tests lane"
    );

    shipkit::release_cut(&mut w);
    assert_eq!(w.steps_of("suite").len(), 1);
    assert_eq!(
        w.said.last().unwrap(),
        "  release waits for 1 tests-lane item of the red suite"
    );

    w.bugs_now.insert("tests".into(), vec![]);
    shipkit::release_cut(&mut w);
    assert_eq!(w.steps_of("suite").len(), 2);
    assert!(
        w.said
            .contains(&"  release suite again on main0: the full suite on main's head".to_string()),
        "{:?}",
        w.said
    );
    assert_eq!(w.steps_of("cut "), ["cut v1.3.0 at main0"]);
    assert_eq!(listed(&w, "tests"), Some(ids(&[])));
}

#[test]
fn a_red_suite_freezes_only_its_own_failures_not_unrelated_tests_items() {
    let mut w = kit();
    w.suites = vec![red("prw::a::b")];
    w.bugs_now
        .insert("tests".into(), vec!["item-unrelated".into()]);
    w.adds = vec!["bug-x".into()];
    w.freeze.insert("tests".into(), vec![]);
    shipkit::release_cut(&mut w);
    assert_eq!(w.steps_of("cut "), Vec::<&str>::new());
    assert_eq!(listed(&w, "tests"), Some(ids(&["bug-x"])));

    w.bugs_now
        .insert("tests".into(), vec!["item-unrelated".into()]);
    shipkit::release_cut(&mut w);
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
    shipkit::release_cut(&mut again);
    assert_eq!(again.steps_of("cut "), Vec::<&str>::new());
    assert_eq!(listed(&again, "tests"), Some(ids(&["bug-x"])));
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
        Found::RerunRed,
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
    shipkit::release_cut(&mut w);
    assert!(
        w.steps_of("suite").is_empty() && w.steps_of("cut ").is_empty(),
        "{:?}",
        w.steps
    );
    assert_eq!(w.said, ["  release waits on \"prw::a::b fails on main abc1234.\", parked: the maintainer decides (dev/topics/red-prw-a-b.md)"]);
    let (name, topic) = &w.topics[0];
    assert_eq!(name, "red-prw-a-b");
    for part in [
        "State: asking, high (prw::a::b red after two fixes). Opened: ",
        "Test: `prw::a::b`",
        "- Retry alone: the fix made no commit",
        "- Parked: 2026-11-13 04:00",
        "/t/sessions/a.txt",
        "/t/sessions/b.txt",
    ] {
        assert!(topic.contains(part), "{part}: {topic}");
    }
    let first = topic.clone();
    shipkit::release_cut(&mut w);
    assert_eq!(w.topics.len(), 1);
    assert_eq!(w.topics[0].1, first);
}

#[test]
fn a_suite_the_mac_slept_through_cuts_nothing_and_says_why() {
    let mut w = kit();
    w.kind = "minor".into();
    w.suites = vec![Suite::Stopped("the Mac slept during it".into())];
    shipkit::release_cut(&mut w);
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
    shipkit::release_cut(&mut w);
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
    shipkit::release_cut(&mut moved);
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
    shipkit::release_cut(&mut w);
    assert_eq!(w.steps_of("queue ").len(), 1);

    let mut pages = kit();
    pages.suites = vec![red("test_pages::a")];
    shipkit::release_cut(&mut pages);
    assert_eq!(pages.steps_of("queue "), Vec::<&str>::new());
    assert_eq!(pages.steps_of("cut "), ["cut v1.3.0 at main0"]);

    let mut gallery = kit();
    gallery.suites = vec![red(
        "ticket-workflow::testsuite::chrome::ui_kit::the_ui_kit_renders_clean_in_every_theme",
    )];
    shipkit::release_cut(&mut gallery);
    assert_eq!(gallery.steps_of("queue "), Vec::<&str>::new());
    assert_eq!(gallery.steps_of("cut "), ["cut v1.3.0 at main0"]);
}

#[test]
fn two_lanes_pushed_since_the_last_release_get_one_suite() {
    let mut w = kit();
    shipkit::push_and_note(&mut w, "", "item", None);
    shipkit::push_and_note(&mut w, "bugs", "item2", None);
    assert!(
        w.steps_of("suite").is_empty() && w.steps_of("cut ").is_empty(),
        "{:?}",
        w.steps
    );
    shipkit::release_cut(&mut w);
    assert_eq!(w.steps_of("suite"), ["suite at main0"]);
    assert_eq!(w.steps_of("cut "), ["cut v1.3.0 at main0"]);
}

#[test]
fn the_real_world_reads_a_parked_item_and_never_overwrites_a_topic() {
    use prw_dev::ship::ShipQueue;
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
    let w = Real::on(q, Lane::of("testfix", "", "", ""));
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
fn a_red_suite_found_in_one_github_run_is_queued_as_one_run() {
    let mut w = kit();
    w.adds = vec!["bug-x".into()];
    w.suites = vec![Suite::Red {
        log: "/t/s.log".into(),
        failed: vec!["FAIL prw::a::b: assertion failed".into()],
        found: Found::OneRun,
    }];
    shipkit::release_cut(&mut w);
    assert_eq!(
        w.steps_of("queue "),
        ["queue 1 failures of main0 in tests, OneRun"]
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
        found: Found::RerunRed,
    }];
    shipkit::release_cut(&mut w);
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
        found: Found::RerunRed,
    }];
    shipkit::release_cut(&mut w);
    assert!(w.steps_of("high ").is_empty(), "{:?}", w.steps);
}

#[test]
fn a_red_suite_keeps_its_fixes_listed_when_the_lane_could_not_be_read_after() {
    let mut w = kit();
    w.bugs_now.insert("tests".into(), vec!["old".into()]);
    w.adds = vec!["bug-new".into()];
    w.unread_once_queued = vec!["tests".into()];
    w.suites = vec![red("prw::a::b")];
    shipkit::release_cut(&mut w);
    assert_eq!(listed(&w, "tests"), Some(ids(&["bug-new"])));
    assert!(w.steps_of("high ").is_empty(), "{:?}", w.steps);

    shipkit::release_cut(&mut w);
    assert_eq!(w.steps_of("suite").len(), 1);
    assert_eq!(
        w.said.last().unwrap(),
        "  release waits: the tests lane could not be read"
    );
}

#[test]
fn the_watchdogs_look_at_the_chain_writes_no_list_and_says_nothing() {
    let mut w = kit();
    w.lists("bugs", Some(&["bug-a"]), Some(&["bug-a"]));
    assert!(shipkit::release_waits(&mut w, true).is_some());
    assert_eq!(w.said, Vec::<String>::new());
    assert_eq!(listed(&w, "bugs"), Some(ids(&["bug-a"])));

    let mut fresh = kit();
    fresh.lists("bugs", None, Some(&["bug-a"]));
    assert_eq!(shipkit::release_waits(&mut fresh, true), None);
    assert!(!fresh.freeze.contains_key("bugs"));

    let mut parked = kit();
    parked.freeze.insert("tests".into(), vec!["bug-x".into()]);
    parked.bugs_now.insert("tests".into(), vec![]);
    parked.parked.insert(
        "bug-x".into(),
        ("prw::a::b fails".into(), "Parked: 2026-11-13\n".into()),
    );
    assert_eq!(
        shipkit::release_waits(&mut parked, true).as_deref(),
        Some("  release waits on \"prw::a::b fails\", parked: the maintainer decides (dev/topics/red-prw-a-b.md)")
    );
    assert_eq!(parked.said, Vec::<String>::new());
    assert_eq!(parked.topics.len(), 1);
    assert_eq!(parked.topics[0].0, "red-prw-a-b");
    assert!(shipkit::release_waits(&mut parked, true).is_some());
    assert_eq!(parked.topics.len(), 1, "the topic is written once");
}

#[test]
fn a_release_clears_the_frozen_list() {
    let mut w = kit();
    w.freeze.insert("app".into(), vec!["old".into()]);
    shipkit::release_cut(&mut w);
    assert_eq!(listed(&w, "app"), Some(ids(&[])));
}

#[test]
fn a_red_suite_of_tests_fixed_after_the_run_waits_without_freezing_or_marking_high() {
    let mut w = kit();
    w.suites = vec![Suite::Red {
        log: "/t/sessions/suite-main0.log".into(),
        failed: vec![
            "FAIL prw::a::one: boom".into(),
            "FAIL prw::a::two: boom".into(),
        ],
        found: Found::RerunRed,
    }];
    w.skipped_fixes = vec!["def5678".into(), "def5678".into()];
    w.bugs_now.insert("tests".into(), vec!["unrelated".into()]);
    w.freeze.insert("tests".into(), vec![]);
    shipkit::release_cut(&mut w);
    assert_eq!(w.steps_of("cut "), Vec::<&str>::new());
    assert!(w.steps_of("high ").is_empty(), "{:?}", w.steps);
    assert_eq!(listed(&w, "tests"), Some(ids(&[])));
    assert_eq!(
        w.said.last().unwrap(),
        "  release waits: the suite on main0 is red only on tests fixed after it (def5678): the next suite runs on a main that has the fix"
    );

    w.suites = vec![Suite::Green];
    w.heads = vec!["main1".into()];
    shipkit::release_cut(&mut w);
    assert_eq!(w.steps_of("suite"), ["suite at main0", "suite at main1"]);
    assert_eq!(w.steps_of("cut "), ["cut v1.3.0 at main1"]);
}

#[test]
fn a_red_suite_with_mixed_skipped_and_fresh_failures_counts_only_the_queued_ones() {
    let mut w = kit();
    w.suites = vec![Suite::Red {
        log: "/t/sessions/suite-main0.log".into(),
        failed: vec![
            "FAIL prw::a::one: boom".into(),
            "FAIL prw::a::two: boom".into(),
        ],
        found: Found::RerunRed,
    }];
    w.skipped_fixes = vec!["def5678".into()];
    w.adds = vec!["bug-two".into()];
    w.bugs_now.insert("tests".into(), vec![]);
    w.freeze.insert("tests".into(), vec![]);
    shipkit::release_cut(&mut w);
    assert_eq!(w.steps_of("cut "), Vec::<&str>::new());
    assert_eq!(w.steps_of("high "), ["high tests bug-two"]);
    assert_eq!(listed(&w, "tests"), Some(ids(&["bug-two"])));
    assert_eq!(
        w.said.last().unwrap(),
        "  release waits: the suite on main0 is red: 1 failure, queued in the tests lane"
    );
}

struct TempDir(std::path::PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("prw-symbols-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn symbols_prune_sorts_by_semver_not_name() {
    let names = ["1.9.0", "1.10.0", "1.8.0"].map(String::from).to_vec();
    assert_eq!(
        prw_dev::ship::symbols::Symbols::prune(&names, 2),
        vec!["1.8.0"]
    );
}

#[test]
fn symbols_kept_after_cut_prunes_to_two_newest() {
    let temp = TempDir::new("prune");
    let dev_home = temp.path().join("dev-home");
    let symbols = dev_home.join("symbols");
    for old in ["1.0.0", "1.1.0", "1.2.0"] {
        fs::create_dir_all(symbols.join(old).join("pr-watch-app.dSYM")).unwrap();
    }
    let source = temp.path().join("pr-watch-app.dSYM");
    fs::create_dir_all(source.join("Contents/Resources/DWARF")).unwrap();
    fs::write(source.join("Contents/Resources/DWARF/pr-watch-app"), b"sym").unwrap();

    let mut w = kit();
    w.symbols_paths = Some(shipkit::SymbolsPaths {
        dev_home: dev_home.clone(),
        source,
    });
    shipkit::release_cut(&mut w);

    assert_eq!(told(&w), ["  released v1.3.0"]);
    assert!(symbols
        .join("1.3.0/pr-watch-app.dSYM/Contents/Resources/DWARF/pr-watch-app")
        .is_file());
    assert!(symbols.join("1.2.0").is_dir());
    assert!(!symbols.join("1.1.0").exists());
    assert!(!symbols.join("1.0.0").exists());
}

#[test]
fn symbols_not_written_when_dev_home_missing() {
    let temp = TempDir::new("no-home");
    let dev_home = temp.path().join("no-such-dev-home");
    let source = temp.path().join("pr-watch-app.dSYM");
    fs::create_dir_all(&source).unwrap();

    let mut w = kit();
    w.symbols_paths = Some(shipkit::SymbolsPaths {
        dev_home: dev_home.clone(),
        source,
    });
    shipkit::release_cut(&mut w);

    assert!(!dev_home.exists());
    assert_eq!(told(&w), ["  released v1.3.0"]);
}

#[test]
fn symbols_missing_source_logs_and_still_releases() {
    let temp = TempDir::new("missing-src");
    let dev_home = temp.path().join("dev-home");
    fs::create_dir_all(&dev_home).unwrap();
    let source = temp.path().join("missing.dSYM");

    let mut w = kit();
    w.kind = "minor".into();
    w.symbols_paths = Some(shipkit::SymbolsPaths { dev_home, source });
    shipkit::release_cut(&mut w);

    assert_eq!(w.kind, "");
    let lines = told(&w);
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0], "  released v1.3.0");
    assert!(
        lines[1].starts_with("  symbols v1.3.0: not kept ("),
        "{}",
        lines[1]
    );
}

#[test]
fn symbols_not_copied_on_failed_cut() {
    let temp = TempDir::new("failed-cut");
    let dev_home = temp.path().join("dev-home");
    fs::create_dir_all(&dev_home).unwrap();
    let source = temp.path().join("pr-watch-app.dSYM");
    fs::create_dir_all(&source).unwrap();

    let mut w = kit();
    w.cuts = vec![CutEnd::Failed];
    w.symbols_paths = Some(shipkit::SymbolsPaths {
        dev_home: dev_home.clone(),
        source,
    });
    shipkit::release_cut(&mut w);

    assert!(!dev_home.join("symbols").exists());
}

#[test]
fn scan_stop_in_finish_cut_opens_a_topic() {
    let mut w = kit();
    w.heads = vec!["main0".into()];
    w.cuts = vec![CutEnd::ScanStopped("STOP: secret in DMG".into())];
    shipkit::release_cut(&mut w);

    assert_eq!(w.release_pause, Some(("STOP: secret in DMG".into(), true)));
    assert_eq!(w.topics.len(), 1);
    let (name, body) = &w.topics[0];
    assert!(name.contains("v1-3-0"), "name: {name}");
    assert!(body.starts_with("# "), "body: {body}");
    assert!(body.contains("State: asking, high"), "body: {body}");
    assert!(body.contains("STOP: secret in DMG"), "body: {body}");
    assert!(
        body.contains("/t/sessions/release-v1.3.0-failed-1146.log"),
        "body: {body}"
    );
    assert!(body.contains("False find"), "body: {body}");
    assert!(body.contains("Real find"), "body: {body}");
    assert!(!body.contains("until a cut passes"), "body: {body}");
}

#[test]
fn passed_cut_opens_no_scan_stop_topic() {
    let mut w = kit();
    w.heads = vec!["main0".into()];
    shipkit::release_cut(&mut w);
    assert_eq!(w.topics, Vec::new());
}

#[test]
fn scan_stop_in_resume_draft_opens_a_topic() {
    let mut w = kit();
    w.tag = "v1.2.0".into();
    w.draft_tags = vec!["v1.2.0".into()];
    w.resumes = vec![CutEnd::ScanStopped("STOP: secret in draft".into())];
    shipkit::release_cut(&mut w);

    assert_eq!(
        w.release_pause,
        Some(("STOP: secret in draft".into(), true))
    );
    assert_eq!(w.topics.len(), 1);
    let (name, body) = &w.topics[0];
    assert!(name.contains("v1-2-0"), "name: {name}");
    assert!(body.starts_with("# "), "body: {body}");
    assert!(body.contains("State: asking, high"), "body: {body}");
    assert!(body.contains("v1.2.0"), "body: {body}");
    assert!(body.contains("STOP: secret in draft"), "body: {body}");
    assert!(
        body.contains("/t/sessions/release-v1.2.0-failed-1146.log"),
        "body: {body}"
    );
}

#[test]
fn second_scan_stop_of_same_version_appends_to_the_same_topic() {
    let mut w = kit();
    w.heads = vec!["main0".into(), "main0".into()];
    w.cuts = vec![
        CutEnd::ScanStopped("STOP: first find".into()),
        CutEnd::ScanStopped("STOP: second find".into()),
    ];
    shipkit::release_cut(&mut w);
    shipkit::release_cut(&mut w);

    assert_eq!(w.topics.len(), 1);
    let (_, body) = &w.topics[0];
    assert!(body.contains("STOP: first find"), "body: {body}");
    assert!(body.contains("STOP: second find"), "body: {body}");
    assert!(body.contains("Stopped again"), "body: {body}");
    assert!(
        body.contains("/t/sessions/release-v1.3.0-failed-1146.log"),
        "body: {body}"
    );
}

#[test]
fn failed_cut_opens_no_scan_stop_topic() {
    let mut w = kit();
    w.heads = vec!["main0".into()];
    w.cuts = vec![CutEnd::Failed];
    shipkit::release_cut(&mut w);
    assert_eq!(w.topics, Vec::new());
}

#[test]
fn scan_pause_failure_says_releases_are_not_paused_and_keeps_broken_holds() {
    use prw_dev::cmds::devhome::DevHome;
    use prw_dev::ship::release::ScanStop;
    use prw_dev::ship::world::Real;

    let queueworld::World { clone, .. } = queueworld::world("real-scan-pause-broken");
    let tools = clone.join("dev");
    let state = DevHome::of(&tools).join("state");
    fs::create_dir_all(&tools).unwrap();
    fs::create_dir_all(&state).unwrap();
    let broken = "{\"paused\": {\"bugs\": ";
    fs::write(state.join("holds.json"), broken).unwrap();
    let real = Real::at(&tools, "");
    let err = real
        .scan_pause("STOP: secret in DMG")
        .unwrap_err()
        .to_string();
    assert!(err.contains("holds.json"), "{err}");
    assert_eq!(
        fs::read_to_string(state.join("holds.json")).unwrap(),
        broken
    );

    let mut w = kit();
    w.heads = vec!["main0".into()];
    w.cuts = vec![CutEnd::ScanStopped("STOP: secret in DMG".into())];
    w.scan_pause_error = Some("state/holds.json does not parse: EOF".into());
    shipkit::release_cut(&mut w);

    assert_eq!(w.release_pause, None);
    let lines = told(&w);
    assert!(
        lines
            .iter()
            .any(|l| l.contains("releases are NOT paused: state/holds.json does not parse")),
        "{lines:?}"
    );
    assert_eq!(w.topics.len(), 1);
    let (_, body) = &w.topics[0];
    assert!(
        body.contains("releases are NOT paused: state/holds.json does not parse"),
        "{body}"
    );
}

#[test]
fn retry_cut_lifts_scan_pause_on_early_stop_and_resets_it_on_another_scan_stop() {
    let red_suite = || {
        vec![Suite::Red {
            log: "/tmp/s.log".into(),
            failed: vec!["x".into()],
            found: Found::RerunRed,
        }]
    };

    for cut in [
        shipkit::release_again as fn(&mut Kit),
        shipkit::release_left,
    ] {
        let mut scan = kit();
        scan.release_pause = Some(("STOP: secret in DMG".into(), true));
        scan.suites = red_suite();
        cut(&mut scan);
        assert_eq!(scan.release_pause, None);

        let mut manual = kit();
        manual.release_pause = Some(("waiting for a fix".into(), false));
        manual.suites = red_suite();
        cut(&mut manual);
        assert_eq!(
            manual.release_pause,
            Some(("waiting for a fix".into(), false))
        );
    }

    let mut frozen = kit();
    frozen.release_pause = Some(("STOP: secret in DMG".into(), true));
    frozen.lists("bugs", Some(&["a"]), Some(&["a"]));
    shipkit::release_left(&mut frozen);
    assert_eq!(frozen.release_pause, None);

    let mut again_stopped = kit();
    again_stopped.release_pause = Some(("STOP: old find".into(), true));
    again_stopped.cuts = vec![CutEnd::ScanStopped("STOP: new find".into())];
    shipkit::release_again(&mut again_stopped);
    assert_eq!(
        again_stopped.release_pause,
        Some(("STOP: new find".into(), true))
    );

    let mut draft_failed = kit();
    draft_failed.tag = "v1.2.0".into();
    draft_failed.draft_tags = vec!["v1.2.0".into()];
    draft_failed.release_pause = Some(("STOP: old find".into(), true));
    draft_failed.resumes = vec![CutEnd::Failed];
    shipkit::release_again(&mut draft_failed);
    assert_eq!(draft_failed.release_pause, None);

    let mut draft_stopped = kit();
    draft_stopped.tag = "v1.2.0".into();
    draft_stopped.draft_tags = vec!["v1.2.0".into()];
    draft_stopped.release_pause = Some(("STOP: old find".into(), true));
    draft_stopped.resumes = vec![CutEnd::ScanStopped("STOP: draft find".into())];
    shipkit::release_again(&mut draft_stopped);
    assert_eq!(
        draft_stopped.release_pause,
        Some(("STOP: draft find".into(), true))
    );
}

#[test]
fn noop_release_exits_do_not_lift_scan_pause() {
    let pause = || Some(("STOP: secret in DMG".into(), true));

    let mut busy = kit();
    busy.release_pause = pause();
    busy.cut_since = Some("19:34".into());
    shipkit::release_again(&mut busy);
    assert_eq!(busy.release_pause, pause());

    let mut unknown = kit();
    unknown.release_pause = pause();
    unknown
        .release_state_errors
        .insert("v1.2.3".into(), "offline".into());
    shipkit::release_again(&mut unknown);
    assert_eq!(unknown.release_pause, pause());

    let mut no_shipped = kit();
    no_shipped.release_pause = pause();
    no_shipped.shipped_files = vec![];
    shipkit::release_again(&mut no_shipped);
    assert_eq!(no_shipped.release_pause, pause());

    let mut no_version = kit();
    no_version.release_pause = pause();
    no_version.changelog = "## v1.2.3\n".into();
    shipkit::release_again(&mut no_version);
    assert_eq!(no_version.release_pause, pause());
}
