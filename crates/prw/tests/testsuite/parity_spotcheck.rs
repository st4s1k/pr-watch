//! Parity check, part 3 (dev/specs/rust-parity.md, "Spot-checks"): `in Rust` lines of the first check that named no
//! test, run once as `prw` with the fake gh. One run per line; a run that shows a difference is ignored and names its
//! item.
use crate::common;

use common::ghworld::{answer, mine, open_prs_with};
use common::gitworld::BRANCH;
use common::PRW;
use serde_json::json;
use testkit::Sandbox;

use common::loopworld::{get, serve};

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

#[test]
#[ignore = "gap, item parity-card-recency: Rust orders cards by when their state last changed, the old app by GitHub's last activity (updatedAt, a red check, a change request, a resolved thread)"]
fn my_prs_are_listed_by_their_last_activity_on_github_newest_first() {
    // old app: cards/recency.py. The PR that moved last on GitHub is on top.
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let mut first = mine(167, ("h167", BRANCH, "main"), "clean");
    first.1["updatedAt"] = json!("2026-11-02T07:00:00Z");
    let mut second = mine(168, ("h168", "feature/y-168", "main"), "clean");
    second.1["updatedAt"] = json!("2026-11-02T09:00:00Z");
    open_prs_with(&s, &[first, second], vec![]);
    assert_eq!(
        s.prw_at("2026-11-02T10:00:00Z", &["check", "--once"]).code,
        0
    );
    let server = serve(&s, &[]);
    let status = get(&server, "/api/status");
    let numbers: Vec<u64> = status["myPrs"]
        .as_array()
        .expect("myPrs")
        .iter()
        .filter_map(|card| card["number"].as_u64())
        .collect();
    assert_eq!(numbers, vec![168, 167], "{status}");
}

#[test]
fn the_switches_of_a_pr_are_told_as_lines_and_as_json() {
    // old app: prswitches. `switches <repo> <pr> [--json]` says each switch of the PR and whether it is on.
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let (number, node) = mine(167, ("h167", BRANCH, "main"), "clean");
    let view = answer(
        &["pr", "view", "167"],
        &[],
        json!({"state": "OPEN", "author": {"login": "me"}}).to_string(),
    );
    open_prs_with(&s, &[(number, node)], vec![view]);
    assert_eq!(s.prw(&["check", "--once"]).code, 0);
    assert_eq!(
        s.prw(&["switch", "orders#167", "auto_merge", "off"]).code,
        0
    );
    let shown = s.prw(&["switches", "orders", "167", "--json"]);
    assert_eq!(shown.code, 0, "{}", shown.err);
    assert!(shown.out.contains("auto_merge"), "{}", shown.out);
    let lines = s.prw(&["switches", "orders", "167"]);
    assert_eq!(lines.code, 0, "{}", lines.err);
    assert!(lines.out.to_lowercase().contains("merge"), "{}", lines.out);
}
