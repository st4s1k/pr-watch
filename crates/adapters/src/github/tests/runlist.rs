use prw_core::githost::CheckRun;
use serde_json::json;

use super::RunList;

#[test]
fn the_answer_reads_whole_and_a_missing_field_is_its_default() {
    let text = json!([
        {"name": "build", "status": "completed", "conclusion": "failure", "url": "https://ci.test/run/1",
         "sha": "abc1234def", "started": "2026-12-09T10:00:00Z", "completed": "2026-12-09T10:05:00Z"},
        {"name": null, "status": "queued", "conclusion": null}
    ])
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
}
