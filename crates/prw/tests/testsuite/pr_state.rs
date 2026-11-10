//! A PR's state kept and owned, end to end: `prw` run as a program in the testkit's sandbox with the fake gh. One
//! scenario in four worlds: the door (pictures, done, jobs, items), one check's read of GitHub, a repo that hangs, and
//! a big one.
use std::time::Instant;

use crate::common;

use common::ghworld::{answer, node, world_for};
use serde_json::{json, Value};
use testkit::Sandbox;

const PRW: &str = env!("CARGO_BIN_EXE_prw");
const T0: &str = "2026-11-02T10:00:00Z";

/// A picture with the facts a test sets; every other fact is quiet.
fn pic(key: &str, facts: Value) -> Value {
    let mut picture = json!({
        "key": key, "mine": true, "head": "h1", "base": "main", "main": "main",
        "reviews": [{"by": "me", "state": "COMMENTED", "head": "h1", "mine": true}],
    });
    for (name, value) in facts.as_object().expect("facts") {
        picture[name] = value.clone();
    }
    picture
}

fn send(s: &Sandbox, at: &str, pictures: Vec<Value>) -> Value {
    let body = json!({"pictures": pictures}).to_string();
    let run = s.prw_with(&[("PRW_NOW", at)], &body, &["state", "pictures", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    run.json()
}

fn of<'a>(answer: &'a Value, key: &str) -> &'a Value {
    answer["pictures"]
        .as_array()
        .expect("pictures")
        .iter()
        .find(|p| p["key"] == key)
        .unwrap_or_else(|| panic!("no {key} in {answer}"))
}

fn started(answer: &Value) -> (String, String) {
    let start = &answer["start"];
    (
        start["kind"].as_str().unwrap_or("").to_string(),
        start["job"].as_str().unwrap_or("").to_string(),
    )
}

fn done(s: &Sandbox, key: &str, outcome: &str, job: &str) -> Value {
    let run = s.prw_with(
        &[("PRW_NOW", T0)],
        "",
        &["state", "done", key, outcome, "--job", job, "--json"],
    );
    assert_eq!(run.code, 0, "{}", run.err);
    run.json()
}

fn job(s: &Sandbox, key: &str, job: &str, by: &str) -> Value {
    let run = s.prw_with(
        &[("PRW_NOW", T0)],
        "",
        &["state", "job", key, job, "take", "--by", by, "--json"],
    );
    assert_eq!(run.code, 0, "{}", run.err);
    run.json()
}

fn kept(s: &Sandbox, key: &str) -> Value {
    let list = s.prw(&["state", "list", "pr", "--json"]).json();
    list["states"]
        .as_array()
        .unwrap()
        .iter()
        .find(|k| k["key"] == key)
        .unwrap_or_else(|| panic!("no {key} kept"))
        .clone()
}

fn item(s: &Sandbox, pr: &str, id: &str, event: &str, by: &str, job: &str) -> testkit::Run {
    let mut args = vec![
        "state", "item", pr, id, event, "--by", by, "--kind", "finding",
    ];
    if !job.is_empty() {
        args.extend(["--job", job]);
    }
    s.prw_with(&[("PRW_NOW", T0)], "", &args)
}

fn items(s: &Sandbox, pr: &str) -> Vec<(String, String)> {
    let list = s.prw(&["state", "items", pr, "--json"]).json();
    list["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| {
            (
                i["item"].as_str().unwrap().into(),
                i["state"].as_str().unwrap().into(),
            )
        })
        .collect()
}

#[test]
fn a_prs_state_is_kept_and_owned() {
    the_door();
    one_check_reads_github();
    a_frozen_repo();
    a_big_repo();
}

