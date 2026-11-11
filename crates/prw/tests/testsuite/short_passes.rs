//! The short passes on other people's PRs, run against `prw` as a program with the fake gh, the fake claude and real git
//! on a temp remote. A PR of someone else in conflict with main gets the conflict pass; one with a failing required
//! check gets the failing-check pass. Each is a short session: it prints what it needs, the session writes its file,
//! and its end posts ONE comment on the PR (the earlier one deleted). Neither marks a head reviewed, each waits after the
//! full reviews, is off with its switch or for a Not reviewed PR, and counts toward the day's limit.
use crate::common;

use common::ghworld::{answer, main_checks, node, open_prs_with};
use common::gitworld::{git, remote, Remote, BRANCH, TITLE};
use common::server::Server;
use common::{tag_env, World};
use serde_json::{json, Value};
use testkit::Run;

const REVIEW: &str = "orders-167-review";
const COMMENTS: &str = "repos/acme/orders/issues/167/comments";

/// Only when you ask (so no full review starts by itself), one repo; `top` is more of the config's top level (a switch,
/// a rule) and `review` more of its Automatic review.
fn config(top: &str, review: &str) -> String {
    format!(
        r#"{{"me": "me", "check_interval": 0, "review_level": "ask", {top}
        "repos": [{{"repo": "acme/orders", "name": "orders"}}],
        "auto_review": {{"on": true, "at_once": {{"prs": 1, "mine": 1}}{review}}}}}"#
    )
}

/// Bob's PR 167 at the remote's branch head, with `extra` fields; GitHub posts a comment as 7001, then 7002.
fn github(w: &World, head: &str, extra: &Value, posted: &[&str]) {
    let mut fields = json!({"headRefOid": head, "headRefName": BRANCH});
    for (name, value) in extra.as_object().expect("extra") {
        fields[name] = value.clone();
    }
    let mut answers = vec![answer(
        &["api", "repos/acme/orders/issues/comments/7001"],
        &[],
        String::new(),
    )];
    answers.extend(
        posted
            .iter()
            .map(|id| answer(&["api", COMMENTS], &[], format!("{id}\n"))),
    );
    answers.push(main_checks("success"));
    open_prs_with(&w.s, &[(167, node(167, "bob", TITLE, fields))], answers);
}

fn prw(w: &World, now: &str, words: &[&str]) -> Run {
    *w.now.borrow_mut() = now.into();
    let (args, log) = (w.log("short-args"), w.log("short"));
    let mut env = tag_env(&args, &log).to_vec();
    env.push(("PRW_ZONE_OFFSET_MINUTES", "0"));
    w.run(&env, "", words)
}

