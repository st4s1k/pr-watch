//! What prw does to a PR, part 4 end to end: what a PR needs to merge. `prw` runs as a program with real git on a temp
//! bare remote, the fake gh and the fake claude. A new PR with nobody asked asks one reviewer once; after a push a
//! teammate whose comments are answered is asked again, once; a red required check runs again once and then starts the
//! check session (main red blames nobody); a wait holds the merge until it is cleared; the merged PR's branch goes
//! when the page asks.
use crate::common;

use common::ghworld::{answer, main_checks, mine, open_prs_with, ticket_session};
use common::gitworld::{kept, remote, stage, Remote, BRANCH, STACK};
use common::server::Server;
use common::World;
use serde_json::{json, Value};
use testkit::Sandbox;

pub(crate) const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_merge": {"on": true}}"#;

pub(crate) fn check(s: &Sandbox) {
    let run = s.prw(&["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
}

fn state(s: &Sandbox, key: &str) -> String {
    kept(s, key)["state"].as_str().unwrap().to_string()
}

fn calls(s: &Sandbox, word: &str) -> Vec<String> {
    s.gh_calls()
        .iter()
        .map(|call| call.join(" "))
        .filter(|call| call.contains(word))
        .collect()
}

pub(crate) fn asked(s: &Sandbox) -> Vec<String> {
    calls(s, "requested_reviewers")
}

/// The merged PRs' reviewers GitHub's search gives: ann and bob review, a bot and you do not count.
pub(crate) fn search() -> Value {
    let reviewer =
        |login: &str, kind: &str| json!({"author": {"__typename": kind, "login": login}});
    answer(
        &["api", "graphql"],
        &["is:pr is:merged"],
        json!({"data": {"search": {"nodes": [{"author": {"login": "carl"}, "reviews": {"nodes": [
            reviewer("bob", "User"), reviewer("ann", "User"), reviewer("ci[bot]", "Bot"),
            reviewer("me", "User"), reviewer("carl", "User")]}}]}}})
        .to_string(),
    )
}

pub(crate) fn post() -> Value {
    answer(
        &["api", "-X", "POST"],
        &["requested_reviewers"],
        "{}".into(),
    )
}

pub(crate) fn review(by: &str, state: &str, head: &str) -> Value {
    json!({"author": {"login": by}, "state": state, "commit": {"oid": head}})
}

pub(crate) fn thread(id: &str, by: &str, last: &str) -> Value {
    json!({"id": id, "isResolved": false, "isOutdated": false, "path": "b.txt", "line": 1,
        "comments": {"nodes": [{"author": {"login": by, "name": by}, "body": "why?", "url": "u", "createdAt": "t"}]},
        "last": {"nodes": [{"author": {"login": last}}]}})
}

#[test]
fn a_new_pr_with_nobody_asked_asks_one_reviewer_once() {
    let s = Sandbox::new(common::PRW);
    s.config(CONFIG);
    // PR Watch's sessions worked on both tickets
    ticket_session(&s, "ORD-5");
    ticket_session(&s, "ORD-6");
    let first = mine(167, ("h167", BRANCH, "main"), "clean");
    // GitHub asked ann for this one already (a code owner): nobody more is asked, now or later
    let (_, mut owned) = mine(169, ("h169", "feature/z-169", "main"), "clean");
    owned["reviewRequests"] = json!({"nodes": [{"requestedReviewer": {"login": "ann"}}]});
    let prs = vec![first, (169, owned)];
    open_prs_with(&s, &prs, vec![search(), post()]);
    check(&s);
    let one = asked(&s);
    assert_eq!(one.len(), 1, "{one:?}");
    assert!(
        one[0].contains("pulls/167/") && one[0].contains("reviewers[]=ann"),
        "{one:?}"
    );
    check(&s);
    assert_eq!(asked(&s).len(), 1, "once per PR");

    // a subtask's PR, after its story moved on: the next in turn
    let mut prs = prs;
    prs.push(mine(168, ("h168", STACK, "main"), "clean"));
    open_prs_with(&s, &prs, vec![search(), post()]);
    check(&s);
    let two = asked(&s);
    assert_eq!(two.len(), 2, "{two:?}");
    assert!(
        two[1].contains("pulls/168/") && two[1].contains("reviewers[]=bob"),
        "{two:?}"
    );
    check(&s);
    assert_eq!(asked(&s).len(), 2);
}

#[test]
fn after_a_push_a_teammate_whose_comments_are_answered_is_asked_once() {
    let s = Sandbox::new(common::PRW);
    s.config(CONFIG);
    let github = |head: &str| {
        let (number, mut node) = mine(167, (head, BRANCH, "main"), "clean");
        node["reviews"] = json!({"nodes": [
            review("ann", "APPROVED", "old"), review("bob", "COMMENTED", "old"),
            review("cat", "COMMENTED", "old"), review("dan", "CHANGES_REQUESTED", "h1"),
            review("me", "COMMENTED", "old")]});
        node["reviewThreads"] =
            json!({"nodes": [thread("t-1", "bob", "bob"), thread("t-2", "cat", "me")]});
        open_prs_with(&s, &[(number, node)], vec![search(), post()]);
    };
    // dan's change request is at the head: it stands. ann's approval and cat's comments (answered) were given at an
    // earlier head; bob's comment still waits for an answer
    github("h1");
    check(&s);
    let sent = asked(&s);
    assert_eq!(sent.len(), 2, "{sent:?}");
    assert!(
        sent.iter().any(|call| call.contains("reviewers[]=ann")),
        "{sent:?}"
    );
    assert!(
        sent.iter().any(|call| call.contains("reviewers[]=cat")),
        "{sent:?}"
    );
    assert!(
        sent.iter().all(|call| !call.contains("reviewers[]=bob")),
        "{sent:?}"
    );
    check(&s);
    assert_eq!(asked(&s).len(), 2, "once per push");

    // another push: asked again, dan too, bob still not
    github("h2");
    check(&s);
    let sent = asked(&s);
    assert_eq!(sent.len(), 5, "{sent:?}");
    assert_eq!(
        sent.iter()
            .filter(|call| call.contains("reviewers[]=dan"))
            .count(),
        1
    );
    assert!(sent.iter().all(|call| !call.contains("reviewers[]=bob")));
}

/// GitHub's world for the red check: PR 167 at the remote's head with one required check failing.
pub(crate) fn red(w: &World, remote: &Remote, more: Vec<Value>) {
    let failed = json!({"__typename": "CheckRun", "status": "COMPLETED", "conclusion": "FAILURE", "isRequired": true});
    red_with(w, remote, failed, more);
}

/// The same, with `context` as the head's one required check.
fn red_with(w: &World, remote: &Remote, context: Value, more: Vec<Value>) {
    let (number, mut node) = mine(167, (&remote.head, BRANCH, "main"), "clean");
    node["commits"] =
        json!({"nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": [context]}}}}]});
    node["reviews"] = json!({"nodes": [review("me", "COMMENTED", &remote.head)]});
    let mut answers = vec![
        answer(&["run", "list"], &[], "555\n".into()),
        answer(&["run", "rerun", "555"], &[], String::new()),
    ];
    answers.extend(more);
    open_prs_with(&w.s, &[(number, node)], answers);
}

