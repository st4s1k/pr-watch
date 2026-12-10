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
        RunList::read(&text).expect("the runs"),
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
    assert!(RunList::read("{}").is_err());
    assert!(RunList::read(r#"{"check_runs": "nope"}"#).is_err());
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
    assert_eq!(RunList::failed(&text), 2);
    assert_eq!(RunList::failed(""), 0);
}
