//! What the page reads of a review that took your approval (Approve again) and of the session lines of a PR of yours
//! (the switch, part 5). `prw` runs as a program with the fake gh and the fake claude.
use crate::common;

use common::ghworld::{answer, node, world_for};
use common::gitworld::kept;
use common::server::Server;
use common::shape::reads;
use common::World;
use serde_json::{json, Value};

const FULL: &str = r#"{"me": "me", "check_interval": 0, "review_level": "full",
    "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
const REVIEWS: &str = "repos/acme/orders/pulls/301/reviews";

fn status(server: &Server) -> Value {
    let said = server.api("GET", "/api/status", &json!({}));
    assert_eq!(said.code, 200, "{}", said.body);
    said.json()
}

fn pr(state: &Value, number: u64) -> Value {
    state["repos"][0]["prs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["number"] == number)
        .cloned()
        .unwrap_or_else(|| panic!("no PR {number} in {state:#}"))
}

fn mine_at(state: &str) -> Value {
    json!({"author": {"login": "me"}, "state": state, "commit": {"oid": "h301"}})
}

/// GitHub's world: PR 301 of ann, with these reviews of yours on it, and what a pass posts.
fn github(w: &World, reviews: Vec<Value>) {
    let prs = [(
        301,
        node(
            301,
            "ann",
            "Fix a thing",
            json!({"reviews": {"nodes": reviews}}),
        ),
    )];
    w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "301\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&prs).to_string()),
            answer(&["api", "repos/acme/orders/pulls/301"], &[], "open\th301\tann\tmain\n".into()),
            answer(&["api", REVIEWS], &["event=REQUEST_CHANGES"], "9001\n".into()),
            answer(&["api", REVIEWS], &["event=APPROVE"], "9003\n".into()),
            answer(&["api", &format!("{REVIEWS}/9001")], &[], "{}".into()),
            answer(&["api", &format!("{REVIEWS}/9001/dismissals")], &[], "{}".into()),
        ]})
        .to_string(),
    );
}

fn check(w: &World) {
    let run = w.run(&[], "", &["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
}

fn review(w: &World, words: &[&str]) {
    let run = w.run(&[("PR_WATCH_BACKGROUND", "s1")], "", words);
    assert_eq!(run.code, 0, "{}{}", run.out, run.err);
}

fn approvals(w: &World) -> usize {
    w.s.gh_calls()
        .iter()
        .filter(|call| call.join(" ").contains("event=APPROVE"))
        .count()
}

fn approve(server: &Server) -> Value {
    server
        .api(
            "POST",
            "/api/approve",
            &json!({"repo": "orders", "pr": 301, "head": "h301"}),
        )
        .json()
}

#[test]
fn a_review_that_took_your_approval_offers_approve_again_until_you_press_it_once() {
    let w = World::new(FULL);
    github(&w, vec![mine_at("APPROVED")]);
    check(&w);
    let server = Server::start(&w.s, &[]);
    let before = pr(&status(&server), 301);
    assert_eq!(before["approvalDropped"], Value::Null, "{before}");

    // a pass puts its lock over your approval and ends with no verdict: the approval is gone, the card says so
    review(&w, &["review", "start-pass", "orders", "301"]);
    review(
        &w,
        &[
            "review",
            "end-pass",
            "orders",
            "301",
            "--head",
            "h301",
            "--verdict",
            "none",
        ],
    );
    let lock = [
        mine_at("APPROVED"),
        mine_at("CHANGES_REQUESTED"),
        mine_at("DISMISSED"),
    ];
    github(&w, lock.to_vec());
    check(&w);
    let state = status(&server);
    reads(&state, "status");
    let card = pr(&state, 301);
    assert_eq!(card["approvalDropped"], "h301", "{card}");

    // Approve again posts your approval once, at that head, and the card stops offering it
    assert_eq!(approvals(&w), 0);
    assert_eq!(approve(&server)["ok"], true);
    assert_eq!(approvals(&w), 1);
    assert_eq!(approve(&server)["ok"], false, "once");
    assert_eq!(approvals(&w), 1);
    assert_eq!(pr(&status(&server), 301)["approvalDropped"], Value::Null);

    // GitHub counts your approval again: nothing was dropped
    github(&w, [lock.to_vec(), vec![mine_at("APPROVED")]].concat());
    check(&w);
    assert_eq!(pr(&status(&server), 301)["approvalDropped"], Value::Null);
}

#[test]
fn approve_again_waits_while_a_review_runs_and_while_your_change_request_stands() {
    let w = World::new(FULL);
    github(&w, vec![mine_at("APPROVED")]);
    check(&w);
    let server = Server::start(&w.s, &[]);
    review(&w, &["review", "start-pass", "orders", "301"]);
    let running = approve(&server);
    assert_eq!(running["ok"], false, "{running}");
    assert!(
        running["message"].as_str().unwrap_or("").contains("review"),
        "{running}"
    );
    assert_eq!(approvals(&w), 0);

    // the pass asks for changes: that request stands, so the approval is not offered again
    review(
        &w,
        &[
            "review",
            "end-pass",
            "orders",
            "301",
            "--head",
            "h301",
            "--verdict",
            "request",
        ],
    );
    let asked = [mine_at("APPROVED"), mine_at("CHANGES_REQUESTED")];
    github(&w, asked.to_vec());
    check(&w);
    assert_eq!(pr(&status(&server), 301)["approvalDropped"], Value::Null);
    assert_eq!(approve(&server)["ok"], false);
    assert_eq!(approvals(&w), 0);
}

const FIXING: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_review": {"models": {"fix": {"model": "sonnet", "effort": "high"}}}}"#;
const T0: &str = "2026-11-02T10:00:00Z";
const T1: &str = "2026-11-02T10:01:00Z";
const T3: &str = "2026-11-02T10:03:00Z";
const T6: &str = "2026-11-02T10:06:00Z";
const T30: &str = "2026-11-02T10:30:00Z";
const FIX: &str = "ORD-5-orders-167-fix";

/// GitHub's world: PR 167 of yours with a finding of yours and a comment of a teammate.
fn mine_github(w: &World) {
    let thread = |id: &str, by: &str, body: &str| {
        json!({"id": id, "isResolved": false, "isOutdated": false, "path": "b.txt", "line": 1,
            "comments": {"nodes": [{"author": {"login": by, "name": by}, "body": body,
                "url": format!("https://github.com/acme/orders/pull/167#{id}"), "createdAt": "2026-11-02T09:00:00Z"}]}})
    };
    let fields = json!({"reviewThreads": {"nodes": [thread("PRRT_me", "me", "rename it"), thread("t-1", "ann", "why?")]}});
    let prs = [(167, node(167, "me", "ORD-5 Add the thing", fields))];
    w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "167\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&prs).to_string()),
        ]})
        .to_string(),
    );
}

