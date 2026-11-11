//! A review pass is always a new session, which hears what to do: the head, a new pass (`prw review start-pass`) and `--full` for
//! Review now, so a Not reviewed PR or a head reviewed before is no refusal. Automatic review queues another person's
//! PR only when the level that wins for it is Full review or Comments only; a repo's switch off counts as Only when
//! you ask, the lowest rule. `prw` runs as a program with the fake gh and the fake claude.
use crate::common;

use common::ghworld::{answer, node, world_for};
use common::reviewsworld::{check, prw, T1};
use common::World;
use serde_json::{json, Value};

fn config(more: &str) -> String {
    format!(
        r#"{{"me": "me", "check_interval": 0, "auto_review": {{"on": true, "at_once": {{"prs": 1}}}}, "repos": [{{"repo": "acme/orders", "name": "orders"{}"#,
        more
    )
}

/// 201 by ann, 202 by bob, 204 by dee (not reviewed yet), 205 by eve (reviewed by you at its head).
fn github(w: &World) {
    let plain = |number: u32, by: &str| (number, node(number, by, "Fix a thing", json!({})));
    let prs = [
        plain(201, "ann"),
        plain(202, "bob"),
        plain(204, "dee"),
        (
            205,
            node(
                205,
                "eve",
                "Fix a thing",
                json!({"reviews": {"nodes": [
                    {"author": {"login": "me"}, "state": "COMMENTED", "commit": {"oid": "h205"}}]}}),
            ),
        ),
    ];
    let mut answers = vec![
        answer(
            &["api", "repos/acme/orders/pulls?state=open&per_page=100"],
            &[],
            "201\n202\n204\n205\n".into(),
        ),
        answer(
            &["api", "graphql"],
            &["name=orders"],
            world_for(&prs).to_string(),
        ),
    ];
    for (number, by) in [(201, "ann"), (205, "eve")] {
        answers.push(answer(
            &["api", &format!("repos/acme/orders/pulls/{number}")],
            &[],
            format!("open\th{number}\t{by}\tmain\n"),
        ));
        answers.push(answer(
            &["api", &format!("repos/acme/orders/pulls/{number}/reviews")],
            &["event=REQUEST_CHANGES"],
            "9001\n".into(),
        ));
        answers.push(answer(
            &[
                "api",
                &format!("repos/acme/orders/issues/{number}/comments"),
            ],
            &[],
            "7001\n".into(),
        ));
    }
    w.s.world(&json!({ "answers": answers }).to_string());
}

fn running(w: &World) -> Vec<String> {
    let mut ids: Vec<String> = w
        .sessions()
        .iter()
        .map(|one| one["id"].as_str().unwrap().to_string())
        .collect();
    ids.sort();
    ids
}

