//! Parity check, part 2 (dev/specs/rust-parity.md): the fix pushes and the fix sessions of the pushes group, settled by
//! running prw with real git on a temp remote, the fake gh and the fake claude.
use crate::common;

use std::time::Duration;

use common::ghworld::{answer, node, world_for};
use common::gitworld::{kept, picture, remote, send, stage, Remote, BRANCH, TITLE};
use common::server::Server;
use common::{wait, World, CONFIG};
use serde_json::json;

const FIXING: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_review": {"models": {"fix": {"model": "sonnet", "effort": "high"}}}}"#;
const T0: &str = "2026-11-02T10:00:00Z";
const T1: &str = "2026-11-02T10:01:00Z";
const T10: &str = "2026-11-02T10:10:00Z";
const FIX: &str = "ORD-5-orders-167-fix";
const REVIEW: &str = "ORD-5-orders-167-review";
const CONFLICT: &str = "ORD-5-orders-167-conflict";

fn log_of(w: &World, tag: &str) -> String {
    std::fs::read_to_string(w.log(tag)).unwrap_or_default()
}

/// A world with PR 167 in Fixing (the picture's findings), a plan session of ORD-5 running, and a fix staged.
fn staged_world() -> (World, Remote) {
    let w = World::new(CONFIG);
    common::auto_on(&w.s, "orders#167");
    let remote = remote(&w.s);
    send(
        &w.s,
        vec![picture(&remote.head, json!({"ticket": "ORD-5"}))],
    );
    assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
    (w, remote)
}

fn plan_session(w: &World) {
    let folder = w.folder("plan");
    let flags = [
        "--repo",
        "orders",
        "--ticket",
        "ORD-5",
        "--folder",
        folder.to_str().unwrap(),
    ];
    assert_eq!(w.start("plan", "plan", &flags)["result"], "started");
}

