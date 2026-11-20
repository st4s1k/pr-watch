//! The world of the review tests: a repo with four PRs of others waiting for a pass, the hours and limits that hold them,
//! and `prw` run at a given time with the fake claude.
#![allow(dead_code)]
use super::session_id;
use prw_core::session::Kind;
use serde_json::{json, Value};
use testkit::{Run, Sandbox};

use super::ghworld::{answer, node, world_for};
use super::server::Server;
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
    github_with(w, json!({"additions": 12, "deletions": 0}));
}

/// `github`, with PR 201 as `pr_201` says (for example, with a lock review of yours standing on it).
pub fn github_with(w: &World, pr_201: Value) {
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
        (201, node(201, "ann", "Fix a thing", pr_201)),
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

/// The session's own first prompt word comes from its host a moment after the start: wait for it, or it lands after a
/// later idle and the session is working again.
pub fn prompted(w: &World, id: &str) {
    assert!(
        super::wait(|| w.state_of(id) == "working"),
        "the session heard its prompt: {}",
        w.state_of(id)
    );
}

/// The session watch (`prw serve` runs it) has told session `id` its open items and looked at it: what it leaves in
/// `watchsign`. Until then an idle session with work open is held, its pass is not ended idle.
pub fn watch_looked(w: &World, id: &str) {
    let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
    let began: i64 = db
        .query_row("SELECT began FROM sessions WHERE id = ?1", [id], |row| {
            row.get(0)
        })
        .unwrap();
    db.execute(
        "INSERT INTO serve (name, value) VALUES (?1, ?2) ON CONFLICT (name) DO UPDATE SET value = excluded.value",
        [
            format!("note:watchsign:{id}"),
            format!("{began}:idle-open:{began}:looked"),
        ],
    )
    .unwrap();
}

/// The ids of the review sessions that run.
pub fn running(w: &World) -> Vec<String> {
    let mut ids: Vec<String> = w
        .sessions()
        .iter()
        .filter(|one| one["kind"] == "review")
        .map(|one| one["id"].as_str().unwrap().to_string())
        .collect();
    ids.sort();
    ids
}

pub fn serve(w: &World, now: &str) -> Server {
    let (args, log) = (w.log("rev-args"), w.log("rev"));
    let mut env = tag_env(&args, &log).to_vec();
    env.extend([("PRW_NOW", now), ("PRW_ZONE_OFFSET_MINUTES", "0")]);
    Server::start(&w.s, &env)
}

pub fn status(server: &Server) -> Value {
    server.api("GET", "/api/status", &json!({})).json()
}

/// The card of PR `number` of orders in the repo list.
pub fn card(state: &Value, number: u64) -> Value {
    state["repos"][0]["prs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["number"] == number)
        .cloned()
        .unwrap_or_else(|| panic!("no PR {number} in {state:#}"))
}

/// A teammate's PR's Stages map as `/api/map/review` answers it.
pub fn map_of(server: &Server, repo: &str, number: u64) -> Value {
    let reply = server.api(
        "GET",
        &format!("/api/map/review?repo={repo}&number={number}"),
        &json!({}),
    );
    assert_eq!(reply.code, 200, "{}", reply.body);
    reply.json()
}

/// The `now` of that map.
pub fn map_now(server: &Server, repo: &str, number: u64) -> Value {
    map_of(server, repo, number)["now"].clone()
}

/// GitHub's world: PR 205 of eve, reviewed by you at its head at 09:00, as `extra` changes it.
pub fn reviewed_pr(w: &World, extra: Value) {
    let mut fields = json!({"additions": 8, "deletions": 0, "reviews": {"nodes": [
        {"id": "r1", "state": "COMMENTED", "body": "Looks fine, one thing to watch.", "submittedAt": "2026-11-02T09:00:00Z",
         "createdAt": "2026-11-02T09:00:00Z", "author": {"login": "me"}, "commit": {"oid": "h205"}}]}});
    for (name, value) in extra.as_object().expect("extra") {
        fields[name] = value.clone();
    }
    let prs = [(205, node(205, "eve", "Fix a thing", fields))];
    w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "205\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&prs).to_string()),
        ]})
        .to_string(),
    );
}

pub fn guard(s: &Sandbox, kind: &str, call: Value) -> testkit::Run {
    let folder = s.home().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let limits =
        json!({"kind": kind, "folders": [folder.to_str().unwrap()], "jira_keys": []}).to_string();
    let mut call = call;
    call["cwd"] = json!(folder.to_str().unwrap());
    s.prw_with(
        &[(
            "PR_WATCH_BACKGROUND",
            session_id(Kind::Review, "", "orders", "201"),
        )],
        &call.to_string(),
        &["guard", &limits],
    )
}

pub fn bash(s: &Sandbox, command: &str) -> testkit::Run {
    guard(
        s,
        "review",
        json!({"tool_name": "Bash", "tool_input": {"command": command}}),
    )
}
