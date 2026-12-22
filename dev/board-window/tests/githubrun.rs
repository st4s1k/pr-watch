use prw_dev::githubrun::{first_error, Step};
use serde_json::json;

const LOG: &str = "2026-11-07T18:43:01.1234567Z ##[group]Run cargo clippy\n\
2026-11-07T18:43:09.1234567Z error: method `options` is never used\n\
2026-11-07T18:43:09.1234567Z   --> crates/core/src/notify.rs:27:5\n\
2026-11-07T18:43:10.1234567Z ##[error]Process completed with exit code 101.";

#[test]
fn first_error_names_the_step_the_error_and_its_file() {
    let steps = Step::all_of(&json!({ "steps": [
        { "name": "Build", "conclusion": "success" },
        { "name": "Clippy", "conclusion": "failure" }
    ]}));
    assert_eq!(
        first_error(&steps, LOG),
        "Clippy: method `options` is never used, crates/core/src/notify.rs:27"
    );
    assert_eq!(
        first_error(
            &steps,
            "2026-11-07T18:43:09.1Z error[E0308]: mismatched types\nno place"
        ),
        "Clippy: mismatched types"
    );
    assert_eq!(
        first_error(
            &[],
            "2026-11-07T18:43:10.1Z ##[error]Process completed with exit code 1."
        ),
        "Process completed with exit code 1."
    );
    assert_eq!(first_error(&steps, "nothing to see"), "Clippy");
}

#[test]
fn a_job_with_no_steps_yet_has_none() {
    assert!(Step::all_of(&json!({ "name": "linux" })).is_empty());
}