#[test]
fn after_a_push_the_fix_session_is_told_to_settle_the_threads_and_prw_resolves_none() {
    let (w, remote) = staged_world();
    let folder = w.folder("fix");
    let flags = [
        "--repo",
        "orders",
        "--pr",
        "167",
        "--ticket",
        "ORD-5",
        "--folder",
        folder.to_str().unwrap(),
    ];
    w.start("fix", "fix", &flags);
    stage(&w.s, "fix.txt", "the fix\n");
    let run = w.s.prw(&["fixes-staged", "orders", "167", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(run.json()["outcome"], "pushed");
    assert_eq!(remote.over_main(&w.s), (1, TITLE.to_string()));
    assert!(
        wait(|| log_of(&w, "fix").contains("resolve")),
        "the fix session was told after the push: {:?}",
        log_of(&w, "fix")
    );
    let heard = log_of(&w, "fix");
    assert!(heard.contains("posted your replies"), "{heard:?}");
    assert!(
        heard.contains("keep open, with a reply saying why"),
        "{heard:?}"
    );
    assert!(heard.contains("prw threads orders 167"), "{heard:?}");
    let resolved =
        w.s.gh_calls()
            .iter()
            .any(|call| call.join(" ").contains("resolveReviewThread"));
    assert!(!resolved, "prw itself resolves no thread");
}

#[test]
fn staged_fixes_wait_for_the_private_review_to_read_them() {
    let (w, remote) = staged_world();
    // the tests' config has Private review off; this one is about the wait for it
    w.s.config(&CONFIG.replace(
        r#""auto_review": {"#,
        r#""auto_review": {"mine": {"on": true}, "#,
    ));
    github(&w, &remote, false);
    let job = kept(&w.s, "orders#167")["job"]
        .as_str()
        .unwrap()
        .to_string();
    let item = [
        "state",
        "item",
        "orders#167",
        "f1",
        "found",
        "--by",
        "app",
        "--job",
        &job,
        "--kind",
        "finding",
    ];
    assert_eq!(w.s.prw(&item).code, 0);
    assert_eq!(w.s.prw(&["ack", "orders", "167", "f1"]).code, 0);
    let folder = stage(&w.s, "fix.txt", "the fix\n");
    let said = w.s.prw(&[
        "settled",
        "orders",
        "167",
        "f1",
        "fixed",
        "Fixed: renamed.",
        "--folder",
        folder.to_str().unwrap(),
    ]);
    assert_eq!(said.code, 0, "{}", said.err);
    let run = w.s.prw(&["fixes-staged", "orders", "167", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(
        run.json()["outcome"],
        "staged",
        "pushed with no private review read of the fix: {}",
        remote.over_main(&w.s).0
    );
    assert_eq!(
        remote.branch_head(&w.s),
        remote.head,
        "nothing is pushed yet"
    );
    assert_eq!(kept(&w.s, "orders#167")["state"], "in_review");

    // the check starts the private review; the fixes wait while it reads them
    at(&w, T0, &["check", "--once"]);
    assert_eq!(
        w.state_of(REVIEW),
        "working",
        "the review reads the staged fix"
    );
    assert_eq!(remote.branch_head(&w.s), remote.head, "still waiting");
    let as_review = |words: &[&str]| w.run(&[("PR_WATCH_BACKGROUND", REVIEW)], "", words);
    let start = as_review(&["review", "self-start", "orders", "167"]);
    assert_eq!(start.code, 0, "{}", start.err);
    assert!(start.out.contains("+the fix"), "{}", start.out);
    let file = start
        .out
        .lines()
        .find_map(|line| line.strip_prefix("findings file: "))
        .expect("the findings file")
        .to_string();
    let written = json!({"head": remote.head, "summary": "fine", "findings": [], "fixed": []});
    std::fs::write(&file, written.to_string()).unwrap();
    let end = as_review(&["review", "self-end", "orders", "167", "--file", &file]);
    assert_eq!(end.code, 0, "{}", end.err);

    // it read them: the next check pushes, with the lease
    at(&w, T1, &["check", "--once"]);
    assert_eq!(remote.over_main(&w.s), (1, TITLE.to_string()));
    assert_ne!(remote.branch_head(&w.s), remote.head);
}

#[test]
fn a_word_on_a_failing_check_is_kept_for_the_card_and_given_to_no_review() {
    let (w, _) = staged_world();
    let job = kept(&w.s, "orders#167")["job"]
        .as_str()
        .unwrap()
        .to_string();
    let item = [
        "state",
        "item",
        "orders#167",
        "k1",
        "found",
        "--by",
        "app",
        "--job",
        &job,
        "--kind",
        "check",
    ];
    assert_eq!(w.s.prw(&item).code, 0);
    let said = w.s.prw(&[
        "settled",
        "orders",
        "167",
        "k1",
        "no-change",
        "flaky on CI, run it again",
    ]);
    assert_eq!(said.code, 0, "{}", said.err);
    let items = w.s.prw(&["state", "items", "orders#167", "--json"]).json();
    let row = items["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["item"] == "k1")
        .unwrap()
        .clone();
    let server = Server::start(&w.s, &[]);
    let status = server.api("GET", "/api/status", &json!({})).json();
    let card = status["myPrs"][0].to_string();
    assert_ne!(row["state"], "debating", "given to the review: {row}");
    assert!(
        card.contains("flaky on CI"),
        "the card does not show the word"
    );
    server.stop();
}

/// GitHub's world: PR 167 of yours with a teammate's comment (`ann`, t-1) and a finding of yours.
fn github(w: &World, remote: &Remote, comment: bool) {
    let thread = |id: &str, by: &str, body: &str| {
        json!({"id": id, "isResolved": false, "isOutdated": false, "path": "b.txt", "line": 1,
            "comments": {"nodes": [{"author": {"login": by, "name": by}, "body": body,
                "url": format!("https://github.com/acme/orders/pull/167#{id}"), "createdAt": "2026-11-02T09:00:00Z"}]}})
    };
    let mut threads = vec![thread("PRRT_me", "me", "rename it")];
    if comment {
        threads.push(thread("t-1", "ann", "why?"));
    }
    let fields = json!({"headRefOid": remote.head, "headRefName": BRANCH,
        "reviewThreads": {"nodes": threads}});
    let prs = [(167, node(167, "me", TITLE, fields))];
    w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "167\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&prs).to_string()),
        ]})
        .to_string(),
    );
}

fn at(w: &World, now: &str, words: &[&str]) -> testkit::Run {
    *w.now.borrow_mut() = now.into();
    let run = w.run(&[], "", words);
    assert_eq!(run.code, 0, "{words:?}: {}{}", run.out, run.err);
    run
}

#[test]
fn tell_again_sends_the_open_work_to_the_session_once_more() {
    let w = World::new(FIXING);
    common::auto_on(&w.s, "orders#167");
    let remote = remote(&w.s);
    github(&w, &remote, true);
    at(&w, T0, &["check", "--once"]);
    let folder = w.folder("fix");
    let flags = [
        "--repo",
        "orders",
        "--pr",
        "167",
        "--ticket",
        "ORD-5",
        "--folder",
        folder.to_str().unwrap(),
    ];
    w.start("fix", "fix", &flags);
    at(&w, T1, &["check", "--once"]);
    let heard = |w: &World| log_of(w, "fix").matches("why?").count();
    assert!(wait(|| heard(&w) == 1), "told once: {}", log_of(&w, "fix"));
    at(&w, T1, &["check", "--once"]);
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(heard(&w), 1, "a second check says nothing new");

    let server = Server::start(&w.s, &[("PRW_NOW", T1)]);
    let press = |what: &str| {
        let body = json!({"action": "thread-tell", "repo": "orders", "pr": 167, "do": what,
            "session": FIX, "name": FIX});
        server.api("POST", "/api/action", &body).json()
    };
    assert_eq!(press("stop")["ok"], true);
    assert_eq!(press("again")["ok"], true);
    server.stop();
    at(&w, T1, &["check", "--once"]);
    assert!(
        wait(|| heard(&w) == 2),
        "Tell again sent the open work once more: {}",
        log_of(&w, "fix")
    );
}

fn end(w: &World) {
    end_of(w, FIX);
}

fn end_of(w: &World, id: &str) {
    assert!(w.session(id).is_some(), "{id} runs");
    assert_eq!(w.s.prw(&["send", id, "quit"]).code, 0);
    assert!(wait(|| w.session(id).is_none()), "{id} ended");
}

#[test]
fn a_fix_session_that_ended_twice_is_not_started_a_third_time() {
    let w = World::new(FIXING);
    common::auto_on(&w.s, "orders#167");
    let remote = remote(&w.s);
    github(&w, &remote, true);
    at(&w, T0, &["check", "--once"]);
    at(&w, T10, &["check", "--once"]);
    assert!(w.session(FIX).is_some(), "the fix session started");

    // it ends with work waiting: started once more
    end(&w);
    at(&w, T10, &["check", "--once"]);
    assert!(w.session(FIX).is_some(), "started again, once");

    // that one ends too: nothing starts by itself a third time
    end(&w);
    at(&w, T10, &["check", "--once"]);
    assert!(
        w.session(FIX).is_none(),
        "a third fix session started by itself"
    );
}

#[test]
fn a_ticket_s_plan_or_build_session_never_hears_a_pr_s_findings() {
    let w = World::new(FIXING);
    common::auto_on(&w.s, "orders#167");
    let remote = remote(&w.s);
    github(&w, &remote, false);
    at(&w, T0, &["check", "--once"]);
    let job = kept(&w.s, "orders#167")["job"]
        .as_str()
        .unwrap()
        .to_string();
    let item = [
        "state",
        "item",
        "orders#167",
        "f1",
        "found",
        "--by",
        "app",
        "--job",
        &job,
        "--kind",
        "finding",
    ];
    at(&w, T0, &item);
    plan_session(&w);
    at(&w, T1, &["check", "--once"]);
    std::thread::sleep(Duration::from_secs(2));
    let heard = log_of(&w, "plan");
    assert!(
        !heard.contains("f1"),
        "the ticket's plan session was told the finding: {heard:?}"
    );
    assert!(
        w.session(FIX).is_none(),
        "nobody fixes it before 10 minutes"
    );

    // after its 10 minutes the PR's own fix session starts, and it is the one that hears the finding
    at(&w, T10, &["check", "--once"]);
    assert!(
        wait(|| w.session(FIX).is_some()),
        "the fix session started for the finding"
    );
    assert!(
        !log_of(&w, "plan").contains("f1"),
        "still unheard by the plan session"
    );
}

#[test]
fn a_conflict_session_never_hears_a_pr_s_findings_and_the_fix_session_starts_once_it_ended() {
    let w = World::new(FIXING);
    common::auto_on(&w.s, "orders#167");
    let remote = remote(&w.s);
    github(&w, &remote, false);
    at(&w, T0, &["check", "--once"]);
    let job = kept(&w.s, "orders#167")["job"]
        .as_str()
        .unwrap()
        .to_string();
    let item = [
        "state",
        "item",
        "orders#167",
        "f1",
        "found",
        "--by",
        "app",
        "--job",
        &job,
        "--kind",
        "finding",
    ];
    at(&w, T0, &item);
    let folder = w.folder("conflict");
    let flags = [
        "--repo",
        "orders",
        "--pr",
        "167",
        "--ticket",
        "ORD-5",
        "--folder",
        folder.to_str().unwrap(),
    ];
    assert_eq!(w.start("conflict", "conflict", &flags)["result"], "started");
    assert!(w.session(CONFLICT).is_some(), "{:?}", w.sessions());

    // past the 10 minutes too: the conflict session hears nothing, and no fix session starts beside it
    at(&w, T10, &["check", "--once"]);
    std::thread::sleep(Duration::from_secs(2));
    let heard = log_of(&w, "conflict");
    assert!(
        !heard.contains("f1"),
        "the conflict session was told the finding: {heard:?}"
    );
    assert!(
        w.session(FIX).is_none(),
        "no fix session beside the conflict session"
    );

    end_of(&w, CONFLICT);
    at(&w, T10, &["check", "--once"]);
    assert!(
        wait(|| w.session(FIX).is_some()),
        "the fix session started once the conflict session ended"
    );
}

/// The state of item `id` of PR 167.
fn item_state(w: &World, id: &str) -> String {
    let list = w.s.prw(&["state", "list", "item", "--json"]).json();
    list["states"]
        .as_array()
        .unwrap()
        .iter()
        .find(|kept| kept["key"] == format!("orders#167/{id}"))
        .unwrap_or_else(|| panic!("no item {id}: {list}"))["state"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn an_agreed_finding_whose_fix_is_in_the_pushed_head_is_settled_fixed_with_nothing_staged() {
    let (w, remote) = staged_world();
    let job = kept(&w.s, "orders#167")["job"]
        .as_str()
        .unwrap()
        .to_string();
    for event in ["found", "agree"] {
        let by = if event == "found" { "app" } else { "session" };
        let mut item = vec![
            "state",
            "item",
            "orders#167",
            "f1",
            event,
            "--by",
            by,
            "--job",
            &job,
        ];
        if event == "found" {
            item.extend(["--kind", "finding"]);
        }
        let run = w.s.prw(&item);
        assert_eq!(run.code, 0, "{event}: {}", run.err);
    }
    // the finding is all that is left: GitHub has no finding and no comment that waits
    let only = json!({"ticket": "ORD-5", "findings": 0, "threads": [], "teammate_comments": 0});
    send(&w.s, vec![picture(&remote.head, only)]);
    assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
    let folder = w.folder("fix");
    let flags = [
        "--repo",
        "orders",
        "--pr",
        "167",
        "--ticket",
        "ORD-5",
        "--folder",
        folder.to_str().unwrap(),
    ];
    w.start("fix", "fix", &flags);
    let checkout = w.s.prw(&["checkout", "orders", "167"]);
    assert_eq!(checkout.code, 0, "{}", checkout.err);
    let worktree = std::path::PathBuf::from(checkout.out.trim());
    let fixed = |why: &str| {
        w.s.prw(&[
            "settled",
            "orders",
            "167",
            "f1",
            "fixed",
            why,
            "--folder",
            worktree.to_str().unwrap(),
        ])
    };

    // each refusal on the way names the word
    let disputed =
        w.s.prw(&["settled", "orders", "167", "f1", "no-change", "It is in."]);
    assert_ne!(disputed.code, 0);
    assert!(
        disputed.err.contains("prw settled <id> fixed"),
        "{}",
        disputed.err
    );
    let nothing = w.s.prw(&["fixes-staged", "orders", "167"]);
    assert_ne!(nothing.code, 0);
    assert!(
        nothing.err.contains("prw settled <id> fixed"),
        "{}",
        nothing.err
    );
    // a change that is not staged is no fix in the head
    std::fs::write(worktree.join("b.txt"), "half a fix\n").unwrap();
    let dirty = fixed("Half.");
    assert_ne!(dirty.code, 0);
    assert!(dirty.err.contains("nothing is staged"), "{}", dirty.err);
    common::gitworld::git(&w.s, &worktree, &["checkout", "b.txt"]);

    let said = fixed("Already in the pushed head.");
    assert_eq!(said.code, 0, "{}", said.err);
    assert_eq!(item_state(&w, "f1"), "fixed_locally");
    let run = w.s.prw(&["fixes-staged", "orders", "167", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(run.json()["outcome"], "no_push");
    assert_eq!(item_state(&w, "f1"), "pushed", "the review reads it next");
    assert_ne!(kept(&w.s, "orders#167")["state"], "fixing");
    assert_eq!(remote.branch_head(&w.s), remote.head, "nothing was pushed");
}

#[test]
fn prw_open_lists_only_the_comments_that_wait_for_an_answer() {
    let w = World::new(CONFIG);
    let remote = remote(&w.s);
    let threads = json!([
        {"id": "t-1", "by": "ann", "name": "Ann", "path": "b.txt", "line": 1, "body": "why?", "answered": true},
        {"id": "t-2", "by": "bob", "name": "Bob", "path": "b.txt", "line": 2, "body": "and this?"},
    ]);
    send(
        &w.s,
        vec![picture(&remote.head, json!({"threads": threads}))],
    );
    let open = w.s.prw(&["open", "orders", "167"]);
    assert_eq!(open.code, 0, "{}", open.err);
    assert!(open.out.contains("t-2 comment by Bob"), "{}", open.out);
    assert!(!open.out.contains("t-1"), "{}", open.out);
}
