//! The parity run of 2026-11-06: the old Python app and `prw` read one scenario (a fixture folder of tests/fixtures/)
//! on the old kit's fake gh, and `tests/parity_run.py` puts out what each shows and where they differ, both ways
//! (dev/specs/rust-parity.md, "The run of both apps"). Here it is run on a quiet scenario, and what it puts out is
//! checked against itself: a difference is a difference of the two views, never of anything else.
use std::collections::{BTreeMap, BTreeSet};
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

/// The value at `path` of a view, where a name of the path may hold dots of its own (a setting's key); None where nothing is.
fn lookup<'a>(view: &'a Value, path: &str) -> Option<&'a Value> {
    if path.is_empty() {
        return Some(view);
    }
    view.as_object()?.iter().find_map(|(name, inside)| {
        let rest = path.strip_prefix(name.as_str())?;
        match rest.strip_prefix('.') {
            Some(deeper) => lookup(inside, deeper),
            None if rest.is_empty() => Some(inside),
            None => None,
        }
    })
}

#[test]
fn health_lists_a_line_per_repo_and_host_and_both_apps_answer_ok() {
    let run = run("parity-quiet");
    let health = at(&run["rust"], "screens.health");
    assert_eq!(health["ok"], true);
    for id in ["config", "login:github.com", "repo:api", "state"] {
        assert_eq!(
            health["checks"][id], "green",
            "{id} is a green line of Health"
        );
    }
    let found: Vec<&Value> = run["differences"]
        .as_array()
        .expect("a list")
        .iter()
        .filter(|found| {
            found["where"]
                .as_str()
                .unwrap_or("")
                .starts_with("screens.health")
        })
        .collect();
    assert!(
        found.is_empty(),
        "Health differs from the old app: {found:?}"
    );
}

#[test]
fn the_header_buttons_the_update_line_and_activity_say_what_the_old_app_said() {
    let run = run("parity-quiet");
    let found: Vec<&Value> = run["differences"]
        .as_array()
        .expect("a list")
        .iter()
        .filter(|found| {
            let place = found["where"].as_str().unwrap_or("");
            place.starts_with("screens.panel") || place.starts_with("screens.activity")
        })
        .collect();
    assert!(found.is_empty(), "the panel or Activity differs: {found:?}");
}

