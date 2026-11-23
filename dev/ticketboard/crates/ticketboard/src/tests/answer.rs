use std::path::Path;

use serde_json::{json, Value};

use super::*;
use crate::clock;
use crate::facts::{text, Facts};
use crate::fake::{fixture_board, fixture_json, Fake, CWD, TICKETS};

const AWAY: &str = "/work/acme-architecture";

fn ask() -> Value {
    json!({"key": "", "seen": {}, "now": "12:52"})
}

fn answer(fake: &Fake, cwd: &str, ask: &Value) -> Value {
    board(fake, Path::new(cwd), Path::new(TICKETS), ask)
}

/// `got` is `want`: field by field first, so the failing field shows, then the fields' names, then the whole.
fn assert_same(what: &str, got: &Value, want: &Value) {
    for (key, value) in want.as_object().expect("an object") {
        assert_eq!(&got[key], value, "{what}: field {key}");
    }
    let names = |v: &Value| -> Vec<String> {
        v.as_object().expect("an object").keys().cloned().collect()
    };
    assert_eq!(names(got), names(want), "{what}: the fields");
    assert_eq!(got, want, "{what}");
}

/// A scenario's world (tests/fixture/scenarios.json): the fixture with facts and files changed, a file's text edited,
/// and outside git when it says so.
fn world(scenario: &Value) -> Fake {
    let mut fake = Fake::new().with(scenario["facts"].clone(), scenario["files"].clone());
    for edit in scenario["edits"].as_array().into_iter().flatten() {
        let [path, old, new] = [0, 1, 2].map(|at| edit[at].as_str().expect("a text"));
        fake = fake.edit(path, |text| {
            assert!(text.contains(old), "{path} has no {old:?}");
            text.replace(old, new)
        });
    }
    fake.outside_git = scenario["outside_git"] == true;
    fake
}

#[test]
fn the_board_equals_the_fixtures_board_js() {
    assert_same(
        "the fixture",
        &answer(&Fake::new(), CWD, &ask()),
        &fixture_board(),
    );
}

#[test]
fn the_board_equals_the_typescript_readers_in_every_made_up_world() {
    let (scenarios, boards) = (
        fixture_json("scenarios.json"),
        fixture_json("boards.json"),
    );
    let scenarios = scenarios.as_array().expect("a list of scenarios");
    assert_eq!(
        boards.as_object().map(|b| b.len()),
        Some(scenarios.len()),
        "a board for each scenario, none more: run node tools/fixture.mjs"
    );
    for scenario in scenarios {
        let name = text(scenario, "name");
        let cwd = scenario["cwd"].as_str().unwrap_or(CWD);
        let got = answer(&world(scenario), cwd, &scenario["ask"]);
        assert_same(&name, &got, &boards[&name]);
    }
}

#[test]
fn no_seen_gives_no_jira_card() {
    for seen in [json!(null), json!(0)] {
        let got = answer(&Fake::new(), CWD, &json!({"key": "", "seen": seen}));
        assert_eq!(got["jira"], Value::Null);
        assert_eq!(got["ok"], true);
        assert_eq!(got["story"]["key"], "ABC-100");
        assert_eq!(got["subtasks"].as_array().map(Vec::len), Some(3));
    }
    let absent = answer(&Fake::new(), CWD, &json!({"key": ""}));
    assert_eq!(absent["jira"], Value::Null);
}

#[test]
fn a_key_with_no_story_gives_the_repos_stories_to_pick_from() {
    let got = answer(
        &Fake::new(),
        CWD,
        &json!({"key": "ABC-999", "seen": {}, "now": "12:52"}),
    );
    assert_eq!(got["ok"], false);
    assert!(got["why"].as_str().expect("a line").contains("ABC-999"));
    assert_eq!(got["service"], "acme-invoices");
    assert_eq!(got["repo"], "invoices");
    let keys: Vec<&Value> = got["stories"]
        .as_array()
        .expect("stories")
        .iter()
        .map(|s| &s["key"])
        .collect();
    assert_eq!(keys, ["ABC-100", "ABC-110", "ABC-140", "ABC-130"]);
    assert_eq!(got["stories"][0]["shown"], false); // nothing is shown: no story is picked
    assert_eq!(got["no_story"], json!(["feature/ABC-99", "feature/ABC-98"]));
    assert_eq!(got["me"], json!({"name": "ABC-100", "sessionId": "s-own"}));
    assert_eq!(got.as_object().map(|o| o.len()), Some(7));
}

#[test]
fn outside_git_says_only_why() {
    let mut fake = Fake::new();
    fake.outside_git = true;
    let got = answer(&fake, "/tmp", &ask());
    assert_eq!(got.as_object().map(|o| o.len()), Some(2));
    assert_eq!(got["ok"], false);
    assert!(got["why"]
        .as_str()
        .expect("a line")
        .contains("is not a git repository"));
}

#[test]
fn away_gives_only_who_this_session_is() {
    let got = answer(&Fake::new(), AWAY, &json!({"key": ""}));
    assert_eq!(got["ok"], false);
    assert!(got["why"].is_string());
    assert_eq!(got["me"], json!({"name": "ABC-100", "sessionId": "s-own"}));
    assert_eq!(got.as_object().map(|o| o.len()), Some(3));
}

#[test]
fn now_is_the_clock_when_the_ask_has_none() {
    let fake = Fake::new();
    let minutes = clock::local_minutes(fake.now_ms().div_euclid(1000));
    let want = format!("{:02}:{:02}", minutes / 60, minutes % 60);
    let got = answer(&fake, CWD, &json!({"key": "", "seen": {}}));
    assert_eq!(got["now"], want);
}
