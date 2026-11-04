//! Reviews in prw: the private review of your own PR goes out of date as before. `prw` runs as a program with real git
//! on a temp bare remote, the fake gh, the fake claude and a fake Jira. Two scenarios: (1) the review's session reads
//! the ticket; a check that finds it unchanged marks nothing; once the ticket is edited in Jira the next check says
//! "ORD-5 edited" on the card and the head is not reviewed any more; the recheck is told what changed and, when it
//! ends, the mark is gone; (2) the review's session reads a file in a reference repo; when that file changes on the
//! reference repo, the next check says "architecture changed" on the card and un-reviews the head; the recheck is told
//! the `prw read refs diff` command and, when it ends, the mark is gone.
use crate::common;

use common::ghworld::{answer, node, world_for};
use common::gitworld::{remote, BRANCH, TITLE};
use common::jiraworld::{page, start, SEARCH};
use common::server::Server;
use common::{tag_env, World};
use serde_json::{json, Value};
use testkit::{FakeJira, Run};

const T0: &str = "2026-11-02T10:00:00Z";
const T1: &str = "2026-11-02T10:01:00Z";
const T2: &str = "2026-11-02T10:02:00Z";
const T3: &str = "2026-11-02T10:03:00Z";
const T4: &str = "2026-11-02T10:04:00Z";
const T5: &str = "2026-11-02T10:05:00Z";
const REVIEW: &str = "review-ORD-5-orders-167";

fn config(site: &str) -> String {
    json!({"me": "me", "check_interval": 0, "jira_site": site,
        "repos": [{"repo": "acme/orders", "name": "orders"}],
        "auto_review": {"on": true, "mine": {"on": false}, "at_once": {"prs": 1, "mine": 1}}})
    .to_string()
}

/// A Jira whose ticket ORD-5 is called `summary` and has `comments` comments.
fn jira(summary: &str, comments: u32) -> FakeJira {
    let one = |n: u32| json!({"id": format!("c{n}"), "updated": "2026-11-02T09:00:00.000+0000", "body": "hello"});
    let list: Vec<Value> = (0..comments).map(one).collect();
    let issue = json!({"key": "ORD-5", "fields": {"summary": summary, "description": null,
        "issuetype": {"name": "Story", "subtask": false},
        "comment": {"comments": list, "total": comments}}});
    start(&[
        (
            "GET /rest/api/3/myself".into(),
            r#"{"accountId": "me-id", "displayName": "Me"}"#.into(),
        ),
        (SEARCH.into(), page(&[issue])),
    ])
}

fn github(w: &World, head: &str) {
    let fields = json!({"headRefOid": head, "headRefName": BRANCH});
    w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "167\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&[(167, node(167, "me", TITLE, fields))]).to_string()),
        ]})
        .to_string(),
    );
}

fn prw(w: &World, now: &str, words: &[&str]) -> Run {
    *w.now.borrow_mut() = now.into();
    let (args, log) = (w.log("ood-args"), w.log("ood"));
    let mut env = tag_env(&args, &log).to_vec();
    env.push(("PRW_ZONE_OFFSET_MINUTES", "0"));
    w.run(&env, "", words)
}

fn session(w: &World, words: &[&str]) -> Run {
    w.run(&[("PR_WATCH_BACKGROUND", REVIEW)], "", words)
}

