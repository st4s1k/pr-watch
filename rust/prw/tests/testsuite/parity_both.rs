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
    differences_are_the_views_own(&run);
}

/// Every difference is a difference of the views, each side's own value (or absent), and none is reported twice.
fn differences_are_the_views_own(run: &Value) {
    let found = run["differences"].as_array().expect("a list");
    let mut seen = Vec::new();
    for one in found {
        let path = one["where"].as_str().expect("a place");
        assert!(!seen.contains(&path), "{path} reported twice");
        seen.push(path);
        assert_eq!(one["old"], *at(&run["old"], path), "{path}: the old side");
        assert_eq!(
            one["rust"],
            *at(&run["rust"], path),
            "{path}: the Rust side"
        );
    }
}

/// The calls that change GitHub, as one side's view lists them.
fn writes(view: &Value) -> Vec<&str> {
    view["writes"]
        .as_array()
        .expect("a list")
        .iter()
        .map(|call| call.as_str().expect("a call"))
        .collect()
}

#[test]
fn a_scenario_is_a_fixture_with_its_switches_and_both_apps_merge_the_same_pr_and_no_other() {
    let run = run("parity-merge");
    for side in ["old", "rust"] {
        let made = writes(&run[side]);
        assert!(
            made.contains(&"MERGE pr merge 199"),
            "{side} merges the approved green PR: {made:?}"
        );
        for number in [201, 202, 203, 204] {
            assert!(
                !made.contains(&format!("MERGE pr merge {number}").as_str()),
                "{side} leaves #{number} (another base, no approval, a failing build, a draft)"
            );
        }
    }
    // the scenario's switches reached both apps: Auto review was off in it, so neither started a session
    assert_eq!(run["old"]["sessions"], run["rust"]["sessions"]);
    assert_eq!(run["old"]["unanswered"], run["rust"]["unanswered"]);
    differences_are_the_views_own(&run);
}

#[test]
fn a_pr_of_yours_says_the_merge_line_and_what_is_missing_in_the_old_words() {
    let merge = run("parity-merge");
    for path in [
        "prs.api#202 mine.merge",
        "prs.api#202 mine.missing",
        "prs.api#203 mine.merge",
        "prs.api#203 mine.missing",
    ] {
        assert_eq!(at(&merge["old"], path), at(&merge["rust"], path), "{path}");
    }
    assert_eq!(
        at(&merge["rust"], "prs.api#202 mine.merge"),
        "waits: waits for an approval"
    );
    assert_eq!(
        at(&merge["rust"], "prs.api#203 mine.missing")[1],
        "failing: build failed · you · you"
    );
    // Merge off (the default): no merge line at all
    let quiet = run("default");
    for path in ["prs.api#199 mine.merge", "prs.api#199 mine.missing"] {
        assert_eq!(at(&quiet["old"], path), at(&quiet["rust"], path), "{path}");
    }
    assert_eq!(at(&quiet["rust"], "prs.api#199 mine.merge"), "None: None");
}

#[test]
fn with_auto_review_off_neither_app_starts_a_session_or_writes_on_a_history_of_your_reviews() {
    let run = run("parity-reviewed-quiet");
    for side in ["old", "rust"] {
        assert_eq!(
            run[side]["sessions"],
            serde_json::json!({}),
            "{side} starts no session"
        );
        assert!(
            writes(&run[side]).is_empty(),
            "{side} writes nothing to GitHub"
        );
        assert!(
            run[side]["prs"]["api#302 reviews"].is_object(),
            "{side} lists the PR with your change request"
        );
    }
    differences_are_the_views_own(&run);
}

#[test]
fn a_scenario_name_gives_its_fixture_and_its_switches_and_a_bare_fixture_name_gives_no_switches() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("the repo's root");
    let script = "import json, sys; sys.path.insert(0, 'tests'); import parity_run as p; \
        into = {'auto_review': {'on': True, 'max_lines': 400}}; p.merged(into, {'auto_review': {'on': False}}); \
        print(json.dumps([p.scenario('parity-merge'), p.scenario('parity-quiet'), into]))";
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
    let found: Value = serde_json::from_slice(&done.stdout).expect("JSON");
    assert_eq!(found[0][0], "parity-mine");
    assert_eq!(found[0][1]["auto_merge"]["on"], true);
    assert_eq!(found[1], serde_json::json!(["parity-quiet", {}]));
    assert_eq!(
        found[2],
        serde_json::json!({"auto_review": {"on": false, "max_lines": 400}}),
        "a switch changes, the rest stays"
    );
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
