//! The act of a rebase's force push, on its own: `prw` run as a program with real git on a temp bare remote. After main
//! moves, the rebased branch is pushed with a lease on the head prw read, and so is a solved conflict's continued
//! rebase; a teammate's push after prw read the head refuses it, leaves the remote as it was and does not mark the PR
//! rebased.
use crate::common;

use common::ghworld::{mine, open_prs};
use common::gitworld::{git, kept, remote, BRANCH, STACK};
use common::{World, PRW};
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_rebase": {"on": true}}"#;

fn refs(s: &Sandbox, dir: &std::path::Path) -> String {
    git(
        s,
        dir,
        &["for-each-ref", "--format=%(refname) %(objectname)"],
    )
}

fn check(s: &Sandbox) {
    let run = s.prw(&["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
}

fn actions(s: &Sandbox) -> String {
    std::fs::read_to_string(s.state().join("logs").join("actions.log")).unwrap_or_default()
}

#[test]
fn a_rebase_is_pushed_with_a_lease_on_the_head_its_owner_read() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let remote = remote(&s);
    let main = remote.main_moves(&s, "c.txt", "from main\n");
    open_prs(&s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
    let before = refs(&s, &remote.dir);

    check(&s);

    // only the PR's branch moved: one commit over main, which is as it was
    assert_ne!(remote.branch_head(&s), remote.head);
    assert_eq!(remote.commits_over(&s, "main", BRANCH), 1);
    assert_eq!(remote.head_of(&s, "main"), main);
    let after = refs(&s, &remote.dir);
    let moved: Vec<&str> = before
        .lines()
        .filter(|line| !after.contains(line))
        .collect();
    assert_eq!(moved.len(), 1, "{moved:?}");
    assert!(moved[0].contains(BRANCH), "{moved:?}");
    assert_eq!(kept(&s, "orders#167")["state"], "in_review");
}

#[test]
fn a_teammates_push_after_prw_read_the_head_refuses_the_rebase() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let remote = remote(&s);
    remote.main_moves(&s, "c.txt", "from main\n");
    open_prs(&s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
    let theirs = remote.teammate_pushes(&s);
    let before = refs(&s, &remote.dir);

    check(&s);

    assert_eq!(
        remote.branch_head(&s),
        theirs,
        "the teammate's commit is still the head"
    );
    assert_eq!(refs(&s, &remote.dir), before, "nothing else was pushed");
    assert_eq!(kept(&s, "orders#167")["state"], "in_review");
    let log = actions(&s);
    assert!(log.contains("orders#167: rebase lease lost"), "{log}");
    assert!(!log.contains("orders#167: rebased"), "{log}");
}

/// Main and the PR's branch both add b.txt, and the conflict session's words solve it in the worktree.
fn solved(w: &World) -> (common::gitworld::Remote, std::path::PathBuf) {
    let remote = remote(&w.s);
    remote.main_moves(&w.s, "b.txt", "main's version\n");
    open_prs(
        &w.s,
        &[mine(167, (&remote.head, BRANCH, "main"), "conflict")],
    );
    check(&w.s);
    assert_eq!(kept(&w.s, "orders#167")["state"], "conflicts_with_main");
    let folder = w.s.state().join("checkouts").join("orders-167");
    std::fs::write(folder.join("b.txt"), "both\n").unwrap();
    git(&w.s, &folder, &["add", "b.txt"]);
    (remote, folder)
}

#[test]
fn a_solved_conflicts_continued_rebase_is_pushed_with_a_lease() {
    let w = World::new(CONFIG);
    let (remote, _) = solved(&w);
    let run = w.s.prw(&["conflicts-solved", "orders", "167"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_ne!(remote.branch_head(&w.s), remote.head);
    assert_eq!(remote.commits_over(&w.s, "main", BRANCH), 1);
    assert_eq!(remote.file(&w.s, "b.txt"), "both");
    assert_eq!(kept(&w.s, "orders#167")["state"], "in_review");
}

#[test]
fn a_teammates_push_after_prw_read_the_head_refuses_the_solved_conflict() {
    let w = World::new(CONFIG);
    let (remote, _) = solved(&w);
    let theirs = remote.teammate_pushes(&w.s);
    let before = refs(&w.s, &remote.dir);

    let run = w.s.prw(&["conflicts-solved", "orders", "167"]);
    assert_eq!(run.code, 0, "{}", run.err);

    assert_eq!(remote.branch_head(&w.s), theirs);
    assert_eq!(refs(&w.s, &remote.dir), before, "nothing else was pushed");
    assert_eq!(kept(&w.s, "orders#167")["state"], "in_review");
    let log = actions(&w.s);
    assert!(log.contains("orders#167: conflict lease lost"), "{log}");
    assert!(!log.contains("orders#167: solved"), "{log}");
}

/// The conflict session works for minutes. The check refreshes the PR's picture meanwhile, so the head it reads is
/// not the head the rebase started from.
fn refreshed(w: &World, (head, base): (&str, &str)) {
    open_prs(&w.s, &[mine(167, (head, BRANCH, base), "conflict")]);
    check(&w.s);
    assert_eq!(kept(&w.s, "orders#167")["state"], "conflicts_with_main");
}

#[test]
fn a_push_to_the_branch_while_the_conflict_was_solved_is_not_overwritten() {
    let w = World::new(CONFIG);
    let (remote, _) = solved(&w);
    let theirs = remote.teammate_pushes(&w.s);
    refreshed(&w, (&theirs, "main"));
    let before = refs(&w.s, &remote.dir);

    let run = w.s.prw(&["conflicts-solved", "orders", "167"]);
    assert_eq!(run.code, 0, "{}", run.err);

    assert_eq!(
        remote.branch_head(&w.s),
        theirs,
        "their commit is still the head"
    );
    assert_eq!(refs(&w.s, &remote.dir), before, "nothing was pushed");
    assert_eq!(kept(&w.s, "orders#167")["state"], "in_review");
    assert!(actions(&w.s).contains("orders#167: conflict lease lost"));
}

#[test]
fn a_conflict_solved_after_main_moved_pushes_nothing() {
    let w = World::new(CONFIG);
    let (remote, _) = solved(&w);
    remote.main_moves(&w.s, "c.txt", "from main again\n");
    refreshed(&w, (&remote.head, "main"));
    let before = refs(&w.s, &remote.dir);

    let run = w.s.prw(&["conflicts-solved", "orders", "167"]);
    assert_eq!(run.code, 0, "{}", run.err);

    assert_eq!(refs(&w.s, &remote.dir), before, "nothing was pushed");
    assert!(run.out.contains("the base moved"), "{}", run.out);
    assert_eq!(kept(&w.s, "orders#167")["state"], "in_review");
    let log = actions(&w.s);
    assert!(
        log.contains("the base moved while the conflict was solved"),
        "{log}"
    );
    assert!(!log.contains("orders#167: solved"), "{log}");
}

#[test]
fn a_conflict_job_kept_before_the_start_head_was_kept_pushes_nothing() {
    let w = World::new(CONFIG);
    let (remote, _) = solved(&w);
    let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
    let gone = db
        .execute(
            "DELETE FROM serve WHERE name = 'note:rebase-start:orders#167'",
            [],
        )
        .unwrap();
    assert_eq!(gone, 1, "the start head was kept with the job");
    let before = refs(&w.s, &remote.dir);

    let run = w.s.prw(&["conflicts-solved", "orders", "167"]);
    assert_eq!(run.code, 0, "{}", run.err);

    assert_eq!(refs(&w.s, &remote.dir), before, "nothing was pushed");
    assert!(run.out.contains("start head"), "{}", run.out);
    assert_eq!(kept(&w.s, "orders#167")["state"], "in_review");
}

#[test]
fn a_conflict_solved_after_the_pr_below_moved_pushes_nothing() {
    let w = World::new(CONFIG);
    let remote = remote(&w.s);
    let stack = remote.stacked(&w.s);
    remote.main_moves(&w.s, "d.txt", "main's version\n");
    let prs = |below: &str, merge: &str| {
        open_prs(
            &w.s,
            &[
                mine(167, (below, BRANCH, "main"), "behind"),
                mine(168, (&stack, STACK, BRANCH), merge),
            ],
        )
    };
    prs(&remote.head, "conflict");
    check(&w.s);
    assert_eq!(kept(&w.s, "orders#168")["state"], "conflicts_with_main");
    let folder = w.s.state().join("checkouts").join("orders-168");
    std::fs::write(folder.join("d.txt"), "both\n").unwrap();
    git(&w.s, &folder, &["add", "d.txt"]);

    // the maintainer pushes the PR below while the conflict is being solved
    let mate = &remote.teammate;
    git(&w.s, mate, &["fetch", "-q", "origin"]);
    git(
        &w.s,
        mate,
        &["reset", "-q", "--hard", &format!("origin/{BRANCH}")],
    );
    let below = remote.teammate_pushes(&w.s);
    prs(&below, "conflict");
    let before = refs(&w.s, &remote.dir);

    let run = w.s.prw(&["conflicts-solved", "orders", "168"]);
    assert_eq!(run.code, 0, "{}", run.err);

    assert_eq!(refs(&w.s, &remote.dir), before, "nothing was pushed");
    assert_eq!(remote.head_of(&w.s, STACK), stack);
    assert!(run.out.contains("the base moved"), "{}", run.out);
}