fn at(w: &World, now: &str, words: &[&str]) -> testkit::Run {
    *w.now.borrow_mut() = now.into();
    let run = w.run(&[], "", words);
    assert_eq!(run.code, 0, "{words:?}: {}{}", run.out, run.err);
    run
}

fn serve(w: &World, now: &str) -> Server {
    Server::start(&w.s, &[("PRW_NOW", now)])
}

fn card(server: &Server) -> Value {
    let state = status(server);
    reads(&state, "status");
    state["myPrs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["number"] == 167)
        .cloned()
        .unwrap_or_else(|| panic!("no PR 167 in {state:#}"))
}

fn tell(server: &Server, body: Value) -> Value {
    let mut body = body;
    body["action"] = json!("thread-tell");
    body["repo"] = json!("orders");
    body["pr"] = json!(167);
    server.api("POST", "/api/action", &body).json()
}

#[test]
fn the_session_told_and_who_is_on_each_item_as_the_card_reads_them() {
    let w = World::new(FIXING);
    mine_github(&w);
    at(&w, T0, &["check", "--once"]);
    at(&w, T0, &["switch", "orders#167", "auto_fix", "on"]);
    let job = kept(&w.s, "orders#167")["job"]
        .as_str()
        .unwrap()
        .to_string();
    at(
        &w,
        T0,
        &[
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
        ],
    );

    // nobody is on the PR: its items wait for a session
    let server = serve(&w, T0);
    let waiting = card(&server);
    assert_eq!(waiting["thread"]["tell"]["state"], "none", "{waiting}");
    assert_eq!(waiting["thread"]["owners"]["f1"]["kind"], "waits");
    assert_eq!(waiting["thread"]["owners"]["c1"]["kind"], "waits");
    server.stop();

    // a fix session holds the PR and is told its work at the next check: sent, with the time
    let folder = w.folder("fix");
    w.start(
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
    at(&w, T1, &["check", "--once"]);
    let server = serve(&w, T6);
    let told = card(&server);
    let line = &told["thread"]["tell"];
    assert_eq!(
        (
            line["state"].as_str(),
            line["session"].as_str(),
            line["name"].as_str()
        ),
        (Some("started"), Some(FIX), Some(FIX)),
        "{told}"
    );
    assert_eq!(
        (
            line["ours"].as_bool(),
            line["ticket"].as_str(),
            line["number"].as_u64()
        ),
        (Some(true), Some("ORD-5"), Some(167))
    );
    assert_eq!(line["told"]["at"], T1, "{line}");
    assert_eq!(line["ids"], json!(["f1", "c1"]));
    let sent = &told["thread"]["owners"]["f1"];
    assert_eq!(
        (
            sent["kind"].as_str(),
            sent["who"].as_str(),
            sent["at"].as_str()
        ),
        (Some("sent"), Some(FIX), Some(T1)),
        "{sent}"
    );

    // it reads f1: on it since then; the comment it has not read stays sent
    at(&w, T3, &["ack", "orders", "167", "f1"]);
    let reading = card(&server);
    let on = &reading["thread"]["owners"]["f1"];
    assert_eq!(
        (on["kind"].as_str(), on["since"].as_str()),
        (Some("on it"), Some(T3)),
        "{on}"
    );
    assert_eq!(reading["thread"]["owners"]["c1"]["kind"], "sent");
    assert_eq!(
        reading["thread"]["owners"]["c1"]["comment"], true,
        "a teammate's comment goes by its own words"
    );

    // 29 minutes with no answer: stuck, and the first one carries the move
    server.stop();
    let server = serve(&w, T30);
    let stuck = card(&server);
    let owner = &stuck["thread"]["owners"]["c1"];
    assert_eq!(
        (owner["kind"].as_str(), owner["since"].as_str()),
        (Some("stuck"), Some(T1)),
        "{owner}"
    );
    assert_eq!(
        (owner["acts"].as_str(), &owner["ids"]),
        (Some("stuck"), &json!(["c1"]))
    );
    assert_eq!(
        stuck["thread"]["owners"]["f1"]["kind"], "on it",
        "it answered f1"
    );

    // the page names a comment by its label: sending c1 finds the comment, and an id of no work finds none
    let send = |ids: Value| {
        server
            .api(
                "POST",
                "/api/action",
                &json!({"action": "thread-send", "repo": "orders", "pr": 167, "ids": ids}),
            )
            .json()
    };
    assert_eq!(send(json!(["c1"]))["ok"], true);
    assert_eq!(send(json!(["c9"]))["ok"], false);

    // you stop telling it: the items wait, and Tell again goes back
    assert_eq!(
        tell(&server, json!({"do": "stop", "session": FIX, "name": FIX}))["ok"],
        true
    );
    let stopped = card(&server);
    assert_eq!(stopped["thread"]["tell"]["state"], "stopped", "{stopped}");
    assert_eq!(stopped["thread"]["owners"]["f1"]["kind"], "waits");
    assert_eq!(
        tell(&server, json!({"do": "again", "session": FIX, "name": FIX}))["ok"],
        true
    );
    assert_eq!(card(&server)["thread"]["tell"]["state"], "started");

    // Auto-fix off for the PR: nothing goes to a session by itself
    at(&w, T6, &["switch", "orders#167", "auto_fix", "off"]);
    assert_eq!(card(&server)["thread"]["tell"]["state"], "off");
    at(&w, T6, &["switch", "orders#167", "auto_fix", "on"]);

    // the ticket's own session hears none of the PR's work: the fix session still holds it
    w.start(
        "plan",
        "plan",
        &[
            "--repo",
            "orders",
            "--ticket",
            "ORD-5",
            "--folder",
            w.folder("plan").to_str().unwrap(),
        ],
    );
    let plan = card(&server);
    assert_eq!(plan["thread"]["tell"]["state"], "started", "{plan}");
    assert_eq!(plan["thread"]["tell"]["session"], FIX);
    server.stop();
}

/// GitHub's world: PR 167 of yours with no finding and no comment of a teammate.
fn quiet_github(w: &World) {
    let prs = [(167, node(167, "me", "ORD-5 Add the thing", json!({})))];
    w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "167\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&prs).to_string()),
        ]})
        .to_string(),
    );
}

