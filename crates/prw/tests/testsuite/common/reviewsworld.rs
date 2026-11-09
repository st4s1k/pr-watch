//! The world of the review tests: a repo with four PRs of others waiting for a pass, the hours and limits that hold them,
//! and `prw` run at a given time with the fake claude.
#![allow(dead_code)]
use serde_json::json;
use testkit::Run;

use super::ghworld::{answer, node, world_for};
use super::{tag_env, World};

pub const T1: &str = "2026-11-02T10:00:00Z";
pub const T1_5: &str = "2026-11-02T10:05:00Z";
pub const T1_10: &str = "2026-11-02T10:10:00Z";
pub const T2: &str = "2026-11-02T20:00:00Z";
pub const T3: &str = "2026-11-03T07:00:00Z";
pub const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "working_hours": {"on": true, "from": "09:00", "to": "17:00"},
    "auto_review": {"on": true, "max_lines": 100, "max_per_day": 2, "at_once": {"prs": 1, "mine": 1}}}"#;

/// GitHub's world: the PRs of others, as `size` lines each (ann 12, bob 20, cy 500, dee 30).
pub fn github(w: &World) {
    let pr = |number: u32, by: &str, lines: u32| {
        (
            number,
            node(
                number,
                by,
                "Fix a thing",
                json!({"additions": lines, "deletions": 0}),
            ),
        )
    };
    let prs = [
        pr(201, "ann", 12),
        pr(202, "bob", 20),
        pr(203, "cy", 500),
        pr(204, "dee", 30),
        // reviewed by you at its head: nothing new
        (
            205,
            node(
                205,
                "eve",
                "Fix a thing",
                json!({"additions": 8, "deletions": 0, "reviews": {"nodes": [
                    {"author": {"login": "me"}, "state": "COMMENTED", "commit": {"oid": "h205"}}]}}),
            ),
        ),
    ];
    let mut answers = vec![
        answer(
            &["api", "repos/acme/orders/pulls?state=open&per_page=100"],
            &[],
            "201\n202\n203\n204\n205\n".into(),
        ),
        answer(
            &["api", "graphql"],
            &["name=orders"],
            world_for(&prs).to_string(),
        ),
    ];
    answers.extend(pass_201());
    w.s.world(&json!({ "answers": answers }).to_string());
}

/// What ending a pass on PR 201 reads and posts.
pub fn pass_201() -> Vec<serde_json::Value> {
    pass_answers("orders", 201, "ann")
}

/// What ending a pass on PR `number` of `repo` (by `author`) reads and posts.
pub fn pass_answers(repo: &str, number: u32, author: &str) -> Vec<serde_json::Value> {
    let pr = format!("repos/acme/{repo}/pulls/{number}");
    let reviews = format!("{pr}/reviews");
    let issue_comments = format!("repos/acme/{repo}/issues/{number}/comments");
    let dismissals = format!("{reviews}/9001/dismissals");
    let dismissed = format!("{reviews}/9001");
    let open = format!("open\th{number}\t{author}\tmain\n");
    vec![
        answer(&["api", &pr], &[], open),
        answer(
            &["api", &reviews],
            &["event=REQUEST_CHANGES"],
            "9001\n".into(),
        ),
        answer(&["api", &reviews], &["event=COMMENT"], "9002\n".into()),
        answer(&["api", &dismissed], &[], "{}".into()),
        answer(&["api", &dismissals], &[], "{}".into()),
        answer(&["api", &issue_comments], &[], "7001\n".into()),
    ]
}

/// `prw <words>` at `now`, in the zone of UTC, with the files of the fake claude.
pub fn prw(w: &World, now: &str, words: &[&str]) -> Run {
    *w.now.borrow_mut() = now.into();
    let (args, log) = (w.log("rev-args"), w.log("rev"));
    let mut env = tag_env(&args, &log).to_vec();
    env.push(("PRW_ZONE_OFFSET_MINUTES", "0"));
    w.run(&env, "", words)
}

pub fn check(w: &World, now: &str) {
    let run = prw(w, now, &["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
}
