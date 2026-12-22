use serde_json::json;

use super::{Check, Context};

fn checked(context: &serde_json::Value) -> Check {
    let context: Context = serde_json::from_value(context.clone()).expect("a context");
    Check::from(&context)
}

#[test]
fn a_status_context_reads_its_state_as_its_conclusion() {
    let legacy = checked(&json!({
        "__typename": "StatusContext", "context": "ci/legacy", "state": "SUCCESS",
        "targetUrl": "https://ci/legacy", "description": null, "createdAt": null, "isRequired": true
    }));
    assert_eq!(
        legacy,
        Check {
            name: "ci/legacy".into(),
            status: String::new(),
            conclusion: "SUCCESS".into(),
            url: "https://ci/legacy".into(),
            required: true,
        }
    );
}

#[test]
fn a_check_run_that_still_runs_has_no_conclusion() {
    let running = checked(&json!({
        "__typename": "CheckRun", "name": "build", "status": "IN_PROGRESS", "conclusion": null,
        "detailsUrl": "https://ci/1", "startedAt": null, "completedAt": null, "isRequired": false
    }));
    assert_eq!(
        running,
        Check {
            name: "build".into(),
            status: "IN_PROGRESS".into(),
            conclusion: String::new(),
            url: "https://ci/1".into(),
            required: false,
        }
    );
}