#[test]
fn a_card_has_no_tell_while_no_session_is_told_and_no_work_waits() {
    let w = World::new(FIXING);
    quiet_github(&w);
    at(&w, T0, &["check", "--once"]);
    at(&w, T0, &["switch", "orders#167", "auto_fix", "on"]);
    let server = serve(&w, T0);
    let quiet = card(&server);
    assert!(quiet["thread"]["tell"].is_null(), "{quiet}");
    server.stop();

    // one open comment: the work waits for a session, Auto-fix is on and none is told
    mine_github(&w);
    at(&w, T1, &["check", "--once"]);
    let server = serve(&w, T1);
    let waiting = card(&server);
    assert_eq!(waiting["thread"]["tell"]["state"], "none", "{waiting}");
    server.stop();
}

/// GitHub's world: PR 167 with one open comment of a teammate.
fn one_comment(w: &World) {
    let say = |by: &str, body: &str, at: &str| {
        json!({"author": {"login": by, "name": by}, "body": body,
            "url": format!("https://github.com/acme/orders/pull/167#{at}"), "createdAt": "2026-11-02T09:00:00Z"})
    };
    let nodes = vec![say("ann", "why?", "t-1")];
    let thread = json!({"id": "t-1", "isResolved": false, "isOutdated": false, "path": "b.txt", "line": 1,
        "comments": {"nodes": nodes}});
    let fields = json!({"reviewThreads": {"nodes": [thread]}});
    let prs = [(167, node(167, "me", "ORD-5 Add the thing", fields))];
    w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "167\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&prs).to_string()),
        ]})
        .to_string(),
    );
}

