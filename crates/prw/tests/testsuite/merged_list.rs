//! The Merged lists, end to end: `prw check` reads merged PRs by their number, `prw serve` lists them with who merged,
//! what their branch allows and the open PRs built on it; "Merged PRs stay for" (`merged_keep`) says how long.
use crate::common;

use common::ghworld::{answer, node, world_for};
use common::server::Server;
use serde_json::{json, Value};
use testkit::Sandbox;

const T0: &str = "2026-11-02T10:00:00Z";
const HOUR_LATER: &str = "2026-11-02T11:00:00Z";
const DAY_LATER: &str = "2026-11-03T12:00:00Z";

fn config(keep: Option<u64>) -> String {
    let keep = keep.map_or(String::new(), |secs| format!(r#", "merged_keep": {secs}"#));
    format!(r#"{{"me": "me", "repos": [{{"repo": "acme/orders", "name": "orders"}}]{keep}}}"#)
}

/// A PR as GitHub reads it: `mine` says by whom, `merged` is the merger (None: still open), `branch` is whether its
/// head branch is still there, `fork` whether it lives in another repo.
fn pr(number: u32, who: &str, merged: Option<&str>, (branch, fork): (bool, bool)) -> (u32, Value) {
    let name = format!("feature/x-{number}");
    let head = if branch {
        json!({"name": name})
    } else {
        Value::Null
    };
    let extra = json!({"merged": merged.is_some(), "closed": merged.is_some(), "headRef": head,
        "mergedBy": merged.map(|login| json!({"login": login})), "isCrossRepository": fork});
    (
        number,
        node(number, who, &format!("ORD-{number} A thing"), extra),
    )
}

fn check(s: &Sandbox, now: &str) {
    let run = s.prw_with(&[("PRW_NOW", now)], "", &["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
}

/// GitHub's world for the next check: these PRs as they stand; only the open ones are listed as open.
fn github(s: &Sandbox, prs: &[(u32, Value)]) {
    let open: String = prs
        .iter()
        .filter(|(_, node)| node["merged"] != true)
        .map(|(number, _)| format!("{number}\n"))
        .collect();
    s.world(
        &json!({"answers": [
            answer(&["api", "user"], &[], "me\n".into()),
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], open),
            answer(&["api", "graphql"], &["name=orders"], world_for(prs).to_string()),
        ]})
        .to_string(),
    );
}

fn merged(s: &Sandbox, now: &str) -> Value {
    let server = Server::start(s, &[("PRW_NOW", now)]);
    let status = server.api("GET", "/api/status", &json!({})).json();
    server.stop();
    status["merged"].clone()
}

fn line<'a>(list: &'a Value, which: &str, number: u64) -> &'a Value {
    list[which]
        .as_array()
        .and_then(|lines| lines.iter().find(|one| one["number"] == number))
        .unwrap_or_else(|| panic!("#{number} is not in {which}: {list}"))
}

#[test]
fn a_merged_line_says_who_merged_it_and_what_its_branch_allows() {
    let s = Sandbox::new(common::PRW);
    s.config(&config(None));
    let open = |merger: Option<&str>| {
        vec![
            pr(201, "lena", merger.map(|_| "sam"), (true, false)),
            pr(202, "me", merger.map(|_| "me"), (false, false)),
            pr(203, "lena", merger.map(|_| "sam"), (true, true)),
            pr(204, "me", merger.map(|_| "sam"), (true, false)),
        ]
    };
    // an open PR is built on 204's branch: GitHub would close it, so 204's line says "used"
    let mut before = open(None);
    let mut built = pr(205, "me", None, (true, false));
    built.1["baseRefName"] = json!("feature/x-204");
    before.push(built.clone());
    github(&s, &before);
    check(&s, T0);
    let mut after = open(Some("x"));
    after.push(built);
    github(&s, &after);
    check(&s, T0);

    let list = merged(&s, T0);
    let there = line(&list, "prs", 201);
    assert_eq!(there["mergedBy"], "sam", "{there}");
    assert_eq!(there["byYou"], false);
    assert_eq!(there["branchState"], "there");
    assert_eq!(there["usedBy"], json!([]));
    let gone = line(&list, "mine", 202);
    assert_eq!(gone["mergedBy"], "me", "{gone}");
    assert_eq!(gone["byYou"], true);
    assert_eq!(
        gone["branchState"], "deleted",
        "a line whose branch is gone"
    );
    assert_eq!(line(&list, "prs", 203)["branchState"], "fork");
    let used = line(&list, "mine", 204);
    assert_eq!(used["branchState"], "used", "{used}");
    assert_eq!(used["usedBy"], json!([205]));
}

#[test]
fn a_branch_deleted_by_hand_after_the_merge_is_seen_at_the_next_check() {
    let s = Sandbox::new(common::PRW);
    s.config(&config(None));
    github(&s, &[pr(210, "iurii", None, (true, false))]);
    check(&s, T0);
    // merged by its author with the branch still there
    github(&s, &[pr(210, "iurii", Some("iurii"), (true, false))]);
    check(&s, T0);
    assert_eq!(line(&merged(&s, T0), "prs", 210)["branchState"], "there");
    // someone deletes the branch on GitHub; the merged PR is read again
    github(&s, &[pr(210, "iurii", Some("iurii"), (false, false))]);
    check(&s, HOUR_LATER);
    let list = merged(&s, HOUR_LATER);
    let one = line(&list, "prs", 210);
    assert_eq!(one["branchState"], "deleted", "{one}");
    assert_eq!(one["mergedBy"], "iurii");
    assert_eq!(one["byYou"], false);
}

#[test]
fn merged_prs_stay_for_the_time_the_setting_says_and_none_at_zero() {
    for (keep, at, shown) in [
        (None, DAY_LATER, 0),
        (None, HOUR_LATER, 1),
        (Some(7200), HOUR_LATER, 1),
        (Some(1800), HOUR_LATER, 0),
        (Some(0), T0, 0),
    ] {
        let s = Sandbox::new(common::PRW);
        s.config(&config(keep));
        github(&s, &[pr(220, "lena", None, (true, false))]);
        check(&s, T0);
        github(&s, &[pr(220, "lena", Some("sam"), (true, false))]);
        check(&s, T0);
        let list = merged(&s, at);
        let count = list["prs"].as_array().unwrap().len();
        assert_eq!(count, shown, "merged_keep {keep:?} at {at}: {list}");
    }
}

#[test]
fn delete_branch_leaves_a_fork_alone_and_a_refusal_shows_on_its_line() {
    let s = Sandbox::new(common::PRW);
    s.config(&config(None));
    let both = |merger: Option<&str>| {
        vec![
            pr(230, "lena", merger, (true, true)),
            pr(231, "lena", merger, (true, false)),
        ]
    };
    github(&s, &both(None));
    check(&s, T0);
    github(&s, &both(Some("sam")));
    check(&s, T0);
    let delete = |number: u64| {
        let server = Server::start(&s, &[("PRW_NOW", T0)]);
        let reply = server.api(
            "POST",
            "/api/merged/branch",
            &json!({"repo": "orders", "pr": number}),
        );
        let list = server.api("GET", "/api/status", &json!({})).json()["merged"].clone();
        server.stop();
        (reply, list)
    };
    let (reply, _) = delete(230);
    assert_eq!(reply.code, 409, "{}", reply.body);
    assert!(
        s.gh_calls()
            .iter()
            .all(|call| !call.join(" ").contains("-X DELETE")),
        "a fork's branch is never deleted from here: {:?}",
        s.gh_calls()
    );
    // GitHub refuses the other one (no right to delete there): its line says why
    let world = |delete: Value| {
        s.world(
            &json!({"answers": [answer(&["api"], &["state=open"], String::new()), delete]})
                .to_string(),
        );
    };
    world(
        json!({"args": ["api", "-X", "DELETE"], "stderr": "Resource not accessible by integration", "code": 1}),
    );
    let (reply, list) = delete(231);
    assert_eq!(reply.code, 502, "{}", reply.body);
    let one = line(&list, "prs", 231);
    assert_eq!(one["branchState"], "there", "{one}");
    assert!(
        one["refused"].as_str().unwrap().contains("not accessible"),
        "{one}"
    );
    // allowed later: it goes, and the refusal with it
    world(answer(&["api", "-X", "DELETE"], &[], String::new()));
    let (reply, list) = delete(231);
    assert_eq!(reply.code, 200, "{}", reply.body);
    let one = line(&list, "prs", 231);
    assert_eq!(one["branchState"], "deleted", "{one}");
    assert_eq!(one["refused"], Value::Null);
}
