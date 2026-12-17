use jiff::Timestamp;
use prw_dev::reader::hang::{self, Step};
use prw_dev::session::ROOM_AGAIN;

fn at(t: &str) -> Timestamp {
    let d: jiff::civil::DateTime = format!("2026-11-04T{t}:00").parse().unwrap();
    d.to_zoned(jiff::tz::TimeZone::system())
        .unwrap()
        .timestamp()
}

fn night() -> Vec<String> {
    ["04:14  216f2fa parses", "04:14  216f2fa runs cargo", "04:17   waits for the Refactor runner's cargo tests of 7966db8 (since 04:17), then runs cargo tests of 216f2fa"]
        .iter()
        .map(|l| format!("2026-11-04 {l}"))
        .collect()
}

#[test]
fn runs_cargo_is_the_check_and_a_line_for_the_cargo_lock_waits_while_its_holder_runs() {
    let lines = night();
    let u = hang::usuals(&lines, &lines);
    let r = hang::ship_stage(&lines, at("04:10"), &u).unwrap();
    assert_eq!(r.step, Step::Check);
    assert!(r.waiting.queued);
    let now = at("05:40");
    assert!(
        hang::stuck(now, r.since, None, r.usual, &[]),
        "past its time and quiet"
    );
    assert!(
        hang::waits(&r, false, false, true),
        "the holder runs: it waits on purpose"
    );
    assert!(
        !hang::waits(&r, false, false, false),
        "the holder is gone: stuck after the usual time"
    );
}

#[test]
fn a_line_for_the_release_suite_or_the_tools_runners_window_tests_waits_in_line() {
    for wait in [
        "waits for the runner's release suite of 3f14e1f",
        "waits for the tools runner's devboard window tests",
    ] {
        let mut lines = night();
        lines[2] =
            format!("2026-11-04 04:17   {wait} (since 04:17), then runs cargo tests of 216f2fa");
        let u = hang::usuals(&lines, &lines);
        let r = hang::ship_stage(&lines, at("04:10"), &u).unwrap();
        assert!(r.waiting.queued, "{wait}");
        assert!(hang::waits(&r, false, false, true), "{wait}");
    }
}

#[test]
fn a_lane_with_no_release_takes_the_usual_release_time_of_every_lane() {
    let all: Vec<String> = [
        "2026-11-06 11:34 [bugs]   pushed aaaaaaa to main",
        "2026-11-06 11:47 [bugs]   released v1.0.1",
        "2026-11-06 12:18 [refactor 2]   pushed bbbbbbb to main",
    ]
    .iter()
    .map(std::string::ToString::to_string)
    .collect();
    let own = &all[2..];
    let u = hang::usuals(own, &all);
    assert_eq!(
        u.release, 13.0,
        "no release of its own: the bugs lane's 13 min"
    );
    let moved: Vec<String> = [
        "2026-11-06 11:47 [bugs]   pushed aaaaaaa to main",
        "2026-11-06 12:03 [bugs]   main moved during the cut: cut again at 5c34c61",
        "2026-11-06 12:16 [bugs]   released v1.0.2",
    ]
    .iter()
    .map(std::string::ToString::to_string)
    .collect();
    assert_eq!(
        hang::usuals(&moved, &moved).release,
        14.0,
        "16 and 13 min cuts: the middle, rounded"
    );
}

#[test]
fn a_line_for_the_tests_job_run_waits_until_the_next_line_starts_the_clock_again() {
    let mut lines = night();
    lines[2] = "2026-11-04 04:17   waits for the runner's tests job run of 705b1fd (since 04:17), then runs cargo tests of 216f2fa".into();
    let u = hang::usuals(&lines, &lines);
    let r = hang::ship_stage(&lines, at("04:10"), &u).unwrap();
    assert!(
        r.waiting.told && hang::waits(&r, false, false, false),
        "the tests job runs: not stuck"
    );
    lines.push("2026-11-04 04:40  216f2fa runs cargo".into());
    let r = hang::ship_stage(&lines, at("04:10"), &u).unwrap();
    assert!(
        !r.waiting.told && !hang::waits(&r, false, false, false),
        "the next line: its own clock"
    );
}

#[test]
fn a_fix_or_rebase_session_waiting_for_quota_room_waits_and_its_clock_starts_at_the_resume_line() {
    let waits = [
        "the Claude week is at 100 %: it waits for the reset",
        "the Claude week is full: no session takes the subscription, it waits for the API credit or Antigravity (x)",
        "the usage gate has no room: the session waits for room or another source (x)",
        "the API credit ran out: it waits for a source with room",
    ];
    for (why, label) in [("fails cargo", "fix"), ("clashes with main", "rebase")] {
        for wait in waits {
            let mut lines = vec![
                format!("2026-11-04 04:14   216f2fa {why}"),
                format!("2026-11-04 04:17   {label} session: {wait}"),
            ];
            let u = hang::usuals(&lines, &lines);
            let r = hang::ship_stage(&lines, at("04:10"), &u).unwrap();
            assert!(r.waiting.room, "{wait}");
            assert!(hang::waits(&r, false, false, false), "{wait}");
            lines.push(format!("2026-11-04 04:40   {label} session: {ROOM_AGAIN}"));
            let r = hang::ship_stage(&lines, at("04:10"), &u).unwrap();
            assert_eq!((r.since, r.waiting.room), (at("04:40"), false), "{wait}");
            assert!(
                hang::stuck(at("06:40"), r.since, None, r.usual, &[]),
                "{wait}"
            );
        }
    }
}

