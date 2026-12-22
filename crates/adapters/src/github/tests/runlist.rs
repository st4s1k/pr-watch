use prw_core::githost::CheckRun;
use serde_json::json;

use super::RunList;

#[test]
fn the_answer_reads_whole_and_a_missing_field_is_its_default() {
    let text = json!({"check_runs": [
        {"name": "build", "status": "completed", "conclusion": "failure", "details_url": "https://ci.test/run/1",
         "head_sha": "abc1234def", "started_at": "2026-12-09T10:00:00Z", "completed_at": "2026-12-09T10:05:00Z"},
        {"name": null, "status": "queued", "conclusion": null}
    ]})
    .to_string();
    assert_eq!(
        RunList::read(&[text]).expect("the runs").runs(),
        [
            CheckRun {
                name: Some("build".into()),
                url: Some("https://ci.test/run/1".into()),
                status: "completed".into(),
                conclusion: "failure".into(),
                sha: "abc1234def".into(),
                started: "2026-12-09T10:00:00Z".into(),
                completed: "2026-12-09T10:05:00Z".into(),
            },
            CheckRun {
                status: "queued".into(),
                ..CheckRun::default()
            },
        ]
    );
}

#[test]
fn a_text_that_is_no_list_is_an_error() {
    assert!(RunList::read(&["{}".into()]).is_err());
    assert!(RunList::read(&[r#"{"check_runs": "nope"}"#.into()]).is_err());
}

#[test]
fn failed_counts_failure_and_timed_out_runs() {
    let text = json!({"check_runs": [
        {"conclusion": "failure"},
        {"conclusion": "timed_out"},
        {"conclusion": "success"},
        {"conclusion": null}
    ]})
    .to_string();
    assert_eq!(RunList::read(&[text]).expect("the runs").failed(), 2);
}

#[test]
fn failed_counts_leave_out_a_cancelled_run() {
    let text = json!({"check_runs": [
        {"conclusion": "failure"},
        {"conclusion": "timed_out"},
        {"conclusion": "cancelled"}
    ]})
    .to_string();
    assert_eq!(RunList::read(&[text]).expect("the runs").failed(), 2);
}

#[test]
fn failed_run_ids_keep_failure_and_timed_out_runs() {
    let text = json!({"workflow_runs": [
        {"id": 11, "conclusion": "failure"},
        {"id": 12, "conclusion": "timed_out"},
        {"id": 13, "conclusion": "cancelled"},
        {"id": 14, "conclusion": "success"},
        {"id": 15, "conclusion": null}
    ]})
    .to_string();
    assert_eq!(
        RunList::failed_run_ids(&text).expect("the ids"),
        ["11".to_string(), "12".to_string()]
    );
}

#[test]
fn failed_run_ids_of_a_text_that_is_no_list_is_an_error() {
    assert!(RunList::failed_run_ids("not json").is_err());
    assert!(RunList::failed_run_ids("{}").is_err());
}