fn check(w: &World, now: &str) {
    let run = prw(w, now, &["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
}

fn session(w: &World, words: &[&str]) -> Run {
    w.run(&[("PR_WATCH_BACKGROUND", REVIEW)], "", words)
}

fn posts(w: &World) -> Vec<String> {
    w.s.gh_calls()
        .iter()
        .map(|call| call.join(" "))
        .filter(|call| call.contains("issues/167/comments") && call.contains("body="))
        .collect()
}

fn deleted(w: &World) -> Vec<String> {
    w.s.gh_calls()
        .iter()
        .map(|call| call.join(" "))
        .filter(|call| call.contains("-X DELETE"))
        .collect()
}

/// The state of the pass of orders#167, and its note of a short pass.
fn pass(w: &World) -> Option<String> {
    let list = w.s.prw(&["state", "list", "pass", "--json"]).json();
    list["states"]
        .as_array()?
        .iter()
        .find(|one| one["key"] == "orders#167")
        .map(|one| one["state"].as_str().unwrap_or_default().to_string())
}

/// The file the start names, written with `text`.
fn write_file(start: &Run, text: &str) {
    let file = start
        .out
        .lines()
        .find_map(|line| {
            line.strip_prefix("Write the suggestions to: ")
                .or_else(|| line.strip_prefix("Write the findings to: "))
        })
        .expect("the start names its file");
    std::fs::write(file, text).unwrap();
}

/// The PR's branch changes `a.txt`'s line and main changes it another way: the two conflict. The branch's head.
fn conflict(w: &World, remote: &mut Remote) {
    git(&w.s, &remote.teammate, &["checkout", "-q", BRANCH]);
    std::fs::write(remote.teammate.join("a.txt"), "the PR's line\n").unwrap();
    git(
        &w.s,
        &remote.teammate,
        &["commit", "-q", "-am", "PR edits a.txt"],
    );
    git(
        &w.s,
        &remote.teammate,
        &["push", "-q", "-f", "origin", BRANCH],
    );
    remote.head = remote.branch_head(&w.s);
    remote.main_moves(&w.s, "a.txt", "main's line\n");
}

const T0: &str = "2026-11-03T10:00:00Z";
const T1: &str = "2026-11-03T10:01:00Z";
const T2: &str = "2026-11-03T10:02:00Z";

/// A teammate's PR you moved to Quiet gets no short pass, though it conflicts with main.
#[test]
fn a_pr_moved_to_quiet_gets_no_short_pass() {
    let w = World::new(&config("", ""));
    let mut remote = remote(&w.s);
    github(&w, &remote.head, &json!({}), &[]);
    check(&w, T0);
    let hold =
        w.s.prw(&["state", "move", "pr", "orders#167", "hold", "--by", "you"]);
    assert_eq!(hold.code, 0, "{}", hold.err);
    conflict(&w, &mut remote);
    github(&w, &remote.head, &json!({"mergeable": "CONFLICTING"}), &[]);
    check(&w, T1);
    assert_eq!(pass(&w), None);
}

#[test]
fn a_conflict_with_main_gets_one_short_pass_that_posts_one_comment_and_reads_no_head() {
    let w = World::new(&config("", ""));
    let mut remote = remote(&w.s);
    conflict(&w, &mut remote);
    github(
        &w,
        &remote.head,
        &json!({"mergeable": "CONFLICTING"}),
        &["7001", "7002"],
    );

    // the check puts the pass in line and starts its session; the PR stays where it is
    check(&w, T0);
    assert_eq!(pass(&w).as_deref(), Some("running"));
    let start = session(&w, &["review", "conflict-start", "orders", "167"]);
    assert_eq!(start.code, 0, "{}", start.err);
    assert!(start.out.contains("In conflict: a.txt"), "{}", start.out);
    assert!(start.out.contains("=== a.txt"), "{}", start.out);
    assert!(
        start.out.contains("the PR's line") && start.out.contains("main's line"),
        "{}",
        start.out
    );
    assert!(
        start.out.contains("<<<<<<<") && start.out.contains(">>>>>>>"),
        "{}",
        start.out
    );

    // the file must name a section for each conflicting file; a file without it posts nothing
    write_file(&start, "Nothing here.");
    let bad = session(&w, &["review", "conflict-end", "orders", "167"]);
    assert_eq!(bad.code, 1, "{}", bad.out);
    assert!(bad.err.contains("a.txt"), "{}", bad.err);
    assert!(posts(&w).is_empty());

    write_file(&start, "## a.txt\nPR: edits the line.\nmain: edits it too.\nSuggested resolution:\n```\nboth lines\n```\n");
    let end = session(&w, &["review", "conflict-end", "orders", "167"]);
    assert_eq!(end.code, 0, "{}", end.err);
    let sent = posts(&w);
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert!(
        sent[0].contains("Conflicts with main") && sent[0].contains("## a.txt"),
        "{sent:?}"
    );
    assert!(deleted(&w).is_empty());

    // the session ends: the pass is over and marks no head read; the same conflict starts no other pass
    w.s.prw(&["send", REVIEW, "quit"]);
    assert!(common::wait(|| w.sessions().is_empty()), "the host ended");
    check(&w, T1);
    check(&w, T2);
    assert_eq!(posts(&w).len(), 1, "{:?}", posts(&w));
    assert_ne!(pass(&w).as_deref(), Some("running"));
    let head_read = w.s.prw(&["state", "list", "pr", "--json"]).json();
    assert!(
        !head_read.to_string().contains("\"reviewed\":true"),
        "{head_read}"
    );
}

#[test]
fn the_conflict_comment_replaces_the_one_before_and_a_stopped_pass_posts_nothing() {
    let w = World::new(&config("", ""));
    let mut remote = remote(&w.s);
    conflict(&w, &mut remote);
    github(
        &w,
        &remote.head,
        &json!({"mergeable": "CONFLICTING"}),
        &["7001", "7002"],
    );

    check(&w, T0);
    let start = session(&w, &["review", "conflict-start", "orders", "167"]);
    write_file(
        &start,
        "## a.txt\nPR: x\nmain: y\nSuggested resolution:\n```\nz\n```\n",
    );
    assert_eq!(
        session(&w, &["review", "conflict-end", "orders", "167"]).code,
        0
    );
    w.s.prw(&["send", REVIEW, "quit"]);
    assert!(common::wait(|| w.sessions().is_empty()), "the host ended");

    // a push to the PR is a new conflict: the second comment goes up, the first comes down
    git(&w.s, &remote.teammate, &["checkout", "-q", BRANCH]);
    std::fs::write(remote.teammate.join("a.txt"), "the PR's line again\n").unwrap();
    git(
        &w.s,
        &remote.teammate,
        &["commit", "-q", "-am", "PR edits a.txt again"],
    );
    git(
        &w.s,
        &remote.teammate,
        &["push", "-q", "-f", "origin", BRANCH],
    );
    remote.head = remote.branch_head(&w.s);
    github(
        &w,
        &remote.head,
        &json!({"mergeable": "CONFLICTING"}),
        &["7001", "7002"],
    );
    check(&w, T1);
    assert_eq!(pass(&w).as_deref(), Some("running"));
    let again = session(&w, &["review", "conflict-start", "orders", "167"]);
    write_file(
        &again,
        "## a.txt\nPR: x2\nmain: y2\nSuggested resolution:\n```\nz2\n```\n",
    );
    let end = session(&w, &["review", "conflict-end", "orders", "167"]);
    assert_eq!(end.code, 0, "{}", end.err);
    assert_eq!(posts(&w).len(), 2, "{:?}", posts(&w));
    let gone = deleted(&w);
    assert_eq!(gone.len(), 1, "{gone:?}");
    assert!(gone[0].contains("issues/comments/7001"), "{gone:?}");

    // the pass ends early: nothing more is posted
    // the pass is over: another end word has no pass to end
    let none = session(&w, &["review", "conflict-end", "orders", "167", "--none"]);
    assert_eq!(none.code, 1, "{}", none.out);
    assert_eq!(posts(&w).len(), 2);
}

/// Bob's PR with one failing required check, `test`, at GitHub's run 555.
fn red() -> Value {
    json!({"commits": {"nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": [
        {"__typename": "CheckRun", "name": "test", "status": "COMPLETED", "conclusion": "FAILURE", "isRequired": true,
         "detailsUrl": "https://github.com/acme/orders/actions/runs/555/job/9", "completedAt": "2026-11-03T09:00:00Z"}]}}}}]}})
}

