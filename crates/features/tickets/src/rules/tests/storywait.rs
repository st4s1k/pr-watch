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
fn only_a_later_green_run_of_main_settles_a_red_or_running_merge_run() {
    let red = || WaitCheck::from_run("6cb88fb01234", &json!({"state": "red"}));
    let running = || WaitCheck::from_run("6cb88fb01234", &json!({"state": "running"}));
    let unread = || WaitCheck::from_run("6cb88fb01234", &json!({"error": "timeout"}));
    assert_eq!(
        red().settled_by(MainRun::LaterGreen),
        RunStatus::GreenOrNone
    );
    assert_eq!(
        running().settled_by(MainRun::LaterGreen),
        RunStatus::GreenOrNone
    );
    assert_eq!(unread().settled_by(MainRun::LaterGreen), unread());
    for main in [MainRun::SameGreen, MainRun::SameWaits, MainRun::NoFact] {
        assert_eq!(red().settled_by(main), red(), "{main:?}");
        assert_eq!(running().settled_by(main), running(), "{main:?}");
    }
}
