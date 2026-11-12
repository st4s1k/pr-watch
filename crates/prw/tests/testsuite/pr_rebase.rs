//! What prw does to a PR, part 3 end to end: Behind main and conflicts. `prw` runs as a program with real git on a temp
//! bare remote, the fake gh and the fake claude. Auto-rebase off is the default and the card's switch; Rebase now asks
//! first and changes nothing, then rebases; a stacked PR is rebased after its base; a rebase waits for staged fixes
//! and follows their push; a conflict starts the conflict session, whose words finish the rebase or make it your call;
//! the trial merge finds a conflict GitHub has not seen.
use crate::common;

use common::ghworld::{mine, open_prs};
use common::gitworld::{git, kept, picture, remote, send, stage, Remote, BRANCH, STACK};
use common::server::Server;
use common::{World, PRW};
use serde_json::{json, Value};
use std::path::PathBuf;
use testkit::Sandbox;

pub(crate) const OFF: &str =
    r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
pub(crate) const ON: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_rebase": {"on": true}}"#;
pub(crate) const CONFLICT_SESSION: &str = "ORD-5-orders-167-conflict";

pub(crate) fn check(s: &Sandbox) {
    let run = s.prw(&["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
}

pub(crate) fn state(s: &Sandbox) -> String {
    kept(s, "orders#167")["state"].as_str().unwrap().to_string()
}

pub(crate) fn checkout_dir(s: &Sandbox) -> PathBuf {
    s.state().join("checkouts").join("orders-167")
}

pub(crate) fn rebasing(s: &Sandbox) -> bool {
    let dir = git(
        s,
        &checkout_dir(s),
        &["rev-parse", "--git-path", "rebase-merge"],
    );
    checkout_dir(s).join(dir).exists()
}

/// A line of one word refused: exit 1, one line.
fn refused(run: &testkit::Run) {
    assert_eq!(
        (run.code, run.err.lines().count()),
        (1, 1),
        "{} {}",
        run.out,
        run.err
    );
}

#[test]
fn behind_main_waits_for_its_switch_and_rebase_now_asks_first() {
    let s = Sandbox::new(PRW);
    s.config(OFF);
    let remote = remote(&s);
    let main = remote.main_moves(&s, "c.txt", "from main\n");
    open_prs(&s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);

    // Auto-rebase is off until it is switched on: the PR is Behind main and nothing is pushed
    check(&s);
    assert_eq!(state(&s), "behind_main");
    assert_eq!(remote.branch_head(&s), remote.head);

    // Rebase now asks first: what it would do, and nothing changes
    let server = Server::start(&s, &[]);
    let ask = |prs: Value| {
        server.api(
            "POST",
            "/api/action",
            &json!({"action": "rebase-now", "prs": prs, "ask": true}),
        )
    };
    let asked = ask(json!(["orders#167"]));
    assert_eq!(asked.code, 200, "{}", asked.body);
    let body = asked.json();
    let one = &body["prs"][0];
    assert_eq!(one["key"], "orders#167");
    assert_eq!(one["branch"], BRANCH);
    assert_eq!(one["head"], remote.head[..7]);
    assert_eq!(one["base"], "main");
    assert_eq!(one["main"], main[..7]);
    assert_eq!(one["behind"], 1);
    assert_eq!(one["follow"], json!([]));
    assert_eq!(remote.branch_head(&s), remote.head, "asking pushes nothing");
    assert_eq!(state(&s), "behind_main");
    let none = ask(json!(["orders#999"]));
    assert_eq!(none.code, 400, "{}", none.body);
    assert!(none.json()["refused"][0]
        .as_str()
        .unwrap()
        .contains("orders #999"));

    // the press rebases whatever the switch says: one commit over the new main, pushed with a lease
    let go = server.api(
        "POST",
        "/api/action",
        &json!({"action": "rebase-now", "prs": ["orders#167"]}),
    );
    assert_eq!(go.code, 200, "{}", go.body);
    assert!(go.json()["message"]
        .as_str()
        .unwrap()
        .contains("orders #167"));
    assert_ne!(remote.branch_head(&s), remote.head);
    assert_eq!(remote.commits_over(&s, "main", BRANCH), 1);
    assert_eq!(remote.file(&s, "c.txt"), "from main");
    assert_eq!(remote.file(&s, "b.txt"), "the thing");
    assert_eq!(remote.head_of(&s, "main"), main, "main is as it was");
    assert_eq!(state(&s), "in_review");
    server.stop();
}

#[test]
fn a_stacked_pr_is_rebased_after_its_base() {
    let s = Sandbox::new(PRW);
    s.config(ON);
    let remote = remote(&s);
    let stack = remote.stacked(&s);
    remote.main_moves(&s, "c.txt", "from main\n");
    open_prs(
        &s,
        &[
            mine(167, (&remote.head, BRANCH, "main"), "behind"),
            mine(168, (&stack, STACK, BRANCH), "behind"),
        ],
    );

    // the base's own switch is off: the PR built on it waits for it, whatever its own switch says
    assert_eq!(
        s.prw(&["switch", "orders#167", "auto_rebase", "off"]).code,
        0
    );
    check(&s);
    assert_eq!(state(&s), "behind_main");
    assert_eq!(kept(&s, "orders#168")["state"], "behind_main");
    assert_eq!(remote.branch_head(&s), remote.head);
    assert_eq!(remote.head_of(&s, STACK), stack);

    // switched on, the base is rebased first and the PR built on it follows: its own commit only
    assert_eq!(
        s.prw(&["switch", "orders#167", "auto_rebase", "on"]).code,
        0
    );
    check(&s);
    assert_eq!(remote.commits_over(&s, "main", BRANCH), 1);
    assert_eq!(remote.commits_over(&s, BRANCH, STACK), 1);
    assert_eq!(remote.file_of(&s, STACK, "d.txt"), "the other thing");
    assert_eq!(remote.file_of(&s, STACK, "c.txt"), "from main");
    assert_eq!(kept(&s, "orders#168")["state"], "in_review");
}

#[test]
fn a_rebase_waits_for_staged_fixes_and_follows_their_push() {
    let s = Sandbox::new(PRW);
    s.config(ON);
    let remote = remote(&s);
    open_prs(&s, &[mine(167, (&remote.head, BRANCH, "main"), "clean")]);
    send(&s, vec![picture(&remote.head, json!({}))]);
    assert_eq!(state(&s), "fixing");
    assert_eq!(s.prw(&["switch", "orders#167", "auto_push", "off"]).code, 0);
    stage(&s, "fix.txt", "the fix\n");
    let run = s.prw(&["fixes-staged", "orders", "167"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(state(&s), "staged");

    // main moved: the fixes are staged, so the push comes first and no rebase starts
    remote.main_moves(&s, "c.txt", "from main\n");
    open_prs(&s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
    check(&s);
    assert_eq!(state(&s), "staged");
    assert_eq!(remote.branch_head(&s), remote.head);
    let server = Server::start(&s, &[]);
    let now = server.api(
        "POST",
        "/api/action",
        &json!({"action": "rebase-now", "prs": ["orders#167"]}),
    );
    assert_eq!(now.code, 400, "{}", now.body);
    assert!(now.json()["message"].as_str().unwrap().contains("staged"));
    server.stop();

    // Auto-push on: the push goes first (one commit with the fix), then the rebase of that push onto main
    assert_eq!(s.prw(&["switch", "orders#167", "auto_push", "on"]).code, 0);
    check(&s);
    assert_eq!(remote.commits_over(&s, "main", BRANCH), 1);
    assert_eq!(remote.file(&s, "fix.txt"), "the fix");
    assert_eq!(remote.file(&s, "c.txt"), "from main");
    assert_eq!(state(&s), "in_review");
}

/// Main and the PR's branch both add b.txt: a conflict GitHub reports.
pub(crate) fn conflicting(w: &World) -> Remote {
    let remote = remote(&w.s);
    remote.main_moves(&w.s, "b.txt", "main's version\n");
    open_prs(
        &w.s,
        &[mine(167, (&remote.head, BRANCH, "main"), "conflict")],
    );
    remote
}

#[test]
fn a_conflict_starts_the_conflict_session_and_its_words_finish_the_rebase() {
    let w = World::new(ON);
    let remote = conflicting(&w);
    check(&w.s);
    assert_eq!(state(&w.s), "conflicts_with_main");
    let session = w.session(CONFLICT_SESSION).expect("the conflict session");
    assert_eq!(session["pr"], "orders#167");
    assert!(rebasing(&w.s), "the rebase stopped in the PR's worktree");
    assert_eq!(remote.branch_head(&w.s), remote.head);
    let again = w.s.prw(&["check", "--once"]);
    assert_eq!(again.code, 0, "{}", again.err);
    assert_eq!(w.sessions().len(), 1, "one conflict session, not two");

    // a file still in conflict: it says which, and the PR stays as it is
    let early = w.s.prw(&["conflicts-solved", "orders", "167"]);
    assert_eq!(early.code, 0, "{}", early.err);
    assert_eq!(early.out.lines().count(), 1, "{}", early.out);
    assert!(early.out.contains("b.txt"), "{}", early.out);
    assert_eq!(state(&w.s), "conflicts_with_main");

    // solved and staged: the app continues the rebase and pushes with a lease
    let folder = checkout_dir(&w.s);
    std::fs::write(folder.join("b.txt"), "both\n").unwrap();
    git(&w.s, &folder, &["add", "b.txt"]);
    let run = w.s.prw(&["conflicts-solved", "orders", "167"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(run.out.lines().count(), 1, "{}", run.out);
    assert_eq!(remote.commits_over(&w.s, "main", BRANCH), 1);
    assert_eq!(remote.file(&w.s, "b.txt"), "both");
    assert_eq!(state(&w.s), "in_review");
    assert!(!rebasing(&w.s));
    let late = w.s.prw(&["conflicts-solved", "orders", "167"]);
    refused(&late);
}

/// The kept `rebase-start` note of orders#167, none once its rebase is over.
fn rebase_start(s: &Sandbox) -> Option<String> {
    let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
    db.query_row(
        "SELECT value FROM serve WHERE name = 'note:rebase-start:orders#167'",
        [],
        |row| row.get(0),
    )
    .ok()
}

/// orders#167's conflict solved by its session and pushed by PR Watch: the remote and the pushed head.
fn solved_and_pushed(w: &World) -> (Remote, String) {
    let remote = conflicting(w);
    check(&w.s);
    assert!(rebasing(&w.s));
    let folder = checkout_dir(&w.s);
    std::fs::write(folder.join("b.txt"), "both\n").unwrap();
    git(&w.s, &folder, &["add", "b.txt"]);
    let run = w.s.prw(&["conflicts-solved", "orders", "167"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let pushed = remote.branch_head(&w.s);
    assert_ne!(pushed, remote.head);
    assert_eq!(rebase_start(&w.s), None);
    (remote, pushed)
}

#[test]
fn a_picture_read_before_prw_s_own_push_moves_nothing_and_starts_no_rebase() {
    let w = World::new(ON);
    let (remote, pushed) = solved_and_pushed(&w);

    // a picture read before the push still has the head it replaced, reviewed and in conflict: it moves nothing,
    // and the check that brings it starts no rebase
    let old = picture(&remote.head, json!({"conflicts": true}));
    send(&w.s, vec![old]);
    assert_eq!(state(&w.s), "in_review");
    check(&w.s);
    assert_eq!(state(&w.s), "in_review");
    assert!(!rebasing(&w.s), "no rebase from the old head");
    assert_eq!(rebase_start(&w.s), None);
    assert_eq!(remote.branch_head(&w.s), pushed);

    // the pushed head in conflict is news
    send(&w.s, vec![picture(&pushed, json!({"conflicts": true}))]);
    assert_eq!(state(&w.s), "conflicts_with_main");
}

#[test]
fn the_old_head_long_after_prw_s_push_is_news_again() {
    let w = World::new(ON);
    let (remote, _) = solved_and_pushed(&w);
    // someone put the branch back: the PR does not wait for ever
    let old = json!({"pictures": [picture(&remote.head, json!({"conflicts": true}))]});
    let later = [("PRW_NOW", "2099-01-01")];
    let run =
        w.s.prw_with(&later, &old.to_string(), &["state", "pictures", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(state(&w.s), "conflicts_with_main");
}

#[test]
fn a_conflict_can_be_your_call() {
    let w = World::new(ON);
    let remote = conflicting(&w);
    check(&w.s);
    assert!(rebasing(&w.s));
    let run =
        w.s.prw(&["conflicts-call", "orders", "167", "Which side wins?"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(run.out.lines().count(), 1, "{}", run.out);
    assert_eq!(state(&w.s), "your_call");
    assert!(!rebasing(&w.s), "the stopped rebase is given up");
    assert_eq!(remote.branch_head(&w.s), remote.head);
}

#[test]
fn the_trial_merge_finds_a_conflict_github_has_not_seen() {
    let w = World::new(ON);
    let remote = remote(&w.s);
    open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "main"), "clean")]);
    check(&w.s);
    assert_eq!(state(&w.s), "waits_for_github");
    // prw's own clone exists once a worktree was made; main then moves and GitHub has not caught up
    let run = w.s.prw(&["checkout", "orders", "167"]);
    assert_eq!(run.code, 0, "{}", run.err);
    remote.main_moves(&w.s, "b.txt", "main's version\n");
    check(&w.s);
    assert_eq!(state(&w.s), "conflicts_with_main");
    assert!(w.session(CONFLICT_SESSION).is_some());
}

/// orders#167 behind main in Your call (Auto-rebase `config`): the call came from the two open comments.
fn behind_in_your_call(config: &str) -> (World, Remote) {
    let w = World::new(config);
    let remote = remote(&w.s);
    remote.main_moves(&w.s, "c.txt", "from main\n");
    open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
    check(&w.s);
    assert_eq!(state(&w.s), "behind_main");
    let call = w.s.prw(&[
        "state",
        "move",
        "pr",
        "orders#167",
        "your_call",
        "--by",
        "app",
    ]);
    assert_eq!(call.code, 0, "{}", call.err);
    assert_eq!(state(&w.s), "your_call");
    (w, remote)
}

pub(crate) fn rebase_now(s: &Sandbox, ask: bool) -> (u16, Value) {
    let server = Server::start(s, &[]);
    let got = server.api(
        "POST",
        "/api/action",
        &json!({"action": "rebase-now", "prs": ["orders#167"], "ask": ask}),
    );
    server.stop();
    (got.code, got.json())
}

#[test]
fn rebase_now_in_your_call_behind_main_asks_then_moves_it_and_rebases() {
    let (w, remote) = behind_in_your_call(OFF);
    let (code, asked) = rebase_now(&w.s, true);
    assert_eq!((code, &asked["ok"]), (200, &json!(true)), "{asked}");
    assert_eq!(asked["prs"][0]["key"], "orders#167");
    assert_eq!(state(&w.s), "your_call", "asking changes nothing");
    let (code, done) = rebase_now(&w.s, false);
    assert_eq!(code, 200, "{done}");
    assert_eq!(done["message"], "Rebased orders #167", "{done}");
    assert_eq!(remote.file(&w.s, "c.txt"), "from main");
    let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
    let by: String = db
        .query_row(
            "SELECT \"by\" FROM moves WHERE key = 'orders#167' AND event = 'rebase_again'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(by, "you");
    assert_eq!(
        state(&w.s),
        "in_review",
        "the table picks: the new head is read first"
    );
}

#[test]
fn rebase_now_in_your_call_level_with_main_names_the_state() {
    let (w, remote) = behind_in_your_call(OFF);
    open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "main"), "clean")]);
    send(
        &w.s,
        vec![picture(&remote.head, json!({"behind_main": false}))],
    );
    let (code, got) = rebase_now(&w.s, true);
    assert_eq!(code, 400, "{got}");
    assert!(
        got["message"].as_str().unwrap().contains("Your call"),
        "{got}"
    );
    assert_eq!(state(&w.s), "your_call");
}

#[test]
fn rebase_now_in_fixing_behind_main_says_the_card_is_fixing_never_not_behind() {
    let s = Sandbox::new(PRW);
    s.config(OFF);
    let remote = remote(&s);
    open_prs(&s, &[mine(167, (&remote.head, BRANCH, "main"), "clean")]);
    send(&s, vec![picture(&remote.head, json!({}))]);
    assert_eq!(state(&s), "fixing");
    remote.main_moves(&s, "c.txt", "from main\n");
    open_prs(&s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
    send(
        &s,
        vec![picture(&remote.head, json!({"behind_main": true}))],
    );
    assert_eq!(state(&s), "fixing");
    let (code, got) = rebase_now(&s, true);
    assert_eq!(code, 400, "{got}");
    let message = got["message"].as_str().unwrap();
    assert!(message.contains("so no rebase can start now"), "{message}");
    assert!(!message.contains("not behind main"), "{message}");
}

#[test]
fn auto_rebase_leaves_a_pr_in_your_call_alone() {
    let (w, remote) = behind_in_your_call(OFF);
    w.s.config(ON);
    check(&w.s);
    assert_eq!(state(&w.s), "your_call");
    assert_eq!(remote.branch_head(&w.s), remote.head);
}

pub(crate) const SOLVE_OFF: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "solve_conflicts": {"on": false}}"#;

/// orders#167 is in Behind main, and main has moved again since that check: it now clashes on b.txt. No session runs.
pub(crate) fn clashing_and_behind(config: &str) -> (World, Remote) {
    let w = World::new(config);
    let remote = remote(&w.s);
    remote.main_moves(&w.s, "c.txt", "from main\n");
    open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
    check(&w.s);
    assert_eq!(state(&w.s), "behind_main");
    remote.main_moves(&w.s, "b.txt", "main's version\n");
    assert!(w.sessions().is_empty());
    (w, remote)
}

/// A rebase stopped by hand in the PR's folder: b.txt in clash, and a file staged as a rebase stages its own.
pub(crate) fn stop_a_rebase(w: &World) -> PathBuf {
    let run = w.s.prw(&["checkout", "orders", "167"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let folder = checkout_dir(&w.s);
    let main = "+refs/heads/main:refs/remotes/origin/main";
    git(&w.s, &folder, &["fetch", "-q", "origin", main]);
    let stopped = std::process::Command::new("git")
        .args(["rebase", "-q", "refs/remotes/origin/main"])
        .current_dir(&folder)
        .env("HOME", w.s.home())
        .output()
        .unwrap();
    assert!(!stopped.status.success(), "the rebase stops on b.txt");
    std::fs::write(folder.join("staged.txt"), "staged by the rebase\n").unwrap();
    git(&w.s, &folder, &["add", "staged.txt"]);
    assert!(rebasing(&w.s));
    folder
}

#[test]
fn a_rebase_stopped_in_the_folder_is_run_again_by_the_press_never_read_as_unsaved_changes() {
    let (w, remote) = clashing_and_behind(OFF);
    let folder = stop_a_rebase(&w);

    let (code, done) = rebase_now(&w.s, false);
    assert_eq!(code, 200, "{done}");
    let message = done["message"].as_str().unwrap();
    assert!(!message.contains("Unsaved changes"), "{message}");
    let pr = kept(&w.s, "orders#167");
    assert_eq!(pr["state"], "conflicts_with_main", "{pr}");
    assert!(
        !pr["why"].as_str().unwrap_or_default().contains("Unsaved"),
        "{pr}"
    );
    assert!(rebasing(&w.s), "the new rebase stopped for the session");
    assert!(
        !folder.join("staged.txt").exists(),
        "the old one was given up"
    );
    assert_eq!(remote.branch_head(&w.s), remote.head);
}

#[test]
fn a_press_that_meets_a_clash_starts_the_conflict_session_though_solve_conflicts_is_off() {
    let (w, remote) = clashing_and_behind(SOLVE_OFF);
    let (code, done) = rebase_now(&w.s, false);
    assert_eq!((code, &done["ok"]), (200, &json!(true)), "{done}");
    assert_eq!(
        done["message"],
        format!("orders #167: the conflict session {CONFLICT_SESSION} started"),
        "{done}"
    );
    assert_eq!(state(&w.s), "conflicts_with_main");
    let session = w.session(CONFLICT_SESSION).expect("the conflict session");
    assert_eq!(session["pr"], "orders#167");
    assert!(rebasing(&w.s));
    assert_eq!(remote.branch_head(&w.s), remote.head);
}

#[test]
fn a_pr_built_on_a_fix_push_is_moved_onto_its_new_head_from_the_old_one() {
    let s = Sandbox::new(PRW);
    s.config(ON);
    let remote = remote(&s);
    let stack = remote.stacked(&s);
    open_prs(
        &s,
        &[
            mine(167, (&remote.head, BRANCH, "main"), "clean"),
            mine(168, (&stack, STACK, BRANCH), "clean"),
        ],
    );
    send(&s, vec![picture(&remote.head, json!({}))]);
    assert_eq!(state(&s), "fixing");
    // the fix rewrites a line the PR's own commit added: replaying the old commit would clash
    stage(&s, "b.txt", "the fixed thing\n");
    let run = s.prw(&["fixes-staged", "orders", "167"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let pushed = remote.branch_head(&s);
    assert_ne!(pushed, remote.head, "the fix push amended the head");

    // the next check: 168 still holds the old head under it, GitHub calls it behind
    open_prs(
        &s,
        &[
            mine(167, (&pushed, BRANCH, "main"), "clean"),
            mine(168, (&stack, STACK, BRANCH), "behind"),
        ],
    );
    check(&s);
    assert_eq!(remote.commits_over(&s, BRANCH, STACK), 1);
    assert_eq!(remote.file_of(&s, STACK, "d.txt"), "the other thing");
    assert_eq!(remote.file_of(&s, STACK, "b.txt"), "the fixed thing");
    assert_eq!(kept(&s, "orders#168")["state"], "in_review");
}
