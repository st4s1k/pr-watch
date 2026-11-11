//! Reviews in prw, part 3 end to end: the private review of your own PR. `prw` runs as a program with real git on a
//! temp bare remote, the fake gh and the fake claude. One scenario: with Private review off only Review now starts a
//! review of your PR, its session reads the earlier findings and writes its own, which show on the card and are kept
//! as items; your marks move them; the staged fixes of the fix session are read before the push (a "fixes staged"
//! word handed after its push asks the review nothing); with Private review on a new head starts one by itself; and
//! the fake gh sees no write at all.
use crate::common;

use common::ghworld::{answer, node, world_for};
use common::gitworld::{kept, remote, stage, BRANCH, TITLE};
use common::server::Server;
use common::{tag_env, wait, World};
use serde_json::{json, Value};
use testkit::Run;

const T0: &str = "2026-11-02T10:00:00Z";
const T1: &str = "2026-11-02T10:01:00Z";
const T2: &str = "2026-11-02T10:02:00Z";
const T3: &str = "2026-11-02T10:03:00Z";
const T4: &str = "2026-11-02T10:04:00Z";
const T5: &str = "2026-11-02T10:05:00Z";
const T6: &str = "2026-11-02T10:06:00Z";
const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_review": {"on": true, "mine": {"on": false}, "quiet_minutes": 0, "at_once": {"prs": 1, "mine": 1}}}"#;
const REVIEW: &str = "ORD-5-orders-167-review";
const F1: &str = "orders-167-f1";
const F2: &str = "orders-167-f2";

/// GitHub's world: your PR 167 at `head`; nothing else, and nothing posted.
fn github(w: &World, head: &str) {
    let fields = json!({"headRefOid": head, "headRefName": BRANCH});
    w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "167\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&[(167, node(167, "me", TITLE, fields))]).to_string()),
        ]})
        .to_string(),
    );
}

fn prw(w: &World, now: &str, words: &[&str]) -> Run {
    *w.now.borrow_mut() = now.into();
    let (args, log) = (w.log("priv-args"), w.log("priv"));
    let mut env = tag_env(&args, &log).to_vec();
    env.push(("PRW_ZONE_OFFSET_MINUTES", "0"));
    w.run(&env, "", words)
}

/// A word of the review session, as its Claude runs it.
fn session(w: &World, words: &[&str]) -> Run {
    w.run(&[("PR_WATCH_BACKGROUND", REVIEW)], "", words)
}

