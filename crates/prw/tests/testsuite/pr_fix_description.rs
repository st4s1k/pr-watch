//! Findings about a PR's description, end to end: the finished review session is told nothing and does not hold the
//! fix session back; the fix session is told the text of each finding, asks PR Watch to edit the description
//! with `prw pr-edit` (never `--base`; `gh pr edit` is refused), and closes the findings by that edit. `prw` runs as a program with the fake gh and fake claude.
use crate::common;

use crate::claimed_ticket::{story_read, yours};
use common::ghworld::{answer, node, world_for};
use common::gitworld::{kept, remote, BRANCH, TITLE};
use common::server::Server;
use common::{tag_env, World};
use serde_json::{json, Value};
use testkit::Run;

const T0: &str = "2026-11-02T10:00:00Z";
const T2: &str = "2026-11-02T10:02:00Z";
const T11: &str = "2026-11-02T10:11:00Z";
const T12: &str = "2026-11-02T10:12:00Z";
const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_review": {"on": true, "mine": {"on": false}, "at_once": {"prs": 1, "mine": 1}}}"#;
const REVIEW: &str = "ORD-5-orders-167-review";
const FIX: &str = "ORD-5-orders-167-fix";
const F1: &str = "orders-167-f1";
const F2: &str = "orders-167-f2";

fn github(w: &World, head: &str) {
    let fields = json!({"headRefOid": head, "headRefName": BRANCH});
    w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "167\n".into()),
            answer(&["pr", "edit"], &[], String::new()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&[(167, node(167, "me", TITLE, fields))]).to_string()),
        ]})
        .to_string(),
    );
}

/// `prw <words>` at `now`, the session files of `tag` on.
fn prw(w: &World, tag: &str, now: &str, words: &[&str]) -> Run {
    *w.now.borrow_mut() = now.into();
    let (args, log) = (w.log(&format!("{tag}-args")), w.log(tag));
    let mut env = tag_env(&args, &log).to_vec();
    env.push(("PRW_ZONE_OFFSET_MINUTES", "0"));
    w.run(&env, "", words)
}

fn ok(run: &Run) {
    assert_eq!(run.code, 0, "{}", run.err);
}

fn refused(run: &Run) -> String {
    assert_eq!(
        (run.code, run.err.lines().count()),
        (1, 1),
        "{} {}",
        run.out,
        run.err
    );
    run.err.trim().to_string()
}

