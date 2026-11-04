//! Parity check, part 2 (dev/specs/rust-parity.md): the rebase lines of the pushes group, settled by running prw with
//! real git on a temp remote. A test that fails is ignored and names the item that un-ignores it.
use crate::common;

use std::path::Path;
use std::time::Duration;

use common::ghworld::{answer, mine, open_prs, open_prs_with};
use common::gitworld::{git, kept, remote, Remote, BRANCH};
use common::server::Server;
use common::{wait, World, PRW};
use serde_json::{json, Value};
use testkit::Sandbox;

const OFF: &str =
    r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
const ON: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_rebase": {"on": true}}"#;
const SERVING: &str = r#"{"me": "me", "check_interval": 60, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_rebase": {"on": true}}"#;
const OTHER: &str = "feature/z-169";

fn check(s: &Sandbox) {
    let run = s.prw(&["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
}

/// A second branch of the teammate, off main as it is now (one commit adding e.txt); its head.
fn second_branch(s: &Sandbox, remote: &Remote) -> String {
    git(
        s,
        &remote.teammate,
        &["checkout", "-q", "-b", OTHER, "main"],
    );
    std::fs::write(remote.teammate.join("e.txt"), "the other\n").unwrap();
    git(s, &remote.teammate, &["add", "e.txt"]);
    git(s, &remote.teammate, &["commit", "-q", "-m", "ORD-5 more"]);
    git(s, &remote.teammate, &["push", "-q", "origin", OTHER]);
    let head = git(s, &remote.teammate, &["rev-parse", "HEAD"]);
    git(s, &remote.teammate, &["checkout", "-q", BRANCH]);
    head
}

/// Two PRs of yours behind main (167 and 169, built on main), main moved once.
fn two_behind(s: &Sandbox) -> (Remote, String) {
    let remote = remote(s);
    let other = second_branch(s, &remote);
    remote.main_moves(s, "c.txt", "from main\n");
    open_prs_with(
        s,
        &[
            mine(167, (&remote.head, BRANCH, "main"), "behind"),
            mine(169, (&other, OTHER, "main"), "behind"),
        ],
        vec![answer(
            &["api", "repos/acme/orders/branches/main"],
            &[],
            "mainsha1234\n".into(),
        )],
    );
    (remote, other)
}

fn status(server: &Server) -> Value {
    server.api("GET", "/api/status", &json!({})).json()
}

#[test]
fn rebase_all_behind_is_one_press_that_rebases_every_pr_it_lists() {
    let s = Sandbox::new(PRW);
    s.config(OFF);
    let (remote, other) = two_behind(&s);
    check(&s);
    let server = Server::start(&s, &[]);

    // the cards carry what the page's "Rebase all behind (2)" button is built from
    let cards = status(&server);
    for number in [167, 169] {
        let card = cards["myPrs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|card| card["number"] == number)
            .unwrap_or_else(|| panic!("no card {number}"))
            .clone();
        assert!(
            card["behindMain"]["main"]
                .as_str()
                .is_some_and(|m| !m.is_empty()),
            "{number}: {}",
            card["behindMain"]
        );
    }
    let asked = server.api(
        "POST",
        "/api/action",
        &json!({"action": "rebase-now", "prs": ["orders#167", "orders#169"], "ask": true}),
    );
    assert_eq!(
        asked.json()["prs"].as_array().map(Vec::len),
        Some(2),
        "{}",
        asked.body
    );

    // the press: one answer, both branches rebased and pushed
    let go = server.api(
        "POST",
        "/api/action",
        &json!({"action": "rebase-now", "prs": ["orders#167", "orders#169"]}),
    );
    assert_eq!(go.code, 200, "{}", go.body);
    let said = go.json()["message"].as_str().unwrap().to_string();
    assert!(
        said.contains("orders #167") && said.contains("orders #169"),
        "{said}"
    );
    assert_ne!(remote.branch_head(&s), remote.head);
    assert_ne!(remote.head_of(&s, OTHER), other);
    assert_eq!(remote.commits_over(&s, "main", OTHER), 1);
    assert_eq!(kept(&s, "orders#169")["state"], "in_review");
    // each PR's own worktree sits at the pushed head
    let at = |n: &str| s.state().join("checkouts").join(format!("orders-{n}"));
    assert_eq!(
        git(&s, &at("167"), &["rev-parse", "HEAD"]),
        remote.branch_head(&s)
    );
    assert_eq!(
        git(&s, &at("169"), &["rev-parse", "HEAD"]),
        remote.head_of(&s, OTHER)
    );
    server.stop();
}

#[test]
#[ignore = "gap, item rust-parity-rebase-tell: the card has no per-PR rebase result (state and text), only the PR's state and a line in actions.log"]
fn a_rebase_leaves_its_result_on_the_card() {
    let s = Sandbox::new(PRW);
    s.config(ON);
    let remote = remote(&s);
    remote.main_moves(&s, "c.txt", "from main\n");
    open_prs(&s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
    check(&s);
    assert_ne!(remote.branch_head(&s), remote.head, "the rebase ran");
    let server = Server::start(&s, &[]);
    let card = status(&server)["myPrs"][0].clone();
    // the page draws `pr.rebase.state === "rebased"` with its text and time under the card
    assert_eq!(
        card["rebase"]["state"],
        "rebased",
        "the card has no rebase result, its keys: {:?}",
        card.as_object().map(|c| c.keys().collect::<Vec<_>>())
    );
    assert!(
        card["rebase"]["text"].is_string() && card["rebase"]["at"].is_string(),
        "{}",
        card["rebase"]
    );
    server.stop();
}

#[test]
#[ignore = "gap, item rust-parity-rebase-tell: a rebase push tells the ticket's session nothing"]
fn the_tickets_session_hears_a_rebase_in_one_line() {
    let w = World::new(ON);
    let remote = remote(&w.s);
    remote.main_moves(&w.s, "c.txt", "from main\n");
    open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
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
    check(&w.s);
    assert_ne!(remote.branch_head(&w.s), remote.head, "the rebase ran");
    std::thread::sleep(Duration::from_secs(2));
    let heard = std::fs::read_to_string(w.log("plan")).unwrap_or_default();
    assert!(
        heard.to_lowercase().contains("rebase"),
        "the plan session of ORD-5 heard: {heard:?}"
    );
}

/// A `git` first on the PATH that logs the start and end of each `git rebase` and holds it for two seconds.
fn slow_rebase(s: &Sandbox) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let trace = s.home().join("rebase-trace.log");
    let script = format!(
        "#!/bin/sh\nfor a in \"$@\"; do if [ \"$a\" = rebase ]; then echo start >> {t}; sleep 2; /usr/bin/git \"$@\"; c=$?; echo end >> {t}; exit $c; fi; done\nexec /usr/bin/git \"$@\"\n",
        t = trace.display()
    );
    let wrapper = s.bin().join("git");
    std::fs::write(&wrapper, script).unwrap();
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();
    trace
}

fn most_at_once(trace: &Path) -> i32 {
    let (mut open, mut most) = (0, 0);
    for line in std::fs::read_to_string(trace).unwrap_or_default().lines() {
        open += if line == "start" { 1 } else { -1 };
        most = most.max(open);
    }
    most
}

#[test]
#[ignore = "gap, item rust-parity-rebase-tell: the watcher's rebase and a Rebase now press run side by side, no lock"]
fn a_rebase_now_press_waits_while_the_watchers_rebase_runs() {
    let s = Sandbox::new(PRW);
    s.config(SERVING);
    let (remote, other) = two_behind(&s);
    let trace = slow_rebase(&s);
    let server = Server::start(&s, &[]);
    // the watcher's first check rebases 167 (it sleeps in git); the press for 169 comes while that runs
    assert!(wait(|| trace.exists()), "the watcher's rebase started");
    let go = server.api(
        "POST",
        "/api/action",
        &json!({"action": "rebase-now", "prs": ["orders#169"]}),
    );
    assert!(wait(|| remote.head_of(&s, OTHER) != other), "{}", go.body);
    std::thread::sleep(Duration::from_secs(3));
    assert_eq!(most_at_once(&trace), 1, "two git rebase runs side by side");
    server.stop();
}