const VERDICT_FILE: &str = "## test\nVerdict: Flaky, not this PR: the build's cache expired. Fix: none, run it again.\n\n- What failed: `orders::t_cache`\n- Why: the cache key.\n";

#[test]
fn a_failing_required_check_gets_one_short_pass_that_posts_one_comment_and_reads_no_head() {
    let w = World::new(&config("", ""));
    let remote = remote(&w.s);
    github(&w, &remote.head, &red(), &["7001", "7002"]);

    check(&w, T0);
    assert_eq!(pass(&w).as_deref(), Some("running"));
    let start = session(&w, &["review", "checks-start", "orders", "167"]);
    assert_eq!(start.code, 0, "{}", start.err);
    assert!(start.out.contains("=== test"), "{}", start.out);
    assert!(
        start
            .out
            .contains("gh run view 555 -R acme/orders --log-failed"),
        "{}",
        start.out
    );

    // the file needs a section with a verdict for each check; one without posts nothing
    write_file(&start, "## test\nNo verdict line here.\n");
    let bad = session(&w, &["review", "checks-end", "orders", "167"]);
    assert_eq!(bad.code, 1, "{}", bad.out);
    assert!(bad.err.contains("Verdict"), "{}", bad.err);
    assert!(posts(&w).is_empty());

    write_file(&start, VERDICT_FILE);
    let end = session(&w, &["review", "checks-end", "orders", "167"]);
    assert_eq!(end.code, 0, "{}", end.err);
    let sent = posts(&w);
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert!(sent[0].contains("Failing checks at"), "{sent:?}");
    assert!(
        sent[0].contains("<b>test</b> (required)") && sent[0].contains("Flaky, not this PR"),
        "{sent:?}"
    );
    assert!(sent[0].contains("orders::t_cache"), "{sent:?}");

    // the same failure at the same head starts no other pass
    w.s.prw(&["send", REVIEW, "quit"]);
    assert!(common::wait(|| w.sessions().is_empty()), "the host ended");
    check(&w, T1);
    check(&w, T2);
    assert_eq!(posts(&w).len(), 1, "{:?}", posts(&w));
    assert_ne!(pass(&w).as_deref(), Some("running"));
}

#[test]
fn a_red_stale_main_alone_gets_no_failing_check_pass() {
    let w = World::new(&config("", ""));
    let remote = remote(&w.s);
    let stale = json!({"commits": {"nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": [
        {"__typename": "StatusContext", "context": "Stale main", "state": "FAILURE", "isRequired": true,
         "description": "main moved, update this branch", "createdAt": "2026-11-03T09:00:00Z"}]}}}}]}});
    github(&w, &remote.head, &stale, &[]);
    check(&w, T0);
    check(&w, T1);
    assert_eq!(pass(&w), None);
    assert!(posts(&w).is_empty(), "{:?}", posts(&w));
}

