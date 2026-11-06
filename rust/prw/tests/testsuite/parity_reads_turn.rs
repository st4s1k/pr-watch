//! A teammate's PR reads as the old app read it, end to end: `tests/parity_run.py` runs the old Python app and `prw` on
//! two scenarios (the fake gh) and every PR of someone else says the same turn and the same reason on both sides:
//! "New PR by <name>" for a PR just met, the author's name and not the login, and "Reviewing · step 4 of 6 · Find" for
//! a PR whose lock stands.
use std::path::Path;
use std::process::Command;

use serde_json::Value;

fn run(scenario: &str) -> Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("the repo's root");
    let done = Command::new("/usr/bin/python3")
        .args([
            "-B",
            "tests/parity_run.py",
            scenario,
            env!("CARGO_BIN_EXE_prw"),
        ])
        .current_dir(root)
        .output()
        .expect("python3 runs");
    assert!(
        done.status.success(),
        "the parity run failed: {}",
        String::from_utf8_lossy(&done.stderr)
    );
    serde_json::from_slice(&done.stdout).expect("the run answers JSON")
}

/// Every PR the old app lists for review says, on both sides, the same turn and reason; the places it checked.
fn alike(run: &Value) -> Vec<String> {
    let mut checked = Vec::new();
    for (key, old) in run["old"]["prs"].as_object().expect("PRs") {
        if !key.ends_with(" reviews") {
            continue;
        }
        for field in ["turn", "reason"] {
            assert_eq!(old[field], run["rust"]["prs"][key][field], "{key} {field}");
            checked.push(format!("{key} {field}"));
        }
    }
    let said = run["differences"].as_array().expect("a list");
    assert!(
        !said
            .iter()
            .any(|found| found["where"].as_str().is_some_and(|place| place
                .ends_with("reviews.turn")
                || place.ends_with("reviews.reason"))),
        "the run names a turn or reason that differs: {said:?}"
    );
    checked
}

#[test]
fn a_teammates_pr_says_the_turn_and_reason_the_old_app_said_in_both_scenarios() {
    let default = run("default");
    alike(&default);
    let reason = |key: &str| default["rust"]["prs"][key]["reason"].clone();
    assert_eq!(reason("web#80 reviews"), "New PR by James Okafor");
    assert_eq!(reason("api#214 reviews"), "Reviewing · step 4 of 6 · Find");
    assert_eq!(
        default["rust"]["prs"]["api#214 reviews"]["turn"],
        "reviewing"
    );
    assert_eq!(
        default["rust"]["summary"]["yourTurn"],
        default["old"]["summary"]["yourTurn"]
    );

    let quiet = run("parity-reviewed-quiet");
    assert!(
        alike(&quiet).len() >= 10,
        "the quiet scenario lists its PRs"
    );
}
