//! PR Watch's own fix session in a PR's folder never stops PR Watch's rebase or its conflict session, while a session
//! of yours there still does. A rebase stopped in the folder is Conflicts with main, whatever a merge of the tips
//! says. A refused press names who holds the PR, and a rebase refused at two checks in a row is in Health. `prw` as
//! a program with real git on a temp remote, the fake gh and the fake claude.
use crate::common;
use crate::pr_rebase::{
    check, checkout_dir, clashing_and_behind, conflicting, rebase_now, rebasing, state,
    stop_a_rebase, CONFLICT_SESSION, OFF, ON, SOLVE_OFF,
};

use common::ghworld::{mine, open_prs};
use common::gitworld::{git, BRANCH};
use common::server::Server;
use common::World;
use serde_json::{json, Value};
use std::path::Path;

fn actions(w: &World) -> String {
    std::fs::read_to_string(w.s.state().join("logs").join("actions.log")).unwrap_or_default()
}

/// PR Watch's own fix session of orders#167, live in `folder`: its id.
fn fix_session_in(w: &World, folder: &Path) -> String {
    let at = folder.to_str().unwrap();
    let fix = w.start(
        "fix167",
        "fix",
        &[
            "--repo", "orders", "--pr", "167", "--ticket", "ORD-5", "--folder", at,
        ],
    );
    fix["id"].as_str().unwrap().to_string()
}

/// A session of yours, live in `folder`: a row of kind mine, as PR Watch keeps one.
pub(crate) fn session_of_yours_in(w: &World, folder: &Path) {
    let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    // a start an hour ahead: the row stays live however long the test takes
    let began = now + 3600;
    db.execute(
        "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, began, folder)
         VALUES ('by-hand', 'mine', '', '', '', '', '', ?1, 'starting', ?2, ?3)",
        rusqlite::params![now, began, folder.to_str().unwrap()],
    )
    .unwrap();
}

/// The rows of the card of orders#167 that say what is missing, as `GET /api/status` gives them.
fn missing(s: &testkit::Sandbox) -> Vec<Value> {
    let server = Server::start(s, &[]);
    let status = server.api("GET", "/api/status", &json!({})).json();
    server.stop();
    let card = status["myPrs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|card| card["number"] == 167)
        .unwrap_or_else(|| panic!("no card 167 in {status:#}"));
    card["ready"]["missing"].as_array().unwrap().clone()
}

fn of_kind<'a>(rows: &'a [Value], kind: &str) -> Option<&'a Value> {
    rows.iter().find(|row| row["kind"] == kind)
}