#[test]
fn the_failing_check_comment_replaces_the_one_before_and_a_stopped_pass_posts_nothing() {
    let w = World::new(&config("", ""));
    let mut remote = remote(&w.s);
    github(&w, &remote.head, &red(), &["7001", "7002"]);
    check(&w, T0);
    let start = session(&w, &["review", "checks-start", "orders", "167"]);
    write_file(&start, VERDICT_FILE);
    assert_eq!(
        session(&w, &["review", "checks-end", "orders", "167"]).code,
        0
    );
    w.s.prw(&["send", REVIEW, "quit"]);
    assert!(common::wait(|| w.sessions().is_empty()), "the host ended");

    // a push, still red: the second comment goes up, the first comes down
    remote.head = remote.teammate_pushes(&w.s);
    github(&w, &remote.head, &red(), &["7001", "7002"]);
    check(&w, T1);
    assert_eq!(pass(&w).as_deref(), Some("running"));
    let again = session(&w, &["review", "checks-start", "orders", "167"]);
    write_file(&again, VERDICT_FILE);
    let end = session(&w, &["review", "checks-end", "orders", "167"]);
    assert_eq!(end.code, 0, "{}", end.err);
    assert_eq!(posts(&w).len(), 2, "{:?}", posts(&w));
    let gone = deleted(&w);
    assert_eq!(gone.len(), 1, "{gone:?}");
    assert!(gone[0].contains("issues/comments/7001"), "{gone:?}");

    // the pass is over: another end word has no pass to end
    let none = session(&w, &["review", "checks-end", "orders", "167", "--none"]);
    assert_eq!(none.code, 1, "{}", none.out);
    assert_eq!(posts(&w).len(), 2);
}