/// Every difference is a difference of the views, each side's own value (or absent), and none is reported twice.
fn differences_are_the_views_own(run: &Value) {
    let found = run["differences"].as_array().expect("a list");
    let mut seen = Vec::new();
    for one in found {
        let path = one["where"].as_str().expect("a place");
        assert!(!seen.contains(&path), "{path} reported twice");
        seen.push(path);
        for (side, shown) in [("old", &one["old"]), ("rust", &one["rust"])] {
            let own = lookup(&run[side], path)
                .cloned()
                .unwrap_or_else(|| Value::from("(absent)"));
            assert_eq!(*shown, own, "{path}: the {side} side");
        }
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
fn a_pr_of_yours_the_app_has_not_met_gets_its_private_review_one_at_a_time_as_in_the_old_app() {
    let run = run("parity-mine-auto");
    let (old, rust) = (&run["old"], &run["rust"]);
    let differs = |wanted: &dyn Fn(&str) -> bool| {
        run["differences"]
            .as_array()
            .expect("a list")
            .iter()
            .any(|found| wanted(found["where"].as_str().unwrap_or_default()))
    };
    // the newest PR (a draft too) starts at once, the other five wait in line, as the old app has it
    assert_eq!(at(rust, "sessions.review-api-315.pr"), 315);
    assert_eq!(at(old, "sessions.review-api-315.pr"), 315);
    for number in 310..=314 {
        let queued = format!("prs.api#{number} mine.queued");
        assert_eq!(at(rust, &queued), "auto", "{queued}");
        assert_eq!(at(old, &queued), at(rust, &queued), "{queued}");
        let merge = format!("prs.api#{number} mine.merge");
        assert_eq!(at(old, &merge), "waits: waits for its private review");
        assert_eq!(at(rust, &merge), at(old, &merge), "{merge}");
        let missing = at(rust, &format!("prs.api#{number} mine.missing"));
        assert_eq!(missing[0], "reviewing: Private review runs · the review");
        assert_eq!(
            missing[0],
            at(old, &format!("prs.api#{number} mine.missing"))[0]
        );
    }
    // only the one review runs: no other session
    let sessions: Vec<&String> = rust["sessions"]
        .as_object()
        .expect("a map")
        .keys()
        .collect();
    assert_eq!(sessions, ["review-api-315"]);
    assert!(!differs(&|path| path.ends_with("mine.queued")));
    assert!(!differs(&|path| path.ends_with("mine.merge")));
    // the review of the draft ended with its finding: the card names it
    assert!(at(rust, "prs.api#315 mine.missing")[0]
        .as_str()
        .is_some_and(|line| line.starts_with("findings: 1 finding")));
    assert!(at(rust, "writes").as_array().is_some_and(|writes| writes
        .iter()
        .all(|call| !call.as_str().unwrap_or_default().contains("reviews"))));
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
    assert_eq!(
        found[1],
        serde_json::json!(["parity-quiet", {}, null, null])
    );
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

/// The keys of the tickets a view's My tickets lists, rows and subtasks, sorted.
fn ticket_keys(view: &Value) -> Vec<String> {
    let mut keys = Vec::new();
    for group in view["screens"]["tickets"]["groups"]
        .as_array()
        .expect("groups")
    {
        for row in group["rows"].as_array().expect("rows") {
            keys.push(row["key"].as_str().expect("a key").to_string());
            for sub in row["subtasks"].as_array().into_iter().flatten() {
                keys.push(sub["key"].as_str().expect("a key").to_string());
            }
        }
    }
    keys.sort();
    keys
}

#[test]
fn both_apps_read_my_tickets_from_one_fake_jira_and_every_call_that_changes_jira_is_listed() {
    let run = run("parity-tickets");
    for side in ["old", "rust"] {
        assert_eq!(
            ticket_keys(&run[side]),
            ["API-11", "API-7", "API-8", "API-9"],
            "{side} lists the sprint's tickets and a subtask"
        );
        assert_eq!(
            run[side]["jira"]["unanswered"],
            serde_json::json!([]),
            "{side} asked Jira nothing the fake could not answer"
        );
        assert!(
            run[side]["jira"]["writes"].is_array(),
            "{side} lists the calls that change Jira"
        );
    }
    differences_are_the_views_own(&run);
}

/// Every leaf of `view` by its path ("[0].rows[1].key"), arrays by position.
fn leaves(view: &Value, path: String, into: &mut BTreeMap<String, Value>) {
    match view {
        Value::Object(all) => all
            .iter()
            .for_each(|(name, inside)| leaves(inside, format!("{path}.{name}"), into)),
        Value::Array(all) => all
            .iter()
            .enumerate()
            .for_each(|(at, inside)| leaves(inside, format!("{path}[{at}]"), into)),
        leaf => {
            into.insert(path, leaf.clone());
        }
    }
}

#[test]
fn my_tickets_says_what_the_old_app_said_row_by_row_but_for_what_decisions_records() {
    let run = run("parity-tickets");
    let (old, rust) = (
        at(&run["old"], "screens.tickets"),
        at(&run["rust"], "screens.tickets"),
    );
    // the sprint's note counts the subtask, its id is the sprint's number
    let (was, now) = (&old["groups"][0], &rust["groups"][0]);
    assert_eq!(now["id"], "active:42");
    assert_eq!(now["id"], was["id"]);
    assert_eq!(now["note"], was["note"]);
    // the story carries the Start button and its subtask none; your own rows name you; decisions are in the side
    let story = &now["rows"][0];
    assert_eq!(story["button"]["label"], "Start");
    assert!(story["subtasks"][0]["button"].is_null());
    assert_eq!(
        story["side"]["assignee"],
        was["rows"][0]["side"]["assignee"]
    );
    assert_eq!(story["side"]["decisions"], serde_json::json!([]));
    assert!(
        rust.get("decisions").is_none(),
        "the page reads none: {rust}"
    );
    // what is left on the tab is what DECISIONS records ("My tickets shows the last list at once", 2026-10-30: `kept`,
    // `checking`, "as of HH:MM")
    let mut left: Vec<&str> = run["differences"]
        .as_array()
        .expect("a list")
        .iter()
        .filter_map(|found| found["where"].as_str())
        .filter(|place| place.starts_with("screens.tickets") && *place != "screens.tickets.groups")
        .collect();
    left.sort_unstable();
    assert_eq!(
        left,
        [
            "screens.tickets.checking",
            "screens.tickets.kept",
            "screens.tickets.lastRead"
        ]
    );
    // and the rows differ only where other items own it: the Jira move's line and the PR line of the ticket's steps
    let (mut before, mut after) = (BTreeMap::new(), BTreeMap::new());
    leaves(&old["groups"], String::new(), &mut before);
    leaves(&rust["groups"], String::new(), &mut after);
    let paths: BTreeSet<&String> = before.keys().chain(after.keys()).collect();
    let wrong: Vec<&&String> = paths
        .iter()
        .filter(|path| before.get(**path) != after.get(**path))
        .filter(|path| !path.contains(".jira") && !path.ends_with(".now.text"))
        .collect();
    assert!(wrong.is_empty(), "My tickets differs at {wrong:?}");
}

#[test]
fn a_scenario_with_no_jira_has_no_jira_calls_and_the_screens_are_read_from_both_apps_cleaned_of_the_run(
) {
    let run = run("parity-quiet");
    for side in ["old", "rust"] {
        assert_eq!(
            run[side]["jira"],
            serde_json::json!({}),
            "{side}: no fake Jira"
        );
        for screen in [
            "settings", "activity", "panel", "health", "usage", "whatsnew", "tickets",
        ] {
            assert!(
                run[side]["screens"][screen].is_object(),
                "{side} serves the {screen} screen"
            );
        }
        let all = run[side]["screens"].to_string();
        assert!(
            !all.contains("pr-watch-sandbox"),
            "{side}: the sandbox's folder is scrubbed"
        );
    }
    // what both say alike is not reported
    assert_eq!(
        at(&run["old"], "screens.settings.config.me"),
        at(&run["rust"], "screens.settings.config.me")
    );
    assert!(!run["differences"]
        .as_array()
        .expect("a list")
        .iter()
        .any(|found| found["where"] == "screens.settings.config.me"));
    differences_are_the_views_own(&run);
}

#[test]
fn after_a_push_both_apps_check_again_and_review_the_pushed_pr_alone() {
    let run = run("parity-reviewed-push");
    for side in ["old", "rust"] {
        let after = &run[side]["afterPush"];
        let made = writes(after);
        assert!(
            made.contains(&"POST repos/acme/api/pulls/302/reviews"),
            "{side} locks #302 after its push: {made:?}"
        );
        for other in [301, 304, 305, 307] {
            assert!(
                !made
                    .iter()
                    .any(|call| call.contains(&format!("/pulls/{other}/"))),
                "{side} leaves #{other} alone: {made:?}"
            );
        }
        assert!(
            after["sessions"]
                .as_object()
                .expect("sessions")
                .values()
                .any(|session| session["pr"] == 302 && session["job"] == "review"),
            "{side} started the review session of #302"
        );
    }
    // the pass leaves one trail on GitHub: the lock's two edits and its one dismissal, the same words on the card, one name
    let rust = writes(&run["rust"]["afterPush"]);
    let count = |end: &str| rust.iter().filter(|call| call.ends_with(end)).count();
    assert_eq!(count("/reviews/9001"), 2, "two edits of the lock: {rust:?}");
    assert_eq!(
        count("/reviews/9001/dismissals"),
        1,
        "one dismissal: {rust:?}"
    );
    assert_eq!(writes(&run["old"]["afterPush"]), rust);
    assert!(run["differences"]
        .as_array()
        .expect("a list")
        .iter()
        .all(|found| !found["where"]
            .as_str()
            .is_some_and(|at| at.starts_with("afterPush.prs.") && at.ends_with(".reason"))));
    assert!(run["rust"]["afterPush"]["sessions"]["review-api-302"].is_object());
    // the first look wrote nothing on either side: the second check is the push's
    for side in ["old", "rust"] {
        assert!(
            writes(&run[side]).is_empty(),
            "{side}: nothing before the push"
        );
    }
    differences_are_the_views_own(&run);
}

#[test]
fn the_fake_jira_answers_by_rule_keeps_every_call_and_lists_the_writes_alone() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("the repo's root");
    let script = r#"
import json, sys, urllib.request
sys.path.insert(0, 'tests/fake-gh')
import fakejira
j = fakejira.Jira([
    {'method': 'GET', 'path': '/rest/api/3/myself', 'body': {'accountId': 'me'}},
    {'method': 'POST', 'path': '/rest/api/3/search/jql', 'contains': 'mine', 'body': {'issues': [1]}},
    {'method': 'GET', 'path': '/x.xml', 'text': '<rss/>'},
    {'method': 'POST', 'path': '/rest/api/3/issue/A-1/transitions', 'body': {}}])
def ask(method, path, body=None):
    return urllib.request.urlopen(urllib.request.Request(j.url + path, data=body, method=method))
out = [ask('GET', '/rest/api/3/myself').read().decode(),
       ask('POST', '/rest/api/3/search/jql', b'mine').read().decode(),
       ask('POST', '/rest/api/3/search/jql', b'other').read().decode(),
       ask('GET', '/x.xml').read().decode(),
       ask('POST', '/rest/api/3/issue/A-1/transitions', b'{}').status]
try:
    ask('GET', '/nope')
except Exception as failure:
    out.append(str(failure))
print(json.dumps([out, j.writes(), j.unanswered, len(j.seen)]))
j.stop()
"#;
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
    assert_eq!(
        found[0][0], "{\"accountId\": \"me\"}",
        "the first rule that fits"
    );
    assert_eq!(
        found[0][1], "{\"issues\": [1]}",
        "a search by a piece of its body"
    );
    assert_eq!(
        found[0][2], "{\"issues\": [], \"isLast\": true}",
        "a search no rule fits is empty"
    );
    assert_eq!(found[0][3], "<rss/>", "a text rule");
    assert_eq!(found[0][4], 200);
    assert!(found[0][5].as_str().expect("an error").contains("404"));
    assert_eq!(
        found[1].as_array().expect("writes").len(),
        1,
        "a POST that is no search is a write"
    );
    assert_eq!(found[2], serde_json::json!(["GET /nope"]));
    assert_eq!(found[3], 6, "every call is kept");
}

#[test]
fn a_scenario_with_a_git_remote_lists_its_refs_after_each_app_and_the_old_app_rebases_the_pr_behind_main(
) {
    let run = run("parity-git-rebase");
    for side in ["old", "rust"] {
        let refs = &run[side]["remote"];
        for name in ["main", "feature-310", "feature-312"] {
            assert!(
                refs[format!("refs/heads/{name}")].is_object(),
                "{side} lists the remote's {name}"
            );
        }
        assert_eq!(
            refs["refs/heads/feature-312"]["moved"], false,
            "{side} never pushes the PR that conflicts"
        );
        assert_eq!(
            refs["refs/heads/main"]["moved"], false,
            "{side} leaves main alone"
        );
        assert_eq!(
            run[side]["unanswered"],
            serde_json::json!([]),
            "{side} asked the fake gh nothing it could not answer"
        );
    }
    // the old app wins every difference: it rebases the PR behind main and force-pushes it with a lease
    let old = &run["old"]["remote"]["refs/heads/feature-310"];
    assert_eq!(old["moved"], true);
    assert_eq!(old["onMain"], true);
    assert_eq!(old["commits"], serde_json::json!(["change on feature-310"]));
    // and so does prw: the same tree, the same writes (the comment, the review asked again), no ref or write differs
    assert_eq!(run["rust"]["remote"]["refs/heads/feature-310"], *old);
    assert_eq!(writes(&run["rust"]), writes(&run["old"]));
    for one in run["differences"].as_array().expect("a list") {
        let place = one["where"].as_str().expect("a place");
        assert!(
            !place.starts_with("remote.") && place != "writes",
            "{place} differs"
        );
    }
    differences_are_the_views_own(&run);
}
