//! Reviews in prw: the private review of your own PR goes out of date as before. `prw` runs as a program with real git
//! on a temp bare remote, the fake gh, the fake claude and a fake Jira. Two scenarios: (1) the review's session reads
//! the ticket; a check that finds it unchanged marks nothing; once the ticket is edited in Jira the next check says
//! "ORD-5 edited" on the card and the head is not reviewed any more; the recheck is told what changed and, when it
//! ends, the mark is gone; (2) the review's session reads a file in a reference repo; when that file changes on the
//! reference repo, the next check says "architecture changed" on the card and un-reviews the head; the recheck is told
//! the `prw read refs diff` command and, when it ends, the mark is gone; (3) the title or the description alone is
//! edited at the head that was reviewed: the card says "title or description edited" and the next pass is a short pass
//! on the text, which keeps the code's findings and refuses a finding with a file; (4) with the private review of your
//! PRs on, an edit of the text or the ticket on a PR already reviewed starts its pass at the next check.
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
const REVIEW: &str = "ORD-5-orders-167-review";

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
    github_text(w, head, (TITLE, ""));
}

/// The same PR with `title` and `body` as its text.
fn github_text(w: &World, head: &str, (title, body): (&str, &str)) {
    let fields = json!({"headRefOid": head, "headRefName": BRANCH, "body": body});
    w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "167\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&[(167, node(167, "me", title, fields))]).to_string()),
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
    review_with(w, head, now, &json!([]), None)
}