fn the_door() {
    let s = Sandbox::new(PRW);
    for number in 170..=176 {
        common::auto_on(&s, &format!("orders#{number}"));
    }
    // Auto-merge is off until the config says on: a PR approved and green is Merging only with it on
    s.config(r#"{"auto_merge": {"on": true}}"#);

    // orders#170: the first sight (your own PR, never reviewed by you: counted reviewed) waits for GitHub, the
    // findings are for a fix session; the same picture twice changes nothing.
    let p = pic("orders#170", json!({"findings": 1}));
    let first = send(&s, T0, vec![p.clone()]);
    let r = of(&first, "orders#170");
    assert_eq!(
        (r["state"].as_str(), r["moved"].as_bool()),
        (Some("fixing"), Some(true))
    );
    assert_eq!(started(r), ("fix".into(), "fix-orders#170-2".into()));
    let again = send(&s, T0, vec![p]);
    assert_eq!(of(&again, "orders#170")["moved"], false);
    assert_eq!(started(of(&again, "orders#170")).0, "");
    assert_eq!(kept(&s, "orders#170")["version"], 2);

    // Behind main and two teammates' comments during Fixing: nothing moves; a running step is never interrupted.
    let busy = pic(
        "orders#170",
        json!({"findings": 1, "behind_main": true, "teammate_comments": 2}),
    );
    assert_eq!(
        of(&send(&s, T0, vec![busy.clone()]), "orders#170")["moved"],
        false
    );

    // The fix is done: the rebase is named first (the priority), the fix on the rebased head after it (orders#170).
    let end = done(&s, "orders#170", "nothing_to_fix", "fix-orders#170-2");
    assert_eq!(end["state"], "behind_main");
    assert_eq!(
        started(&end),
        ("rebase".into(), "rebase-orders#170-3".into())
    );
    assert_eq!(
        job(&s, "orders#170", "rebase-orders#170-3", "app")["answer"],
        "go"
    );
    let end = done(&s, "orders#170", "rebased", "rebase-orders#170-3");
    assert_eq!(end["state"], "fixing");
    assert_eq!(started(&end), ("fix".into(), "fix-orders#170-4".into()));

    // Pushing owns the branch: a picture with behind main moves nothing, a rebase waits, yours parks the push.
    let end = done(&s, "orders#170", "fixes_staged", "fix-orders#170-4");
    assert_eq!(end["state"], "pushing");
    assert_eq!(started(&end), ("push".into(), "push-orders#170-5".into()));
    assert_eq!(of(&send(&s, T0, vec![busy]), "orders#170")["moved"], false);
    let wait = job(&s, "orders#170", "rebase-orders#170-6", "app");
    assert_eq!(wait["answer"], "wait");
    assert!(wait["why"].as_str().unwrap().contains("push"), "{wait}");
    let park = job(&s, "orders#170", "rebase-orders#170-6", "you");
    assert_eq!(park["answer"], "park");
    let row = kept(&s, "orders#170");
    assert_eq!(
        (row["state"].as_str(), row["parked"].as_bool()),
        (Some("pushing"), Some(true))
    );
    assert_eq!(row["why"].as_str().unwrap().lines().count(), 1);
    // The push is done, behind main still holds: the rebase follows.
    let end = done(&s, "orders#170", "pushed", "push-orders#170-5");
    assert_eq!(end["state"], "behind_main");
    assert_eq!(started(&end).0, "rebase");
    assert_eq!(kept(&s, "orders#170")["parked"], false);

    // orders#171: behind main read during Pushing, gone by the time the push is done: no rebase.
    let p = pic("orders#171", json!({"findings": 1}));
    send(&s, T0, vec![p]);
    done(&s, "orders#171", "fixes_staged", "fix-orders#171-2");
    let fresh = pic("orders#171", json!({"head": "h2", "behind_main": false}));
    send(&s, T0, vec![fresh]);
    let end = done(&s, "orders#171", "pushed", "push-orders#171-3");
    assert_eq!(
        end["state"], "in_review",
        "the pushed head is reviewed, no rebase"
    );
    assert_eq!(
        started(&end),
        ("review".into(), "review-orders#171-4".into())
    );

    // orders#175: a done from a job that does not own the state is kept, and taken once the row allows.
    send(&s, T0, vec![pic("orders#175", json!({}))]);
    send(&s, T0, vec![pic("orders#175", json!({"head": "h2"}))]);
    assert_eq!(kept(&s, "orders#175")["state"], "in_review");
    let early = done(&s, "orders#175", "fixes_staged", "fix-orders#175-3");
    assert_eq!(
        (early["state"].as_str(), early["kept"].as_bool()),
        (Some("in_review"), Some(true))
    );
    assert!(kept(&s, "orders#175")["waiting"]
        .as_str()
        .unwrap()
        .contains("waits"));
    let end = done(&s, "orders#175", "findings", "review-orders#175-2");
    assert_eq!(
        end["state"], "pushing",
        "the kept done was taken when Fixing came"
    );
    assert_eq!(started(&end), ("push".into(), "push-orders#175-4".into()));

    // A change asked in a chat during Pushing waits for the push, then Reworking; the merge holds until it is pushed.
    send(&s, T0, vec![pic("orders#172", json!({"findings": 1}))]);
    done(&s, "orders#172", "fixes_staged", "fix-orders#172-2");
    let asked = s.prw_with(
        &[("PRW_NOW", T0)],
        "",
        &[
            "state",
            "change",
            "orders#172",
            "--why",
            "rename it",
            "--json",
        ],
    );
    assert_eq!(asked.code, 0, "{}", asked.err);
    assert_eq!(
        (
            asked.json()["state"].as_str(),
            asked.json()["moved"].as_bool()
        ),
        (Some("pushing"), Some(false))
    );
    let green = pic("orders#172", json!({"approvals": 1}));
    assert_eq!(of(&send(&s, T0, vec![green]), "orders#172")["moved"], false);
    let end = done(&s, "orders#172", "pushed", "push-orders#172-3");
    assert_eq!(end["state"], "reworking");
    assert_eq!(started(&end), ("build".into(), "build-orders#172-4".into()));
    let end = done(&s, "orders#172", "fixes_staged", "build-orders#172-4");
    assert_eq!(end["state"], "pushing");
    let end = done(&s, "orders#172", "pushed", "push-orders#172-5");
    assert_eq!(end["state"], "in_review", "reviewed before any merge");
    // Waiting for GitHub with the PR approved and green: a change asked comes before the merge.
    send(&s, T0, vec![pic("orders#173", json!({}))]);
    let asked = s.prw_with(
        &[("PRW_NOW", T0)],
        "",
        &["state", "change", "orders#173", "--json"],
    );
    assert_eq!(asked.json()["state"], "reworking");
    send(&s, T0, vec![pic("orders#174", json!({"approvals": 1}))]);
    assert_eq!(kept(&s, "orders#174")["state"], "merging");

    // orders#176: items. Three findings asked, then marked done, not relevant and left as is: three moves out of
    // asked, no refusal. A rebase keeps every item's state; the PR merged closes the open ones.
    send(&s, T0, vec![pic("orders#176", json!({"findings": 1}))]);
    let owner = "fix-orders#176-2";
    for id in ["f1", "f2", "f3", "f4", "f5"] {
        let run = item(&s, "orders#176", id, "found", "session:review", owner);
        assert_eq!(run.code, 0, "{}", run.err);
    }
    for id in ["f1", "f2", "f3", "f5"] {
        assert_eq!(
            item(&s, "orders#176", id, "ask", "session:review", owner).code,
            0
        );
    }
    assert_eq!(item(&s, "orders#176", "f1", "mark_done", "you", "").code, 0);
    assert_eq!(
        item(&s, "orders#176", "f2", "not_relevant", "you", "").code,
        0
    );
    assert_eq!(item(&s, "orders#176", "f3", "leave", "you", "").code, 0);
    let moves = s
        .prw(&["state", "moves", "--since", "2000-01-01", "--json"])
        .json();
    let out_of_asked: Vec<&Value> = moves["moves"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| {
            m["tbl"] == "item"
                && m["from"] == "asked"
                && m["key"].as_str().unwrap().starts_with("orders#176/")
        })
        .collect();
    assert_eq!(out_of_asked.len(), 3);
    assert!(out_of_asked.iter().all(|m| m["refused"] == false));
    // A staged change of another PR's item is refused with one line; an item nobody knows too.
    let other = item(&s, "orders#170", "f1", "mark_done", "you", "");
    assert_eq!(
        (other.code, other.err.lines().count()),
        (1, 1),
        "{}",
        other.err
    );
    assert!(other.err.contains("orders#176"), "{}", other.err);
    assert_eq!(
        item(
            &s,
            "orders#170",
            "nope",
            "ask",
            "session:x",
            "push-orders#170-5"
        )
        .code,
        1
    );
    // The job must be the PR's owner.
    assert_eq!(
        item(
            &s,
            "orders#176",
            "f4",
            "ask",
            "session:x",
            "fix-orders#176-9"
        )
        .code,
        1
    );

    let before = items(&s, "orders#176");
    assert_eq!(before.len(), 5);
    send(
        &s,
        T0,
        vec![pic(
            "orders#176",
            json!({"findings": 1, "behind_main": true}),
        )],
    );
    let end = done(&s, "orders#176", "nothing_to_fix", owner);
    assert_eq!(end["state"], "behind_main");
    let end = done(&s, "orders#176", "rebased", "rebase-orders#176-3");
    assert_eq!(end["state"], "fixing");
    assert_eq!(
        items(&s, "orders#176"),
        before,
        "a rebase moves the PR, never an item"
    );

    // Merged ends the PR from Fixing and closes its open items.
    let merged = send(&s, T0, vec![pic("orders#176", json!({"merged": true}))]);
    assert_eq!(of(&merged, "orders#176")["state"], "merged");
    let after = items(&s, "orders#176");
    let state_of = |id: &str| after.iter().find(|i| i.0 == id).unwrap().1.clone();
    assert_eq!(
        (state_of("f4"), state_of("f5")),
        ("done".into(), "done".into())
    );
    assert_eq!(state_of("f2"), "not_relevant");

    // First sight: your review at the head, or your own open PR never reviewed, names no review; others' PRs wait until a pass is queued.
    let seen = send(
        &s,
        T0,
        vec![
            pic("orders#180", json!({"reviews": []})),
            pic("orders#181", json!({"mine": false})),
            pic("orders#182", json!({"mine": false, "reviews": []})),
            pic("orders#183", json!({"draft": true})),
        ],
    );
    for (key, state, kind) in [
        ("orders#180", "waits_for_github", ""),
        ("orders#181", "waits_for_github", ""),
        ("orders#182", "waits_for_github", ""),
        ("orders#183", "draft", ""),
    ] {
        assert_eq!(of(&seen, key)["state"], state, "{key}");
        assert_eq!(started(of(&seen, key)).0, kind, "{key}");
    }

    // A draft is left when GitHub says ready: yours never reviewed is reviewed; the rest waits for GitHub.
    send(
        &s,
        T0,
        vec![
            pic("orders#184", json!({"draft": true, "reviews": []})),
            pic("orders#185", json!({"draft": true, "mine": false})),
        ],
    );
    let ready = send(
        &s,
        T0,
        vec![
            pic("orders#183", json!({"draft": false})),
            pic("orders#184", json!({"draft": false, "reviews": []})),
            pic("orders#185", json!({"draft": false, "mine": false})),
        ],
    );
    for (key, state) in [
        ("orders#183", "waits_for_github"),
        ("orders#184", "in_review"),
        ("orders#185", "waits_for_github"),
    ] {
        assert_eq!(of(&ready, key)["state"], state, "{key}");
        assert_eq!(kept(&s, key)["state"], state, "{key}");
    }
    assert_eq!(started(of(&ready, "orders#184")).0, "review");

    // A teammate's PR no pass is queued for waits quietly: no park, however long (In review would park at 10 minutes).
    send(&s, "2026-11-02T10:11:00Z", vec![]);
    let row = kept(&s, "orders#182");
    assert_eq!(
        (row["state"].as_str(), row["parked"].as_bool()),
        (Some("waits_for_github"), Some(false)),
        "{row}"
    );
}

fn read_only(s: &Sandbox) {
    for call in s.gh_calls() {
        // the trial merge's clone is a read too
        if call[..2] == ["repo", "clone"] {
            continue;
        }
        assert_eq!(call[0], "api", "{call:?}");
        assert!(
            !call
                .iter()
                .any(|a| a == "-X" || a == "--method" || a == "PATCH"),
            "{call:?}"
        );
    }
}

/// The batches that read PRs (a search for a reviewer to ask is another call).
fn graphql_calls(s: &Sandbox) -> usize {
    s.gh_calls()
        .iter()
        .filter(|c| c.get(1).map(String::as_str) == Some("graphql"))
        .filter(|c| c.iter().any(|arg| arg.contains("pullRequest(number")))
        .count()
}

fn one_check_reads_github() {
    let s = Sandbox::new(PRW);
    s.config(r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}, {"repo": "acme/auth", "name": "auth"}]}"#);
    let thread = |resolved: bool, by: &str| json!({"isResolved": resolved, "comments": {"nodes": [{"author": {"login": by}}]}});
    let orders = world_for(&[
        (
            167,
            node(
                167,
                "me",
                "ORD-5 Add the thing",
                json!({
                    "reviews": {"nodes": [{"author": {"login": "me"}, "state": "COMMENTED", "commit": {"oid": "h167"}}]},
                    "reviewThreads": {"nodes": [thread(false, "me"), thread(false, "me"), thread(true, "me")]},
                }),
            ),
        ),
        (
            170,
            node(170, "me", "Move it", json!({"mergeStateStatus": "BEHIND"})),
        ),
    ]);
    let auth = world_for(&[(
        9,
        node(
            9,
            "dana",
            "Fix the auth thing",
            json!({"headRefName": "bugfix/auth-12-x"}),
        ),
    )]);
    let world = |orders_list: &str, pam_extra: Value| {
        let mut pam_list = answer(
            &["api", "repos/acme/auth/pulls?state=open&per_page=100"],
            &[],
            "9\n".into(),
        );
        pam_list
            .as_object_mut()
            .unwrap()
            .extend(pam_extra.as_object().unwrap().clone());
        json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], orders_list.into()),
            pam_list,
            answer(&["api", "graphql"], &["name=orders"], orders.to_string()),
            answer(&["api", "graphql"], &["name=auth"], auth.to_string()),
        ]})
        .to_string()
    };
    s.world(&world("167\n170\n", json!({})));

    let run = s.prw_with(&[("PRW_NOW", T0)], "", &["check", "--once", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let checked = run.json();
    let prs = &checked["prs"];
    let find = |key: &str| {
        prs.as_array()
            .unwrap()
            .iter()
            .find(|p| p["key"] == key)
            .unwrap_or_else(|| panic!("no {key}"))
            .clone()
    };
    assert_eq!(prs.as_array().unwrap().len(), 3, "three pictures");
    assert_eq!(find("orders#167")["state"], "fixing");
    assert_eq!(find("orders#167")["ticket"], "ORD-5");
    assert_eq!(find("orders#170")["state"], "behind_main");
    assert_eq!(find("auth#9")["state"], "waits_for_github");
    assert_eq!(find("auth#9")["ticket"], "AUTH-12");
    assert_eq!(graphql_calls(&s), 2);
    assert_eq!(checked["calls"], 6);
    read_only(&s);
    let actions = std::fs::read_to_string(s.state().join("logs/actions.log")).unwrap();
    assert!(
        actions.contains("check: 2 repos, 3 PRs, 6 calls"),
        "{actions}"
    );
    assert_eq!(checked["names"], 2, "authors' names kept");

    // The same check again changes nothing.
    let again = s
        .prw_with(&[("PRW_NOW", T0)], "", &["check", "--once", "--json"])
        .json();
    assert!(
        again["prs"]
            .as_array()
            .unwrap()
            .iter()
            .all(|p| p["moved"] == false),
        "{again}"
    );

    // A PR merged on GitHub (not in the open list any more) becomes Merged.
    let merged = world_for(&[
        (
            167,
            node(
                167,
                "me",
                "ORD-5 Add the thing",
                json!({"merged": true, "closed": true}),
            ),
        ),
        (
            170,
            node(170, "me", "Move it", json!({"mergeStateStatus": "BEHIND"})),
        ),
    ]);
    let mut gone = serde_json::from_str::<Value>(&world("170\n", json!({}))).unwrap();
    gone["answers"][2] = answer(
        &["api", "graphql"],
        &["name=orders", "pr167: pullRequest"],
        merged.to_string(),
    );
    s.world(&gone.to_string());
    let after = s
        .prw_with(&[("PRW_NOW", T0)], "", &["check", "--once", "--json"])
        .json();
    let state = |key: &str| {
        after["prs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["key"] == key)
            .unwrap()["state"]
            .clone()
    };
    assert_eq!(state("orders#167"), "merged");
    read_only(&s);

    // One repo that cannot be read fails alone; the other repo is still read in the same check. It fails at once: no
    // limit runs here, so the healthy repo races no clock (a 3 second limit on both cut it too in a loaded run).
    s.world(&world(
        "170\n",
        json!({"code": 1, "stderr": "HTTP 502: Bad gateway"}),
    ));
    let before = s.gh_calls().len();
    let broken = s.prw_with(&[("PRW_NOW", T0)], "", &["check", "--once", "--json"]);
    assert_eq!(broken.code, 0, "{}", broken.err);
    let broken = broken.json();
    let failed = broken["failed"].as_array().unwrap();
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0]["repo"], "auth");
    assert!(
        failed[0]["why"]
            .as_str()
            .unwrap()
            .contains("reading auth failed"),
        "{broken}"
    );
    assert!(broken["prs"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["key"] == "orders#170"));
    assert!(s.gh_calls().len() > before);
}