fn check(w: &World, now: &str) {
    let run = prw(w, now, &["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
}

fn one_line(run: &Run) -> String {
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(run.out.lines().count(), 1, "{}", run.out);
    run.out.trim().to_string()
}

fn refused(run: &Run) -> String {
    assert_eq!(
        (run.code, run.err.lines().count()),
        (1, 1),
        "{} {}",
        run.out,
        run.err
    );
    run.err.trim().to_string()
}

fn state(w: &World) -> String {
    kept(&w.s, "orders#167")["state"].as_str().unwrap().into()
}

fn status(server: &Server) -> Value {
    server.api("GET", "/api/status", &json!({})).json()["myPrs"][0].clone()
}

fn findings(server: &Server) -> Vec<Value> {
    status(server)["review"]["findings"]
        .as_array()
        .unwrap()
        .clone()
}

fn mark(server: &Server, id: &str, mark: &str) -> (u16, Value) {
    let reply = server.api(
        "POST",
        "/api/action",
        &json!({"action": "mark-finding", "repo": "orders", "pr": 167, "id": id, "mark": mark}),
    );
    (reply.code, reply.json())
}

fn press(server: &Server, action: &str) -> (u16, Value) {
    let reply = server.api(
        "POST",
        "/api/action",
        &json!({"action": action, "repo": "orders", "pr": 167}),
    );
    (reply.code, reply.json())
}

fn serve(w: &World, now: &'static str) -> Server {
    let (args, log) = (w.log("priv-args"), w.log("priv"));
    let mut env = tag_env(&args, &log).to_vec();
    env.extend([("PRW_NOW", now), ("PRW_ZONE_OFFSET_MINUTES", "0")]);
    Server::start(&w.s, &env)
}

/// The writes the fake gh saw: a POST, a body, a delete or a GraphQL mutation.
fn writes(w: &World) -> Vec<String> {
    w.s.gh_calls()
        .iter()
        .map(|call| call.join(" "))
        .filter(|call| {
            call.contains("event=")
                || call.contains("body=")
                || call.contains("DELETE")
                || call.contains("mutation")
        })
        .collect()
}

/// The findings file the session's start named.
fn file_of(start: &Run) -> String {
    let line = start
        .out
        .lines()
        .find_map(|line| line.strip_prefix("findings file: "))
        .unwrap_or_else(|| panic!("no findings file: {}", start.out));
    line.to_string()
}

fn write_findings(file: &str, head: &str, found: Value, fixed: Value) {
    let text = json!({"head": head, "summary": "two things", "findings": found, "fixed": fixed});
    std::fs::write(file, text.to_string()).unwrap();
}

/// The session ends by itself once its review is done; its record is ended before the next check.
fn session_ends(w: &World) {
    w.s.prw(&["send", REVIEW, "quit"]);
    assert!(wait(|| w.sessions().is_empty()), "the host ended");
}

#[test]
fn reviews_part_three_the_private_review_of_your_own_pr() {
    let w = World::new(CONFIG);
    let remote = remote(&w.s);
    github(&w, &remote.head);

    // Private review off: your PR waits In review and no session starts by itself
    check(&w, T0);
    check(&w, T1);
    assert_eq!(state(&w), "in_review");
    assert!(w.sessions().is_empty(), "Private review is off");

    // Review now starts the private review, at once
    let server = serve(&w, T2);
    let (code, said) = press(&server, "review-mine");
    assert_eq!((code, &said["ok"]), (200, &json!(true)), "{said}");
    assert!(wait(|| w.session(REVIEW).is_some()), "one review session");
    let started = w.session(REVIEW).expect("one review session");
    assert_eq!(started["pr"], "orders#167");
    let prompt = w.launched("priv")["args"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .to_string();
    assert!(prompt.contains("self-start"), "{prompt}");
    assert!(
        prompt.contains("not a git repo") && prompt.contains("prw read code"),
        "{prompt}"
    );
    // a file only the PR has, and the pages of a long diff
    assert!(
        prompt.contains("`prw read pr orders 167 file <path>`")
            && prompt.contains("`prw read pr orders 167 diff <line>`"),
        "{prompt}"
    );

    // its words: self-start names the head and the file; self-end keeps the findings as items
    let start = session(&w, &["review", "self-start", "orders", "167"]);
    assert_eq!(start.code, 0, "{}", start.err);
    assert!(
        start.out.contains(&format!("head: {}", remote.head)),
        "{}",
        start.out
    );
    assert!(start.out.contains("staged work: none"), "{}", start.out);
    let file = file_of(&start);
    refused(&session(
        &w,
        &[
            "review",
            "self-end",
            "orders",
            "167",
            "--file",
            "/nowhere.json",
        ],
    ));
    write_findings(&file, "not-the-head", json!([]), json!([]));
    let stale = refused(&session(
        &w,
        &["review", "self-end", "orders", "167", "--file", &file],
    ));
    assert!(stale.contains("head"), "{stale}");
    write_findings(
        &file,
        &remote.head,
        json!([
            {"file": "b.txt", "line": 1, "title": "Rename the thing", "problem": "The name lies.",
             "fix": "let total = 1;", "severity": "critical"},
            {"file": "b.txt", "line": 2, "title": "Drop the dead line", "problem": "Nothing reads it.",
             "fix": "", "severity": "minor"},
        ]),
        json!([]),
    );
    one_line(&session(
        &w,
        &["review", "self-end", "orders", "167", "--file", &file],
    ));
    assert_eq!(state(&w), "fixing", "findings make Fixing");
    let shown = findings(&server);
    assert_eq!(shown.len(), 2, "{shown:?}");
    assert_eq!(shown[0]["id"], F1);
    assert_eq!(shown[0]["title"], "Rename the thing");
    assert_eq!(shown[0]["file"], "b.txt");
    assert_eq!(shown[0]["severity"], "critical");
    assert_eq!(shown[0]["mark"], "");
    assert_eq!(status(&server)["current"], true, "the head is reviewed");

    // the pass is kept as a run for the picker: private, its findings counted, the steps a private review skips said
    let runs = server
        .api("GET", "/api/runs?repo=orders&pr=167", &json!({}))
        .json();
    let run = &runs["runs"][0];
    assert_eq!(
        (
            run["kind"].as_str(),
            run["findings"].as_u64(),
            run["outcome"].as_str(),
            run["tone"].as_str()
        ),
        (Some("private"), Some(2), Some("2 findings"), Some("amber")),
        "{runs}"
    );
    let path = format!(
        "/api/runs?repo=orders&pr=167&at={}",
        run["at"].as_str().unwrap()
    );
    let one = server.api("GET", &path, &json!({})).json();
    assert_eq!(one["run"]["title"], "3 steps done, 3 skipped", "{one}");
    assert_eq!(
        one["run"]["steps"][0]["why"],
        "a private review: no lock on GitHub"
    );

    // your marks, as the page sends them: not relevant, open again, a pick of a fix, done; a wrong one is refused
    let (_, said) = mark(&server, F2, "not relevant");
    assert_eq!(said["ok"], true, "{said}");
    assert_eq!(findings(&server)[1]["mark"], "not relevant");
    let (_, said) = mark(&server, F2, "");
    assert_eq!(said["ok"], true, "{said}");
    assert_eq!(findings(&server)[1]["mark"], "");
    one_line(&prw(
        &w,
        T3,
        &[
            "state",
            "item",
            "orders#167",
            F2,
            "your_call",
            "--by",
            "you",
        ],
    ));
    let (_, said) = mark(&server, F2, "pick:session");
    assert_eq!(said["ok"], true, "{said}");
    let (_, said) = mark(&server, F2, "done");
    assert_eq!(said["ok"], true, "{said}");
    assert_eq!(findings(&server)[1]["mark"], "done");
    let (code, said) = mark(&server, F2, "bogus");
    assert_eq!((code, &said["ok"]), (400, &json!(false)), "{said}");
    let (code, said) = mark(&server, "orders-167-f9", "done");
    assert_eq!((code, &said["ok"]), (400, &json!(false)), "{said}");
    server.stop();

    // the stop of the session ends its pass; the head is reviewed, so nothing starts by itself again
    session_ends(&w);
    check(&w, T3);
    assert!(
        wait(|| w.state_of(REVIEW) == "ended"),
        "{}",
        w.state_of(REVIEW)
    );

    // the fix session fixes in its folder and stages; with Auto-push off the fixes wait: Review now reads them first
    one_line(&prw(&w, T3, &["switch", "orders#167", "auto_push", "off"]));
    let folder = stage(&w.s, "fix.txt", "fixed it\n");
    let folder = folder.to_str().unwrap();
    one_line(&prw(
        &w,
        T3,
        &[
            "settled", "orders", "167", F1, "fixed", "Renamed.", "--folder", folder,
        ],
    ));
    let staged = prw(&w, T3, &["fixes-staged", "orders", "167", "--json"]);
    assert_eq!(staged.code, 0, "{}", staged.err);
    assert_eq!(staged.json()["outcome"], "staged");
    assert_eq!(state(&w), "staged");
    let server = serve(&w, T4);
    let (code, said) = press(&server, "review-mine");
    assert_eq!((code, &said["ok"]), (200, &json!(true)), "{said}");
    assert_eq!(
        state(&w),
        "in_review",
        "Review now on staged fixes reviews them"
    );
    let start = session(&w, &["review", "self-start", "orders", "167"]);
    assert_eq!(start.code, 0, "{}", start.err);
    assert!(
        start.out.contains("fix.txt") && start.out.contains("+fixed it"),
        "the review reads the staged change: {}",
        start.out
    );
    assert!(
        start.out.contains(F1),
        "the earlier findings are listed: {}",
        start.out
    );
    let file = file_of(&start);
    write_findings(&file, &remote.head, json!([]), json!([]));
    one_line(&session(
        &w,
        &["review", "self-end", "orders", "167", "--file", &file],
    ));
    assert_eq!(
        state(&w),
        "staged",
        "nothing new: the fixes still wait for the push"
    );
    server.stop();
    session_ends(&w);

    // Private review on, Auto-push on: the push carries the fixes, and the new head starts a review by itself
    one_line(&prw(&w, T5, &["mine-review-on"]));
    one_line(&prw(&w, T5, &["switch", "orders#167", "auto_push", "on"]));
    check(&w, T5);
    assert_eq!(state(&w), "in_review", "the push carried the fixes");
    assert_ne!(remote.branch_head(&w.s), remote.head);
    assert!(
        wait(|| w.state_of(REVIEW) == "working"),
        "the new head starts the review by itself: {}",
        w.state_of(REVIEW)
    );
    github(&w, &remote.branch_head(&w.s));
    check(&w, T6);
    assert_eq!(w.sessions().len(), 1, "one review, not one per check");

    // a "fixes staged" word handed after its push asks the review nothing
    let late = refused(&prw(&w, T6, &["fixes-staged", "orders", "167"]));
    assert!(late.contains("167"), "{late}");
    let start = session(&w, &["review", "self-start", "orders", "167"]);
    assert_eq!(start.code, 0, "{}", start.err);
    assert!(
        start.out.contains("staged work: none"),
        "the push carried them: {}",
        start.out
    );
    assert!(start.out.contains(F1), "{}", start.out);
    let file = file_of(&start);
    write_findings(
        &file,
        &remote.branch_head(&w.s),
        json!([{"file": "b.txt", "line": 1, "title": "A new thing", "problem": "Check it.",
                "fix": "", "severity": "minor"}]),
        json!([F1]),
    );
    one_line(&session(
        &w,
        &["review", "self-end", "orders", "167", "--file", &file],
    ));
    let items = w.s.prw(&["state", "items", "orders#167", "--json"]).json();
    let of = |id: &str| {
        items["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["item"] == id)
            .unwrap_or_else(|| panic!("no {id}"))["state"]
            .clone()
    };
    assert_eq!(of(F1), "done", "the push carried it and the review read it");
    assert_eq!(of("orders-167-f3"), "open");
    assert_eq!(state(&w), "fixing");
    assert_eq!(
        prw(&w, T6, &["queue-order"]).out,
        "",
        "nothing waits for a pass"
    );
    session_ends(&w);

    // the thread with the fix session that holds the PR: Send reaches it, Stop telling holds it back, Tell again lifts that
    let fix = w.start(
        "fix5",
        "fix",
        &[
            "--repo", "orders", "--pr", "167", "--ticket", "ORD-5", "--folder", folder,
        ],
    );
    let holder = fix["id"].as_str().unwrap().to_string();
    let server = serve(&w, T6);
    let tell = |what: &str| {
        let body = json!({"action": "thread-tell", "repo": "orders", "pr": 167, "do": what, "session": holder});
        server.api("POST", "/api/action", &body).json()
    };
    let send = || press(&server, "thread-send").1;
    assert_eq!(send()["ok"], true);
    assert_eq!(tell("stop")["ok"], true);
    let held = send();
    assert_eq!(held["ok"], false, "{held}");
    assert!(
        held["message"].as_str().unwrap().contains("Tell again"),
        "{held}"
    );
    assert_eq!(tell("again")["ok"], true);
    assert_eq!(send()["ok"], true);
    server.stop();

    // the whole way, GitHub saw no write
    assert!(writes(&w).is_empty(), "{:?}", writes(&w));
}

#[test]
fn a_review_word_takes_the_short_name_the_full_name_and_owner_slash_name() {
    let w = World::new(
        r#"{"me": "me", "repos": [{"repo": "acme/team-orders", "name": "orders"}]}"#,
    );
    for name in ["orders", "team-orders", "acme/team-orders"] {
        let run = session(&w, &["review", "status", name, "171"]);
        assert_eq!(
            (run.code, run.out.trim()),
            (0, "free"),
            "{name}: {}",
            run.err
        );
    }
    let said = refused(&session(&w, &["review", "status", "orders", "171"]));
    assert!(said.contains("is not a repo prw watches"), "{said}");
}

#[test]
fn review_now_moves_nothing_while_a_fix_session_works_and_the_start_moves_the_pr() {
    let w = World::new(CONFIG);
    let remote = remote(&w.s);
    github(&w, &remote.head);
    check(&w, T0);
    check(&w, T1);
    let server = serve(&w, T2);
    assert_eq!(press(&server, "review-mine").1["ok"], true);
    let start = session(&w, &["review", "self-start", "orders", "167"]);
    let file = file_of(&start);
    write_findings(
        &file,
        &remote.head,
        json!([{"file": "b.txt", "line": 1, "title": "Rename the thing", "problem": "The name lies.",
                "fix": "let total = 1;", "severity": "critical"}]),
        json!([]),
    );
    one_line(&session(
        &w,
        &["review", "self-end", "orders", "167", "--file", &file],
    ));
    session_ends(&w);
    assert_eq!(state(&w), "fixing", "findings make Fixing");

    // the fix session works the PR: Review now queues the pass and the PR stays Fixing, owned by that session
    let folder = w.folder("fix");
    let fix = w.start(
        "fix",
        "fix",
        &[
            "--repo",
            "orders",
            "--pr",
            "167",
            "--ticket",
            "ORD-5",
            "--folder",
            folder.to_str().unwrap(),
        ],
    );
    let holder = fix["id"].as_str().unwrap().to_string();
    let (code, said) = press(&server, "review-mine");
    assert_eq!((code, &said["ok"]), (200, &json!(true)), "{said}");
    assert_eq!(
        said["message"],
        format!("orders #167: queued, waits for {holder} to close"),
        "{said}"
    );
    assert!(said["busy"].is_null(), "{said}");
    assert_eq!(state(&w), "fixing", "the press moves nothing");
    let cards = w.s.prw(&["cards", "--json"]).json();
    let card = cards["cards"]
        .as_array()
        .unwrap()
        .iter()
        .find(|card| card["key"] == "orders#167")
        .cloned()
        .expect("the card");
    assert!(card["queued"].is_object(), "its pass is queued: {card}");

    // the fix session closes: the review really starts, and only then the PR is In review
    w.s.prw(&["send", &holder, "quit"]);
    assert!(
        wait(|| w.session(&holder).is_none()),
        "the fix session ended"
    );
    check(&w, T3);
    assert!(w.session(REVIEW).is_some(), "the review started");
    assert_eq!(state(&w), "in_review", "the start moved it");
    server.stop();
}
