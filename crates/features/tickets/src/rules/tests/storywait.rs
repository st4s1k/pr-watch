use serde_json::json;

use super::*;

#[test]
fn finishing_ticket_picks_first_merged_ticket_in_finishing_step() {
    let candidates = [
        WaitCandidate {
            ticket: "PRJ-1",
            has_merged: true,
            is_finishing_step: false,
        },
        WaitCandidate {
            ticket: "PRJ-2",
            has_merged: false,
            is_finishing_step: true,
        },
        WaitCandidate {
            ticket: "PRJ-3",
            has_merged: true,
            is_finishing_step: true,
        },
    ];
    assert_eq!(
        WaitCheck::finishing_ticket(&candidates),
        Some("PRJ-3".into())
    );
}

#[test]
fn from_run_maps_green_running_red_and_unread_states() {
    assert_eq!(
        WaitCheck::from_run("6cb88fb01234", &json!({"state": "green"})),
        RunStatus::GreenOrNone
    );
    assert_eq!(
        WaitCheck::from_run("6cb88fb01234", &json!({"state": "none"})),
        RunStatus::GreenOrNone
    );
    assert_eq!(
        WaitCheck::from_run(
            "6cb88fb01234",
            &json!({"state": "running", "going": [{"name": "test", "status": "queued", "url": "https://ci/1", "started": "2026-11-16T14:47:00Z"}]})
        ),
        RunStatus::Running {
            sha: "6cb88fb".into(),
            name: "test".into(),
            status: "queued".into(),
            url: "https://ci/1".into(),
            started: "2026-11-16T14:47:00Z".into(),
        }
    );
    assert_eq!(
        WaitCheck::from_run(
            "6cb88fb01234",
            &json!({"state": "red", "failing": [{"name": "build", "url": "https://ci/2"}]})
        ),
        RunStatus::Red {
            name: "build".into(),
            url: "https://ci/2".into(),
            sha: "6cb88fb".into(),
        }
    );
    assert_eq!(
        WaitCheck::from_run("6cb88fb01234", &json!({"error": "timeout"})),
        RunStatus::Unread("timeout".into())
    );
}

#[test]
fn said_running_formats_queued_running_empty_name_and_missing_since() {
    assert_eq!(
        WaitCheck::said_running("6cb88fb", "test", "queued", Some("14:47")),
        "Waits for main's run of 6cb88fb · its test job queued since 14:47"
    );
    assert_eq!(
        WaitCheck::said_running("6cb88fb", "test", "in_progress", Some("yesterday 23:50")),
        "Waits for main's run of 6cb88fb · its test job running since yesterday 23:50"
    );
    assert_eq!(
        WaitCheck::said_running("6cb88fb", "build", "in_progress", None),
        "Waits for main's run of 6cb88fb · its build job running"
    );
    assert_eq!(
        WaitCheck::said_running("6cb88fb", "", "queued", None),
        "Waits for main's run of 6cb88fb."
    );
}

#[test]
fn said_finishing_red_and_unread_format_plain_lines() {
    assert_eq!(
        WaitCheck::said_finishing("PRJ-2"),
        "Waits for PRJ-2 to finish."
    );
    assert_eq!(
        WaitCheck::said_red("build", "6cb88fb"),
        "Main's run build is red on 6cb88fb."
    );
    assert_eq!(
        WaitCheck::said_unread("boom"),
        "Main's run was not read: boom; tried again at the next check"
    );
}

#[test]
fn finishing_ticket_returns_none_when_no_merged_in_finishing() {
    let candidates = [WaitCandidate {
        ticket: "PRJ-1",
        has_merged: false,
        is_finishing_step: true,
    }];
    assert_eq!(WaitCheck::finishing_ticket(&candidates), None);
}

#[test]
fn from_run_shortens_long_sha_to_seven_chars() {
    let out = WaitCheck::from_run(
        "abcdef1234567",
        &json!({"state": "red", "failing": [{"name": "lint", "url": "https://ci/3"}]}),
    );
    assert_eq!(
        out,
        RunStatus::Red {
            name: "lint".into(),
            url: "https://ci/3".into(),
            sha: "abcdef1".into(),
        }
    );
}

#[test]
fn from_run_maps_missing_state_without_error_to_unread() {
    assert_eq!(
        WaitCheck::from_run("abcdef1234567", &json!({})),
        RunStatus::Unread("unknown".into())
    );
}

#[test]
fn the_kept_run_of_main_answers_for_the_merge_commit_unless_it_says_nothing_of_it() {
    let failing = json!([{"name": "build", "url": "https://ci/2"}]);
    let going = json!([{"name": "test", "status": "queued", "url": "https://ci/1", "started": "2026-11-16T14:47:00Z"}]);
    let green = json!({"state": "green", "error": null});
    let red = json!({"state": "red", "failing": failing, "error": null});
    let running = json!({"state": "running", "going": going, "error": null});
    let red_then_failed = json!({"state": "red", "failing": failing, "error": "HTTP 502"});
    let running_then_failed = json!({"state": "running", "going": going, "error": "HTTP 502"});
    let is_red = RunStatus::Red {
        name: "build".into(),
        url: "https://ci/2".into(),
        sha: "6cb88fb".into(),
    };
    let is_running = RunStatus::Running {
        sha: "6cb88fb".into(),
        name: "test".into(),
        status: "queued".into(),
        url: "https://ci/1".into(),
        started: "2026-11-16T14:47:00Z".into(),
    };
    for (note, main, known) in [
        (
            Some(&green),
            MainRun::SameGreen,
            Some(RunStatus::GreenOrNone),
        ),
        (
            Some(&green),
            MainRun::LaterGreen,
            Some(RunStatus::GreenOrNone),
        ),
        (Some(&red), MainRun::SameWaits, Some(is_red)),
        (Some(&running), MainRun::SameWaits, Some(is_running)),
        (Some(&red_then_failed), MainRun::SameWaits, None),
        (Some(&running_then_failed), MainRun::SameWaits, None),
        (Some(&red), MainRun::NoFact, None),
        (Some(&running), MainRun::NoFact, None),
        (Some(&green), MainRun::NoFact, None),
        (None, MainRun::NoFact, None),
    ] {
        assert_eq!(
            WaitCheck::known("6cb88fb01234", note, main),
            known,
            "{main:?} {note:?}"
        );
    }
}
