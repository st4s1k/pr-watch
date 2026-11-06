//! The parity run of 2026-11-06: the old Python app and `prw` read one scenario (a fixture folder of tests/fixtures/)
//! on the old kit's fake gh, and `tests/parity_run.py` puts out what each shows and where they differ, both ways
//! (dev/specs/rust-parity.md, "The run of both apps"). Here it is run on a quiet scenario, and what it puts out is
//! checked against itself: a difference is a difference of the two views, never of anything else.
use std::path::Path;
use std::process::Command;

use serde_json::Value;

/// `tests/parity_run.py <fixture> <prw>` from the repo's root; its answer.
fn run(fixture: &str) -> Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("the repo's root");
    let done = Command::new("/usr/bin/python3")
        .args([
            "-B",
            "tests/parity_run.py",
            fixture,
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

/// The value at `path` ("prs.api#212 reviews.reason") of a view.
fn at<'a>(view: &'a Value, path: &str) -> &'a Value {
    path.split('.').fold(view, |found, name| &found[name])
}

#[test]
fn the_two_apps_read_one_scenario_and_the_run_names_where_their_screens_differ() {
    let run = run("parity-quiet");
    let (old, rust) = (&run["old"], &run["rust"]);
    // both apps list both PRs, under the same list
    for key in ["api#199 mine", "api#212 reviews"] {
        assert!(old["prs"][key].is_object(), "the old app lists {key}");
        assert!(rust["prs"][key].is_object(), "prw lists {key}");
    }
    // what both say alike is not reported
    for path in [
        "prs.api#212 reviews.reason",
        "prs.api#212 reviews.turn",
        "prs.api#212 reviews.title",
        "prs.api#199 mine.title",
        "writes",
        "sessions",
    ] {
        assert_eq!(at(old, path), at(rust, path), "{path}");
        assert!(
            !run["differences"]
                .as_array()
                .expect("a list")
                .iter()
                .any(|found| found["where"] == path),
            "{path} is the same on both sides"
        );
    }
    // every difference is a difference of the views, each side's own value (or absent), and none is reported twice
    let found = run["differences"].as_array().expect("a list");
    let mut seen = Vec::new();
    for one in found {
        let path = one["where"].as_str().expect("a place");
        assert!(!seen.contains(&path), "{path} reported twice");
        seen.push(path);
        assert_eq!(one["old"], *at(old, path), "{path}: the old side");
        assert_eq!(one["rust"], *at(rust, path), "{path}: the Rust side");
    }
}

#[test]
fn a_thing_only_one_app_shows_or_does_is_a_difference_both_ways() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("the repo's root");
    let script = "import json, sys; sys.path.insert(0, 'tests'); import parity_run as p; \
        old = {'sessions': [], 'writes': ['POST a'], 'prs': {'x': {'turn': 'me'}}}; \
        rust = {'sessions': ['review x'], 'writes': ['POST a'], 'prs': {'x': {'turn': 'queued'}, 'y': {'turn': 'me'}}}; \
        print(json.dumps(p.differences(old, rust)))";
    let done = Command::new("/usr/bin/python3")
        .args(["-B", "-c", script])
        .current_dir(root)
        .output()
        .expect("python3 runs");
    assert!(
        done.status.success(),
        "{}",
        String::from_utf8_lossy(&done.stderr)
    );
    let found: Vec<(String, Value, Value)> = serde_json::from_slice::<Vec<Value>>(&done.stdout)
        .expect("JSON")
        .into_iter()
        .map(|one| {
            (
                one["where"].as_str().unwrap().to_string(),
                one["old"].clone(),
                one["rust"].clone(),
            )
        })
        .collect();
    assert_eq!(
        found,
        [
            ("prs.x.turn".to_string(), "me".into(), "queued".into()),
            (
                "prs.y".to_string(),
                "(absent)".into(),
                serde_json::json!({"turn": "me"})
            ),
            (
                "sessions".to_string(),
                serde_json::json!([]),
                serde_json::json!(["review x"])
            ),
        ]
    );
    // the other way: a thing only the old app shows
    let reversed = script.replace("p.differences(old, rust)", "p.differences(rust, old)");
    let back = Command::new("/usr/bin/python3")
        .args(["-B", "-c", &reversed])
        .current_dir(root)
        .output()
        .expect("python3 runs");
    let back: Vec<Value> = serde_json::from_slice(&back.stdout).expect("JSON");
    assert!(back
        .iter()
        .any(|one| one["where"] == "prs.y" && one["rust"] == "(absent)"));
}
