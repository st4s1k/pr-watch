#![allow(dead_code)]
use super::session_id;
use prw_core::session::Kind;
use serde_json::{json, Value};
use testkit::{Run, Sandbox};

use super::ghworld::{answer, api, node, open_list, pr_facts, user, world_for};
use super::server::Server;
use super::{tag_env, wait, World};

pub const T1: &str = "2026-11-02T10:00:00Z";
pub const T1_5: &str = "2026-11-02T10:05:00Z";
pub const T1_10: &str = "2026-11-02T10:10:00Z";
pub const T2: &str = "2026-11-02T20:00:00Z";
pub const T3: &str = "2026-11-03T07:00:00Z";
pub const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "after_hours_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "working_hours": {"on": true, "from": "09:00", "to": "17:00"},
    "auto_review": {"on": true, "max_lines": 100, "max_per_day": 2, "at_once": {"prs": 1, "mine": 1}}}"#;

pub fn github(w: &World) {
    github_with(w, &json!({"additions": 12, "deletions": 0}));
}

pub fn github_with(w: &World, pr_201: &Value) {
    let pr = |number: u32, by: &str, lines: u32| {
        (
            number,
            node(
                number,
                by,
                "Fix a thing",
                &json!({"additions": lines, "deletions": 0}),
            ),
        )
    };
    let prs = [
        (201, node(201, "ann", "Fix a thing", pr_201)),
        pr(202, "bob", 20),
        pr(203, "cy", 500),
        pr(204, "dee", 30),
        (
            205,
            node(
                205,
                "eve",
                "Fix a thing",
                &json!({"additions": 8, "deletions": 0, "reviews": {"nodes": [
                    {"author": {"login": "me"}, "state": "COMMENTED", "commit": {"oid": "a000205"}}]}}),
            ),
        ),
    ];
    let mut answers = vec![
        user("me"),
        open_list("acme/orders", &[201, 202, 203, 204, 205]),
        answer(
            &["api", "graphql"],
            &["name=orders"],
            &world_for(&prs).to_string(),
        ),
    ];
    answers.extend(pass_201());
    answers.extend(pass_answers("orders", 202, "bob"));
    answers.extend(pass_answers("orders", 203, "cy"));
    answers.extend(pass_answers("orders", 204, "dee"));
    answers.extend(pass_answers("orders", 205, "eve"));
    w.s.world(&json!({ "answers": answers }).to_string());
}

pub fn pass_201() -> Vec<serde_json::Value> {
    pass_answers("orders", 201, "ann")
}

pub fn pass_answers(repo: &str, number: u32, author: &str) -> Vec<serde_json::Value> {
    let pr = format!("repos/acme/{repo}/pulls/{number}");
    let reviews = format!("{pr}/reviews");
    let issue_comments = format!("repos/acme/{repo}/issues/{number}/comments");
    let dismissals = format!("{reviews}/9001/dismissals");
    let dismissed = format!("{reviews}/9001");
    vec![
        api(
            &format!("GET {dismissed}"),
            &[],
            r#"{"state":"CHANGES_REQUESTED"}"#,
        ),
        json!({"call": format!("GET {reviews}?"), "body": [
            {"id": 9001, "user": {"login": "me"}, "state": "DISMISSED", "commit_id": format!("a{number:06}"),
             "body": "**Reviewed** · finished 10:00 UTC"},
        ]}),
        pr_facts(
            &format!("acme/{repo}"),
            number,
            "open",
            &format!("a{number:06}"),
            author,
            "main",
            "main",
        ),
        json!({"call": format!("POST {reviews}"), "has": ["event=REQUEST_CHANGES"], "body": {"id": 9001}}),
        json!({"call": format!("POST {reviews}"), "has": ["event=COMMENT"], "body": {"id": 9002}}),
        json!({"call": format!("PUT {dismissals}"), "body": {}}),
        json!({"call": format!("PUT {dismissed}"), "body": {}}),
        json!({"call": format!("POST {issue_comments}"), "body": {"id": 7001}}),
    ]
}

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

pub fn prompted(w: &World, id: &str) {
    assert!(
        super::wait(|| w.state_of(id) == "working"),
        "the session heard its prompt: {}",
        w.state_of(id)
    );
}

pub fn watch_looked(w: &World, id: &str) {
    let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
    let began: i64 = db
        .rx()
        .query_row("SELECT began FROM sessions WHERE id = ?1", [id], |row| {
            row.get(0)
        })
        .unwrap();
    db.write(|tx| tx.exec(
        "INSERT INTO serve (name, value) VALUES (?1, ?2) ON CONFLICT (name) DO UPDATE SET value = excluded.value",
        [
            format!("note:watchsign:{id}"),
            format!("{began}:idle-open:{began}:looked"),
        ],
    ))
    .unwrap();
}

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

pub fn status_until(server: &Server, mut reached: impl FnMut(&Value) -> bool) -> Value {
    let mut state = Value::Null;
    wait(|| {
        state = status(server);
        reached(&state)
    });
    state
}

pub fn card(state: &Value, number: u64) -> Value {
    state["repos"][0]["prs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["number"] == number)
        .cloned()
        .unwrap_or_else(|| panic!("no PR {number} in {state:#}"))
}

pub fn map_of(server: &Server, repo: &str, number: u64) -> Value {
    let reply = server.api(
        "GET",
        &format!("/api/map/review?repo={repo}&number={number}"),
        &json!({}),
    );
    assert_eq!(reply.code, 200, "{}", reply.body);
    reply.json()
}

pub fn map_now(server: &Server, repo: &str, number: u64) -> Value {
    map_of(server, repo, number)["now"].clone()
}

pub fn reviewed_pr(w: &World, extra: &Value) {
    let mut fields = json!({"additions": 8, "deletions": 0, "reviews": {"nodes": [
        {"id": "r1", "state": "COMMENTED", "body": "Looks fine, one thing to watch.", "submittedAt": "2026-11-02T09:00:00Z",
         "createdAt": "2026-11-02T09:00:00Z", "author": {"login": "me"}, "commit": {"oid": "a000205"}}]}});
    for (name, value) in extra.as_object().expect("extra") {
        fields[name] = value.clone();
    }
    let prs = [(205, node(205, "eve", "Fix a thing", &fields))];
    w.s.world(
        &json!({"answers": [
            user("me"),
            open_list("acme/orders", &[205]),
            answer(&["api", "graphql"], &["name=orders"], &world_for(&prs).to_string()),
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
        json!({"tool_name": "Bash", "tool_input": {"command": command, "description": "Run command — to check the PR"}}),
    )
}
