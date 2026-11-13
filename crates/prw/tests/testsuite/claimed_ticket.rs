//! A PR of a claimed ticket gets no Auto-rebase, conflict, fix or check session: your own session is on it. So does a
//! PR whose ticket a session you opened yourself is on (named for it, or on the PR's branch), while it runs. A PR
//! whose ticket is not claimed, or whose claim was let go, or whose session ended, gets them as before.
use crate::common;

use common::ghworld::{mine, open_prs};
use common::gitworld::{kept, remote, BRANCH};
use common::World;
use serde_json::json;
use std::path::{Path, PathBuf};
use testkit::Sandbox;

use crate::fix::pr_fix::{github, prw, FIX, T0, T10, T20};
use crate::merge::pr_merge::{red, CONFIG as MERGE};
use crate::rebase::pr_rebase::{conflicting, CONFLICT_SESSION, ON};

fn check(w: &World) {
    let run = w.s.prw(&["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
}

fn ctl(s: &Sandbox, word: &str) {
    let run = s.prw(&[word, "ORD-5"]);
    assert_eq!(run.code, 0, "{}", run.err);
}

pub(crate) fn actions(s: &Sandbox) -> String {
    std::fs::read_to_string(s.state().join("logs").join("actions.log")).unwrap_or_default()
}

#[test]
fn a_claimed_ticket_gets_no_rebase_until_it_is_let_go() {
    let w = World::new(ON);
    let remote = remote(&w.s);
    remote.main_moves(&w.s, "c.txt", "from main\n");
    open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
    ctl(&w.s, "claim-ticket");
    check(&w);
    assert_eq!(remote.branch_head(&w.s), remote.head, "nothing was pushed");
    assert_eq!(kept(&w.s, "orders#167")["state"], "behind_main");
    let log = actions(&w.s);
    assert!(
        log.contains("orders#167: left alone: ORD-5 is claimed"),
        "{log}"
    );
    ctl(&w.s, "unclaim-ticket");
    check(&w);
    assert_ne!(remote.branch_head(&w.s), remote.head, "rebased and pushed");
}

#[test]
fn a_claimed_ticket_gets_no_conflict_session_until_it_is_let_go() {
    let w = World::new(ON);
    conflicting(&w);
    ctl(&w.s, "claim-ticket");
    check(&w);
    assert_eq!(kept(&w.s, "orders#167")["state"], "conflicts_with_main");
    assert!(w.sessions().is_empty(), "{:?}", w.sessions());
    assert!(actions(&w.s).contains("left alone: ORD-5 is claimed"));
    ctl(&w.s, "unclaim-ticket");
    check(&w);
    assert!(w.session(CONFLICT_SESSION).is_some(), "it starts again");
}

#[test]
fn a_claimed_ticket_gets_no_check_session_until_it_is_let_go() {
    let w = World::new(MERGE);
    let remote = remote(&w.s);
    let main = common::ghworld::main_checks("success");
    ctl(&w.s, "claim-ticket");
    red(&w, &remote, vec![main.clone()]);
    check(&w); // the red check runs again
    check(&w);
    assert_eq!(kept(&w.s, "orders#167")["state"], "check_failing");
    assert!(w.sessions().is_empty(), "{:?}", w.sessions());
    assert!(actions(&w.s).contains("left alone: ORD-5 is claimed"));
    ctl(&w.s, "unclaim-ticket");
    check(&w);
    assert!(w.session("ORD-5-orders-167-check").is_some());
}

#[test]
fn a_claimed_ticket_gets_no_fix_session_until_it_is_let_go() {
    let w = World::new(crate::fix::pr_fix::CONFIG);
    common::auto_on(&w.s, "orders#167");
    let remote = remote(&w.s);
    github(&w, &remote, json!({}));
    let run = prw(&w, T0, &["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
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
    assert_eq!(prw(&w, T0, &item).code, 0);
    ctl(&w.s, "claim-ticket");
    prw(&w, T10, &["check", "--once"]);
    assert!(w.sessions().is_empty(), "{:?}", w.sessions());
    assert_eq!(kept(&w.s, "orders#167")["state"], "your_call");
    assert_eq!(prw(&w, T10, &["unclaim-ticket", "ORD-5"]).code, 0);
    assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
    prw(&w, T20, &["check", "--once"]);
    assert!(w.session(FIX).is_some(), "it starts again");
}

/// A session of yours that runs (this test's own process) in `folder`, as Claude Code lists it. Removing the file is the
/// session ending.
pub(crate) fn yours(w: &World, name: &str, folder: &Path) -> PathBuf {
    let listed = w.s.home().join(".claude/sessions");
    std::fs::create_dir_all(&listed).unwrap();
    let file = listed.join(format!("{}.json", std::process::id()));
    let one = json!({"pid": std::process::id(), "sessionId": "mine-1", "name": name, "cwd": folder, "status": "idle",
        "startedAt": 1_793_000_000_000u64, "updatedAt": 1_793_000_100_000u64});
    std::fs::write(&file, one.to_string()).unwrap();
    file
}

/// A clone of the watched repo on `branch`, as a folder of yours is.
pub(crate) fn clone_on(w: &World, branch: &str) -> PathBuf {
    let folder = w.folder("mine-orders");
    let git = |args: &[&str]| {
        let run = std::process::Command::new("git")
            .arg("-C")
            .arg(&folder)
            .args(args)
            .output()
            .unwrap();
        assert!(
            run.status.success(),
            "{}",
            String::from_utf8_lossy(&run.stderr)
        );
    };
    git(&["init", "-q", "-b", branch]);
    // no ".git": the world turns that address into its own remote, and the folder would name another repo
    git(&["remote", "add", "origin", "https://github.com/acme/orders"]);
    folder
}

#[test]
fn a_session_of_yours_named_for_the_ticket_holds_the_rebase_until_it_ends() {
    let w = World::new(ON);
    let remote = remote(&w.s);
    remote.main_moves(&w.s, "c.txt", "from main\n");
    open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
    let session = yours(&w, "ORD-5 void flag", &w.folder("elsewhere"));
    check(&w);
    assert_eq!(remote.branch_head(&w.s), remote.head, "nothing was pushed");
    assert_eq!(kept(&w.s, "orders#167")["state"], "behind_main");
    let log = actions(&w.s);
    assert!(
        log.contains("orders#167: left alone: ORD-5 is held by your session ORD-5 void flag"),
        "{log}"
    );
    std::fs::remove_file(session).unwrap();
    check(&w);
    assert_ne!(remote.branch_head(&w.s), remote.head, "rebased and pushed");
}

#[test]
fn a_pr_rebased_by_hand_leaves_behind_main_while_your_session_holds_it() {
    let w = World::new(ON);
    let remote = remote(&w.s);
    remote.main_moves(&w.s, "c.txt", "from main\n");
    open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
    yours(&w, "ORD-5 void flag", &w.folder("elsewhere"));
    check(&w);
    assert_eq!(kept(&w.s, "orders#167")["state"], "behind_main");
    // your session rebased it: the branch has main under it; the job never ran and never ends
    let level = remote.updated_by_hand(&w.s);
    open_prs(&w.s, &[mine(167, (&level, BRANCH, "main"), "clean")]);
    check(&w);
    assert_ne!(kept(&w.s, "orders#167")["state"], "behind_main");
    assert_eq!(remote.branch_head(&w.s), level, "prw pushed nothing");
}

#[test]
fn a_pr_solved_by_hand_leaves_conflicts_with_main_while_your_session_holds_it() {
    let w = World::new(ON);
    let remote = conflicting(&w);
    yours(&w, "ORD-5 void flag", &w.folder("elsewhere"));
    check(&w);
    assert_eq!(kept(&w.s, "orders#167")["state"], "conflicts_with_main");
    let level = remote.updated_by_hand(&w.s);
    open_prs(&w.s, &[mine(167, (&level, BRANCH, "main"), "clean")]);
    check(&w);
    assert_ne!(kept(&w.s, "orders#167")["state"], "conflicts_with_main");
    assert!(
        w.session(CONFLICT_SESSION).is_none(),
        "no conflict session starts"
    );
}

#[test]
fn a_session_of_yours_on_the_prs_branch_holds_the_rebase() {
    let w = World::new(ON);
    let remote = remote(&w.s);
    remote.main_moves(&w.s, "c.txt", "from main\n");
    open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
    yours(&w, "", &clone_on(&w, BRANCH));
    check(&w);
    let log = actions(&w.s);
    assert!(
        log.contains("orders#167: left alone: ORD-5 is held by your session an unnamed session"),
        "{log}"
    );
    assert_eq!(remote.branch_head(&w.s), remote.head, "nothing was pushed");
}

/// The kept read of your tickets: ORD-5 is a subtask of a story titled "UPL-018: ...", as the ticket board reads it.
pub(crate) fn story_read(w: &World) {
    w.s.prw(&["state", "list", "pr", "--json"]); // opens the db, with its tables
    let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
    let read = json!({"rows": [{"key": "ORD-5", "parent": {"key": "ORD-1", "title": "UPL-018: Upload"}}], "family": []});
    db.execute(
        "INSERT OR REPLACE INTO serve (name, value) VALUES ('tickets-read', ?1)",
        [read.to_string()],
    )
    .unwrap();
}

#[test]
fn a_session_the_ticket_board_named_for_the_story_holds_the_rebase_until_it_ends() {
    let w = World::new(ON);
    let remote = remote(&w.s);
    remote.main_moves(&w.s, "c.txt", "from main\n");
    open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
    story_read(&w);
    let session = yours(&w, "UPL-018-orders", &w.folder("elsewhere"));
    check(&w);
    assert_eq!(remote.branch_head(&w.s), remote.head, "nothing was pushed");
    let log = actions(&w.s);
    assert!(
        log.contains("orders#167: left alone: ORD-5 is held by your session UPL-018-orders"),
        "{log}"
    );
    std::fs::remove_file(session).unwrap();
    check(&w);
    assert_ne!(remote.branch_head(&w.s), remote.head, "rebased and pushed");
}

#[test]
fn a_session_of_yours_on_another_branch_holds_nothing() {
    let w = World::new(ON);
    let remote = remote(&w.s);
    remote.main_moves(&w.s, "c.txt", "from main\n");
    open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
    yours(&w, "a scratch session", &clone_on(&w, "someone/else"));
    check(&w);
    assert_ne!(remote.branch_head(&w.s), remote.head, "rebased and pushed");
}

#[test]
fn a_session_of_yours_named_for_another_ticket_holds_nothing() {
    let w = World::new(ON);
    let remote = remote(&w.s);
    remote.main_moves(&w.s, "c.txt", "from main\n");
    open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
    yours(&w, "ORD-50 another ticket", &w.folder("elsewhere"));
    check(&w);
    assert_ne!(remote.branch_head(&w.s), remote.head, "ORD-50 is not ORD-5");
}

#[test]
fn a_session_of_yours_on_the_ticket_holds_the_conflict_session_until_it_ends() {
    let w = World::new(ON);
    conflicting(&w);
    let session = yours(&w, "ORD-5 void flag", &w.folder("elsewhere"));
    check(&w);
    assert_eq!(kept(&w.s, "orders#167")["state"], "conflicts_with_main");
    assert!(w.sessions().is_empty(), "{:?}", w.sessions());
    assert!(actions(&w.s).contains("left alone: ORD-5 is held by your session"));
    std::fs::remove_file(session).unwrap();
    check(&w);
    assert!(w.session(CONFLICT_SESSION).is_some(), "it starts again");
}

#[test]
fn a_session_of_yours_on_the_ticket_holds_the_check_session_until_it_ends() {
    let w = World::new(MERGE);
    let remote = remote(&w.s);
    let main = common::ghworld::main_checks("success");
    let session = yours(&w, "ORD-5 void flag", &w.folder("elsewhere"));
    red(&w, &remote, vec![main.clone()]);
    check(&w); // the red check runs again
    check(&w);
    assert_eq!(
        kept(&w.s, "orders#167")["state"],
        "check_failing",
        "{}",
        actions(&w.s)
    );
    assert!(w.sessions().is_empty(), "{:?}", w.sessions());
    assert!(actions(&w.s).contains("left alone: ORD-5 is held by your session"));
    std::fs::remove_file(session).unwrap();
    check(&w);
    assert!(w.session("ORD-5-orders-167-check").is_some());
}

#[test]
fn a_session_of_yours_on_the_ticket_holds_the_fix_session_until_it_ends() {
    let w = World::new(crate::fix::pr_fix::CONFIG);
    common::auto_on(&w.s, "orders#167");
    let remote = remote(&w.s);
    github(&w, &remote, json!({}));
    let run = prw(&w, T0, &["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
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
    assert_eq!(prw(&w, T0, &item).code, 0);
    let session = yours(&w, "ORD-5 void flag", &w.folder("elsewhere"));
    prw(&w, T10, &["check", "--once"]);
    assert!(w.sessions().is_empty(), "{:?}", w.sessions());
    assert!(actions(&w.s).contains("left alone: ORD-5 is held by your session"));
    std::fs::remove_file(session).unwrap();
    prw(&w, T10, &["check", "--once"]);
    assert!(w.session(FIX).is_some(), "it starts again");
}

#[test]
fn a_claim_moves_a_card_out_of_fixing_when_its_fix_session_is_gone() {
    let w = World::new(crate::fix::pr_fix::CONFIG);
    common::auto_on(&w.s, "orders#167");
    let remote = remote(&w.s);
    github(&w, &remote, json!({}));
    assert_eq!(prw(&w, T0, &["check", "--once"]).code, 0);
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
    assert_eq!(prw(&w, T0, &item).code, 0);
    assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
    ctl(&w.s, "claim-ticket");
    let card = kept(&w.s, "orders#167");
    assert_eq!(card["state"], "your_call", "{card}");
    assert!(
        card["why"].as_str().unwrap().contains("you claimed ORD-5"),
        "{card}"
    );
}