/// The last word of a launch: the prompt a session is typed.
fn prompt(launch: &Value) -> String {
    launch["args"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .as_str()
        .unwrap()
        .to_string()
}

fn start_pass(w: &World, number: &str, full: bool) -> testkit::Run {
    let session = format!("orders-{number}-review");
    let mut words = vec!["review", "start-pass", "orders", number];
    if full {
        words.push("--full");
    }
    w.run(&[("PR_WATCH_BACKGROUND", session.as_str())], "", &words)
}

fn world(more: &str, workers: u32) -> World {
    let w = World::new(&config(more).replace("\"prs\": 1", &format!("\"prs\": {workers}")));
    github(&w);
    w
}

#[test]
fn review_now_starts_a_new_session_with_the_whole_prompt_and_full() {
    let w = world(
        r#"}], "rules": [{"author": "bob", "review_level": "none"}, {"author": "dee", "review_level": "none"}]}"#,
        1,
    );

    // the first pass: a new session, the opening line and the words, without --full
    check(&w, T1);
    assert_eq!(running(&w), ["orders-201-review"]);
    let first = prompt(&w.launches("rev", 1)[0]);
    assert!(first.contains("Use the prw-pr-review skill"), "{first}");
    assert!(first.contains("at head h201"), "{first}");
    assert!(
        first.contains("`prw review start-pass orders 201`"),
        "{first}"
    );
    let run = start_pass(&w, "201", false);
    assert_eq!(run.code, 0, "{}", run.err);

    // Stop, then Review now: a new session under a new id, with the whole first prompt and --full; the old one stays
    let first_launch = w.launches("rev", 1).remove(0);
    let first_claude = common::flag(first_launch["args"].as_array().unwrap(), "--session-id");
    let stop = prw(&w, T1, &["review-stop", "orders", "201"]);
    assert_eq!(stop.code, 0, "{}", stop.err);
    let now = prw(&w, T1, &["review-now", "orders", "201"]);
    assert_eq!(now.code, 0, "{}", now.err);
    let second = w.launches("rev", 2).remove(1);
    let args = second["args"].as_array().unwrap();
    assert!(!args.iter().any(|arg| arg == "--resume"), "{args:?}");
    let new_claude = common::flag(args, "--session-id");
    assert!(
        !new_claude.is_empty() && new_claude != first_claude,
        "{args:?}"
    );
    assert_eq!(common::flag(args, "--name"), "orders-201-review-2");
    assert_eq!(w.state_of("orders-201-review"), "ended");
    let heard = prompt(&second);
    assert!(heard.contains("Use the prw-pr-review skill"), "{heard}");
    assert!(
        heard.contains("`prw review start-pass orders 201 --full`"),
        "{heard}"
    );
    let run = w.run(
        &[("PR_WATCH_BACKGROUND", "orders-201-review-2")],
        "",
        &["review", "start-pass", "orders", "201", "--full"],
    );
    assert_eq!(run.code, 0, "{}", run.err);
}

#[test]
fn review_now_on_a_not_reviewed_pr_and_on_a_head_reviewed_before_ends_in_a_review() {
    let w = world(
        r#", "auto_review": false}], "rules": [{"author": "ann", "review_level": "none"}]}"#,
        1,
    );
    check(&w, T1);
    assert!(running(&w).is_empty(), "nothing by itself");

    // Not reviewed: only Review now reviews it, as Comments only
    let now = prw(&w, T1, &["review-now", "orders", "201"]);
    assert_eq!(now.code, 0, "{}", now.err);
    let heard = prompt(&w.launches("rev", 1)[0]);
    assert!(
        heard.contains("`prw review start-pass orders 201 --full`"),
        "{heard}"
    );
    let refused = start_pass(&w, "201", false);
    assert_eq!(refused.code, 1);
    assert!(
        refused.err.contains("only Review now reviews it"),
        "{}",
        refused.err
    );
    let run = start_pass(&w, "201", true);
    assert_eq!(run.code, 0, "{}", run.err);
    assert!(run.out.contains("review level: none"), "{}", run.out);
    assert!(run.out.contains("Comments only"), "{}", run.out);

    // a head reviewed before
    let stop = prw(&w, T1, &["review-stop", "orders", "201"]);
    assert_eq!(stop.code, 0, "{}", stop.err);
    let now = prw(&w, T1, &["review-now", "orders", "205"]);
    assert_eq!(now.code, 0, "{}", now.err);
    let heard = prompt(&w.launches("rev", 2)[1]);
    assert!(
        heard.contains("`prw review start-pass orders 205 --full`"),
        "{heard}"
    );
    let run = start_pass(&w, "205", true);
    assert_eq!(run.code, 0, "{}", run.err);
}

#[test]
fn automatic_review_queues_only_what_the_winning_level_starts() {
    // a repo's switch off: nothing is queued, no session starts
    let w = world(r#", "auto_review": false}]}"#, 4);
    check(&w, T1);
    assert!(running(&w).is_empty());
    let cards = w.s.prw(&["cards", "--json"]).json();
    assert!(
        cards["cards"]
            .as_array()
            .unwrap()
            .iter()
            .all(|card| card["queued"].is_null()),
        "{cards}"
    );

    // the switch on, a rule Not reviewed for bob and Only when you ask for dee: only ann (and eve's reviewed head waits)
    let w = world(
        r#"}], "rules": [{"author": "bob", "review_level": "none"}, {"author": "dee", "review_level": "ask"}]}"#,
        4,
    );
    check(&w, T1);
    assert_eq!(running(&w), ["orders-201-review"]);

    // a rule Full review over the switched-off repo queues its PRs
    let w = world(
        r#", "auto_review": false}], "rules": [{"author": "bob", "review_level": "full"}]}"#,
        4,
    );
    check(&w, T1);
    assert_eq!(running(&w), ["orders-202-review"]);
}

#[test]
fn a_not_reviewed_pr_never_starts_without_review_now() {
    // a pass queued before the PR became Not reviewed is dropped when a worker frees up, never started without --full
    let w = world(r#"}]}"#, 1);
    check(&w, T1);
    assert_eq!(running(&w), ["orders-201-review"]);
    assert_eq!(w.launches("rev", 1).len(), 1);
    w.s.config(&config(
        r#", "review_level": "comments", "auto_review": false}], "groups": {"Core": ["bob", "dee"]}, "rules": [{"group": "Core", "review_level": "none"}]}"#,
    ));
    let stop = prw(&w, T1, &["review-stop", "orders", "201"]);
    assert_eq!(stop.code, 0, "{}", stop.err);
    assert!(
        running(&w).is_empty(),
        "queued Not reviewed passes are dropped, not started without --full"
    );

    // a check queues no pass for a Not reviewed PR; Review now starts it with --full
    check(&w, T1);
    assert!(running(&w).is_empty());
    let now = prw(&w, T1, &["review-now", "orders", "202"]);
    assert_eq!(now.code, 0, "{}", now.err);
    let heard = prompt(&w.launches("rev", 2)[1]);
    assert!(
        heard.contains("`prw review start-pass orders 202 --full`"),
        "{heard}"
    );
}