#[test]
fn the_apps_own_idle_fix_session_never_blocks_the_rebase_and_a_clash_ends_pushed() {
    let (w, remote) = clashing_and_behind(OFF);
    let folder = stop_a_rebase(&w);
    // only the rebase's own files are in the folder: nothing of the session's to keep
    git(&w.s, &folder, &["rm", "-q", "-f", "staged.txt"]);
    let fix = fix_session_in(&w, &folder);
    assert_eq!(w.event("fix167", &fix, "idle", "").code, 0);
    w.s.config(ON);

    check(&w.s);
    assert_eq!(state(&w.s), "conflicts_with_main", "{}", actions(&w));
    check(&w.s);
    assert!(
        w.session(CONFLICT_SESSION).is_some(),
        "the conflict session runs: {}",
        actions(&w)
    );
    assert_eq!(w.state_of(&fix), "ended", "the fix session was closed");
    assert!(
        !actions(&w).contains("its owner is working there"),
        "{}",
        actions(&w)
    );

    let folder = checkout_dir(&w.s);
    std::fs::write(folder.join("b.txt"), "both\n").unwrap();
    git(&w.s, &folder, &["add", "b.txt"]);
    let run = w.s.prw(&["conflicts-solved", "orders", "167"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(
        remote.commits_over(&w.s, "main", BRANCH),
        1,
        "{} {}",
        run.out,
        actions(&w)
    );
    assert_eq!(remote.file(&w.s, "b.txt"), "both");
    assert_eq!(state(&w.s), "in_review");
    assert!(!rebasing(&w.s));
}

/// orders#167 behind main with Auto-rebase on, a rebase stopped in its folder and a session of yours live there.
fn yours_in_the_folder() -> (World, common::gitworld::Remote) {
    let (w, remote) = clashing_and_behind(OFF);
    let folder = stop_a_rebase(&w);
    session_of_yours_in(&w, &folder);
    w.s.config(ON);
    (w, remote)
}

#[test]
fn a_session_of_yours_in_the_folder_still_stops_the_rebase() {
    let (w, remote) = yours_in_the_folder();
    check(&w.s);
    assert_eq!(state(&w.s), "behind_main", "{}", actions(&w));
    assert!(rebasing(&w.s), "the stopped rebase is left as it is");
    assert_eq!(remote.branch_head(&w.s), remote.head);
    assert!(
        actions(&w).contains("its owner is working there"),
        "{}",
        actions(&w)
    );
}

#[test]
fn a_rebase_refused_at_two_checks_in_a_row_is_in_health() {
    let (w, _) = yours_in_the_folder();
    let refused = |w: &World| -> Option<Value> {
        let health = w.s.prw(&["health", "--json"]).json();
        let found = health["problems"].as_array().unwrap().iter();
        found
            .clone()
            .find(|problem| problem["id"] == "refused:orders#167")
            .cloned()
    };
    check(&w.s);
    assert_eq!(refused(&w), None, "one refusal is not listed yet");
    check(&w.s);
    let listed = refused(&w).unwrap_or_else(|| panic!("not in Health: {}", actions(&w)));
    let text = listed["text"].as_str().unwrap();
    assert!(text.contains("orders #167"), "{text}");
    assert!(text.contains("its owner is working there"), "{text}");
}

#[test]
fn a_stopped_rebase_keeps_the_pr_in_conflicts_with_main_when_main_moves() {
    let w = World::new(ON);
    let remote = conflicting(&w);
    check(&w.s);
    assert_eq!(state(&w.s), "conflicts_with_main");
    assert!(rebasing(&w.s));

    // main takes the PR's own words: a merge of the two tips is clean now, and the rebase is still stopped
    remote.main_moves(&w.s, "b.txt", "the thing\n");
    open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
    check(&w.s);
    assert_eq!(state(&w.s), "conflicts_with_main", "{}", actions(&w));
    let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
    let moved: i64 = db
        .query_row(
            "SELECT count(*) FROM moves WHERE key = 'orders#167' AND event = 'main_moved'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(moved, 0, "no move to Behind main");

    let rows = missing(&w.s);
    let row = of_kind(&rows, "conflict").unwrap_or_else(|| panic!("no conflict row in {rows:?}"));
    assert!(of_kind(&rows, "behind").is_none(), "{rows:?}");
    assert!(row["act"].is_null(), "no Rebase now on it: {row}");
}

#[test]
fn a_press_refused_in_conflicts_with_main_names_who_holds_the_pr() {
    let (w, _) = clashing_and_behind(SOLVE_OFF);
    let moved = w.s.prw(&[
        "state",
        "move",
        "pr",
        "orders#167",
        "conflicts",
        "--by",
        "app",
    ]);
    assert_eq!(moved.code, 0, "{}", moved.err);
    assert_eq!(state(&w.s), "conflicts_with_main");
    let folder = stop_a_rebase(&w);
    // the check reads the stopped rebase into the picture; with Solve conflicts off it starts nothing
    check(&w.s);
    assert_eq!(state(&w.s), "conflicts_with_main");

    let refusal = "orders #167: its card is Conflicts with main, so no rebase can start now: ";
    let (code, got) = rebase_now(&w.s, false);
    assert_eq!(code, 400, "{got}");
    assert_eq!(
        got["message"],
        format!("{refusal}no conflict session runs, Solve starts one"),
    );
    let rows = missing(&w.s);
    let row = of_kind(&rows, "conflict").unwrap_or_else(|| panic!("no conflict row in {rows:?}"));
    assert!(row["act"].is_null(), "no Rebase now on it: {row}");

    let fix = fix_session_in(&w, &folder);
    let (code, got) = rebase_now(&w.s, false);
    assert_eq!(code, 400, "{got}");
    assert_eq!(got["message"], format!("{refusal}{fix} holds it"));
}

#[test]
fn a_file_the_fix_session_staged_outside_the_clash_keeps_the_stopped_rebase() {
    let (w, remote) = clashing_and_behind(OFF);
    // staged.txt is no file of the commit the rebase replays: it is the session's own work
    let folder = stop_a_rebase(&w);
    let fix = fix_session_in(&w, &folder);
    assert_eq!(w.event("fix167", &fix, "idle", "").code, 0);
    w.s.config(ON);

    check(&w.s);
    check(&w.s);
    assert!(rebasing(&w.s), "the rebase is not given up");
    assert_eq!(
        git(
            &w.s,
            &folder,
            &["diff", "--cached", "--name-only", "--diff-filter=A"]
        ),
        "staged.txt",
        "the staged file is kept"
    );
    assert_ne!(w.state_of(&fix), "ended", "the fix session is not closed");
    assert!(w.session(CONFLICT_SESSION).is_none());
    assert_eq!(remote.branch_head(&w.s), remote.head);
    assert!(
        actions(&w).contains("its owner is working there"),
        "{}",
        actions(&w)
    );
}

#[test]
fn a_stopped_rebase_of_an_older_head_does_not_keep_the_pr_in_conflicts_with_main() {
    let w = World::new(ON);
    let remote = conflicting(&w);
    check(&w.s);
    assert_eq!(state(&w.s), "conflicts_with_main");
    assert!(rebasing(&w.s));

    // main takes the PR's own words and a teammate pushes: the stopped rebase is of the head before that push
    remote.main_moves(&w.s, "b.txt", "the thing\n");
    let theirs = remote.teammate_pushes(&w.s);
    open_prs(&w.s, &[mine(167, (&theirs, BRANCH, "main"), "behind")]);
    check(&w.s);
    assert_ne!(state(&w.s), "conflicts_with_main", "{}", actions(&w));
}

#[test]
fn a_hold_of_yours_takes_a_refused_rebase_off_health() {
    let (w, _) = yours_in_the_folder();
    check(&w.s);
    check(&w.s);
    let listed = |w: &World| {
        let health = w.s.prw(&["health", "--json"]).json();
        let found = health["problems"].as_array().unwrap().clone();
        found
            .iter()
            .any(|problem| problem["id"] == "refused:orders#167")
    };
    assert!(listed(&w), "{}", actions(&w));
    let claim = w.s.prw(&["claim-ticket", "ORD-5"]);
    assert_eq!(claim.code, 0, "{}", claim.err);
    check(&w.s);
    assert!(actions(&w).contains("left alone"), "{}", actions(&w));
    assert!(!listed(&w), "your hold is not PR Watch's refusal");
}

/// Whether the kept picture of orders#167 says it clashes with main.
fn clash_in_the_picture(w: &World) -> bool {
    let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
    let facts: String = db
        .query_row(
            "SELECT facts FROM pictures WHERE tbl = 'pr' AND key = 'orders#167'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    serde_json::from_str::<Value>(&facts).unwrap()["conflicts"] == true
}

#[test]
fn a_rebase_that_still_runs_in_the_folder_is_no_clash_to_a_check() {
    let (w, remote) = clashing_and_behind(OFF);
    stop_a_rebase(&w);
    // main takes the PR's own words: a merge of the two tips is clean, only the folder's rebase says clash
    remote.main_moves(&w.s, "b.txt", "the thing\n");

    // a rebase holds its turn while it runs: a check that comes meanwhile reads no clash from its folder
    let turn = std::fs::File::create(w.s.state().join("rebase.lock")).unwrap();
    turn.lock().unwrap();
    check(&w.s);
    assert!(!clash_in_the_picture(&w), "{}", actions(&w));

    // the turn is free and the rebase is still in the folder: it stopped
    drop(turn);
    check(&w.s);
    assert!(clash_in_the_picture(&w), "{}", actions(&w));
}
