//! A PR of a claimed ticket gets no Auto-rebase, conflict, fix or check session: your own session is on it. A PR
//! whose ticket is not claimed, or whose claim was let go, gets them as before.
use crate::common;

use common::ghworld::{mine, open_prs};
use common::gitworld::{kept, remote, BRANCH};
use common::World;
use serde_json::json;
use testkit::Sandbox;

use crate::pr_fix::{github, prw, FIX, T0, T10};
use crate::pr_merge::{red, CONFIG as MERGE};
use crate::pr_rebase::{conflicting, CONFLICT_SESSION, ON};

fn check(w: &World) {
    let run = w.s.prw(&["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
}

fn ctl(s: &Sandbox, word: &str) {
    let run = s.prw(&[word, "ORD-5"]);
    assert_eq!(run.code, 0, "{}", run.err);
}

fn actions(s: &Sandbox) -> String {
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
    assert!(w.session("check-ORD-5-orders-167").is_some());
}

#[test]
fn a_claimed_ticket_gets_no_fix_session_until_it_is_let_go() {
    let w = World::new(crate::pr_fix::CONFIG);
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
    assert!(actions(&w.s).contains("left alone: ORD-5 is claimed"));
    ctl(&w.s, "unclaim-ticket");
    prw(&w, T10, &["check", "--once"]);
    assert!(w.session(FIX).is_some(), "it starts again");
}