#[test]
fn a_switch_off_or_a_not_reviewed_author_gets_no_short_pass() {
    // (the config, what GitHub says of the PR): none of them starts a pass
    let cases = [
        (
            r#""suggest_conflicts": {"on": false},"#,
            json!({"mergeable": "CONFLICTING"}),
        ),
        (
            r#""rules": [{"author": "bob", "suggest_conflicts": false}],"#,
            json!({"mergeable": "CONFLICTING"}),
        ),
        (
            r#""rules": [{"author": "bob", "review_level": "none"}],"#,
            json!({"mergeable": "CONFLICTING"}),
        ),
        (r#""investigate_checks": {"on": false},"#, red()),
        (
            r#""rules": [{"author": "bob", "review_level": "none"}],"#,
            red(),
        ),
    ];
    for (top, extra) in cases {
        let w = World::new(&config(top, ""));
        let mut remote = remote(&w.s);
        conflict(&w, &mut remote);
        github(&w, &remote.head, &extra, &[]);
        check(&w, T0);
        assert_eq!(pass(&w), None, "{top} {extra}");
    }
}

#[test]
fn a_short_pass_counts_toward_the_days_limit_and_waits_when_it_is_used() {
    let w = World::new(&config("", r#", "max_per_day": 1"#));
    let mut remote = remote(&w.s);
    conflict(&w, &mut remote);
    github(
        &w,
        &remote.head,
        &json!({"mergeable": "CONFLICTING"}),
        &["7001"],
    );
    check(&w, T0);
    assert_eq!(
        pass(&w).as_deref(),
        Some("running"),
        "the first pass of the day starts"
    );
    let start = session(&w, &["review", "conflict-start", "orders", "167"]);
    write_file(
        &start,
        "## a.txt\nPR: x\nmain: y\nSuggested resolution:\n```\nz\n```\n",
    );
    assert_eq!(
        session(&w, &["review", "conflict-end", "orders", "167"]).code,
        0
    );
    w.s.prw(&["send", REVIEW, "quit"]);
    assert!(common::wait(|| w.sessions().is_empty()), "the host ended");

    // a new push, still in conflict: its pass waits in line, the limit of one a day is used
    git(&w.s, &remote.teammate, &["checkout", "-q", BRANCH]);
    std::fs::write(remote.teammate.join("a.txt"), "the PR's line again\n").unwrap();
    git(&w.s, &remote.teammate, &["commit", "-q", "-am", "again"]);
    git(
        &w.s,
        &remote.teammate,
        &["push", "-q", "-f", "origin", BRANCH],
    );
    remote.head = remote.branch_head(&w.s);
    github(
        &w,
        &remote.head,
        &json!({"mergeable": "CONFLICTING"}),
        &["7001"],
    );
    check(&w, T1);
    assert_eq!(pass(&w).as_deref(), Some("queued"));
    let (waiting, _) = card(&w, T1);
    assert_eq!(waiting["queued"]["conflict"], true, "{waiting}");
    assert_eq!(waiting["queued"].get("checks"), None, "{waiting}");
}

/// The card of orders#167 in /api/status at `now`, and the status's `background` part.
fn card(w: &World, now: &str) -> (Value, Value) {
    let (args, log) = (w.log("card-args"), w.log("card"));
    let mut env = tag_env(&args, &log).to_vec();
    env.extend([("PRW_NOW", now), ("PRW_ZONE_OFFSET_MINUTES", "0")]);
    let server = Server::start(&w.s, &env);
    let said = server.api("GET", "/api/status", &json!({}));
    assert_eq!(said.code, 200, "{}", said.body);
    let state = said.json();
    let card = state["repos"][0]["prs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["number"] == 167)
        .cloned()
        .expect("the card of 167");
    (card, state["background"].clone())
}

/// A short pass shows as itself while it works and ends at its end word, also with `--none`: its pass is Ended, the card
/// leaves Reviewing now, and the same cause starts nothing again.
fn ends_at_its_word(w: &World, (kind, start, end): (&str, &[&str], &[&str]), file: &str) {
    check(w, T0);
    assert_eq!(pass(w).as_deref(), Some("running"));
    let (working, _) = card(w, T0);
    assert_eq!(working["background"]["phase"], "reviewing", "{working}");
    assert_eq!(working["background"][kind], true, "{working}");

    let started = session(w, start);
    assert_eq!(started.code, 0, "{}", started.err);
    if !file.is_empty() {
        write_file(&started, file);
    }
    let ended = session(w, end);
    assert_eq!(ended.code, 0, "{}", ended.err);
    // the session is open and not idle, yet the pass is over
    assert_eq!(w.sessions().len(), 1, "the session stays");
    assert_eq!(pass(w).as_deref(), Some("ended"));
    let (after, background) = card(w, T0);
    assert_eq!(after["background"], Value::Null, "{after}");
    assert_eq!(background["running"], json!([]), "{background}");
    check(w, T1);
    check(w, T2);
    assert_ne!(pass(w).as_deref(), Some("running"));
}

#[test]
fn a_failing_check_pass_shows_as_itself_and_ends_at_its_end_word() {
    let w = World::new(&config("", ""));
    let remote = remote(&w.s);
    github(&w, &remote.head, &red(), &["7001", "7002"]);
    let words = (
        "checks",
        &["review", "checks-start", "orders", "167"][..],
        &["review", "checks-end", "orders", "167"][..],
    );
    ends_at_its_word(&w, words, VERDICT_FILE);
    assert_eq!(posts(&w).len(), 1);
}

#[test]
fn a_failing_check_pass_ends_at_none_too() {
    let w = World::new(&config("", ""));
    let remote = remote(&w.s);
    github(&w, &remote.head, &red(), &["7001", "7002"]);
    let words = (
        "checks",
        &["review", "checks-start", "orders", "167"][..],
        &["review", "checks-end", "orders", "167", "--none"][..],
    );
    ends_at_its_word(&w, words, "");
    assert!(posts(&w).is_empty());
}

const CONFLICT_FILE: &str = "## a.txt\nPR: x\nmain: y\nSuggested resolution:\n```\nz\n```\n";

#[test]
fn a_conflict_pass_shows_as_itself_and_ends_at_its_end_word() {
    let w = World::new(&config("", ""));
    let mut remote = remote(&w.s);
    conflict(&w, &mut remote);
    github(
        &w,
        &remote.head,
        &json!({"mergeable": "CONFLICTING"}),
        &["7001"],
    );
    let words = (
        "conflict",
        &["review", "conflict-start", "orders", "167"][..],
        &["review", "conflict-end", "orders", "167"][..],
    );
    ends_at_its_word(&w, words, CONFLICT_FILE);
    assert_eq!(posts(&w).len(), 1);
}

#[test]
fn a_conflict_pass_ends_at_none_too() {
    let w = World::new(&config("", ""));
    let mut remote = remote(&w.s);
    conflict(&w, &mut remote);
    github(
        &w,
        &remote.head,
        &json!({"mergeable": "CONFLICTING"}),
        &["7001"],
    );
    let words = (
        "conflict",
        &["review", "conflict-start", "orders", "167"][..],
        &["review", "conflict-end", "orders", "167", "--none"][..],
    );
    ends_at_its_word(&w, words, "");
    assert!(posts(&w).is_empty());
}
