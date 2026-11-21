use super::*;

const AT: &str = "2026-11-16T15:00:00Z";

#[test]
fn ci_of_keeps_going_jobs_earliest_first() {
    let runs = vec![
        json!({"name": "Stale main", "status": "queued", "conclusion": null,
            "url": "https://ci.test/stale", "sha": "cf2f95c1234", "started": "2026-11-16T14:40:00Z", "completed": null}),
        json!({"name": "dependabot", "status": "in_progress", "conclusion": null,
            "url": "https://ci.test/dep", "sha": "cf2f95c1234", "started": "2026-11-16T14:41:00Z", "completed": null}),
        json!({"name": "lint", "status": "completed", "conclusion": "SUCCESS",
            "url": "https://ci.test/lint", "sha": "cf2f95c1234", "started": "2026-11-16T14:42:00Z", "completed": "2026-11-16T14:43:00Z"}),
        json!({"name": "deploy", "status": "IN_PROGRESS", "conclusion": null,
            "url": "https://ci.test/run/3", "sha": "cf2f95c1234", "started": null, "completed": null}),
        json!({"name": "build", "status": "IN_PROGRESS", "conclusion": null,
            "url": "https://ci.test/run/2", "sha": "cf2f95c1234", "started": "2026-11-16T14:50:00Z", "completed": null}),
        json!({"name": "test", "status": "QUEUED", "conclusion": null,
            "url": "https://ci.test/run/1", "sha": "cf2f95c1234", "started": "2026-11-16T14:47:00Z", "completed": null}),
    ];
    let out = Ci::at(None, AT).of(&runs);
    assert_eq!(out["state"], "running");
    assert_eq!(out["running"], 3);
    assert_eq!(
        out["going"],
        json!([
            {"name": "test", "status": "queued", "url": "https://ci.test/run/1", "started": "2026-11-16T14:47:00Z"},
            {"name": "build", "status": "in_progress", "url": "https://ci.test/run/2", "started": "2026-11-16T14:50:00Z"},
            {"name": "deploy", "status": "in_progress", "url": "https://ci.test/run/3", "started": ""},
        ])
    );
    assert_eq!(Ci::at(None, AT).failed("HTTP 502")["going"], json!([]));
}