fn session(w: &World, id: &str) -> Option<Value> {
    w.session(id)
}

#[test]
fn a_red_check_runs_again_once_and_then_the_check_session_starts() {
    let w = World::new(CONFIG);
    let remote = remote(&w.s);
    red(&w, &remote, vec![]);
    let reruns = |w: &World| calls(&w.s, "run rerun");

    // main's own checks are red: the PR is not blamed, nothing runs again, no session starts
    let main_red = main_checks("failure");
    red(&w, &remote, vec![main_red]);
    check(&w.s);
    assert_eq!(state(&w.s, "orders#167"), "waits_for_github");
    assert!(reruns(&w).is_empty(), "{:?}", w.s.gh_calls());
    assert!(session(&w, "ORD-5-orders-167-check").is_none());

    // main is green: the red required check runs again, once
    let main_green = main_checks("success");
    red(&w, &remote, vec![main_green.clone()]);
    check(&w.s);
    assert_eq!(reruns(&w).len(), 1, "{:?}", reruns(&w));
    assert!(reruns(&w)[0].contains("-R acme/orders") && reruns(&w)[0].contains("--failed"));
    assert_eq!(state(&w.s, "orders#167"), "waits_for_github");
    assert!(
        session(&w, "ORD-5-orders-167-check").is_none(),
        "not before it ran again"
    );

    // still red at the next check: the check session starts in the PR's worktree, nothing runs a third time
    check(&w.s);
    assert_eq!(state(&w.s, "orders#167"), "check_failing");
    let started = session(&w, "ORD-5-orders-167-check").expect("the check session");
    assert_eq!(started["pr"], "orders#167");
    assert_eq!(reruns(&w).len(), 1);
    check(&w.s);
    assert_eq!(w.sessions().len(), 1, "one check session, not two");

    // its word: the fix is staged and pushed in the PR's one commit
    stage(&w.s, "fix.txt", "the fix\n");
    let run = w.s.prw(&["check-staged", "orders", "167"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(run.out.lines().count(), 1, "{}", run.out);
    assert_eq!(remote.commits_over(&w.s, "main", BRANCH), 1);
    assert_eq!(remote.file(&w.s, "fix.txt"), "the fix");
    assert_eq!(state(&w.s, "orders#167"), "in_review");
    let late = w.s.prw(&["check-staged", "orders", "167"]);
    assert_eq!(
        late.code, 1,
        "a word with nothing running is refused: {}",
        late.out
    );
}

#[test]
fn a_red_stale_main_alone_is_no_failing_check_no_rerun_and_no_session() {
    let w = World::new(CONFIG);
    let remote = remote(&w.s);
    let stale = json!({"__typename": "StatusContext", "context": "Stale main", "state": "FAILURE", "isRequired": true,
        "description": "main moved, update this branch", "createdAt": "2026-11-02T08:00:00Z"});
    red_with(&w, &remote, stale, vec![main_checks("success")]);
    check(&w.s);
    check(&w.s);
    assert_ne!(state(&w.s, "orders#167"), "check_failing");
    assert!(calls(&w.s, "run rerun").is_empty(), "{:?}", w.s.gh_calls());
    assert!(session(&w, "ORD-5-orders-167-check").is_none());
    let server = Server::start(&w.s, &[]);
    let card = &server.api("GET", "/api/status", &json!({})).json()["myPrs"][0];
    assert_eq!(card["staleMain"]["state"], "red");
    assert_eq!(card["ci"]["failing"], json!([]));
}

#[test]
fn a_failing_check_can_be_your_call() {
    let w = World::new(CONFIG);
    let remote = remote(&w.s);
    red(&w, &remote, vec![]);
    check(&w.s);
    check(&w.s);
    assert_eq!(state(&w.s, "orders#167"), "check_failing");
    let run =
        w.s.prw(&["check-call", "orders", "167", "The test needs a secret."]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(run.out.lines().count(), 1, "{}", run.out);
    assert_eq!(state(&w.s, "orders#167"), "your_call");
}

/// Your PR 167 at `head`, reviewed by you, and approved by ann when `approval` says so; all green.
fn approved(s: &Sandbox, head: &str, approval: bool, more: Vec<Value>) {
    let (number, mut node) = mine(167, (head, BRANCH, "main"), "clean");
    let mut reviews = vec![review("me", "COMMENTED", head)];
    if approval {
        reviews.push(review("ann", "APPROVED", head));
    }
    node["reviews"] = json!({ "nodes": reviews });
    open_prs_with(s, &[(number, node)], more);
}

fn merges(s: &Sandbox) -> Vec<String> {
    calls(s, "pr merge")
}

#[test]
fn a_wait_holds_the_merge_until_it_is_cleared() {
    let s = Sandbox::new(common::PRW);
    s.config(CONFIG);
    let merge = || vec![answer(&["pr", "merge"], &[], String::new())];
    approved(&s, "h167", false, merge());
    check(&s);
    approved(&s, "h167", true, merge());
    // the story waits for someone outside GitHub: the mark holds the PR, the card says who
    let marked = s.prw(&[
        "wait",
        "orders",
        "167",
        "Lena",
        "which markets count as void?",
        "--story",
    ]);
    assert_eq!(marked.code, 0, "{}", marked.err);
    assert_eq!(marked.out.lines().count(), 1, "{}", marked.out);
    check(&s);
    assert!(merges(&s).is_empty(), "{:?}", s.gh_calls());
    let cards = s.prw(&["cards", "--json"]).json();
    assert_eq!(cards["cards"][0]["merge"]["kind"], "held");
    assert_eq!(cards["cards"][0]["merge"]["text"], "held: waits for Lena");
    assert_eq!(cards["cards"][0]["wait"]["mark"]["who"], "Lena");

    // cleared on the card: the next check merges it, with the head it read
    let server = Server::start(&s, &[]);
    let cleared = server.api(
        "POST",
        "/api/waits/clear",
        &json!({"ticket": "ORD-5", "repo": "orders", "pr": 167}),
    );
    assert_eq!(cleared.json()["ok"], true, "{}", cleared.body);
    let again = server.api(
        "POST",
        "/api/waits/clear",
        &json!({"ticket": "ORD-5", "repo": "orders", "pr": 167}),
    );
    assert_eq!(again.json()["ok"], true, "{}", again.body);
    server.stop();
    check(&s);
    let done = merges(&s);
    assert_eq!(done.len(), 1, "{done:?}");
    assert!(
        done[0].contains("167")
            && done[0].contains("--squash")
            && done[0].contains("--match-head-commit h167")
    );
    assert_eq!(state(&s, "orders#167"), "merged");

    // a mark that is set again by the word, and `unwait` takes it back
    let marked = s.prw(&["wait", "orders", "168", "Lena", "a question"]);
    assert_eq!(marked.code, 0, "{}", marked.err);
    let back = s.prw(&["unwait", "orders", "168"]);
    assert_eq!(back.code, 0, "{}", back.err);
    assert_eq!(back.out.lines().count(), 1, "{}", back.out);
}

#[test]
fn a_pr_can_wait_for_another_pr_of_its_ticket() {
    let s = Sandbox::new(common::PRW);
    s.config(CONFIG);
    let (_, mut base_node) = mine(168, ("h168", STACK, "main"), "clean");
    base_node["reviews"] = json!({"nodes": [review("me", "COMMENTED", "h168")]});
    let (number, mut node) = mine(167, ("h167", BRANCH, "main"), "clean");
    node["reviews"] =
        json!({"nodes": [review("me", "COMMENTED", "h167"), review("ann", "APPROVED", "h167")]});
    let world = |node: &Value| {
        let merge = vec![answer(&["pr", "merge"], &[], String::new())];
        open_prs_with(&s, &[(167, node.clone()), (168, base_node.clone())], merge);
    };
    let _ = number;
    world(&node);
    let marked = s.prw(&["wait", "orders", "167", "--after", "168"]);
    assert_eq!(marked.code, 0, "{}", marked.err);
    check(&s);
    assert!(merges(&s).is_empty(), "{:?}", s.gh_calls());
    let cards = s.prw(&["cards", "--json"]).json();
    let card = cards["cards"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["key"] == "orders#167")
        .unwrap()
        .clone();
    assert_eq!(
        card["merge"]["text"],
        "held: waits for orders #168 to merge"
    );
    let server = Server::start(&s, &[]);
    let cleared = server.api(
        "POST",
        "/api/waits/after/clear",
        &json!({"repo": "orders", "pr": 167}),
    );
    assert_eq!(cleared.json()["ok"], true, "{}", cleared.body);
    server.stop();
    check(&s);
    assert_eq!(merges(&s).len(), 1, "{:?}", s.gh_calls());
}

#[test]
fn the_page_removes_a_merged_pr_and_deletes_its_branch() {
    let s = Sandbox::new(common::PRW);
    s.config(CONFIG);
    let (number, mut node) = mine(167, ("h167", BRANCH, "main"), "clean");
    let mut other = node.clone();
    other["number"] = json!(168);
    other["headRefName"] = json!("feature/y-168");
    // an open PR is built on 168's branch: GitHub would close it, so that branch stays
    let more = vec![
        answer(&["api", "-X", "DELETE"], &[], String::new()),
        answer(
            &["api"],
            &["state=open&base=feature%2Fy-168"],
            "170\n".into(),
        ),
        answer(&["api"], &["state=open&base="], String::new()),
        answer(&["api"], &["state=open&head="], String::new()),
    ];
    open_prs_with(
        &s,
        &[(number, node.clone()), (168, other.clone())],
        more.clone(),
    );
    check(&s);
    node["merged"] = json!(true);
    other["merged"] = json!(true);
    open_prs_with(&s, &[(number, node), (168, other)], more);
    check(&s);
    let server = Server::start(&s, &[]);
    let listed = |server: &Server| {
        server.api("GET", "/api/status", &json!({})).json()["merged"]["mine"]
            .as_array()
            .unwrap()
            .len()
    };
    assert_eq!(listed(&server), 2);

    // Delete branch: the branch goes on GitHub, once
    let deleted = server.api(
        "POST",
        "/api/merged/branch",
        &json!({"repo": "orders", "pr": 167}),
    );
    assert_eq!(deleted.json()["ok"], true, "{}", deleted.body);
    let sent = calls(&s, "-X DELETE");
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert!(
        sent[0].contains("repos/acme/orders/git/refs/heads/feature/x-167"),
        "{sent:?}"
    );
    let unknown = server.api(
        "POST",
        "/api/merged/branch",
        &json!({"repo": "orders", "pr": 999}),
    );
    assert_eq!(unknown.code, 404, "{}", unknown.body);
    let wrong = server.api("POST", "/api/merged/branch", &json!({"repo": "orders"}));
    assert_eq!(wrong.code, 400, "{}", wrong.body);

    // × takes one off the page, nothing on GitHub; Clear all takes the rest; Delete merged branches… does each
    let removed = server.api(
        "POST",
        "/api/merged/remove",
        &json!({"repo": "orders", "pr": 167}),
    );
    assert_eq!(removed.json()["ok"], true, "{}", removed.body);
    assert_eq!(listed(&server), 1);
    let many = server.api(
        "POST",
        "/api/merged/branches",
        &json!({"prs": [{"repo": "orders", "pr": 168}]}),
    );
    assert_eq!(many.code, 409, "{}", many.body);
    assert_eq!(many.json()["ok"], false, "{}", many.body);
    assert!(
        many.json()["message"].as_str().unwrap().contains("#170"),
        "{}",
        many.body
    );
    assert_eq!(many.json()["results"].as_array().unwrap().len(), 1);
    assert_eq!(
        calls(&s, "-X DELETE").len(),
        1,
        "a branch with an open PR on it stays"
    );
    let cleared = server.api(
        "POST",
        "/api/merged/clear",
        &json!({"prs": [{"repo": "orders", "pr": 168}]}),
    );
    assert_eq!(cleared.json()["ok"], true, "{}", cleared.body);
    assert_eq!(listed(&server), 0);
    server.stop();
}