#[test]
fn a_card_whose_only_comment_is_answered_has_no_not_ready_row_and_an_open_one_has() {
    let w = World::new(FIXING);
    one_comment(&w);
    at(&w, T0, &["check", "--once"]);
    at(&w, T0, &["switch", "orders#167", "auto_fix", "on"]);
    let server = serve(&w, T0);
    // you closed it by hand: no work for a session
    let mark = json!({"repo": "orders", "pr": 167, "id": "t-1", "mark": "done"});
    assert_eq!(
        server.api("POST", "/api/teamcomments/mark", &mark).json()["ok"],
        true
    );
    let answered = card(&server);
    assert!(answered["thread"]["tell"].is_null(), "{answered}");
    assert!(answered["thread"]["owners"].as_object().unwrap().is_empty());
    let mark = json!({"repo": "orders", "pr": 167, "id": "t-1", "mark": ""});
    assert_eq!(
        server.api("POST", "/api/teamcomments/mark", &mark).json()["ok"],
        true
    );
    let open = card(&server);
    assert_eq!(open["thread"]["tell"]["state"], "none", "{open}");
    assert!(open["thread"]["tell"].get("menu").is_none(), "{open}");
    assert!(open["thread"]["tell"]["holds"].is_null(), "{open}");
    server.stop();
}

#[test]
fn the_row_names_your_session_that_holds_the_ticket_while_a_comment_is_open() {
    let w = World::new(FIXING);
    one_comment(&w);
    at(&w, T0, &["check", "--once"]);
    at(&w, T0, &["switch", "orders#167", "auto_fix", "on"]);
    let held = crate::tickets::claimed_ticket::yours(&w, "ORD-5 void flag", &w.folder("elsewhere"));
    let server = serve(&w, T1);
    let holding = card(&server);
    assert_eq!(
        holding["thread"]["tell"]["holds"], "ORD-5 void flag",
        "{holding}"
    );
    server.stop();
    std::fs::remove_file(held).unwrap();
}

const T9: &str = "2026-11-02T10:09:59Z";
const T10: &str = "2026-11-02T10:10:00Z";

/// A world with PR 167 in Fixing since T0, a teammate's comment open and nobody on it.
fn fixing_since_t0() -> World {
    let w = World::new(FIXING);
    mine_github(&w);
    at(&w, T0, &["check", "--once"]);
    assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
    w
}

fn starts_at(w: &World, now: &str) -> Value {
    let server = serve(w, now);
    let tell = card(&server)["thread"]["tell"].clone();
    server.stop();
    tell["startsAt"].clone()
}

#[test]
fn a_card_in_fixing_says_when_the_fix_session_starts_until_the_wait_is_over() {
    let w = fixing_since_t0();
    at(&w, T0, &["switch", "orders#167", "auto_fix", "on"]);
    assert_eq!(starts_at(&w, T0), T10);
    assert_eq!(starts_at(&w, T9), T10);
    assert!(starts_at(&w, T10).is_null());
}

#[test]
fn a_card_with_auto_fix_off_never_says_a_fix_session_starts() {
    let w = fixing_since_t0();
    assert!(starts_at(&w, T0).is_null());
    assert!(starts_at(&w, T10).is_null());
}
