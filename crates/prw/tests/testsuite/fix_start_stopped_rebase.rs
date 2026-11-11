//! A rebase stopped in a PR's folder is not leftover files for a session's start: the checkout gives it up, unless a
//! live session works there, and the session starts at the pushed head. A PR that sits in Your call because a fix
//! start met one leaves it at the next check, with no press. Real leftover files still wait for Keep or Set aside.
//! `prw` as a program with real git on a temp remote, the fake gh and the fake claude.
use crate::common;
use crate::fix_start_fails::{check, dirty, FIXING};
use crate::pr_fix::{github, prw, CONFIG, FIX, T0};
use crate::pr_rebase::{clashing_and_behind, rebasing, state, stop_a_rebase, OFF, ON};
use crate::rebase_own_session::session_of_yours_in;

use common::ghworld::{mine, open_prs};
use common::gitworld::{git, kept, remote, Remote, BRANCH};
use common::World;
use serde_json::json;
use std::path::{Path, PathBuf};

const UNSAVED: &str = "Unsaved changes";
/// Later than the 10 minutes a PR waits in Fixing before its fix session starts.
const T40: &str = "2026-11-02T10:40:00Z";

/// A rebase of the folder's head stopped there on b.txt, on a commit made beside it: two commits that clash.
fn stop_a_rebase_in(w: &World, folder: &Path) {
    let head = git(&w.s, folder, &["rev-parse", "HEAD"]);
    git(&w.s, folder, &["checkout", "-q", "--detach", "HEAD~1"]);
    std::fs::write(folder.join("b.txt"), "another thing\n").unwrap();
    git(&w.s, folder, &["add", "b.txt"]);
    git(&w.s, folder, &["commit", "-q", "-m", "clashes"]);
    let other = git(&w.s, folder, &["rev-parse", "HEAD"]);
    git(&w.s, folder, &["checkout", "-q", "--detach", &head]);
    let stopped = std::process::Command::new("git")
        .args(["rebase", "-q", &other])
        .current_dir(folder)
        .env("HOME", w.s.home())
        .output()
        .unwrap();
    assert!(!stopped.status.success(), "the rebase stops on b.txt");
    assert!(rebasing(&w.s));
}