fn state_of(w: &World, item: &str) -> String {
    let list = w.s.prw(&["state", "items", "orders#167", "--json"]).json();
    list["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["item"] == item)
        .map_or_else(String::new, |i| i["state"].as_str().unwrap().into())
}

fn log_of(w: &World, tag: &str) -> String {
    std::fs::read_to_string(w.log(tag)).unwrap_or_default()
}

fn hook(w: &World, folder: &str, command: &str) -> Run {
    let limits = json!({"kind": "fix", "folders": [folder], "jira_keys": []}).to_string();
    let call = json!({"tool_name": "Bash", "tool_input": {"command": command}, "cwd": folder});
    w.s.prw_with(&[], &call.to_string(), &["guard", &limits])
}

/// A private review of PR 167 at `head` ends with `found`: the PR is in Fixing, the review session open and idle.
fn reviewed(w: &World, head: &str, found: &Value) {
    *w.now.borrow_mut() = T2.into();
    let server = Server::start(&w.s, &[("PRW_NOW", T2), ("PRW_ZONE_OFFSET_MINUTES", "0")]);
    let press = server.api(
        "POST",
        "/api/action",
        &json!({"action": "review-mine", "repo": "orders", "pr": 167}),
    );
    assert_eq!(press.json()["ok"], true, "{}", press.body);
    server.stop();
    let session = |words: &[&str]| w.run(&[("PR_WATCH_BACKGROUND", REVIEW)], "", words);
    let start = session(&["review", "self-start", "orders", "167"]);
    ok(&start);
    let file = start
        .out
        .lines()
        .find_map(|l| l.strip_prefix("findings file: "))
        .expect("a findings file");
    std::fs::write(
        file,
        json!({"head": head, "summary": "two", "findings": found, "fixed": []}).to_string(),
    )
    .unwrap();
    ok(&session(&[
        "review", "self-end", "orders", "167", "--file", file,
    ]));
    assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
}

#[test]
fn findings_about_the_description_go_to_the_fix_session_which_edits_it() {
    let w = World::new(CONFIG);
    common::auto_on(&w.s, "orders#167");
    let remote = remote(&w.s);
    github(&w, &remote.head);
    ok(&prw(&w, "rev", T0, &["check", "--once"]));

    // a private review ends with two findings about the description; its session stays open and idle
    let found = json!([
        {"where": "description", "title": "Say what changes", "problem": "The description names no change.",
         "fix": "Add one line of what changes for the user.", "severity": "minor"},
        {"where": "title", "title": "Name the ticket", "problem": "The title has no ticket key.",
         "fix": "Start the title with ORD-5.", "severity": "minor"},
    ]);
    reviewed(&w, &remote.head, &found);

    // 9 minutes in Fixing: nothing starts; the review session is told nothing, ever
    ok(&prw(&w, "rev", T11, &["check", "--once"]));
    assert!(w.session(FIX).is_none(), "9 minutes is not 10");

    // 10 minutes: the fix session starts although the review session lives
    ok(&prw(&w, "fix", T12, &["check", "--once"]));
    assert!(w.session(FIX).is_some(), "{:?}", w.sessions());
    assert!(
        w.session(REVIEW).is_some(),
        "the finished review session lives"
    );
    assert!(
        !log_of(&w, "rev").contains("has work for you"),
        "{}",
        log_of(&w, "rev")
    );
    let prompt = w.launched("fix")["args"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .to_string();
    for told in [
        "The description names no change.",
        "Add one line of what changes",
        "The title has no ticket key.",
    ] {
        assert!(prompt.contains(told), "{told}: {prompt}");
    }
    let open = prw(&w, "fix", T12, &["open", "orders", "167"]);
    ok(&open);
    for told in [
        F1,
        F2,
        "Say what changes",
        "The description names no change.",
        "Start the title with ORD-5.",
    ] {
        assert!(open.out.contains(told), "{told}: {}", open.out);
    }

    // nothing edited yet: the mark is refused; the body edit is allowed, `--base` is not
    let say = |id: &str| {
        prw(
            &w,
            "fix",
            T12,
            &["settled", "orders", "167", id, "no-code", "Edited."],
        )
    };
    assert!(refused(&say(F1)).contains("prw pr-edit"));
    let folder =
        w.s.state()
            .join("checkouts")
            .join("orders-167")
            .display()
            .to_string();
    assert_eq!(
        hook(&w, &folder, "gh pr edit 167 --body-file body.md").code,
        2
    );
    assert_eq!(hook(&w, &folder, "gh pr edit 167 --title ORD-5:x").code, 2);
    for banned in [
        "gh pr edit 167 --base main",
        "gh pr edit 167 -B main",
        "gh pr merge 167",
        "gh pr review 167",
    ] {
        assert_eq!(hook(&w, &folder, banned).code, 2, "{banned}");
    }

    // PR Watch makes the edit the session asks for, and it closes both findings, with no push
    std::fs::write(w.s.home().join("body.md"), "new\n").unwrap();
    let body = w.s.home().join("body.md").display().to_string();
    ok(&w.run(
        &[("PR_WATCH_BACKGROUND", FIX)],
        "",
        &["pr-edit", "orders#167", "--body-file", &body],
    ));
    ok(&say(&format!("{F1},{F2}")));
    assert_eq!(state_of(&w, F1), "done");
    assert_eq!(state_of(&w, F2), "done");
    let pushes =
        w.s.gh_calls()
            .iter()
            .filter(|c| c.join(" ").contains("push"))
            .count();
    assert_eq!(pushes, 0);
}

const BOARD: &str = "UPL-018-orders";

/// PR 167 in Fixing with one finding about its description, and ORD-5 read as a subtask of the story "UPL-018".
fn one_description_finding() -> World {
    let w = World::new(CONFIG);
    let remote = remote(&w.s);
    github(&w, &remote.head);
    ok(&prw(&w, "rev", T0, &["check", "--once"]));
    let found = json!([
        {"where": "description", "title": "Tests section is out of date", "problem": "It names a test that is gone.",
         "fix": "Name the tests of this PR.", "severity": "minor"},
    ]);
    reviewed(&w, &remote.head, &found);
    story_read(&w);
    w
}

/// `prw pr-edit orders#167 <flags>` from a shell with no `PR_WATCH_BACKGROUND`, as a session of yours says it.
fn your_edit(w: &World, flags: &[&str]) -> Run {
    let mut words = vec!["pr-edit", "orders#167"];
    words.extend_from_slice(flags);
    prw(w, "yours", T2, &words)
}

fn body_file(w: &World) -> String {
    let file = w.s.home().join("body.md");
    std::fs::write(&file, "new\n").unwrap();
    file.display().to_string()
}

fn edits(w: &World) -> Vec<String> {
    w.s.gh_calls()
        .iter()
        .map(|call| call.join(" "))
        .filter(|call| call.starts_with("pr edit"))
        .collect()
}

#[test]
fn a_session_of_yours_that_holds_the_pr_edits_the_description_and_closes_the_finding() {
    let w = one_description_finding();
    yours(&w, BOARD, &w.folder("elsewhere"));
    let body = body_file(&w);
    ok(&your_edit(&w, &["--body-file", &body]));
    assert_eq!(
        edits(&w),
        [format!("pr edit 167 -R acme/orders --body-file {body}")]
    );
    let said = prw(
        &w,
        "yours",
        T2,
        &["settled", "orders", "167", F1, "no-code"],
    );
    ok(&said);
    assert_eq!(said.out.trim(), format!("orders#167: {F1} done"));
    assert_eq!(state_of(&w, F1), "done");
}

#[test]
fn with_no_session_of_yours_on_the_pr_the_edit_is_refused_by_the_pr_s_name() {
    let w = one_description_finding();
    let body = body_file(&w);
    let said = refused(&your_edit(&w, &["--body-file", &body]));
    assert_eq!(said, "prw: orders#167: no session of yours holds it");
    assert!(edits(&w).is_empty());
}

#[test]
fn a_session_of_yours_is_refused_the_base() {
    let w = one_description_finding();
    yours(&w, BOARD, &w.folder("elsewhere"));
    let said = refused(&your_edit(&w, &["--base", "main"]));
    assert_eq!(said, "prw: only PR Watch's build session sets the base");
    assert!(edits(&w).is_empty());
}