/// A repo that hangs stops at its limit. It is the check's only repo: no healthy read has to beat the limit.
fn a_frozen_repo() {
    let s = Sandbox::new(PRW);
    s.config(r#"{"me": "me", "repos": [{"repo": "acme/auth", "name": "auth"}]}"#);
    let mut hang = answer(
        &["api", "repos/acme/auth/pulls?state=open&per_page=100"],
        &[],
        "9\n".into(),
    );
    hang["sleep_ms"] = json!(120_000);
    s.world(&json!({"answers": [hang]}).to_string());
    let began = Instant::now();
    let frozen = s.prw_with(
        &[("PRW_NOW", T0), ("PRW_REPO_LIMIT_SECS", "1")],
        "",
        &["check", "--once", "--json"],
    );
    assert_eq!(frozen.code, 0, "{}", frozen.err);
    assert!(
        began.elapsed().as_secs() < 60,
        "stopped at its limit, not at the hang's end"
    );
    let frozen = frozen.json();
    let failed = frozen["failed"].as_array().unwrap();
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0]["repo"], "auth");
    assert!(
        failed[0]["why"]
            .as_str()
            .unwrap()
            .contains("reading auth took over"),
        "{frozen}"
    );
}

fn a_big_repo() {
    let s = Sandbox::new(PRW);
    s.config(r#"{"me": "me", "repos": [{"repo": "acme/big", "name": "big"}]}"#);
    let all: Vec<(u32, Value)> = (1..=12)
        .map(|n| (n, node(n, "dana", &format!("Change {n}"), json!({}))))
        .collect();
    let list: String = (1..=12).map(|n| format!("{n}\n")).collect();
    s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/big/pulls?state=open&per_page=100"], &[], list),
            answer(&["api", "graphql"], &["pr11: pullRequest"], world_for(&all[10..]).to_string()),
            answer(&["api", "graphql"], &["pr1: pullRequest"], world_for(&all[..10]).to_string()),
        ]})
        .to_string(),
    );
    let run = s.prw_with(&[("PRW_NOW", T0)], "", &["check", "--once", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(run.json()["prs"].as_array().unwrap().len(), 12);
    assert_eq!(
        graphql_calls(&s),
        2,
        "12 PRs of one repo cost 2 graphql calls"
    );
    read_only(&s);
}