/// acme-orders#167 in Fixing with Auto-fix on: its folder holds a rebase stopped from the head before the one pushed
/// now, which is not behind its base. The pushed head comes with it.
fn stopped_from_an_older_head() -> (World, Remote, PathBuf, String) {
    let w = World::new(CONFIG);
    let remote = remote(&w.s);
    github(&w, &remote, json!({}));
    assert_eq!(prw(&w, T0, &["check", "--once"]).code, 0);
    assert_eq!(kept(&w.s, FIXING)["state"], "fixing");
    assert_eq!(prw(&w, T0, &["switch", FIXING, "auto_fix", "on"]).code, 0);
    let run = w.s.prw(&["checkout", "orders", "167"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let folder = PathBuf::from(run.out.trim());
    stop_a_rebase_in(&w, &folder);
    let pushed = remote.teammate_pushes(&w.s);
    github(&w, &remote, json!({"headRefOid": pushed}));
    (w, remote, folder, pushed)
}

fn at_the_head_and_clean(w: &World, folder: &Path, head: &str) {
    assert!(!rebasing(&w.s), "the stopped rebase is given up");
    assert_eq!(git(&w.s, folder, &["rev-parse", "HEAD"]), head);
    assert_eq!(git(&w.s, folder, &["status", "--porcelain"]), "");
}

#[test]
fn the_fix_start_gives_a_stopped_rebase_of_an_older_head_up_and_starts_at_the_pushed_head() {
    let (w, _, folder, pushed) = stopped_from_an_older_head();
    check(&w);
    assert!(w.session(FIX).is_some(), "the fix session started");
    at_the_head_and_clean(&w, &folder, &pushed);
    let pr = kept(&w.s, FIXING);
    assert_eq!(pr["state"], "fixing");
    assert!(!pr["why"].as_str().unwrap_or_default().contains(UNSAVED));
}

#[test]
fn the_checkout_every_start_asks_for_gives_a_stopped_rebase_up() {
    let (w, _, folder, pushed) = stopped_from_an_older_head();
    // the check reads the pushed head; the PR's 10 minutes in Fixing are not over, so no session starts
    assert_eq!(prw(&w, T0, &["check", "--once"]).code, 0);
    assert!(w.session(FIX).is_none());
    let run = w.s.prw(&["checkout", "orders", "167"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(PathBuf::from(run.out.trim()), folder);
    at_the_head_and_clean(&w, &folder, &pushed);
}

#[test]
fn a_session_of_yours_in_the_folder_keeps_the_stopped_rebase_at_the_fix_start() {
    let (w, _, folder, _) = stopped_from_an_older_head();
    session_of_yours_in(&w, &folder);
    check(&w);
    assert!(rebasing(&w.s), "the stopped rebase is left as it is");
    assert!(w.session(FIX).is_none(), "no fix session started");
}

#[test]
fn a_pushed_head_that_clashes_with_its_base_is_conflicts_with_main_never_your_call() {
    let (w, remote) = clashing_and_behind(OFF);
    stop_a_rebase(&w);
    let pushed = remote.teammate_pushes(&w.s);
    open_prs(&w.s, &[mine(167, (&pushed, BRANCH, "main"), "conflict")]);
    w.s.config(ON);
    for _ in 0..2 {
        assert_eq!(w.s.prw(&["check", "--once"]).code, 0);
        assert_eq!(state(&w.s), "conflicts_with_main");
    }
    let why = kept(&w.s, FIXING)["why"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    assert!(!why.contains(UNSAVED), "{why}");
}

/// The PR in Your call after 3 fix starts that met leftover files in its folder, which is behind the pushed head.
fn in_your_call() -> (World, PathBuf) {
    let (w, _, folder) = dirty();
    for _ in 0..3 {
        check(&w);
    }
    let pr = kept(&w.s, FIXING);
    assert_eq!(pr["state"], "your_call");
    assert!(pr["why"].as_str().unwrap().contains(UNSAVED), "{pr}");
    (w, folder)
}

#[test]
fn a_your_call_that_only_a_stopped_rebase_caused_is_left_at_the_next_check_with_no_press() {
    let (w, folder) = in_your_call();
    git(&w.s, &folder, &["checkout", "--", "b.txt"]);
    stop_a_rebase_in(&w, &folder);

    check(&w);
    let pr = kept(&w.s, FIXING);
    assert_eq!(pr["state"], "fixing", "{pr}");
    assert!(!pr["why"].as_str().unwrap_or_default().contains(UNSAVED));
    assert!(!rebasing(&w.s), "the stopped rebase is given up");
    assert_eq!(git(&w.s, &folder, &["status", "--porcelain"]), "");

    // a second check moves nothing, and the fix session starts once, after the PR's wait in Fixing
    check(&w);
    assert_eq!(kept(&w.s, FIXING)["state"], "fixing");
    for _ in 0..2 {
        assert_eq!(prw(&w, T40, &["check", "--once"]).code, 0);
    }
    assert_eq!(kept(&w.s, FIXING)["state"], "fixing");
    let fixes = w.sessions();
    let fixes: Vec<_> = fixes.iter().filter(|one| one["kind"] == "fix").collect();
    assert_eq!(fixes.len(), 1, "one fix session: {fixes:?}");
}

#[test]
fn a_your_call_for_real_leftover_files_is_left_alone_by_the_check() {
    let (w, folder) = in_your_call();
    check(&w);
    let pr = kept(&w.s, FIXING);
    assert_eq!(pr["state"], "your_call");
    assert!(pr["why"].as_str().unwrap().contains(UNSAVED), "{pr}");
    assert_eq!(
        std::fs::read_to_string(folder.join("b.txt")).unwrap(),
        "my fix\n"
    );
    assert!(w.session(FIX).is_none(), "no session started");
}