/// Review now and the session's start; its end writes `findings`. With `refused` the end is run once with those
/// findings first and must refuse them, naming that word; returns the start's words.
fn review_with(
    w: &World,
    head: &str,
    now: &'static str,
    findings: &Value,
    refused: Option<(&Value, &str)>,
) -> String {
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
    if let Some((bad, word)) = refused {
        std::fs::write(
            &file,
            json!({"head": head, "summary": "fine", "findings": bad}).to_string(),
        )
        .unwrap();
        let no = session(w, &["review", "self-end", "orders", "167", "--file", &file]);
        assert_ne!(no.code, 0, "{}", no.out);
        assert!(no.err.contains(word), "{}", no.err);
    }
    std::fs::write(
        &file,
        json!({"head": head, "summary": "fine", "findings": findings}).to_string(),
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

    goes_out_of_date(&w, &remote.head, "architecture", &|path, text| {
        push_ref(&writer, path, text)
    });
}

#[test]
fn a_private_review_goes_out_of_date_when_a_docs_folder_file_it_read_changes() {
    let w = World::new(&config("http://unused.test"));
    let remote = remote(&w.s);
    github(&w, &remote.head);
    let notes = w.s.home().join("team-notes");
    std::fs::create_dir_all(notes.join("docs")).unwrap();
    std::fs::write(notes.join("docs/adr.md"), "Status: proposed\n").unwrap();
    std::fs::write(notes.join("docs/other.md"), "Other\n").unwrap();
    w.s.config(
        &json!({"me": "me", "check_interval": 0,
            "repos": [{"repo": "acme/orders", "name": "orders"}],
            "reference_repos": [notes.to_string_lossy()],
            "auto_review": {"on": true, "mine": {"on": false}, "at_once": {"prs": 1, "mine": 1}}})
        .to_string(),
    );
    goes_out_of_date(&w, &remote.head, "team-notes", &|path, text| {
        std::fs::write(notes.join(path), text).unwrap()
    });
}

/// The scenario both kinds of reference folder share: the review reads `docs/adr.md` of `name`, a change to another
/// file marks nothing, `change` of `docs/adr.md` marks the review out of date and the short pass names only that file.
fn goes_out_of_date(w: &World, remote_head: &str, name: &str, change: &dyn Fn(&str, &str)) {
    // the review syncs and reads docs/adr.md, and leaves one finding
    check(w, T0);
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
    let start = session(w, &["review", "self-start", "orders", "167"]);
    assert_eq!(start.code, 0, "{}", start.err);
    assert_eq!(session(w, &["read", "refs", "sync"]).code, 0);
    assert_eq!(
        session(w, &["read", "refs", "show", name, "docs/adr.md"]).out,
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
        json!({"head": remote_head, "summary": "Initial summary", "findings": []}).to_string(),
    )
    .unwrap();
    assert_eq!(
        session(w, &["review", "self-end", "orders", "167", "--file", &file]).code,
        0
    );
    w.s.prw(&["send", REVIEW, "quit"]);
    assert!(common::wait(|| w.sessions().is_empty()), "the host ended");

    // an unchanged repo or a change to another file marks nothing
    check(w, T2);
    assert_eq!(card(w, T2)["changedSince"], Value::Null);
    change("docs/other.md", "Other changed\n");
    check(w, T2);
    assert_eq!(card(w, T2)["changedSince"], Value::Null);
    assert_eq!(card(w, T2)["current"], true);
    assert_eq!(state(w), "waits_for_github");

    // a change to docs/adr.md marks the review out of date
    change("docs/adr.md", "Status: accepted\n");
    check(w, T3);
    let card_now = card(w, T3);
    assert_eq!(
        card_now["changedSince"],
        format!("{name} changed").as_str(),
        "{card_now}"
    );
    assert_eq!(card_now["current"], false);
    check(w, T4);
    // Private review is off: nothing starts by itself, the PR waits for Review now
    assert_eq!(state(w), "waits_for_github");
    assert_eq!(
        card(w, T4)["changedSince"],
        format!("{name} changed").as_str(),
        "one mark, kept until the short pass"
    );

    // the short pass checks only the changed file and drops the mark
    let again = review(w, remote_head, T5);
    assert!(
        again.contains(&format!(
            "pass: a short pass: only {name} changed since the last review"
        )),
        "{again}"
    );
    assert!(
        again.contains(&format!("prw read refs diff {name} ")) && again.contains("-- docs/adr.md"),
        "{again}"
    );
    assert!(!again.contains("docs/other.md"), "{again}");
    assert!(
        again.contains("earlier findings: 0 stay as they are"),
        "{again}"
    );
    let after = card(w, T5);
    assert_eq!(after["changedSince"], Value::Null);
    assert_eq!(after["current"], true);
    check(w, T5);
    assert_eq!(
        card(w, T5)["changedSince"],
        Value::Null,
        "the read file moved to the new commit"
    );
}

fn open_findings(w: &World, now: &'static str) -> Vec<String> {
    card(w, now)["review"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["state"] == "open")
        .map(|f| {
            format!(
                "{} {}",
                f["where"].as_str().unwrap_or_default(),
                f["title"].as_str().unwrap_or_default()
            )
        })
        .collect()
}

#[test]
fn an_edit_of_only_the_title_or_description_gets_a_short_pass_on_the_text() {
    let w = World::new(&config("http://unused.test"));
    let remote = remote(&w.s);
    github_text(
        &w,
        &remote.head,
        (TITLE, "Adds the thing. Tests: none yet."),
    );

    // the first review reads the code and leaves one finding about it and one about the description
    check(&w, T0);
    let code = json!({"file": "a.txt", "line": 1, "title": "Code point", "problem": "p", "fix": "f", "severity": "minor"});
    let text = json!({"where": "description", "title": "Claims tests", "problem": "p", "fix": "f", "severity": "minor"});
    let first = review_with(&w, &remote.head, T1, &json!([code, text]), None);
    assert!(!first.contains("short pass"), "{first}");
    check(&w, T2);
    assert_eq!(card(&w, T2)["changedSince"], Value::Null);
    assert_eq!(card(&w, T2)["current"], true);

    // the same text read again marks nothing; the description edited does, and the head is no longer reviewed
    github_text(
        &w,
        &remote.head,
        (TITLE, "Adds the thing. Tests: in a_test."),
    );
    check(&w, T3);
    let edited = card(&w, T3);
    assert_eq!(
        edited["changedSince"], "title or description edited",
        "{edited}"
    );
    assert_eq!(edited["current"], false);
    check(&w, T4);
    assert_eq!(
        card(&w, T4)["changedSince"],
        "title or description edited",
        "one mark, kept"
    );

    // the short pass prints the new text and the code's finding for reference, and refuses a finding with a file
    let fixed = json!({"where": "description", "title": "Tests named", "problem": "p", "fix": "f", "severity": "minor"});
    let again = review_with(
        &w,
        &remote.head,
        T5,
        &json!([fixed]),
        Some((&json!([code]), "title and description")),
    );
    assert!(
        again.contains("pass: a short pass on the title and description"),
        "{again}"
    );
    assert!(
        again.contains("title: ORD-5 Add the thing") && again.contains("Tests: in a_test."),
        "{again}"
    );
    assert!(
        again.contains("the code, reviewed at") && again.contains("Code point"),
        "{again}"
    );
    assert!(!again.contains("ticket: changed since"), "{again}");
    let after = card(&w, T5);
    assert_eq!(after["changedSince"], Value::Null);
    assert_eq!(after["current"], true);
    let kept = open_findings(&w, T5);
    assert!(
        kept.iter().any(|f| f.contains("Code point")),
        "the code's finding stays: {kept:?}"
    );
    assert!(kept.iter().any(|f| f.contains("Tests named")), "{kept:?}");
    assert!(
        !kept.iter().any(|f| f.contains("Claims tests")),
        "the text finding the edit fixed is gone: {kept:?}"
    );

    // the new text is the print: the next check marks nothing
    check(&w, T5);
    assert_eq!(card(&w, T5)["changedSince"], Value::Null);
}

/// The world of `config`, with the private review of your PRs on: a pass starts by itself.
fn config_mine(site: &str) -> String {
    json!({"me": "me", "check_interval": 0, "jira_site": site,
        "repos": [{"repo": "acme/orders", "name": "orders"}],
        "auto_review": {"on": true, "mine": {"on": true}, "quiet_minutes": 0, "at_once": {"prs": 1, "mine": 1}}})
    .to_string()
}

/// The pass that starts by itself reviews the head and finds nothing; its session quits and the PR waits for GitHub.
fn reviewed_by_itself(w: &World, head: &str) {
    check(w, T0);
    check(w, T1);
    assert_eq!(
        w.state_of(REVIEW),
        "working",
        "the second look starts the review"
    );
    let start = session(w, &["review", "self-start", "orders", "167"]);
    assert_eq!(start.code, 0, "{}", start.err);
    let file = start
        .out
        .lines()
        .find_map(|line| line.strip_prefix("findings file: "))
        .unwrap()
        .to_string();
    let text = json!({"head": head, "summary": "fine", "findings": []});
    std::fs::write(&file, text.to_string()).unwrap();
    let end = session(w, &["review", "self-end", "orders", "167", "--file", &file]);
    assert_eq!(end.code, 0, "{}", end.err);
    w.s.prw(&["send", REVIEW, "quit"]);
    assert!(common::wait(|| w.sessions().is_empty()), "the host ended");
    check(w, T2);
    assert_eq!(state(w), "waits_for_github");
    assert!(w.sessions().is_empty(), "the head is reviewed: no pass");
}

/// A PR of yours at Waits for GitHub, its head already reviewed: an edit of the description queues the short pass on
/// the text at the next check, though the head did not move.
#[test]
fn a_text_edit_on_a_reviewed_pr_of_yours_gets_a_pass_at_the_next_check() {
    let w = World::new(&config_mine("http://unused.test"));
    let remote = remote(&w.s);
    github_text(&w, &remote.head, (TITLE, "Adds the thing."));
    reviewed_by_itself(&w, &remote.head);

    github_text(
        &w,
        &remote.head,
        (TITLE, "Adds the thing. Tests: in a_test."),
    );
    check(&w, T3);
    assert_eq!(
        w.state_of(REVIEW),
        "working",
        "the edit starts the short pass"
    );
    let start = session(&w, &["review", "self-start", "orders", "167"]);
    assert!(
        start
            .out
            .contains("pass: a short pass on the title and description"),
        "{}",
        start.out
    );
}

/// The same for an edit of the ticket in Jira: the next check starts the pass. Refs are left out: a reference repo
/// needs a world of its own, and the mark is read in the same line of `discover` as the ticket's.
#[test]
fn a_ticket_edit_on_a_reviewed_pr_of_yours_gets_a_pass_at_the_next_check() {
    let w = World::new(&config_mine("http://unused.test"));
    w.s.jira_login();
    let remote = remote(&w.s);
    github(&w, &remote.head);
    let before = jira("Add the thing", 0);
    w.s.config(&config_mine(&before.url));
    reviewed_by_itself(&w, &remote.head);

    let after = jira("Add the thing, with a flag", 0);
    w.s.config(&config_mine(&after.url));
    check(&w, T3);
    assert_eq!(card(&w, T3)["changedSince"], "ORD-5 edited");
    assert_eq!(w.state_of(REVIEW), "working", "the edit starts the pass");
}