fn check(w: &World, now: &str) {
    let run = prw(w, now, &["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
}

fn state(w: &World) -> String {
    common::gitworld::kept(&w.s, "orders#167")["state"]
        .as_str()
        .unwrap()
        .into()
}

fn card(w: &World, now: &'static str) -> Value {
    let (args, log) = (w.log("ood-args"), w.log("ood"));
    let mut env = tag_env(&args, &log).to_vec();
    env.extend([("PRW_NOW", now), ("PRW_ZONE_OFFSET_MINUTES", "0")]);
    let server = Server::start(&w.s, &env);
    let found = server.api("GET", "/api/status", &json!({})).json()["myPrs"][0].clone();
    server.stop();
    found
}

/// Review now, the session's start and its end with no findings; returns the start's words.
fn review(w: &World, head: &str, now: &'static str) -> String {
    let (args, log) = (w.log("ood-args"), w.log("ood"));
    let mut env = tag_env(&args, &log).to_vec();
    env.extend([("PRW_NOW", now), ("PRW_ZONE_OFFSET_MINUTES", "0")]);
    let server = Server::start(&w.s, &env);
    let said = server
        .api(
            "POST",
            "/api/action",
            &json!({"action": "review-mine", "repo": "orders", "pr": 167}),
        )
        .json();
    assert_eq!(said["ok"], true, "{said}");
    server.stop();
    let start = session(w, &["review", "self-start", "orders", "167"]);
    assert_eq!(start.code, 0, "{}", start.err);
    let file = start
        .out
        .lines()
        .find_map(|line| line.strip_prefix("findings file: "))
        .unwrap()
        .to_string();
    std::fs::write(
        &file,
        json!({"head": head, "summary": "fine", "findings": []}).to_string(),
    )
    .unwrap();
    let end = session(w, &["review", "self-end", "orders", "167", "--file", &file]);
    assert_eq!(end.code, 0, "{}", end.err);
    w.s.prw(&["send", REVIEW, "quit"]);
    assert!(common::wait(|| w.sessions().is_empty()), "the host ended");
    start.out
}

#[test]
fn a_private_review_goes_out_of_date_when_its_ticket_is_edited() {
    let w = World::new(&config("http://unused.test"));
    w.s.jira_login();
    let remote = remote(&w.s);
    github(&w, &remote.head);
    let before = jira("Add the thing", 0);
    w.s.config(&config(&before.url));

    // the review reads the ticket; a check that finds it as it was marks nothing
    check(&w, T0);
    let first = review(&w, &remote.head, T1);
    assert!(!first.contains("changed since"), "{first}");
    check(&w, T2);
    let card_now = card(&w, T2);
    assert_eq!(card_now["changedSince"], Value::Null, "{card_now}");
    assert_eq!(card_now["current"], true);
    assert_eq!(state(&w), "waits_for_github");

    // a new comment of PR Watch's own kind is not a change; an edit of the title is
    let after = jira("Add the thing, with a flag", 0);
    w.s.config(&config(&after.url));
    check(&w, T3);
    let card_now = card(&w, T3);
    assert_eq!(card_now["changedSince"], "ORD-5 edited", "{card_now}");
    assert_eq!(
        card_now["current"], false,
        "the head is not reviewed any more"
    );
    check(&w, T4);
    // Private review is off: nothing starts by itself, the PR waits for Review now
    assert_eq!(state(&w), "waits_for_github");
    assert_eq!(
        card(&w, T4)["changedSince"],
        "ORD-5 edited",
        "one mark, kept until the recheck"
    );

    // the recheck is told what changed, takes a new print and drops the mark
    let again = review(&w, &remote.head, T5);
    assert!(
        again.contains("ticket: changed since the last review (ORD-5 edited)"),
        "{again}"
    );
    assert_eq!(card(&w, T5)["changedSince"], Value::Null);
    check(&w, T5);
    assert_eq!(
        card(&w, T5)["changedSince"],
        Value::Null,
        "the new print matches Jira"
    );
}

fn git_in(dir: &std::path::Path, args: &[&str]) {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn reference_repo(w: &World) -> (std::path::PathBuf, std::path::PathBuf) {
    let bare = w.s.home().join("architecture.git");
    let writer = w.s.home().join("architecture-writer");
    let clone = w.s.home().join("architecture");
    git_in(
        &w.s.home(),
        &[
            "init",
            "--bare",
            "--quiet",
            "--initial-branch=main",
            bare.to_str().unwrap(),
        ],
    );
    git_in(
        &w.s.home(),
        &[
            "clone",
            "--quiet",
            bare.to_str().unwrap(),
            writer.to_str().unwrap(),
        ],
    );
    git_in(&writer, &["config", "user.email", "arch@example.test"]);
    git_in(&writer, &["config", "user.name", "Arch"]);
    std::fs::create_dir_all(writer.join("docs")).unwrap();
    std::fs::write(writer.join("docs/adr.md"), "Status: proposed\n").unwrap();
    std::fs::write(writer.join("docs/other.md"), "Other\n").unwrap();
    git_in(&writer, &["add", "."]);
    git_in(&writer, &["commit", "--quiet", "-m", "initial"]);
    git_in(&writer, &["push", "--quiet", "origin", "HEAD:main"]);
    git_in(
        &w.s.home(),
        &[
            "clone",
            "--quiet",
            bare.to_str().unwrap(),
            clone.to_str().unwrap(),
        ],
    );
    (writer, clone)
}

fn push_ref(writer: &std::path::Path, path: &str, text: &str) {
    std::fs::write(writer.join(path), text).unwrap();
    git_in(writer, &["add", path]);
    git_in(writer, &["commit", "--quiet", "-m", path]);
    git_in(writer, &["push", "--quiet", "origin", "HEAD:main"]);
}

#[test]
fn a_private_review_goes_out_of_date_when_a_reference_file_it_read_changes() {
    let w = World::new(&config("http://unused.test"));
    let remote = remote(&w.s);
    github(&w, &remote.head);
    let (writer, arch) = reference_repo(&w);
    w.s.config(
        &json!({"me": "me", "check_interval": 0,
            "repos": [{"repo": "acme/orders", "name": "orders"}],
            "reference_repos": [arch.to_string_lossy()],
            "auto_review": {"on": true, "mine": {"on": false}, "at_once": {"prs": 1, "mine": 1}}})
        .to_string(),
    );

    // the review syncs and reads docs/adr.md, and leaves one finding
    check(&w, T0);
    let (args, log) = (w.log("ood-args"), w.log("ood"));
    let mut env = tag_env(&args, &log).to_vec();
    env.extend([("PRW_NOW", T1), ("PRW_ZONE_OFFSET_MINUTES", "0")]);
    let server = Server::start(&w.s, &env);
    assert_eq!(
        server
            .api(
                "POST",
                "/api/action",
                &json!({"action": "review-mine", "repo": "orders", "pr": 167}),
            )
            .json()["ok"],
        true
    );
    server.stop();
    let start = session(&w, &["review", "self-start", "orders", "167"]);
    assert_eq!(start.code, 0, "{}", start.err);
    assert_eq!(session(&w, &["read", "refs", "sync"]).code, 0);
    assert_eq!(
        session(&w, &["read", "refs", "show", "architecture", "docs/adr.md"]).out,
        "Status: proposed\n"
    );
    let file = start
        .out
        .lines()
        .find_map(|line| line.strip_prefix("findings file: "))
        .unwrap()
        .to_string();
    std::fs::write(
        &file,
        json!({"head": remote.head, "summary": "Initial summary", "findings": []}).to_string(),
    )
    .unwrap();
    assert_eq!(
        session(
            &w,
            &["review", "self-end", "orders", "167", "--file", &file]
        )
        .code,
        0
    );
    w.s.prw(&["send", REVIEW, "quit"]);
    assert!(common::wait(|| w.sessions().is_empty()), "the host ended");

    // an unchanged repo or a change to another file marks nothing
    check(&w, T2);
    assert_eq!(card(&w, T2)["changedSince"], Value::Null);
    push_ref(&writer, "docs/other.md", "Other changed\n");
    check(&w, T2);
    assert_eq!(card(&w, T2)["changedSince"], Value::Null);
    assert_eq!(card(&w, T2)["current"], true);
    assert_eq!(state(&w), "waits_for_github");

    // a change to docs/adr.md marks the review out of date
    push_ref(&writer, "docs/adr.md", "Status: accepted\n");
    check(&w, T3);
    let card_now = card(&w, T3);
    assert_eq!(
        card_now["changedSince"], "architecture changed",
        "{card_now}"
    );
    assert_eq!(card_now["current"], false);
    check(&w, T4);
    // Private review is off: nothing starts by itself, the PR waits for Review now
    assert_eq!(state(&w), "waits_for_github");
    assert_eq!(
        card(&w, T4)["changedSince"],
        "architecture changed",
        "one mark, kept until the short pass"
    );

    // the short pass checks only the changed file and drops the mark
    let again = review(&w, &remote.head, T5);
    assert!(
        again.contains("pass: a short pass: only architecture changed since the last review"),
        "{again}"
    );
    assert!(
        again.contains("prw read refs diff architecture ") && again.contains("-- docs/adr.md"),
        "{again}"
    );
    assert!(!again.contains("docs/other.md"), "{again}");
    assert!(
        again.contains("earlier findings: 0 stay as they are"),
        "{again}"
    );
    let after = card(&w, T5);
    assert_eq!(after["changedSince"], Value::Null);
    assert_eq!(after["current"], true);
    check(&w, T5);
    assert_eq!(
        card(&w, T5)["changedSince"],
        Value::Null,
        "the read file moved to the new commit"
    );
}