#[test]
fn any_wait_behind_a_cargo_slot_holder_waits_and_the_turn_line_starts_the_clock_again() {
    let mut lines = night();
    lines[2] = "2026-11-04 04:17   waits for the bug runner's cargo of 190b0e5 (since 02:34), then runs its cargo checks".into();
    let u = hang::usuals(&lines, &lines);
    let r = hang::ship_stage(&lines, at("04:10"), &u).unwrap();
    assert!(r.waiting.queued);
    assert!(hang::waits(&r, false, false, true));
    lines.push("2026-11-04 04:40   waited its turn and now runs its cargo checks".into());
    let r = hang::ship_stage(&lines, at("04:10"), &u).unwrap();
    assert_eq!((r.since, r.waiting.queued), (at("04:40"), false));
    assert!(hang::stuck(at("06:40"), r.since, None, r.usual, &[]));
}

#[test]
fn a_fix_session_stays_open_across_skipped_source_and_fallback_notices_until_its_end_line() {
    let notices = [
        "Antigravity Claude API has no key in the keychain, so it is skipped",
        "Antigravity dropped, gemini-3 is not in agy's model list",
        "the API credit ran out: it goes on at once on Claude subscription",
        "cloud https://claude.ai/code/session_1 on feat/x",
        "the cloud build needs macOS (AppKit): it builds on this machine",
        "the READY sha 1234567 is not a commit, its folder's HEAD 12345678 starts the same: used",
    ];
    for notice in notices {
        let mut lines = vec![
            "2026-11-04 04:14   216f2fa fails cargo".into(),
            format!("2026-11-04 04:15   fix session: {notice}"),
        ];
        let u = hang::usuals(&lines, &lines);
        let r = hang::ship_stage(&lines, at("04:10"), &u).unwrap();
        assert_eq!(r.session, Some("fix"), "{notice}");
        assert_eq!(r.usual, u.fix, "{notice}");
        lines.push("2026-11-04 04:20   fix session: READY abc1234 · 1 % · 6 min".into());
        let r = hang::ship_stage(&lines, at("04:10"), &u).unwrap();
        assert_eq!(r.session, None, "{notice}");
        assert_eq!(r.usual, u.check, "{notice}");
    }
}

#[test]
fn pushes_to_linux_ci_is_check_and_not_stuck_at_25_min() {
    let lines: Vec<String> = [
        "2026-11-04 04:14  216f2fa parses",
        "2026-11-04 04:14  216f2fa pushes to Linux CI (ci/check/216f2fa)",
    ]
    .iter()
    .map(std::string::ToString::to_string)
    .collect();
    let u = hang::usuals(&lines, &lines);
    let r = hang::ship_stage(&lines, at("04:10"), &u).unwrap();
    assert_eq!(r.step, Step::Check);
    assert_eq!(r.usual, 15.0);
    assert!(!hang::stuck(at("04:39"), r.since, None, r.usual, &[]));
    assert!(hang::stuck(at("05:00"), r.since, None, r.usual, &[]));
}

#[test]
fn parses_stays_in_check_and_train_wait_uses_theirs_lock() {
    let mut lines: Vec<String> = vec!["2026-11-04 04:14  216f2fa parses".into()];
    let u = hang::usuals(&lines, &lines);
    let r = hang::ship_stage(&lines, at("04:10"), &u).unwrap();
    assert_eq!(r.step, Step::Check);
    assert!(!r.train);
    assert!(!hang::lock_waits(&r, true, false));
    lines.push("2026-11-04 04:15  216f2fa waits for the merge train".into());
    let r = hang::ship_stage(&lines, at("04:10"), &u).unwrap();
    assert_eq!(r.step, Step::Check);
    assert!(r.train);
    assert!(hang::lock_waits(&r, true, false));
    assert!(!hang::lock_waits(&r, false, false));
    let (since, usual) = (r.since, r.usual);
    lines.push("2026-11-04 04:16  216f2fa is checked alone while it waits (ci/check/own-1)".into());
    let r = hang::ship_stage(&lines, at("04:10"), &u).unwrap();
    assert!(r.train, "its own check leaves it at the train wait");
    assert_eq!((r.step, r.since, r.usual), (Step::Check, since, usual));
}
