use crate::common;

use common::ghworld::{open_list, user, world_for};
use common::server::Server;
use common::shape::reads;
use common::PRW;
use serde_json::{json, Value};
use testkit::Sandbox;

#[test]
fn app_backend_saves_ui_refuses_unknown_and_stops_on_quit() {
    let s = Sandbox::new(PRW);
    s.config(r#"{"title": "Test <PR> Watch"}"#);
    let server = Server::start(&s, &[]);

    assert_eq!(
        server
            .look_save(&prw_answers::look::Look {
                theme: Some("cosmic".into()),
                ..Default::default()
            })
            .json()["ok"],
        true
    );
    assert_eq!(
        server
            .look_save(&prw_answers::look::Look {
                theme: Some("No Good".into()),
                ..Default::default()
            })
            .code,
        400
    );

    let nothing = server.api("GET", "/api/nothing-yet", &json!({}));
    assert_eq!(nothing.code, 404);
    assert!(nothing.json()["message"].as_str().unwrap().len() > 3);

    let quit = s.prw(&["quit"]);
    assert_eq!(quit.code, 0, "{}", quit.err);
    assert!(
        common::wait(|| !server.is_running()),
        "ticket-workflow quit stops the runtime"
    );
    server.stop();
}

const T0: &str = "2026-11-02T10:00:00Z";

fn node(number: u32, author: &str, title: &str, extra: &Value) -> Value {
    let mut node = json!({
        "number": number, "title": title, "headRefName": format!("feature/x-{number}"), "baseRefName": "main",
        "headRefOid": format!("a{number:06}"), "isDraft": false, "merged": false, "closed": false,
        "mergeable": "MERGEABLE", "mergeStateStatus": "CLEAN", "additions": 10, "deletions": 2,
        "author": {"login": author, "name": format!("Name of {author}")},
        "reviewRequests": {"nodes": []}, "reviews": {"nodes": []}, "reviewThreads": {"nodes": []},
        "commits": {"nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": []}}}}]},
    });
    for (name, value) in extra.as_object().expect("extra") {
        node[name] = value.clone();
    }
    crate::common::ghworld::whole_node(node)
}

fn answer(_args: &[&str], has: &[&str], stdout: &str) -> Value {
    json!({"call": "POST graphql", "has": has, "body": stdout})
}

fn world(s: &Sandbox) {
    s.config(r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}, {"repo": "acme/auth", "name": "auth"}], "check_interval": 0,
        "auto_review": {"on": false}}"#);
    let thread = |resolved: bool| json!({"isResolved": resolved, "comments": {"nodes": [{"author": {"login": "me"}}]}});
    let said = |id: &str, by: &str| {
        json!({"id": id, "isResolved": false, "isOutdated": false, "path": "src/a.rs", "line": 7,
        "comments": {"nodes": [{"author": {"login": by, "name": format!("Name of {by}")}, "body": "Why?", "url": format!("https://x/{id}"), "createdAt": "2026-10-30T09:00:00Z"}]}})
    };
    let review = json!({"nodes": [{"author": {"login": "me"}, "state": "COMMENTED", "commit": {"oid": "a000167"}}]});
    let orders = world_for(&[
        (
            167,
            node(
                167,
                "me",
                "ORD-5 Add the thing",
                &json!({"reviews": review, "reviewThreads": {"nodes": [thread(false), thread(false), thread(true),
            said("T1", "lena"), said("T2", "omar"), said("T3", "lena")]}}),
            ),
        ),
        (
            170,
            node(170, "me", "Move it", &json!({"mergeStateStatus": "BEHIND"})),
        ),
    ]);
    let auth = world_for(&[(
        9,
        node(
            9,
            "dana",
            "Fix the auth thing",
            &json!({"headRefName": "bugfix/auth-12-x"}),
        ),
    )]);
    s.world(
        &json!({"answers": [
            user("me"),
            open_list("acme/orders", &[167, 170]),
            open_list("acme/auth", &[9]),
            answer(&["api", "graphql"], &["name=orders"], &orders.to_string()),
            answer(&["api", "graphql"], &["name=auth"], &auth.to_string()),
        ]})
        .to_string(),
    );
}

fn merged(s: &Sandbox) {
    let orders = world_for(&[
        (167, node(167, "me", "ORD-5 Add the thing", &json!({}))),
        (
            170,
            node(
                170,
                "me",
                "Move it",
                &json!({"merged": true, "closed": true}),
            ),
        ),
    ]);
    s.world(&json!({"answers": [
        user("me"),
        open_list("acme/orders", &[167]),
        open_list("acme/auth", &[9]),
        answer(&["api", "graphql"], &["name=orders"], &orders.to_string()),
        answer(&["api", "graphql"], &["name=auth"], &world_for(&[(9, node(9, "dana", "Fix the auth thing", &json!({})))]).to_string()),
    ]}).to_string());
    let run = s.prw_with(&[("PRW_NOW", T0)], "", &["check", "--once", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
}

fn card<'a>(status: &'a Value, key: &str) -> &'a Value {
    let (repo, number) = key.split_once('#').unwrap();
    let number: u64 = number.parse().unwrap();
    status["myPrs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|card| card["repo"] == repo && card["number"] == number)
        .unwrap_or_else(|| panic!("no card {key} in {status:#}"))
}

#[test]
fn a_fixing_card_names_the_fix_session_while_auto_fix_is_on() {
    let s = Sandbox::new(PRW);
    world(&s);
    let run = s.prw_with(&[("PRW_NOW", T0)], "", &["check", "--once", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let on = s.prw(&["switch", "orders#167", "auto_fix", "on"]);
    assert_eq!(on.code, 0, "{}", on.err);
    let server = Server::start(&s, &[("PRW_NOW", T0)]);
    let status = server.api("GET", "/api/status", &json!({})).json();
    assert_eq!(
        card(&status, "orders#167")["stateName"],
        "Fixing · fix session"
    );
}

#[test]
fn prw_serve_gives_the_cards() {
    let s = Sandbox::new(PRW);
    for event in ["read", "plan"] {
        let moved = s.prw(&["state", "move", "step", "ORD-5", event, "--by", "session"]);
        assert_eq!(moved.code, 0, "{}", moved.err);
    }
    world(&s);
    for _ in 0..2 {
        let run = s.prw_with(&[("PRW_NOW", T0)], "", &["check", "--once", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }
    let server = Server::start(&s, &[("PRW_NOW", T0)]);
    let get = |path: &str| server.api("GET", path, &json!({}));

    let status = get("/api/status").json();
    reads(&status, "status");
    let fixing = card(&status, "orders#167");
    assert_eq!(fixing["stateName"], "Fixing · you");
    assert_eq!(
        card(&status, "orders#170")["stateName"],
        "Behind main · PR Watch"
    );
    assert_eq!(fixing["ticket"], "ORD-5");
    let missing = fixing["ready"]["missing"].as_array().unwrap();
    assert!(
        missing
            .iter()
            .any(|m| m["kind"] == "findings" && m["say"] == "2 findings · you"),
        "{missing:?}"
    );
    assert_eq!(fixing["ready"]["ready"], false);

    let from = &fixing["fromReviewers"];
    assert_eq!(from["count"], 3);
    assert_eq!(from["threads"].as_array().unwrap().len(), 3);
    assert_eq!(from["threads"][0]["path"], "src/a.rs");
    assert_eq!(from["threads"][0]["comments"][0]["text"], "Why?");
    assert_eq!(from["groups"][0]["by"], "lena");
    assert_eq!(from["groups"][0]["count"], 2);
    assert_eq!(from["groups"][1]["by"], "omar");
    let stages: Vec<(&str, &str)> = fixing["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (s["name"].as_str().unwrap(), s["state"].as_str().unwrap()))
        .collect();
    assert_eq!(
        stages,
        [
            ("Read", "done"),
            ("Plan", "run"),
            ("Build", "wait"),
            ("Test", "wait"),
            ("PR", "wait")
        ]
    );
    assert_eq!(card(&status, "orders#170")["steps"], json!([]));
    let auth = status["repos"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "auth")
        .unwrap();
    assert_eq!(
        auth["prs"][0]["section"], "not_reviewed",
        "auth#9 has no pass and no review request, so it waits in Not reviewed"
    );
    assert_eq!(
        auth["prs"][0]["state"], "waits_for_approval",
        "auth#9 waits quietly: never In review"
    );
    assert_eq!(auth["prs"][0]["url"], "https://github.com/acme/auth/pull/9");

    let calls = s.github_seen().len();
    let summary = get("/api/summary").json();
    reads(&summary, "summary");
    assert_eq!(summary["yourTurn"], 0);
    assert_eq!(s.github_seen().len(), calls, "the cards never call GitHub");

    let map = get("/api/map?repo=orders&number=167").json();
    reads(&map, "map");
    assert_eq!(map["now"]["state"], "Fixing");
    assert_eq!(
        map["toGo"].as_array().unwrap().last().unwrap()["state"],
        "Merged"
    );
    assert_eq!(get("/api/map?repo=orders&number=999").code, 404);

    let ticket = get("/api/map?ticket=ORD-5").json();
    reads(&ticket, "mapticket");
    assert_eq!(ticket["now"]["state"], "Planning");
    assert_eq!(ticket["prs"][0]["pr"], "orders#167");
    assert_eq!(
        ticket["toGo"].as_array().unwrap().last().unwrap()["state"],
        "Done"
    );
    assert_eq!(get("/api/map?ticket=NONE-1").code, 404);
    let public = s.prw(&["cards", "--json"]).json();
    reads(&public, "cards");
    assert_eq!(public["version"], 1);
    let same = public["cards"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["key"] == "orders#167")
        .unwrap();
    assert_eq!(same["stateName"], fixing["stateName"]);
    assert_eq!(same["ready"], fixing["ready"]);
    assert_eq!(public["cards"].as_array().unwrap().len(), 3);

    assert_eq!(status["merged"]["mine"], json!([]));
    merged(&s);
    let after = get("/api/status").json();
    reads(&after, "status");
    let list = after["merged"]["mine"].as_array().unwrap();
    assert_eq!(list.len(), 1, "{after:#}");
    assert_eq!(list[0]["title"], "Move it");
    assert_eq!(list[0]["branch"], "feature/x-170");
    assert_eq!(list[0]["url"], "https://github.com/acme/orders/pull/170");
    assert_eq!(after["merged"]["prs"], json!([]));
    server.stop();
}

#[test]
fn a_claimed_tickets_pr_names_the_claim_on_its_behind_main_row() {
    let s = Sandbox::new(PRW);
    s.config(
        r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0,
        "auto_review": {"on": false}}"#,
    );
    let behind = json!({"mergeStateStatus": "BEHIND"});
    let orders = world_for(&[
        (
            194,
            node(194, "me", "ABC-123 Remove the seed", &behind.clone()),
        ),
        (170, node(170, "me", "Move it", &behind)),
    ]);
    s.world(
        &json!({"answers": [
            user("me"),
            open_list("acme/orders", &[194, 170]),
            answer(&["api", "graphql"], &["name=orders"], &orders.to_string()),
        ]})
        .to_string(),
    );
    let claimed = s.prw(&["claim-ticket", "ABC-123"]);
    assert_eq!(claimed.code, 0, "{}{}", claimed.out, claimed.err);
    for _ in 0..2 {
        let run = s.prw_with(&[("PRW_NOW", T0)], "", &["check", "--once", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }
    let server = Server::start(&s, &[("PRW_NOW", T0)]);
    let status = server.api("GET", "/api/status", &json!({})).json();
    let behind_row = |key: &str| {
        card(&status, key)["ready"]["missing"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["kind"] == "behind")
            .cloned()
            .unwrap_or_else(|| panic!("no behind row on {key}: {status:#}"))
    };
    let own_card = card(&status, "orders#194");
    assert_eq!(own_card["ticketClaim"]["key"], "ABC-123");
    assert_eq!(own_card["ticketClaim"]["name"], "a terminal");
    assert_eq!(own_card["ticketClaim"]["line"], "Claimed by a terminal");
    assert_eq!(card(&status, "orders#170")["ticketClaim"], Value::Null);
    let behind_fold_row = own_card["mineFold"]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["kind"] == "behind")
        .unwrap();
    assert_eq!(behind_fold_row["owner"]["name"], "a terminal");
    assert_eq!(behind_fold_row["opens"]["now"], Value::Null);
    assert_eq!(behind_row("orders#170")["say"], "Behind main · PR Watch");
}

mod ground_and_door {
    use std::fs;
    use std::thread;

    use serde_json::Value;
    use testkit::{git_remote, FakeJira, Sandbox};

    const PRW: &str = env!("CARGO_BIN_EXE_ticket-workflow");

    fn names(list: &Value, key: &str) -> Vec<String> {
        list.as_array()
            .expect("a list")
            .iter()
            .map(|item| item[key].as_str().expect("a name").to_string())
            .collect()
    }

    #[test]
    fn the_ground_and_the_door() {
        let sandbox = Sandbox::new(PRW);

        let version = sandbox.prw(&["version", "--json"]);
        assert_eq!(version.code, 0);
        let version = version.json();
        assert_eq!(version["version"], 1);
        assert_eq!(version["prw"], env!("CARGO_PKG_VERSION"));
        assert_eq!(version["schema"], prw_store::store::SCHEMA);

        let unknown = sandbox.prw(&["frobnicate"]);
        assert_eq!(unknown.code, 2);
        assert_eq!(unknown.err.lines().count(), 1, "{}", unknown.err);
        assert_eq!(unknown.out, "");

        let find = sandbox.prw(&["libfile", "--find", "X"]);
        assert_eq!(find.code, 2);
        assert_eq!(find.err.lines().count(), 1, "{}", find.err);
        assert!(
            find.err.contains("after the path") && find.err.contains("Maven"),
            "{}",
            find.err
        );

        let paths = sandbox.prw(&["paths"]);
        let state = sandbox.state();
        assert_eq!(paths.code, 0);
        let lines: Vec<&str> = paths.out.lines().collect();
        assert_eq!(
            lines,
            [
                state.join("config.json").to_str().unwrap(),
                state.to_str().unwrap()
            ]
        );

        let db = sandbox.prw(&["db", "--json"]).json();
        assert_eq!(db["journal_mode"], "wal");
        assert_eq!(db["schema"], prw_store::store::SCHEMA);
        assert!(db["path"].as_str().unwrap().ends_with("pr-watch.db"));
        assert!(sandbox.state().join("pr-watch.db").exists());

        let seen = sandbox.prw(&[
            "state",
            "move",
            "pr",
            "orders#167",
            "seen_open",
            "--by",
            "check",
        ]);
        assert_eq!(seen.code, 0, "{}", seen.err);
        let refused = sandbox.prw(&[
            "state",
            "move",
            "pr",
            "orders#167",
            "fixes_staged",
            "--by",
            "you",
        ]);
        assert_eq!(refused.code, 1);
        assert_eq!(refused.err.lines().count(), 1, "{}", refused.err);
        let listed = sandbox.prw(&["state", "list", "pr", "--json"]).json();
        let key = &listed["states"][0];
        assert_eq!(key["key"], "orders#167");
        assert_eq!(key["state"], "waits_for_approval", "nothing moved");
        assert_eq!(key["parked"], true);
        assert_eq!(key["word"], "Waits for approval");
        let machine =
            fs::read_to_string(state.join("logs/state-machine.log")).expect("state-machine.log");
        assert!(
            machine.contains("orders#167") && machine.contains("refused"),
            "{machine}"
        );

        let stale = sandbox.prw(&[
            "state",
            "move",
            "pr",
            "orders#167",
            "findings",
            "--by",
            "app",
            "--version",
            "5",
        ]);
        assert_eq!(stale.code, 1);
        assert!(stale.err.contains("version"), "{}", stale.err);
        let right = sandbox.prw(&[
            "state",
            "move",
            "pr",
            "orders#167",
            "findings",
            "--by",
            "app",
            "--version",
            "1",
        ]);
        assert_eq!(right.code, 0, "{}", right.err);

        for _ in 0..2 {
            assert_eq!(
                sandbox
                    .prw(&[
                        "state",
                        "move",
                        "pr",
                        "orders#170",
                        "seen_open",
                        "--by",
                        "check"
                    ])
                    .code,
                0
            );
        }
        let moves = sandbox
            .prw(&["state", "moves", "--since", "2000-01-01", "--json"])
            .json();
        let of = |key: &str| {
            names(&moves["moves"], "key")
                .iter()
                .filter(|k| *k == key)
                .count()
        };
        assert_eq!(of("orders#170"), 1);

        let odd = sandbox.prw(&["state", "move", "pr", "orders#171", "dance", "--by", "app"]);
        assert_eq!((odd.code, odd.err.lines().count()), (1, 1), "{}", odd.err);

        for event in ["found", "debate"] {
            assert_eq!(
                sandbox
                    .prw(&[
                        "state",
                        "move",
                        "item",
                        "orders#167/f1",
                        event,
                        "--by",
                        "session:fix"
                    ])
                    .code,
                0
            );
        }
        thread::scope(|scope| {
            for _ in 0..2 {
                scope.spawn(|| {
                    for _ in 0..100 {
                        let round = sandbox.prw(&[
                            "state",
                            "move",
                            "item",
                            "orders#167/f1",
                            "round",
                            "--by",
                            "you",
                        ]);
                        assert_eq!(round.code, 0, "{}", round.err);
                    }
                });
            }
        });
        let moves = sandbox
            .prw(&["state", "moves", "--since", "2000-01-01", "--json"])
            .json();
        let rounds = moves["moves"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|m| m["event"] == "round")
            .count();
        assert_eq!(rounds, 200);
        let item = sandbox.prw(&["state", "list", "item", "--json"]).json();
        assert_eq!(item["states"][0]["version"], 202);

        let later = sandbox
            .prw(&["state", "moves", "--since", "2999-01-01", "--json"])
            .json();
        assert_eq!(later["version"], 1);
        assert_eq!(*later["moves"].as_array().unwrap(), Vec::<Value>::new());
        let tables = sandbox.prw(&["tables", "--json"]).json();
        assert_eq!(tables["version"], 1);
        assert_eq!(
            names(&tables["tables"], "name"),
            ["pr", "item", "say", "step", "question", "comment", "session", "pass"]
        );
        let pr = &tables["tables"][0];
        assert_eq!(pr["states"].as_array().unwrap().len(), 19);
        let limit = |table: &serde_json::Value, id: &str| {
            let state = table["states"]
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["id"] == id);
            state.expect(id)["limit"].clone()
        };
        assert_eq!(limit(pr, "fixing"), 70);
        assert!(
            limit(pr, "your_call").is_null(),
            "a reminder has no minutes"
        );
        assert_eq!(
            limit(&tables["tables"][7], "running"),
            30,
            "the setting's minutes"
        );
        let holds: Vec<&str> = pr["rows"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|row| row["event"] == "hold")
            .map(|row| row["from"].as_str().unwrap())
            .collect();
        assert_eq!(
            holds,
            [
                "in_review",
                "waits_for_approval",
                "checks_running",
                "ready_to_merge"
            ],
            "no PR of yours is held"
        );
        assert!(pr["rows"][0]["event"].is_string() && pr["rows"][0]["by"].is_array());
        assert!(tables["log"]
            .as_str()
            .unwrap()
            .ends_with("state-machine.log"));

        assert_eq!(
            sandbox.prw(&["state", "forget", "pr", "orders#171"]).code,
            0
        );
        assert_eq!(
            sandbox
                .prw_at(
                    "2026-11-01",
                    &[
                        "state",
                        "move",
                        "item",
                        "orders#9/f9",
                        "found",
                        "--by",
                        "app"
                    ]
                )
                .code,
            0
        );
        assert_eq!(
            sandbox
                .prw_at(
                    "2026-11-01",
                    &[
                        "state",
                        "move",
                        "item",
                        "orders#9/f9",
                        "pr_ended",
                        "--by",
                        "app"
                    ]
                )
                .code,
            0
        );
        assert_eq!(sandbox.prw_at("2026-11-05", &["daily"]).code, 0);
        let before = sandbox.prw(&["state", "list", "item", "--json"]).json();
        assert_eq!(
            before["states"].as_array().unwrap().len(),
            2,
            "four days after its end it stays"
        );
        assert_eq!(sandbox.prw_at("2026-11-09", &["daily"]).code, 0);
        let after = sandbox.prw(&["state", "list", "item", "--json"]).json();
        assert_eq!(names(&after["states"], "key"), ["orders#167/f1"]);

        let archive = state.join("logs/archive");
        let logs = sandbox.prw_at("2026-12-01", &["logs", "rotate"]);
        assert_eq!(logs.code, 0, "{}", logs.err);
        assert!(
            state.join("logs/actions.log").exists(),
            "rotating logs a line"
        );
        assert_eq!(sandbox.prw_at("2026-12-02", &["logs", "rotate"]).code, 0);
        let packed =
            fs::read(archive.join("actions-2026-12-01.log.gz")).expect("yesterday's archive");
        assert_eq!(packed[..2], [0x1f, 0x8b]);
        assert!(fs::read_to_string(state.join("logs/actions.log"))
            .unwrap()
            .starts_with("2026-12-02"));
        assert_eq!(sandbox.prw_at("2026-12-09", &["logs", "rotate"]).code, 0);
        assert!(
            !archive.join("actions-2026-12-01.log.gz").exists(),
            "8 days is past 7"
        );
        assert!(
            archive.join("actions-2026-12-02.log.gz").exists(),
            "7 days is kept"
        );

        let played = sandbox.claude("prw version\nhook version --json -- {}\n");
        assert_eq!(played.code, 0);
        assert_eq!(
            played
                .out
                .lines()
                .filter(|line| line.starts_with("0 "))
                .count(),
            2,
            "{}",
            played.out
        );
        let jira = FakeJira::start(&[("GET /rest/api/2/issue/ABC-1", r#"{"key": "ABC-1"}"#)]);
        let url = jira.url.trim_start_matches("http://").to_string();
        let mut stream = std::net::TcpStream::connect(&url).unwrap();
        std::io::Write::write_all(&mut stream, b"GET /rest/api/2/issue/ABC-1 HTTP/1.1\r\n\r\n")
            .unwrap();
        let mut reply = String::new();
        std::io::Read::read_to_string(&mut stream, &mut reply).unwrap();
        assert!(
            reply.contains("ABC-1"),
            "fake jira reply missing ABC-1 (len={})",
            reply.len()
        );
        let seen = jira.seen();
        assert_eq!(seen.len(), 1);
        assert_eq!(
            (seen[0].method.as_str(), seen[0].path.as_str()),
            ("GET", "/rest/api/2/issue/ABC-1")
        );
        assert!(git_remote(&sandbox.home()).join("HEAD").exists());
    }
}

mod status_header {
    use crate::common;

    use common::server::Server;
    use common::shape::reads;
    use common::World;
    use serde_json::{json, Value};

    const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "after_hours_interval": 1800,
    "working_hours": {"on": true, "from": "08:00", "to": "19:00"},
    "auto_review": {"max_lines": 400, "max_per_day": 5, "mine": {"on": false}}, "auto_rebase": {"on": true},
    "repos": [{"repo": "acme/orders", "name": "orders"}, {"repo": "acme/billing", "name": "billing", "auto_review": false}]}"#;

    const WORKING: [(&str, &str); 2] = [
        ("PRW_NOW", "2026-11-02T12:00:00Z"),
        ("PRW_ZONE_OFFSET_MINUTES", "0"),
    ];

    fn status(server: &Server) -> Value {
        let said = server.api("GET", "/api/status", &json!({}));
        assert_eq!(said.code, 200, "{}", said.body);
        said.json()
    }

    #[test]
    fn the_status_carries_the_header_s_parts() {
        let w = World::new(CONFIG);
        let server = Server::start(&w.s, &WORKING);
        let state = status(&server);
        reads(&state, "status");

        let watcher = &state["watcher"];
        assert_eq!(watcher["running"], true, "{watcher}");
        assert_eq!(watcher["interval"], 0, "Manual");
        assert_eq!(watcher["checking"], false);
        assert_eq!(watcher["off"], Value::Null);
        assert_eq!(watcher["notify"], true);
        assert_eq!(watcher["intervalRules"]["check"]["least"], 30);
        assert_eq!(watcher["intervalRules"]["after"]["least"], 60);
        assert_eq!(state["health"]["kind"], "ok");

        let review = &state["autoReview"];
        assert_eq!(review["enabled"], true);
        assert_eq!(review["maxLines"], 400);
        assert_eq!(review["maxPerDay"], 5);
        assert_eq!(review["today"], 0);
        let hours = &review["hours"];
        assert_eq!(hours["window"], "08:00–19:00", "{hours}");
        assert_eq!(hours["from"], "08:00");
        assert_eq!(hours["afterEvery"], 1800);
        assert_eq!(hours["on"], true);

        assert_eq!(state["autoRebase"]["on"], true);
        assert_eq!(state["mineReview"]["on"], false, "auto_review.mine.on");
        assert_eq!(state["repos"][0]["autoReview"], true);
        assert_eq!(
            state["repos"][1]["autoReview"], false,
            "turned off in its repo"
        );
    }

    #[test]
    fn the_badges_the_look_and_whats_new_follow_what_prw_keeps() {
        let w = World::new(CONFIG);
        let server = Server::start(&w.s, &WORKING);
        let state = status(&server);
        assert_eq!(state["errors"], json!({"open": 0, "worst": null}));
        assert_eq!(state["sessions"], json!({"live": 0, "rogue": 0}));
        assert_eq!(state["ui"], json!({}));
        assert_eq!(state["whatsNewSeen"], Value::Null);

        let reported =
            w.s.prw(&["report", "The push of orders #167 failed", "--json"]);
        assert_eq!(reported.code, 0, "{}", reported.err);
        let folder = w.folder("orders-121");
        let flags = [
            "--repo",
            "orders",
            "--pr",
            "121",
            "--ticket",
            "PRJ-1",
            "--folder",
            folder.to_str().unwrap(),
        ];
        w.start("badge", "fix", &flags);
        let seen = server.look_save(&prw_answers::look::Look {
            theme: Some("cosmic".into()),
            whats_new_seen: Some("1.2.3".into()),
            ..Default::default()
        });
        assert_eq!(seen.code, 200, "{}", seen.body);

        let state = status(&server);
        assert_eq!(state["errors"]["open"], 1, "{}", state["errors"]);
        assert!(state["errors"]["worst"].is_string());
        assert_eq!(state["sessions"]["live"], 1, "{}", state["sessions"]);
        assert_eq!(state["ui"]["theme"], "cosmic");
        assert_eq!(state["whatsNewSeen"], "1.2.3");
    }

    #[test]
    fn every_press_is_answered_with_the_whole_status() {
        use prw_action::action::{Button, LoopButton, SettingsButton};
        use prw_answers::actions::{SwitchKind, SwitchPress};

        let w = World::new(CONFIG);
        let server = Server::start(&w.s, &WORKING);

        let ok = |reply: common::server::Reply| -> Value {
            assert_eq!(reply.code, 200, "{}", reply.body);
            reply.json()
        };
        let switch = |kind: SwitchKind, on: bool, repo: Option<&str>| SwitchPress {
            kind,
            on,
            repo: repo.map(str::to_string),
            from_panel: false,
        };

        let off = ok(server.press_button_async(Button::Loop(LoopButton::Shutdown)));
        reads(&off["status"], "status");
        assert_eq!(off["status"]["watcher"]["running"], false);
        assert!(off["status"]["watcher"]["off"]["since"].is_string());
        assert_eq!(off["status"]["health"]["kind"], "off");
        assert_eq!(off["status"]["watcher"]["power"], "shut down");

        let on = ok(server.press_button_async(Button::Loop(LoopButton::PowerOn)));
        assert_eq!(on["status"]["watcher"]["running"], true);
        assert_eq!(on["status"]["watcher"]["off"], Value::Null);

        let every = ok(
            server.press_button(Button::Settings(SettingsButton::Interval {
                after: false,
                seconds: Some(300),
            })),
        );
        assert_eq!(every["status"]["watcher"]["interval"], 300, "{every}");
        assert!(every["status"]["repos"].is_array(), "the whole state");

        let after = ok(
            server.press_button(Button::Settings(SettingsButton::Interval {
                after: true,
                seconds: Some(900),
            })),
        );
        assert_eq!(after["status"]["autoReview"]["hours"]["afterEvery"], 900);

        let auto_rebase = ok(server.press_switch(&switch(SwitchKind::AutoRebase, false, None)));
        assert_eq!(
            auto_rebase["status"]["autoRebase"]["on"], false,
            "{auto_rebase}"
        );
        let mine = ok(server.press_switch(&switch(SwitchKind::MineReview, true, None)));
        assert_eq!(mine["status"]["mineReview"]["on"], true, "{mine}");
        let repo = ok(server.press_switch(&switch(SwitchKind::AutoReview, true, Some("billing"))));
        assert_eq!(repo["status"]["repos"][1]["autoReview"], true, "{repo}");

        let asked = ok(server.press_button_async(Button::Loop(LoopButton::Status)));
        assert!(asked["status"]["myPrs"].is_array(), "{asked}");
    }

    #[test]
    fn outside_the_working_hours_the_picker_says_so() {
        let w = World::new(&CONFIG.replace(r#""check_interval": 0"#, r#""check_interval": 60"#));
        let server = Server::start(
            &w.s,
            &[
                ("PRW_NOW", "2026-11-02T22:00:00Z"),
                ("PRW_ZONE_OFFSET_MINUTES", "0"),
            ],
        );
        let watcher = &status(&server)["watcher"];
        let night = &watcher["afterHours"];
        assert_eq!(night["every"], 1800, "{watcher}");
        assert_eq!(night["from"], "08:00");
        assert!(night["next"].is_string());
    }

    #[test]
    fn automatic_review_turned_on_for_a_repo_starts_a_check_at_once() {
        let w = World::new(&CONFIG.replace(r#""check_interval": 0"#, r#""check_interval": 3600"#));
        let server = Server::start(
            &w.s,
            &[
                ("PRW_NOW", "2026-11-02T12:00:00Z"),
                ("PRW_ZONE_OFFSET_MINUTES", "0"),
                ("PRW_TIME_SCALE", "10"),
            ],
        );
        let checks = || status(&server)["watcher"]["checks"].as_u64().unwrap_or(0);
        assert!(common::wait(|| checks() == 1), "the start's check");
        let repo_on = server.press_switch(&prw_answers::actions::SwitchPress {
            kind: prw_answers::actions::SwitchKind::AutoReview,
            on: true,
            repo: Some("billing".into()),
            from_panel: false,
        });
        assert_eq!(repo_on.code, 200, "{}", repo_on.body);
        assert!(
            common::wait(|| checks() == 2),
            "Automatic review turned on asks for a check"
        );
    }

    #[test]
    fn auto_rebase_running_lists_each_pr_whose_conflict_session_lives() {
        let w = World::new(CONFIG);
        let one = json!({"key": "orders#172", "mine": true, "head": "a000001", "base": "main", "branch": "feature/PRJ-1791",
        "title": "Fix the name", "author": "me", "conflicts": true});
        let run = w.run(
            &[],
            &json!({"pictures": [one]}).to_string(),
            &["state", "pictures", "--json"],
        );
        assert_eq!(run.code, 0, "{}", run.err);
        let folder = w.folder("conflict");
        let flags = [
            "--repo",
            "orders",
            "--pr",
            "172",
            "--ticket",
            "PRJ-1791",
            "--folder",
            folder.to_str().unwrap(),
        ];
        let id = w.start("conflict", "conflict", &flags)["id"]
            .as_str()
            .unwrap()
            .to_string();
        let server = Server::start(&w.s, &WORKING);
        assert_eq!(
            status(&server)["autoRebase"]["running"],
            json!(["orders#172"])
        );

        w.crash_end("conflict", &id);
        assert_eq!(status(&server)["autoRebase"]["running"], json!([]));
    }

    #[test]
    fn the_status_sends_the_old_server_s_limits() {
        let w = World::new(CONFIG);
        let server = Server::start(&w.s, &WORKING);
        let limits = &status(&server)["limits"];
        assert_eq!(limits["lockSlow"], 300, "{limits}");
        assert_eq!(limits["lockStuck"], 600, "{limits}");
        assert_eq!(limits["ageOld"], 10800, "{limits}");
    }
}

mod status_reviews {
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::reviewsworld::{
        check, github, github_with, map_now, status_until, CONFIG, T1, T1_10, T1_5, T2,
    };
    use common::server::Server;
    use common::shape::reads;
    use common::{tag_env, World};
    use prw_types::clock;
    use serde_json::{json, Value};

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

    fn serve(w: &World, now: &str) -> Server {
        let (args, log) = (w.log("rev-args"), w.log("rev"));
        let mut env = tag_env(&args, &log).to_vec();
        env.extend([("PRW_NOW", now), ("PRW_ZONE_OFFSET_MINUTES", "0")]);
        Server::start(&w.s, &env)
    }

    #[test]
    fn the_queue_the_workers_your_order_and_a_pause_as_the_page_reads_them() {
        let w = World::new(CONFIG);
        github(&w);
        check(&w, T1);
        let server = serve(&w, T1);

        let state = status(&server);
        reads(&state, "status");
        let background = &state["background"];
        assert_eq!(background["active"], true, "{background}");
        assert_eq!(background["wanted"], true);
        assert_eq!(background["running"], json!(["orders#201"]));
        assert_eq!(
            background["runs"],
            json!({"prs": ["orders#201"], "mine": []})
        );
        assert_eq!(background["atOnce"], json!({"prs": 1, "mine": 1}));
        assert_eq!(background["atOnceMost"], 8);
        assert_eq!(background["raiseQuiet"], Value::Null);
        let (running, next, after) = (pr(&state, 201), pr(&state, 202), pr(&state, 204));
        assert_eq!(running["section"], "in_review", "{running}");
        assert_eq!(running["tag"]["words"], "Reviewing", "{running}");
        assert_eq!(running["background"]["phase"], "reviewing");
        assert_eq!(running["background"].get("paused"), None);
        assert_eq!(next["section"], "in_review", "{next}");
        assert_eq!(next["tag"]["words"], "Queued", "{next}");
        assert_eq!(map_now(&server, "orders", 201)["state"], "Reviewing now");
        assert_eq!(map_now(&server, "orders", 202)["state"], "Queued");
        for kind in ["checks", "conflict"] {
            assert_eq!(running["background"].get(kind), None, "{running}");
            assert_eq!(next["queued"].get(kind), None, "{next}");
        }
        assert_eq!(next["queued"]["why"], "auto");
        assert_eq!(next["queued"]["place"], 1, "its place in its own queue");
        assert_eq!(after["queued"]["place"], 2);
        assert_eq!(next["queued"].get("placed"), None, "no order of yours yet");

        let ordered = server.press_button(prw_action::action::Button::Review(
            prw_action::action::ReviewButton::Order {
                keys: vec!["orders#204", "orders#202"],
                reset: false,
                moved: None,
            },
        ));
        assert_eq!(ordered.code, 200, "{}", ordered.body);
        let state = status(&server);
        let (first, second) = (pr(&state, 204), pr(&state, 202));
        assert_eq!(first["queued"]["placed"], true, "{first}");
        assert_eq!(
            (
                first["queued"]["order"].as_u64(),
                first["queued"]["place"].as_u64()
            ),
            (Some(0), Some(1))
        );
        assert_eq!(
            (
                second["queued"]["order"].as_u64(),
                second["queued"]["place"].as_u64()
            ),
            (Some(1), Some(2))
        );
        let reset = server.queue_press(&prw_answers::queue::QueuePress::Reset);
        assert_eq!(reset.code, 200, "{}", reset.body);
        let state = status(&server);
        assert_eq!(
            pr(&state, 204)["queued"].get("placed"),
            None,
            "back to the automatic order"
        );
        assert_eq!(pr(&state, 204)["queued"].get("order"), None);

        let now = server.review_now(Server::pr("orders", 204), false);
        assert_eq!(now.code, 200, "{}", now.body);
        let state = status(&server);
        assert_eq!(
            pr(&state, 204)["queued"]["asked"],
            true,
            "{}",
            pr(&state, 204)
        );
        assert_eq!(pr(&state, 204)["queued"]["place"], 1);

        let paused_reply = server.press_button(prw_action::action::Button::Review(
            prw_action::action::ReviewButton::Pause(Server::pr("orders", 201)),
        ));
        assert_eq!(paused_reply.code, 200, "{}", paused_reply.body);
        let state = status_until(&server, |state| {
            state["background"]["running"] == json!(["orders#204"])
        });
        let paused = pr(&state, 201);
        assert_eq!(paused["section"], "in_review");
        assert_eq!(paused["tag"]["words"], "Reviewing");
        assert_eq!(paused["background"]["phase"], "reviewing", "{paused}");
        assert!(paused["background"]["paused"].is_string(), "{paused}");
        assert_eq!(
            state["background"]["running"],
            json!(["orders#204"]),
            "a paused pass does not run: the one sent ahead took its worker"
        );
        let resumed = server.review_resume(Server::pr("orders", 201), false);
        assert_eq!(resumed.code, 200, "{}", resumed.body);
        server.stop();

        check(&w, T2);
        let server = serve(&w, T2);
        let state = status(&server);
        assert_eq!(
            pr(&state, 202)["queued"]["why"],
            "hours",
            "{}",
            pr(&state, 202)
        );
        assert_eq!(pr(&state, 202)["queued"].get("place"), None);
        server.stop();
    }

    #[test]
    fn a_card_moves_one_step_in_the_queue_as_it_stands_when_pressed() {
        let w = World::new(CONFIG);
        github(&w);
        check(&w, T1);
        let server = serve(&w, T1);
        let state = status(&server);
        assert_eq!(pr(&state, 202)["queued"]["place"], 1);
        assert_eq!(pr(&state, 204)["queued"]["place"], 2);

        let moved = server
            .queue_press(&prw_answers::queue::QueuePress::Order {
                key: "orders#202".into(),
                way: prw_answers::queue::Way::Down,
            })
            .json();
        assert_eq!(moved["ok"], true, "{moved}");
        let state = status(&server);
        assert_eq!(pr(&state, 204)["queued"]["place"], 1);
        assert_eq!(pr(&state, 202)["queued"]["place"], 2);
        assert_eq!(pr(&state, 204)["queued"]["placed"], true);

        for (key, dir) in [
            ("orders#202", "down"),
            ("orders#204", "up"),
            ("orders#999", "down"),
            ("orders#202", "sideways"),
        ] {
            let said = server.press_button(prw_action::action::Button::Review(
                prw_action::action::ReviewButton::Move { key, dir },
            ));
            assert_eq!(said.code, 400, "{key} {dir}: {}", said.body);
        }
        let state = status(&server);
        assert_eq!(pr(&state, 204)["queued"]["place"], 1);
        assert_eq!(pr(&state, 202)["queued"]["place"], 2);
        server.stop();
    }

    #[test]
    fn a_running_review_pauses_resumes_and_stops_with_github_out_of_reach() {
        let w = World::new(&CONFIG.replace("\"prs\": 1", "\"prs\": 2"));
        github(&w);
        check(&w, T1);
        w.s.world(
            &json!({"answers": [
                {"call": "", "drop": true}
            ]})
            .to_string(),
        );
        let server = serve(&w, T1);
        let phase = |state: &Value| pr(state, 201)["background"].clone();
        assert_eq!(phase(&status(&server))["phase"], "reviewing");
        let pr_201 = Server::pr("orders", 201);
        let pause = server.press_button(prw_action::action::Button::Review(
            prw_action::action::ReviewButton::Pause(pr_201.clone()),
        ));
        assert_eq!(pause.json()["ok"], true, "review-pause");
        let paused_bg = phase(&status(&server));
        assert!(paused_bg["paused"].is_string(), "{paused_bg}");
        let resume = server.review_resume(pr_201.clone(), false);
        assert_eq!(resume.json()["ok"], true, "review-resume");
        let resumed_bg = phase(&status(&server));
        assert!(!resumed_bg["paused"].is_string(), "{resumed_bg}");
        let stop = server.press_button(prw_action::action::Button::Review(
            prw_action::action::ReviewButton::Stop(pr_201),
        ));
        assert_eq!(stop.json()["ok"], true);
        let stopped = phase(&status(&server));
        server.stop();
        assert!(
            stopped.is_null(),
            "a stopped review has no background: {stopped}"
        );
    }

    #[test]
    fn a_review_that_found_nothing_outstanding_offers_its_approval_as_turn_ready() {
        let w = World::new(&CONFIG.replace(
            "\"me\": \"me\",",
            "\"me\": \"me\", \"review_level\": \"full\",",
        ));
        github(&w);
        check(&w, T1);
        let note = w.s.home().join("note.md");
        std::fs::write(&note, "Nothing outstanding.").unwrap();
        *w.now.borrow_mut() = T1.into();
        let session = [(
            "PR_WATCH_BACKGROUND",
            session_id(Kind::Review, "", "orders", "201"),
        )];
        let claimed = w.run(&session, "", &["review", "start-pass", "orders", "201"]);
        assert_eq!(claimed.code, 0, "{}", claimed.err);
        let mid = serve(&w, T1);
        assert_eq!(pr(&status(&mid), 201)["liveLock"], true);
        mid.stop();
        w.run(
            &session,
            "",
            &["review", "limit", "orders", "201", "checked nothing more"],
        );
        let ended = w.run(
            &session,
            "",
            &[
                "review",
                "end-pass",
                "orders",
                "201",
                "--head",
                "a000201",
                "--verdict",
                "comment",
                "--note",
                note.to_str().unwrap(),
            ],
        );
        assert_eq!(ended.code, 0, "{}", ended.err);
        let server = serve(&w, T1);
        let state = status(&server);
        let offered = pr(&state, 201);
        assert_eq!(offered["section"], "in_review", "{offered}");
        assert_eq!(offered["tag"]["words"], "Ready to approve", "{offered}");
        assert_eq!(
            map_now(&server, "orders", 201)["state"],
            "Ready for your approval"
        );
        assert_eq!(
            offered["readyAt"],
            clock::stamp(clock::parse(T1).unwrap()),
            "{offered}"
        );
        assert_eq!(offered["liveLock"], false, "{offered}");
        assert!(
            offered["reason"]
                .as_str()
                .unwrap()
                .contains("Nothing outstanding at"),
            "{offered}"
        );
        server.stop();
    }

    #[test]
    fn a_pass_that_ended_after_the_picture_was_read_leaves_reviewing_now() {
        let w = World::new(&CONFIG.replace(
            "\"me\": \"me\",",
            "\"me\": \"me\", \"review_level\": \"full\",",
        ));
        github(&w);
        check(&w, T1);
        let note = w.s.home().join("note.md");
        std::fs::write(&note, "Nothing outstanding.").unwrap();
        *w.now.borrow_mut() = T1.into();
        let session = [(
            "PR_WATCH_BACKGROUND",
            session_id(Kind::Review, "", "orders", "201"),
        )];
        let claimed = w.run(&session, "", &["review", "start-pass", "orders", "201"]);
        assert_eq!(claimed.code, 0, "{}", claimed.err);
        let lock = json!({"author": {"login": "me"}, "state": "CHANGES_REQUESTED", "commit": {"oid": "a000201"},
            "body": "**Reviewing** · step 2 of 6 · Ticket"});
        github_with(&w, &json!({"reviews": {"nodes": [lock]}}));
        check(&w, T1_5);
        let mid = serve(&w, T1_5);
        let running = pr(&status(&mid), 201);
        assert_eq!(running["section"], "in_review", "{running}");
        assert_eq!(running["tag"]["words"], "Reviewing", "{running}");
        assert_eq!(running["liveLock"], true, "{running}");
        mid.stop();
        w.run(
            &session,
            "",
            &["review", "limit", "orders", "201", "checked nothing more"],
        );
        *w.now.borrow_mut() = T1_10.into();
        let ended = w.run(
            &session,
            "",
            &[
                "review",
                "end-pass",
                "orders",
                "201",
                "--head",
                "a000201",
                "--verdict",
                "comment",
                "--note",
                note.to_str().unwrap(),
            ],
        );
        assert_eq!(ended.code, 0, "{}", ended.err);
        let gone = |at: &str| {
            let server = serve(&w, at);
            let card = pr(&status(&server), 201);
            server.stop();
            assert_ne!(card["tag"]["words"], "Reviewing", "{card}");
            assert!(card["background"].is_null(), "{card}");
            assert_eq!(card["liveLock"], false, "{card}");
        };
        gone(T1_10);
        github(&w);
        check(&w, "2026-11-02T10:15:00Z");
        gone("2026-11-02T10:15:00Z");
    }
}

mod status_runs {
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::reviewsworld::{check, github, serve, CONFIG, T1};
    use common::server::Server;
    use common::shape::reads;
    use common::World;
    use serde_json::{json, Value};

    fn session_name() -> &'static str {
        session_id(Kind::Review, "", "orders", "201")
    }
    const BOOK: &str = "to keep the lock and the status current";

    fn get(server: &Server, path: &str) -> Value {
        let said = server.api("GET", path, &json!({}));
        assert_eq!(said.code, 200, "{path}: {}", said.body);
        said.json()
    }

    fn say(w: &World, now: &str, words: &[&str]) {
        *w.now.borrow_mut() = now.into();
        let run = w.run(&[("PR_WATCH_BACKGROUND", session_name())], "", words);
        assert_eq!(run.code, 0, "{words:?}: {}", run.err);
    }

    fn tool(w: &World, now: &str, name: &str, input: &Value) {
        *w.now.borrow_mut() = now.into();
        let hook = json!({"tool_name": name, "tool_input": input}).to_string();
        let run = w.event("rev", session_name(), "tool", &hook);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn beat(w: &World, now: &str, step: &str, detail: &str) {
        say(
            w,
            now,
            &[
                "review",
                "heartbeat",
                "orders",
                "201",
                "--step",
                step,
                "--detail",
                detail,
            ],
        );
    }

    fn pr_201(state: &Value) -> Value {
        state["repos"][0]["prs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|one| one["number"] == 201)
            .cloned()
            .unwrap_or_else(|| panic!("no PR 201 in {state:#}"))
    }

    fn names(steps: &Value, state: &str) -> Vec<String> {
        steps
            .as_array()
            .unwrap()
            .iter()
            .filter(|step| step["state"] == state)
            .map(|step| step["name"].as_str().unwrap().into())
            .collect()
    }

    #[test]
    fn a_pass_keeps_its_steps_and_rows_and_the_page_lists_and_opens_its_runs() {
        let w = World::new(CONFIG);
        github(&w);
        check(&w, T1);
        let findings = w.s.home().join("findings.json");
        let review = json!({"body": "", "comments": [
        {"path": "src/a.rs", "line": 4, "body": "Rename this."},
        {"path": "src/b.rs", "line": 9, "body": "Drop this."}]});
        std::fs::write(&findings, review.to_string()).unwrap();
        let note = w.s.home().join("note.md");
        std::fs::write(&note, "Two things to fix.").unwrap();

        beat(&w, "2026-11-02T10:01:00Z", "2", "reading the ticket");
        let ticket =
            json!({"file_path": "/work/PRJ-1.xml", "description": "to know what the PR must do"});
        tool(&w, "2026-11-02T10:01:10Z", "Read", &ticket);
        beat(&w, "2026-11-02T10:02:00Z", "3", "reading the code");
        tool(
            &w,
            "2026-11-02T10:02:10Z",
            "Read",
            &json!({"file_path": "src/a.rs"}),
        );
        tool(
            &w,
            "2026-11-02T10:02:20Z",
            "Read",
            &json!({"file_path": "src/a.rs"}),
        );
        tool(
            &w,
            "2026-11-02T10:02:30Z",
            "Read",
            &json!({"file_path": "src/b.rs"}),
        );
        beat(&w, "2026-11-02T10:03:00Z", "4", "looking for problems");
        tool(
            &w,
            "2026-11-02T10:03:10Z",
            "Grep",
            &json!({"pattern": "unwrap", "description": "looking for a panic"}),
        );

        let server = serve(&w, "2026-11-02T10:06:00Z");
        let progress = pr_201(&get(&server, "/api/status"))["background"]["progress"].clone();
        assert_eq!(
            (
                progress["step"].as_u64(),
                progress["of"].as_u64(),
                progress["name"].as_str()
            ),
            (Some(4), Some(6), Some("Find")),
            "{progress}"
        );
        assert_eq!(progress["detail"], "looking for problems");
        assert_eq!(progress["actions"], 1);
        assert_eq!(
            progress["changedAt"], "2026-11-02T10:03:10Z",
            "its newest row"
        );
        assert_eq!(
            names(&progress["steps"], "done"),
            ["Lock", "Ticket", "Code"]
        );
        assert_eq!(names(&progress["steps"], "working"), ["Find"]);
        assert_eq!(
            names(&progress["steps"], "waiting"),
            ["Comments", "Verdict"]
        );
        assert_eq!(progress["steps"][2]["actions"], 3, "{progress}");
        assert_eq!(
            progress["did"][2],
            json!(["Code", "read `src/b.rs`", "", 1, ""]),
            "{progress}"
        );

        beat(&w, "2026-11-02T10:04:00Z", "5", "posting comments");
        tool(
            &w,
            "2026-11-02T10:04:10Z",
            "Bash",
            &json!({"command": "pr-watch review post orders 201 findings.json"}),
        );
        say(
            &w,
            "2026-11-02T10:04:10Z",
            &[
                "review",
                "post",
                "orders",
                "201",
                findings.to_str().unwrap(),
            ],
        );
        beat(&w, "2026-11-02T10:05:00Z", "6", "posting the verdict");
        tool(
            &w,
            "2026-11-02T10:05:30Z",
            "Bash",
            &json!({"command": "pr-watch review end-pass orders 201"}),
        );
        say(
            &w,
            "2026-11-02T10:05:30Z",
            &["review", "limit", "orders", "201", "checked nothing more"],
        );
        say(
            &w,
            "2026-11-02T10:05:30Z",
            &[
                "review",
                "end-pass",
                "orders",
                "201",
                "--head",
                "a000201",
                "--verdict",
                "comment",
                "--note",
                note.to_str().unwrap(),
            ],
        );

        let list = get(&server, "/api/runs?repo=orders&pr=201");
        reads(&list, "runs");
        let at = list["runs"][0]["at"].as_str().unwrap();
        assert!(
            ("2026-11-02T10:05:30Z".."2026-11-02T10:06:00Z").contains(&at),
            "unexpected run timestamp: {at}"
        );
        assert_eq!(
            list["runs"],
            json!([{"at": at, "head": "a000201", "outcome": "2 findings", "tone": "amber", "findings": 2, "kind": "full"}])
        );

        let did = get(&server, "/api/did?repo=orders&pr=201");
        let label = did["runs"][0]["label"].as_str().unwrap();
        assert!(
            label.ends_with(" \u{b7} a000201 \u{b7} 2 findings"),
            "{did}"
        );
        assert_eq!(
            (did["runs"][0]["tone"].as_str(), did["pick"].as_str()),
            (Some("amber"), Some(at)),
            "{did}"
        );
        let panel = get(&server, &format!("/api/did?repo=orders&pr=201&at={at}"));
        assert_eq!(panel["panel"]["title"], "What the review did", "{panel}");
        assert_eq!(
            panel["panel"]["steps"].as_array().unwrap().len(),
            6,
            "{panel}"
        );
        assert_eq!(
            panel["panel"]["result"],
            json!({"tone": "amber", "words": "2 findings"}),
            "{panel}"
        );
        assert_eq!(
            server
                .api("GET", "/api/did?repo=orders&pr=201&at=today", &json!({}))
                .code,
            400
        );

        let one = get(&server, &format!("/api/runs?repo=orders&pr=201&at={at}"));
        reads(&one, "run");
        let run = &one["run"];
        assert_eq!(run["title"], "all 6 steps done");
        assert_eq!(
            (
                run["startedAt"].as_str(),
                run["endedAt"].as_str(),
                run["head"].as_str()
            ),
            (Some(T1), Some(at), Some("a000201"))
        );
        let counts: Vec<(String, Value)> = run["steps"]
            .as_array()
            .unwrap()
            .iter()
            .map(|step| {
                (
                    step["state"].as_str().unwrap().into(),
                    step["actions"].clone(),
                )
            })
            .collect();
        let done = |actions: Value| ("done".to_string(), actions);
        assert_eq!(
            counts,
            [
                done(json!(null)),
                done(json!(1)),
                done(json!(3)),
                done(json!(1)),
                done(json!(1)),
                done(json!(1))
            ],
            "{run}"
        );
        assert_eq!(
            run["steps"][1]["what"],
            "reads the story and its acceptance criteria"
        );
        assert_eq!(
            run["did"],
            json!([
                [
                    "Ticket",
                    "read `/work/PRJ-1.xml`",
                    "to know what the PR must do",
                    1,
                    ""
                ],
                ["Code", "read `src/a.rs`", "", 2, ""],
                ["Code", "read `src/b.rs`", "", 1, ""],
                [
                    "Find",
                    "searched for `unwrap`",
                    "looking for a panic",
                    1,
                    ""
                ],
                [
                    "Comments",
                    "pr-watch bookkeeping: review post",
                    BOOK,
                    1,
                    "bookkeeping"
                ],
                [
                    "Verdict",
                    "pr-watch bookkeeping: review end-pass",
                    BOOK,
                    1,
                    "bookkeeping"
                ],
            ])
        );
        assert_eq!(
            get(&server, "/api/status")["repos"][0]["prs"][0]
                .get("past")
                .map(serde_json::Value::is_null),
            Some(true),
            "its session still stands open"
        );
        for (path, code) in [
            ("/api/runs?repo=orders&pr=201&at=2026-11-02T10:09:09Z", 404),
            ("/api/runs?repo=orders&pr=201&at=today", 400),
            ("/api/runs?repo=orders&pr=abc", 400),
            ("/api/runs?repo=..&pr=201", 400),
        ] {
            assert_eq!(server.api("GET", path, &json!({})).code, code, "{path}");
        }
        assert_eq!(
            get(&server, "/api/runs?repo=orders&pr=202")["runs"],
            json!([]),
            "a PR no pass ran on"
        );

        let closed = server.press_button(prw_action::action::Button::Review(
            prw_action::action::ReviewButton::Close(Server::pr("orders", 201)),
        ));
        assert_eq!(closed.code, 200, "{}", closed.body);
        let past = pr_201(&get(&server, "/api/status"))["past"].clone();
        let reviewed = &past["reviewed"];
        assert_eq!(reviewed["title"], "all 6 steps done", "{past}");
        assert_eq!(reviewed["steps"], run["steps"]);
        assert_eq!(reviewed["did"], run["did"]);
        assert_eq!(
            (
                reviewed["startedAt"].as_str(),
                reviewed["endedAt"].as_str(),
                reviewed["head"].as_str()
            ),
            (Some(T1), Some(at), Some("a000201"))
        );
        server.stop();
    }

    #[test]
    fn a_stopped_pass_keeps_what_it_did_so_far_and_says_it_was_stopped() {
        let w = World::new(CONFIG);
        github(&w);
        check(&w, T1);
        say(
            &w,
            "2026-11-02T10:00:10Z",
            &["review", "start-pass", "orders", "201"],
        );
        beat(&w, "2026-11-02T10:02:00Z", "3", "reading the code");
        tool(
            &w,
            "2026-11-02T10:02:10Z",
            "Read",
            &json!({"file_path": "src/a.rs"}),
        );
        let server = serve(&w, "2026-11-02T10:03:00Z");
        let stopped = server.press_button(prw_action::action::Button::Review(
            prw_action::action::ReviewButton::Stop(Server::pr("orders", 201)),
        ));
        assert_eq!(stopped.code, 200, "{}", stopped.body);

        let list = get(&server, "/api/runs?repo=orders&pr=201");
        reads(&list, "runs");
        assert_eq!(
            list["runs"],
            json!([{"at": "2026-11-02T10:03:00Z", "head": "a000201", "outcome": "stopped", "tone": "red", "findings": 0, "kind": "full", "why": "stopped by you"}])
        );
        let run = get(
            &server,
            "/api/runs?repo=orders&pr=201&at=2026-11-02T10:03:00Z",
        )["run"]
            .clone();
        assert_eq!(run["title"], "stopped");
        assert_eq!(names(&run["steps"], "done"), ["Lock", "Ticket"]);
        assert_eq!(names(&run["steps"], "skipped"), ["Code"]);
        assert_eq!(run["steps"][2]["why"], "stopped during this step");
        assert_eq!(
            names(&run["steps"], "waiting"),
            ["Find", "Comments", "Verdict"]
        );
        assert_eq!(run["did"], json!([["Code", "read `src/a.rs`", "", 1, ""]]));
        server.stop();
    }

    #[test]
    fn a_running_card_carries_the_lock_the_old_server_gave_it() {
        let w = World::new(CONFIG);
        github(&w);
        check(&w, T1);
        say(
            &w,
            "2026-11-02T10:00:10Z",
            &["review", "start-pass", "orders", "201"],
        );
        beat(&w, "2026-11-02T10:02:00Z", "3", "reading the code");
        tool(
            &w,
            "2026-11-02T10:02:10Z",
            "Read",
            &json!({"file_path": "src/a.rs"}),
        );

        let server = serve(&w, "2026-11-02T10:09:10Z");
        let pr = pr_201(&get(&server, "/api/status"));
        let (lock, progress) = (&pr["lock"], &pr["background"]["progress"]);
        assert!(
            lock.is_object(),
            "a running pass fills the card's lock: {pr:#}"
        );
        for key in [
            "step", "of", "name", "detail", "waiting", "actions", "steps", "did",
        ] {
            assert_eq!(lock[key], progress[key], "lock.{key}");
        }
        assert_eq!(lock["step"], 3);
        assert_eq!(lock["detail"], "reading the code");
        assert_eq!(lock["changedAt"], "2026-11-02T10:02:10Z");
        assert_eq!(lock["age"], 420);
        assert_eq!(lock["state"], "slow");
        assert_eq!(lock["local"], true);
        server.stop();
    }
}

mod status_sessions {
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::server::Server;
    use common::shape::reads;
    use common::{wait, World};
    use serde_json::{json, Value};

    const CONFIG: &str = r#"{"repos": [{"repo": "acme/orders", "name": "orders", "auto_review": false}], "me": "me", "session_list": true}"#;
    fn fix_id() -> &'static str {
        session_id(Kind::Fix, "PRJ-1", "orders", "121")
    }
    fn review_id() -> &'static str {
        session_id(Kind::Review, "", "orders", "122")
    }

    fn picture(w: &World, number: u32, mine: bool) {
        let one = json!({"key": format!("orders#{number}"), "mine": mine, "head": "a000001", "base": "main",
        "title": "Fix the name", "author": if mine { "me" } else { "ann" }});
        let run = w.run(
            &[],
            &json!({"pictures": [one]}).to_string(),
            &["state", "pictures", "--json"],
        );
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn get(server: &Server, path: &str) -> Value {
        let said = server.api("GET", path, &json!({}));
        assert_eq!(said.code, 200, "{path}: {}", said.body);
        said.json()
    }

    fn sheet(server: &Server) -> Value {
        let sheet = get(server, "/api/sessions");
        reads(&sheet, "sessions");
        sheet
    }

    fn row(sheet: &Value, tmux: &str) -> Option<Value> {
        sheet["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|one| one["tmux"] == tmux)
            .cloned()
    }

    fn pr(state: &Value, list: &str, number: u64) -> Value {
        let all = if list == "myPrs" {
            state["myPrs"].clone()
        } else {
            state["repos"][0]["prs"].clone()
        };
        all.as_array()
            .unwrap()
            .iter()
            .find(|one| one["number"] == number)
            .cloned()
            .unwrap_or_else(|| panic!("no PR {number} in {state:#}"))
    }

    fn end(w: &World, id: &str) {
        w.crash_end("end", id);
    }

    #[test]
    fn the_sessions_sheet_and_a_cards_session_lines_as_the_page_reads_them() {
        let w = World::new(CONFIG);
        picture(&w, 121, true);
        picture(&w, 122, false);
        let (fix_folder, review_folder) = (w.folder("fix"), w.folder("review"));
        let start = |tag: &str, kind: &str, pr: &str, folder: &std::path::Path, ticket: &[&str]| {
            let mut flags = vec![
                "--repo",
                "orders",
                "--pr",
                pr,
                "--folder",
                folder.to_str().unwrap(),
            ];
            flags.extend_from_slice(ticket);
            w.start(tag, kind, &flags)
        };
        assert_eq!(
            start("fix", "fix", "121", &fix_folder, &["--ticket", "PRJ-1"])["id"],
            fix_id()
        );
        assert_eq!(
            start("review", "review", "122", &review_folder, &[])["id"],
            review_id()
        );
        let said = json!({"last_assistant_message": "Fixing the name"}).to_string();
        assert_eq!(w.event("fix", fix_id(), "stop", &said).code, 0);
        let tool = json!({"tool_name": "Bash", "tool_input": {"description": "Run the tests"}})
            .to_string();
        assert_eq!(w.event("fix", fix_id(), "tool", &tool).code, 0);
        let server = Server::start(&w.s, &[]);

        let sessions = sheet(&server);
        assert_eq!(
            (sessions["live"].as_u64(), sessions["rogue"].as_u64()),
            (Some(2), Some(0))
        );
        assert_eq!(
            (
                sessions["page"].as_u64(),
                sessions["pages"].as_u64(),
                sessions["total"].as_u64()
            ),
            (Some(1), Some(1), Some(2))
        );
        let (fix, review) = (
            row(&sessions, fix_id()).expect("the fix row"),
            row(&sessions, review_id()).expect("the review row"),
        );
        assert_eq!(
            (
                fix["repo"].as_str(),
                fix["pr"].as_u64(),
                fix["job"].as_str()
            ),
            (Some("orders"), Some(121), Some("fix session")),
            "{fix}"
        );
        assert_eq!(
            (
                fix["state"].as_str(),
                fix["rogue"].as_str(),
                fix["own"].as_str()
            ),
            (Some("running"), Some(""), Some("")),
            "{fix}"
        );
        assert_eq!(
            fix["can"],
            json!({"term": true, "end": "session-end", "export": true, "endIt": false}),
            "{fix}"
        );
        assert_eq!(review["job"], "review");
        assert_eq!(
            review["can"]["end"], "review-stop",
            "a running review is stopped from its row: {review}"
        );

        let state = get(&server, "/api/status");
        reads(&state, "status");
        let (mine, other) = (pr(&state, "myPrs", 121), pr(&state, "repos", 122));
        let line = &mine["live"][0];
        assert_eq!(
            (line["fix"].as_bool(), line["who"].as_str()),
            (Some(true), Some(fix_id())),
            "{mine}"
        );
        assert_eq!(
            (
                line["doing"].as_str(),
                line["now"].as_str(),
                line["busy"].as_bool()
            ),
            (Some("Fixing the name"), Some("Run the tests"), Some(true)),
            "{line}"
        );
        assert!(
            line["text"]
                .as_str()
                .is_some_and(|text| text.contains("Fixing the name")),
            "{line}"
        );
        assert_eq!(
            other["live"][0]["fix"], false,
            "the review's own line: {other}"
        );
        assert_eq!(other["past"], Value::Null, "its session still runs");

        end(&w, review_id());
        let closed = row(&sheet(&server), review_id()).expect("the ended row");
        assert_eq!(closed["state"], "ended");
        assert_eq!(closed["can"]["term"], false, "{closed}");
        assert_eq!(closed["can"]["end"], "");
        let claude = w
            .sheet()
            .into_iter()
            .find(|one| one["id"] == review_id())
            .unwrap()["claude"]
            .clone();
        let state = get(&server, "/api/status");
        let other = pr(&state, "repos", 122);
        assert_eq!(other["live"], json!([]));
        assert_eq!(other["past"]["session"], claude, "{other}");
        assert_eq!(other["past"]["open"], false);
        assert!(
            other["past"]["at"].is_string() && other["past"]["startedAt"].is_string(),
            "{other}"
        );

        let rogue = w.s.prw(&["host", "rogue1", "--", "claude"]);
        assert_eq!(rogue.code, 0, "{}", rogue.err);
        let sessions = sheet(&server);
        let red = row(&sessions, "rogue1").expect("the rogue row");
        assert!(
            red["rogue"].as_str().is_some_and(|why| !why.is_empty()),
            "{red}"
        );
        assert_eq!(red["can"]["endIt"], true);
        assert_eq!(sessions["rogue"], 1);
        let end_it = |tmux: &str| {
            server
                .press_button(prw_action::action::Button::EndRogue(tmux))
                .code
        };
        assert_eq!(end_it(fix_id()), 409);
        assert_eq!(end_it("rogue1"), 200);
        assert!(wait(|| row(&sheet(&server), "rogue1").is_none()), "ended");
        server.stop();
    }

    fn conflicting(w: &World, number: u32, branch: &str, base: &str, conflicts: bool) {
        let one = json!({"key": format!("orders#{number}"), "mine": true, "head": "a000001", "base": base, "branch": branch,
        "title": "Fix the name", "author": "me", "conflicts": conflicts, "behind_main": !conflicts});
        let run = w.run(
            &[],
            &json!({"pictures": [one]}).to_string(),
            &["state", "pictures", "--json"],
        );
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn session(w: &World, kind: &str, number: &str) -> String {
        let folder = w.folder(kind);
        let flags = [
            "--repo",
            "orders",
            "--pr",
            number,
            "--folder",
            folder.to_str().unwrap(),
            "--ticket",
            "PRJ-1791",
        ];
        w.start(kind, kind, &flags)["id"]
            .as_str()
            .unwrap()
            .to_string()
    }

    fn conflict_row(card: &Value) -> Value {
        card["ready"]["line"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|one| one["kind"] == "conflict")
            .cloned()
            .unwrap_or_else(|| panic!("no conflict row in {card}"))
    }

    #[test]
    fn a_conflict_row_names_its_live_session_and_the_base_it_conflicts_with() {
        let w = World::new(CONFIG);
        conflicting(&w, 172, "feature/PRJ-1791", "main", true);
        let id = session(&w, "conflict", "172");
        assert_eq!(id, session_id(Kind::Conflict, "PRJ-1791", "orders", "172"));
        let tool = json!({"tool_name": "Bash", "tool_input": {"description": "running tests"}})
            .to_string();
        assert_eq!(w.event("conflict", &id, "tool", &tool).code, 0);
        let server = Server::start(&w.s, &[]);

        let card = pr(&get(&server, "/api/status"), "myPrs", 172);
        assert_eq!(card["behindMain"]["branch"], "main", "{card}");
        assert_eq!(card["solve"]["who"], id, "{card}");
        assert!(card["solve"]["at"].is_string(), "{card}");
        let line = &card["live"][0];
        assert_eq!(
            (
                line["fix"].as_bool(),
                line["who"].as_str(),
                line["now"].as_str()
            ),
            (Some(true), Some(id.as_str()), Some("running tests")),
            "{line}"
        );
        let row = conflict_row(&card);
        assert_eq!(row["say"], format!("Conflicts with main · {id}"), "{row}");
        assert_eq!(row["owner"], id);
        assert_eq!(
            card["ready"]["missing"]
                .as_array()
                .unwrap()
                .iter()
                .find(|one| one["kind"] == "conflict")
                .map(|one| one["owner"].clone()),
            Some(json!(id))
        );

        end(&w, &id);
        let card = pr(&get(&server, "/api/status"), "myPrs", 172);
        assert_eq!(card["solve"], Value::Null, "{card}");
        let row = conflict_row(&card);
        assert!(
            row["say"].as_str().is_some_and(
                |say| say.starts_with("Conflicts with main · ") && !say.contains("conflict-")
            ),
            "{row}"
        );
        assert_ne!(row["owner"], id);
    }

    #[test]
    fn a_fix_session_alone_does_not_solve_a_conflict() {
        let w = World::new(CONFIG);
        conflicting(&w, 173, "feature/PRJ-1791", "main", true);
        session(&w, "fix", "173");
        let server = Server::start(&w.s, &[]);
        let card = pr(&get(&server, "/api/status"), "myPrs", 173);
        assert_eq!(card["solve"], Value::Null, "{card}");
        assert_eq!(card["live"][0]["fix"], true);
        assert!(!conflict_row(&card)["say"]
            .as_str()
            .unwrap()
            .contains("fix-"));
    }

    #[test]
    fn a_conflict_says_the_base_it_is_built_on() {
        let w = World::new(CONFIG);
        conflicting(&w, 174, "feature/y", "feature/x", true);
        let server = Server::start(&w.s, &[]);
        let card = pr(&get(&server, "/api/status"), "myPrs", 174);
        assert_eq!(card["behindMain"]["branch"], "feature/x", "{card}");
        assert!(
            conflict_row(&card)["say"]
                .as_str()
                .unwrap()
                .starts_with("Conflicts with feature/x · "),
            "{card}"
        );
        conflicting(&w, 175, "feature/y", "main", false);
        let card = pr(&get(&server, "/api/status"), "myPrs", 175);
        assert_eq!(card["behindMain"]["branch"], "main", "{card}");
    }
}

mod status_threads {
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ghworld::{answer, node, open_list, pr_facts, user, world_for};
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
        json!({"author": {"login": "me"}, "state": state, "commit": {"oid": "a000301"}})
    }

    fn github(w: &World, reviews: &[Value]) {
        let prs = [(
            301,
            node(
                301,
                "ann",
                "Fix a thing",
                &json!({"reviews": {"nodes": reviews}}),
            ),
        )];
        w.s.world(
        &json!({"answers": [
            user("me"),
            open_list("acme/orders", &[301]),
            answer(&["api", "graphql"], &["name=orders"], &world_for(&prs).to_string()),
            json!({"call": format!("GET {REVIEWS}/9001"), "body": {"state": "CHANGES_REQUESTED"}}),
            json!({"call": format!("GET {REVIEWS}?"), "body": [
                {"id": 1, "user": {"login": "me"}, "state": "APPROVED", "commit_id": "a000301", "body": ""},
                {"id": 9001, "user": {"login": "me"}, "state": "DISMISSED", "commit_id": "a000301",
                 "body": "**Reviewed** · a000301 · finished 10:00 UTC"},
            ]}),
            pr_facts("acme/orders", 301, "open", "a000301", "ann", "main", "main"),
            json!({"call": format!("POST {REVIEWS}"), "has": ["event=REQUEST_CHANGES"], "body": {"id": 9001}}),
            json!({"call": format!("POST {REVIEWS}"), "has": ["event=APPROVE"], "body": {"id": 9003}}),
            json!({"call": format!("PUT {REVIEWS}/9001/dismissals"), "body": {}}),
            json!({"call": format!("PUT {REVIEWS}/9001"), "body": {}}),
        ]})
        .to_string(),
    );
    }

    fn check(w: &World) {
        let run = w.run(&[], "", &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn review(w: &World, words: &[&str]) {
        common::ghworld::review_session(&w.s, "s1", "orders#301");
        let run = w.run(&[("PR_WATCH_BACKGROUND", "s1")], "", words);
        assert_eq!(run.code, 0, "{}{}", run.out, run.err);
    }

    fn approvals(w: &World) -> usize {
        w.s.github_seen()
            .iter()
            .filter(|call| call.contains("POST ") && call.contains("APPROVE"))
            .count()
    }

    fn approve(server: &Server) -> Value {
        server.approve(&Server::pr("orders", 301), "a000301").json()
    }

    #[test]
    fn a_review_that_took_your_approval_offers_approve_again_until_you_press_it_once() {
        let w = World::new(FULL);
        github(&w, &[mine_at("APPROVED")]);
        check(&w);
        let server = Server::start(&w.s, &[]);
        let before = pr(&status(&server), 301);
        assert_eq!(before["approvalDropped"], Value::Null, "{before}");

        review(&w, &["review", "start-pass", "orders", "301"]);
        review(
            &w,
            &["review", "limit", "orders", "301", "checked nothing more"],
        );
        review(
            &w,
            &[
                "review",
                "end-pass",
                "orders",
                "301",
                "--head",
                "a000301",
                "--verdict",
                "request",
            ],
        );
        let lock = [
            mine_at("APPROVED"),
            mine_at("CHANGES_REQUESTED"),
            mine_at("DISMISSED"),
        ];
        github(&w, lock.as_ref());
        check(&w);
        let state = status(&server);
        reads(&state, "status");
        let card = pr(&state, 301);
        assert_eq!(card["approvalDropped"], "a000301", "{card}");

        assert_eq!(approvals(&w), 0);
        assert_eq!(approve(&server)["ok"], true);
        assert_eq!(approvals(&w), 1);
        assert_eq!(approve(&server)["ok"], false, "once");
        assert_eq!(approvals(&w), 1);
        assert_eq!(pr(&status(&server), 301)["approvalDropped"], Value::Null);

        github(&w, &[lock.to_vec(), vec![mine_at("APPROVED")]].concat());
        check(&w);
        assert_eq!(pr(&status(&server), 301)["approvalDropped"], Value::Null);
    }

    #[test]
    fn approve_again_waits_while_a_review_runs_and_while_your_change_request_stands() {
        let w = World::new(FULL);
        github(&w, &[mine_at("APPROVED")]);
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

        review(
            &w,
            &["review", "limit", "orders", "301", "checked nothing more"],
        );
        review(
            &w,
            &[
                "review",
                "end-pass",
                "orders",
                "301",
                "--head",
                "a000301",
                "--verdict",
                "request",
            ],
        );
        let asked = [mine_at("APPROVED"), mine_at("CHANGES_REQUESTED")];
        github(&w, asked.as_ref());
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
    const T4: &str = "2026-11-02T10:04:00Z";
    const T6: &str = "2026-11-02T10:06:00Z";
    const T13: &str = "2026-11-02T10:13:00Z";
    const T14: &str = "2026-11-02T10:14:00Z";
    const T15: &str = "2026-11-02T10:15:00Z";
    const T30: &str = "2026-11-02T10:30:00Z";
    fn fix_id() -> &'static str {
        session_id(Kind::Fix, "ORD-5", "orders", "167")
    }

    fn mine_github(w: &World) {
        let thread = |id: &str, by: &str, body: &str| {
            json!({"id": id, "isResolved": false, "isOutdated": false, "path": "b.txt", "line": 1,
            "comments": {"nodes": [{"author": {"login": by, "name": by}, "body": body,
                "url": format!("https://github.com/acme/orders/pull/167#{id}"), "createdAt": "2026-11-02T09:00:00Z"}]}})
        };
        let fields = json!({"reviewThreads": {"nodes": [thread("PRRT_me", "me", "rename it"), thread("t-1", "ann", "why?")]}});
        let prs = [(167, node(167, "me", "ORD-5 Add the thing", &fields))];
        w.s.world(
            &json!({"answers": [
                user("me"),
                open_list("acme/orders", &[167]),
                answer(&["api", "graphql"], &["name=orders"], &world_for(&prs).to_string()),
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

    fn tell(server: &Server, do_word: &str, session: &str, name: &str) -> Value {
        let how = match do_word {
            "stop" => prw_action::action::Tell::Session(Ok(prw_action::action::Told::Stop {
                session,
                name,
            })),
            "again" => prw_action::action::Tell::Session(Ok(prw_action::action::Told::Again {
                session,
                name,
            })),
            other => panic!("unexpected tell {other}"),
        };
        server
            .press_button(prw_action::action::Button::Fix(
                prw_action::action::FixButton::Tell {
                    pr: Server::pr("orders", 167),
                    how,
                },
            ))
            .json()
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

        let server = serve(&w, T0);
        let waiting = card(&server);
        assert_eq!(waiting["thread"]["tell"]["state"], "none", "{waiting}");
        assert_eq!(waiting["thread"]["owners"]["f1"]["kind"], "waits");
        assert_eq!(waiting["thread"]["owners"]["c1"]["kind"], "waits");
        server.stop();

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
            (Some("started"), Some(fix_id()), Some(fix_id())),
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
            (Some("sent"), Some(fix_id()), Some(T1)),
            "{sent}"
        );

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
            stuck["thread"]["owners"]["f1"]["kind"], "idle",
            "acked at T3, no beat since: the bug of orders#209, \"on it\" for 42 idle minutes"
        );

        let send = |ids: Vec<&str>| {
            server
                .press_button(prw_action::action::Button::Fix(
                    prw_action::action::FixButton::Send {
                        pr: Server::pr("orders", 167),
                        ids,
                    },
                ))
                .json()
        };
        assert_eq!(send(vec!["c1"])["ok"], true);
        assert_eq!(send(vec!["c9"])["ok"], false);

        let typo = tell(&server, "stop", "typo", "typo");
        assert_eq!(typo["ok"], false, "{typo}");
        assert!(
            typo["message"]
                .as_str()
                .unwrap()
                .contains("typo does not hold this PR"),
            "{typo}"
        );
        assert_eq!(card(&server)["thread"]["tell"]["state"], "started");

        assert_eq!(tell(&server, "stop", fix_id(), fix_id())["ok"], true);
        let stopped = card(&server);
        assert_eq!(stopped["thread"]["tell"]["state"], "stopped", "{stopped}");
        assert_eq!(stopped["thread"]["owners"]["f1"]["kind"], "waits");
        let again_typo = tell(&server, "again", "typo", "typo");
        assert_eq!(again_typo["ok"], false, "{again_typo}");
        assert_eq!(card(&server)["thread"]["tell"]["state"], "stopped");
        assert_eq!(tell(&server, "again", fix_id(), fix_id())["ok"], true);
        assert_eq!(card(&server)["thread"]["tell"]["state"], "started");

        at(&w, T6, &["switch", "orders#167", "auto_fix", "off"]);
        assert_eq!(card(&server)["thread"]["tell"]["state"], "off");
        at(&w, T6, &["switch", "orders#167", "auto_fix", "on"]);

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
        assert_eq!(plan["thread"]["tell"]["session"], fix_id());
        server.stop();
    }

    #[test]
    fn an_acked_fix_session_with_no_beat_for_ten_minutes_reads_idle_unless_it_waits() {
        let w = World::new(FIXING);
        mine_github(&w);
        at(&w, T0, &["check", "--once"]);
        at(&w, T0, &["switch", "orders#167", "auto_fix", "on"]);
        let job = kept(&w.s, "orders#167")["job"]
            .as_str()
            .unwrap()
            .to_string();
        let found = ["state", "item", "orders#167", "f1", "found", "--by", "app"];
        at(
            &w,
            T0,
            &[&found[..], &["--job", &job, "--kind", "finding"]].concat(),
        );
        let folder = w.folder("fix");
        let folder = folder.to_str().unwrap();
        let start = [
            "--repo", "orders", "--pr", "167", "--ticket", "ORD-5", "--folder", folder,
        ];
        w.start("fix", "fix", &start);
        at(&w, T1, &["check", "--once"]);
        at(&w, T3, &["ack", "orders", "167", "f1"]);

        let owner = |now: &str| {
            let server = serve(&w, now);
            let owner = card(&server)["thread"]["owners"]["f1"].clone();
            server.stop();
            owner
        };
        let idle = owner(T14);
        assert_eq!(
            (idle["kind"].as_str(), idle["since"].as_str()),
            (Some("idle"), Some(T3)),
            "{idle}"
        );
        *w.now.borrow_mut() = T4.into();
        let now = [
            "now",
            "orders",
            "167",
            "running the tests",
            "--waits",
            "Maven",
            "--on",
            "GitHub",
        ];
        let said = w.run(&[("PR_WATCH_BACKGROUND", fix_id())], "", &now);
        assert_eq!(said.code, 0, "{}{}", said.out, said.err);
        assert_eq!(owner(T15)["kind"], "on it", "it waits for a run");
    }

    #[test]
    fn an_acked_fix_session_that_beat_since_its_ack_reads_on_it_past_ten_minutes() {
        let w = World::new(FIXING);
        mine_github(&w);
        at(&w, T0, &["check", "--once"]);
        at(&w, T0, &["switch", "orders#167", "auto_fix", "on"]);
        let job = kept(&w.s, "orders#167")["job"]
            .as_str()
            .unwrap()
            .to_string();
        let found = ["state", "item", "orders#167", "f1", "found", "--by", "app"];
        at(
            &w,
            T0,
            &[&found[..], &["--job", &job, "--kind", "finding"]].concat(),
        );
        let folder = w.folder("fix");
        let folder = folder.to_str().unwrap();
        let start = [
            "--repo", "orders", "--pr", "167", "--ticket", "ORD-5", "--folder", folder,
        ];
        w.start("fix", "fix", &start);
        at(&w, T1, &["check", "--once"]);
        at(&w, T3, &["ack", "orders", "167", "f1"]);
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        db.write(|tx| {
            tx.exec(
                "INSERT INTO serve (name, value) VALUES (?1, '1793613840')",
                [format!("note:sessionbeat:{}", fix_id())],
            )
        })
        .unwrap();
        let server = serve(&w, T13);
        let owner = card(&server)["thread"]["owners"]["f1"].clone();
        server.stop();
        assert_eq!(owner["kind"], "on it", "it beat at T4: {owner}");
    }

    fn quiet_github(w: &World) {
        let prs = [(167, node(167, "me", "ORD-5 Add the thing", &json!({})))];
        w.s.world(
            &json!({"answers": [
                user("me"),
                open_list("acme/orders", &[167]),
                answer(&["api", "graphql"], &["name=orders"], &world_for(&prs).to_string()),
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

        mine_github(&w);
        at(&w, T1, &["check", "--once"]);
        let server = serve(&w, T1);
        let waiting = card(&server);
        assert_eq!(waiting["thread"]["tell"]["state"], "none", "{waiting}");
        server.stop();
    }

    fn one_comment(w: &World) {
        let say = |by: &str, body: &str, at: &str| {
            json!({"author": {"login": by, "name": by}, "body": body,
            "url": format!("https://github.com/acme/orders/pull/167#{at}"), "createdAt": "2026-11-02T09:00:00Z"})
        };
        let nodes = vec![say("ann", "why?", "t-1")];
        let thread = json!({"id": "t-1", "isResolved": false, "isOutdated": false, "path": "b.txt", "line": 1,
        "comments": {"nodes": nodes}});
        let fields = json!({"reviewThreads": {"nodes": [thread]}});
        let prs = [(167, node(167, "me", "ORD-5 Add the thing", &fields))];
        w.s.world(
            &json!({"answers": [
                user("me"),
                open_list("acme/orders", &[167]),
                answer(&["api", "graphql"], &["name=orders"], &world_for(&prs).to_string()),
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
        let pr = Server::pr("orders", 167);
        assert_eq!(server.team_mark(&pr, "t-1", "done").json()["ok"], true);
        let answered = card(&server);
        assert!(answered["thread"]["tell"].is_null(), "{answered}");
        assert!(answered["thread"]["owners"].as_object().unwrap().is_empty());
        assert_eq!(server.team_mark(&pr, "t-1", "").json()["ok"], true);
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
        let held =
            crate::tickets::claimed_ticket::yours(&w, "ORD-5 void flag", &w.folder("elsewhere"));
        let server = serve(&w, T1);
        let holding = card(&server);
        assert_eq!(
            holding["thread"]["tell"]["holds"], "ORD-5 void flag",
            "{holding}"
        );
        server.stop();
        std::fs::remove_file(held).unwrap();
    }

    fn tell_at(w: &World, now: &str) -> Value {
        let server = serve(w, now);
        let tell = card(&server)["thread"]["tell"].clone();
        server.stop();
        tell
    }

    #[test]
    fn a_card_in_fixing_has_no_starts_at_with_a_session_and_with_none() {
        let w = World::new(FIXING);
        mine_github(&w);
        at(&w, T0, &["check", "--once"]);
        at(&w, T0, &["switch", "orders#167", "auto_fix", "on"]);
        assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
        assert!(tell_at(&w, T0).get("startsAt").is_none());
        let held =
            crate::tickets::claimed_ticket::yours(&w, "ORD-5 void flag", &w.folder("elsewhere"));
        let with = tell_at(&w, T1);
        assert_eq!(with["holds"], "ORD-5 void flag", "{with}");
        assert!(with.get("startsAt").is_none());
        std::fs::remove_file(held).unwrap();
    }
}

mod window_look {
    use super::*;

    fn look(server: &Server) -> Value {
        let reply = server.api("GET", "/api/ui", &json!({}));
        assert_eq!(reply.code, 200, "{}", reply.body);
        reply.json()
    }

    #[test]
    fn the_picks_are_kept_and_read_back_with_the_rest_of_the_look() {
        use prw_answers::look::Look;

        let s = Sandbox::new(PRW);
        let server = Server::start(&s, &[]);
        assert_eq!(look(&server), json!({"ui": {}}), "nothing kept yet");

        let picks = Look {
            mode: Some("system".into()),
            dark_theme: Some("darcula".into()),
            light_theme: Some("latte".into()),
            ..Default::default()
        };
        let kept = server.look_save(&picks);
        assert_eq!(kept.code, 200, "{}", kept.body);
        server.look_save(&Look {
            motion: Some("reduce".into()),
            ..Default::default()
        });
        assert_eq!(
            look(&server),
            json!({"ui": {"mode": "system", "darkTheme": "darcula", "lightTheme": "latte", "motion": "reduce"}}),
            "a pick stays when another key is kept"
        );
    }

    #[test]
    fn a_word_the_window_could_not_read_back_is_refused() {
        use prw_answers::look::Look;

        let s = Sandbox::new(PRW);
        let server = Server::start(&s, &[]);
        for bad in [
            Look {
                mode: Some("auto".into()),
                ..Default::default()
            },
            Look {
                dark_theme: Some("No Good".into()),
                ..Default::default()
            },
            Look {
                light_theme: Some(String::new()),
                ..Default::default()
            },
        ] {
            let reply = server.look_save(&bad);
            assert_eq!(reply.code, 400, "{bad:?}: {}", reply.body);
        }
        assert_eq!(look(&server), json!({"ui": {}}), "nothing was kept");
    }
}

mod window_keys {
    use super::*;

    fn keys(server: &Server) -> Value {
        let reply = server.api("GET", "/api/keys", &json!({}));
        assert_eq!(reply.code, 200, "{}", reply.body);
        reply.json()
    }

    #[test]
    fn keys_are_kept_and_read_back() {
        use std::collections::BTreeMap;

        let s = Sandbox::new(PRW);
        let server = Server::start(&s, &[]);
        assert_eq!(keys(&server), json!({"keys": {}}), "nothing changed yet");

        let changed = BTreeMap::from([
            ("check-now".into(), "Cmd+K".into()),
            ("next-tab".into(), String::new()),
        ]);
        let reply = server.keys_keep(&changed);
        assert_eq!(reply.code, 200, "{}", reply.body);
        assert_eq!(reply.json(), json!({"ok": true, "message": "Kept."}));
        assert_eq!(keys(&server), json!({"keys": changed}));

        let back = server.keys_keep(&BTreeMap::new());
        assert_eq!(back.code, 200, "{}", back.body);
        assert_eq!(keys(&server), json!({"keys": {}}), "reset all keeps none");
    }

    #[test]
    fn a_failed_read_of_the_keys_answers_500_and_not_no_keys() {
        use std::collections::BTreeMap;

        let s = Sandbox::new(PRW);
        let server = Server::start(&s, &[]);
        let kept = BTreeMap::from([("check-now".into(), "Cmd+K".into())]);
        server.keys_keep(&kept);

        let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
        db.write(|tx| {
            tx.exec(
                "INSERT OR REPLACE INTO memory (key, value, at) VALUES ('keys', X'DEADBEEF', 0)",
                [],
            )
        })
        .unwrap();
        let reply = server.api("GET", "/api/keys", &json!({}));
        assert_eq!(reply.code, 500, "{}", reply.body);
        assert_eq!(reply.json()["ok"], json!(false), "{}", reply.body);
    }

    #[test]
    fn a_key_on_two_actions_is_refused_with_its_rule() {
        use std::collections::BTreeMap;

        let s = Sandbox::new(PRW);
        let server = Server::start(&s, &[]);
        let kept = BTreeMap::from([("tab-1".into(), "Alt+1".into())]);
        server.keys_keep(&kept);

        let twice = BTreeMap::from([
            ("check-now".into(), "Cmd+K".into()),
            ("next-tab".into(), "Cmd+K".into()),
        ]);
        let reply = server.keys_keep(&twice);
        assert_eq!(reply.code, 400, "{}", reply.body);
        assert_eq!(
            reply.json(),
            json!({"ok": false, "message": "`Cmd+K` is on check-now and next-tab."})
        );
        assert_eq!(keys(&server), json!({"keys": kept}), "nothing was kept");

        let bad_act = BTreeMap::from([("not an action".into(), "Cmd+K".into())]);
        let none = server.keys_keep(&bad_act);
        assert_eq!(none.code, 400, "{}", none.body);
    }
}

mod json_answers {
    use crate::common;

    use common::server::Server;
    use common::PRW;
    use serde_json::{json, Value};
    use std::path::Path;
    use testkit::Sandbox;

    const POSTS: &[&str] = &[];

    const SKIPPED: &[(&str, &str)] = &[];

    fn registered() -> (Vec<String>, Vec<String>) {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../features/backend/src");
        let routes = std::fs::read_to_string(dir.join("routes.rs")).unwrap();
        let mergepress = std::fs::read_to_string(dir.join("mergepress.rs")).unwrap();
        let settingspress = std::fs::read_to_string(dir.join("settingspress.rs")).unwrap();

        let extract = |text: &str| -> Vec<String> {
            let mut found = Vec::new();
            let mut rest = text;
            while let Some(at) = rest.find("\"/api/") {
                let after = &rest[at + 1..];
                let end = after.find('"').unwrap();
                found.push(after[..end].to_string());
                rest = &after[end + 1..];
            }
            found
        };

        let mut both = extract(&routes);
        both.extend(extract(&mergepress));
        both.extend(extract(&settingspress));
        both.sort();
        both.dedup();
        (both.clone(), both)
    }

    #[test]
    fn the_walk_lists_every_post_the_server_registers() {
        let mut listed: Vec<String> = POSTS.iter().map(std::string::ToString::to_string).collect();
        listed.extend(SKIPPED.iter().map(|(path, _)| path.to_string()));
        listed.sort();
        assert_eq!(
            listed.windows(2).find(|pair| pair[0] == pair[1]),
            None,
            "an address is both walked and skipped"
        );
        assert_eq!(
            listed,
            registered().1,
            "POSTS and SKIPPED must name exactly the POST routes the server registers"
        );
    }

    #[test]
    fn every_ticket_post_is_a_press_or_says_why_not() {
        use prw_action::action::{TicketButton, TicketWord};
        const CLI_ONLY: &[TicketWord] = &[
            TicketWord::Resume,
            TicketWord::CommentSeen,
            TicketWord::Question,
            TicketWord::Decision,
        ];
        let request = json!({"key": "ORD-1"});
        for word in TicketWord::ALL {
            if !CLI_ONLY.contains(word) {
                let button = TicketButton::parse(*word, &request);
                assert_eq!(button.word(), *word);
            }
        }
        let posts: Vec<String> = registered()
            .1
            .into_iter()
            .filter(|path| path.starts_with("/api/tickets/"))
            .collect();
        assert_eq!(
            posts,
            Vec::<String>::new(),
            "each ticket POST uses typed calls, none registered in routes.rs"
        );
    }

    #[test]
    fn every_get_the_server_registers_is_a_read_address_or_says_why_not() {
        use prw_reads::addresses::{ReadAddress, ADDRESSES};

        assert_eq!(ReadAddress::ALL.len(), ADDRESSES.len());
        for (addr, (expected_path, expected_what)) in ReadAddress::ALL.iter().zip(ADDRESSES.iter())
        {
            assert_eq!(addr.path(), *expected_path);
            assert_eq!(addr.what(), *expected_what);
            assert_eq!(ReadAddress::parse(expected_path), Some(*addr));
        }
        let mut listed: Vec<String> = ADDRESSES.iter().map(|(path, _)| path.to_string()).collect();
        listed.sort();
        assert_eq!(
            listed.windows(2).find(|pair| pair[0] == pair[1]),
            None,
            "an address is listed twice"
        );
        let moved = [
            "/api/activity",
            "/api/chat",
            "/api/check-steps",
            "/api/config",
            "/api/config/undo",
            "/api/did",
            "/api/errors",
            "/api/health",
            "/api/history",
            "/api/keys",
            "/api/logs",
            "/api/map",
            "/api/map/review",
            "/api/merged",
            "/api/my-prs",
            "/api/newticket/draft",
            "/api/newticket/needed",
            "/api/panel",
            "/api/presets",
            "/api/queue",
            "/api/recent",
            "/api/refs",
            "/api/repos/seen",
            "/api/reviews",
            "/api/runs",
            "/api/sessions",
            "/api/sessions/screen",
            "/api/settings",
            "/api/settings/ai-provider",
            "/api/settings/ai-provider/how",
            "/api/settings/fields",
            "/api/settings/repos",
            "/api/settings/undo",
            "/api/stages",
            "/api/status",
            "/api/summary",
            "/api/ticketchat",
            "/api/tickets",
            "/api/tickets/comments",
            "/api/tickets/draft",
            "/api/tickets/groups",
            "/api/tickets/instructions",
            "/api/tickets/jiramoves",
            "/api/ui",
            "/api/update/line",
            "/api/usage",
            "/api/welcome",
            "/api/whatsnew",
        ];
        let remaining = registered().0;
        for path in moved {
            assert!(
                !remaining.iter().any(|one| one == path),
                "{path} must no longer be registered in routes.rs"
            );
        }
        for path in &remaining {
            assert!(
                listed.contains(path),
                "routes.rs registers unexpected GET {path}"
            );
        }
    }

    #[test]
    fn every_post_that_answers_2xx_answers_json() {
        let s = Sandbox::new(PRW);
        s.config(r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}]}"#);
        let server = Server::start(&s, &[]);
        for path in POSTS {
            let reply = server.api("POST", path, &json!({}));
            if (200..300).contains(&reply.code) {
                assert!(
                    serde_json::from_str::<Value>(&reply.body).is_ok(),
                    "{path} answered {} with no JSON: {:?}",
                    reply.code,
                    reply.body
                );
            }
        }
    }

    fn with_recorded_world(run: impl FnOnce(&common::World, &Server)) {
        use common::ghworld::user;
        use common::usageworld::{plant_log, world, PATH, PLAN};
        use common::World;
        use prw_sessions::learned::{LearnedOp, LearnedRules};
        use prw_store::store;
        use prw_types::prkey::PrKey;
        use prw_types::statedir::StateDir;
        use testkit::FakeJira;

        let w = World::new(
            r#"{"me": "me", "check_interval": 0, "auto_review": {"on": true}, "repos": [{"repo": "acme/orders", "name": "orders"}], "usage": {"read": true, "week": 70, "window": 80, "mode": "calendar"}}"#,
        );
        world(&w);
        let fake = FakeJira::start(&[(&format!("GET {PATH}"), PLAN)]);
        let plan_addr = format!("{}{PATH}", fake.url);
        plant_log(&w, "s-golden-1", 740);

        let release = w.s.home().join("release");
        std::fs::create_dir_all(&release).unwrap();
        std::fs::write(release.join("VERSION"), "v1.0.0\n").unwrap();
        std::fs::write(release.join("UPSTREAM"), "github.com/acme/pr-watch\n").unwrap();
        std::fs::write(
            release.join("CHANGELOG.md"),
            "## v1.0.0 · 2026-11-01\n- **Added** First feature.\n\n### Details\n- **Fixed** A bug.\n\n## v0.9.0 · 2026-10-25\n- **Changed** Earlier work.\n",
        )
        .unwrap();

        let state_dir = StateDir::new(w.s.state());
        let conn = store::open(&state_dir.db()).unwrap();
        let pr_key: PrKey = "orders#202".parse().unwrap();
        let _ = LearnedRules::apply_ops(
            &conn,
            &state_dir,
            &pr_key,
            &[LearnedOp::Add {
                text: "Keep SQL queries parameterized".into(),
            }],
            1_793_790_000,
        )
        .unwrap();
        prw_store::keep::Keep::on(&conn)
            .serve_put(
                prw_cards::historyfind::FOUND_KEY,
                &json!({
                    "at": {"acme/orders": 1_793_790_000},
                    "prs": [{
                        "key": "orders#199",
                        "title": "Earlier merged fix",
                        "state": "MERGED",
                        "day": "2026-11-01T10:00:00Z",
                        "url": "https://github.com/acme/orders/pull/199"
                    }]
                })
                .to_string(),
            )
            .unwrap();
        drop(conn);

        std::fs::create_dir_all(w.s.state().join("logs")).unwrap();
        std::fs::write(
            w.s.state().join("logs/events.log"),
            "2026-11-04T11:50:00Z orders #202: comment from dana\n",
        )
        .unwrap();
        std::fs::write(
            w.s.state().join("logs/actions.log"),
            "2026-11-04T11:51:00Z orders PR 202: background review finished; tmux review-orders-202 · https://github.com/acme/orders/pull/202#pullrequestreview-9\n",
        )
        .unwrap();
        let err_report = w.s.prw_with(
            &[
                ("PRW_NOW", "2026-11-04T11:55:00Z"),
                ("PRW_VERSION", "v1.0.0"),
            ],
            "",
            &["report", "The push failed", "--pr", "orders", "202"],
        );
        assert_eq!(err_report.code, 0, "{}", err_report.err);

        let notify = w.log("notified");
        let open_log = w.log("opened");
        let env = [
            ("PRW_NOW", "2026-11-04T12:00:00Z"),
            ("PRW_ZONE_OFFSET_MINUTES", "0"),
            ("PRW_PLAN_ADDRESS", plan_addr.as_str()),
            ("PRW_PLAN_TOKEN", "token"),
            ("PRW_RELEASE_DIR", release.to_str().unwrap()),
            ("PRW_NOTIFY_LOG", notify.to_str().unwrap()),
            ("PRW_OPEN_LOG", open_log.to_str().unwrap()),
        ];
        let _ = user("me");
        let server = Server::start(&w.s, &env);
        run(&w, &server);
        server.stop();
        drop(fake);
    }

    #[test]
    fn all_48_read_addresses_match_recorded_world_byte_for_byte() {
        with_recorded_world(|w, server| {
            let query_for = |addr: &str| -> String {
                match addr {
                    "/api/logs" => "/api/logs?name=events".into(),
                    "/api/whatsnew" => "/api/whatsnew?at=v1.0.0".into(),
                    "/api/history" => "/api/history?open=0".into(),
                    "/api/map" | "/api/map/review" | "/api/stages" => {
                        format!("{addr}?repo=orders&number=202")
                    }
                    "/api/runs" | "/api/did" => format!("{addr}?repo=orders&pr=202"),
                    "/api/tickets/groups" | "/api/ticketchat" => format!("{addr}?keys=ORD-1"),
                    "/api/tickets/comments" => "/api/tickets/comments?key=ORD-1".into(),
                    "/api/tickets/draft" => "/api/tickets/draft?key=ORD-1&name=plan.md".into(),
                    "/api/newticket/draft" => "/api/newticket/draft?chat=c1".into(),
                    "/api/chat" => "/api/chat?id=c1&since=0".into(),
                    "/api/sessions/screen" => "/api/sessions/screen?id=s1".into(),
                    "/api/settings/ai-provider/how" => {
                        "/api/settings/ai-provider/how?name=prw-pr-review".into()
                    }
                    _ => addr.into(),
                }
            };

            let mut paths: Vec<String> = prw_reads::addresses::ADDRESSES
                .iter()
                .map(|(addr, _)| query_for(addr))
                .collect();
            paths.extend([
                "/api/logs?name=errors".into(),
                "/api/activity?kind=learned&repo=orders&page=1".into(),
                "/api/health?fresh=1".into(),
                "/api/whatsnew?since=v0.9.0".into(),
                "/api/whatsnew?before=v1.0.0".into(),
            ]);

            let norm = |raw: &str| -> String {
                let mut out = raw.to_string();
                for (path, tag) in [
                    (w.s.state(), "<STATE>"),
                    (w.s.home(), "<HOME>"),
                    (w.s.root().to_path_buf(), "<ROOT>"),
                ] {
                    if let Ok(canon) = std::fs::canonicalize(&path) {
                        out = out.replace(canon.to_string_lossy().as_ref(), tag);
                    }
                    out = out.replace(path.to_string_lossy().as_ref(), tag);
                }
                if let Some(start) = out.find("settings/tokens/new?scopes=") {
                    if let Some(desc_rel) = out[start..].find("&description=") {
                        let val_start = start + desc_rel + "&description=".len();
                        if let Some(val_end_rel) = out[val_start..].find('"') {
                            out.replace_range(val_start..val_start + val_end_rel, "<MAC>");
                        }
                    }
                }
                out
            };

            let mut recorded = serde_json::Map::new();
            for path in paths {
                let reply = server.get(&path);
                recorded.insert(path, json!({"code": reply.code, "body": norm(&reply.body)}));
            }
            let golden_path = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/testsuite/shapes/read_48_golden.json");
            let got = serde_json::to_string_pretty(&Value::Object(recorded)).unwrap() + "\n";
            if std::env::var_os("PRW_GOLDEN_WRITE").is_some() {
                std::fs::write(&golden_path, &got).unwrap();
            } else {
                let expected = std::fs::read_to_string(&golden_path).unwrap();
                assert_eq!(got, expected, "48 read addresses golden mismatch");
            }
        });
    }

    #[test]
    fn part1_typed_answers_equal_recorded_window_structs() {
        with_recorded_world(|_, server| {
            let rt = &server.runtime;
            assert_eq!(
                prw_backend::usagepress::UsagePress::usage_typed(&rt.state_dir, &*rt.parts)
                    .unwrap(),
                prw_answers::usage::UsageAnswer::parse(&server.get("/api/usage").body).unwrap()
            );
            assert_eq!(
                prw_backend::historyroutes::HistoryRoutes::history_typed(
                    &rt.state_dir,
                    &rt.registry,
                    &*rt.parts,
                    Some(rt),
                    false,
                )
                .unwrap(),
                prw_answers::history::HistoryAnswer::parse(&server.get("/api/history?open=0").body)
                    .unwrap()
            );
            assert_eq!(
                prw_backend::reports::Reports::logs_sheet_typed(
                    &rt.state_dir,
                    &prw_answers::logs::LogsAsk {
                        name: prw_answers::logs::LogName::Events,
                        which: prw_answers::logs::LogWhich::Last,
                    },
                )
                .unwrap(),
                prw_answers::logs::LogsAnswer::parse(&server.get("/api/logs?name=events").body)
                    .unwrap()
            );
            assert_eq!(
                prw_backend::reports::Reports::logs_sheet_typed(
                    &rt.state_dir,
                    &prw_answers::logs::LogsAsk {
                        name: prw_answers::logs::LogName::Errors,
                        which: prw_answers::logs::LogWhich::Last,
                    },
                )
                .unwrap(),
                prw_answers::logs::LogsAnswer::parse(&server.get("/api/logs?name=errors").body)
                    .unwrap()
            );
            assert_eq!(
                prw_backend::reports::Reports::activity_typed(
                    &rt.state_dir,
                    &prw_answers::activity::ActivityAsk::default(),
                ),
                prw_answers::activity::ActivityAnswer::parse(&server.get("/api/activity").body)
                    .unwrap()
            );
            assert_eq!(
                prw_backend::reports::Reports::activity_typed(
                    &rt.state_dir,
                    &prw_answers::activity::ActivityAsk {
                        kind: Some(prw_answers::activity::ActivityKind::Learned),
                        repo: Some("orders".into()),
                        page: 1,
                    },
                ),
                prw_answers::activity::ActivityAnswer::parse(
                    &server
                        .get("/api/activity?kind=learned&repo=orders&page=1")
                        .body
                )
                .unwrap()
            );
            assert_eq!(
                prw_backend::reports::Reports::errors_typed(&rt.state_dir)
                    .unwrap()
                    .answer,
                prw_answers::errors::ErrorsAnswer::parse(&server.get("/api/errors").body).unwrap()
            );
            assert_eq!(
                prw_backend::reports::Reports::health_typed(
                    &rt.state_dir,
                    &rt.registry,
                    &*rt.parts,
                    false,
                )
                .health,
                prw_answers::health::Health::parse(&server.get("/api/health").body).unwrap()
            );
            assert_eq!(
                prw_backend::updatepress::UpdatePress::whatsnew_typed(
                    &*rt.parts,
                    &prw_answers::whatsnew::WhatsNewAsk::At("v1.0.0".into()),
                ),
                prw_answers::whatsnew::WhatsNew::parse(&server.get("/api/whatsnew?at=v1.0.0").body)
                    .unwrap()
            );
        });
    }

    #[test]
    fn part1_refusals_keep_their_words() {
        use prw_answers::errors::Acknowledge;
        use prw_answers::refusal::RefusalKind;
        use prw_backend::reports::Reports;
        use prw_backend::usagepress::UsagePress;
        use prw_types::prkey::PrKey;
        use prw_types::PrNumber;

        with_recorded_world(|_, server| {
            let rt = &server.runtime;
            let no_pr =
                UsagePress::open_mine_typed(rt, &PrKey::empty(PrNumber::default())).unwrap_err();
            assert_eq!(no_pr.kind, RefusalKind::BadInput);
            assert_eq!(no_pr.words, "no PR named");

            let not_held =
                UsagePress::open_mine_typed(rt, &"orders#203".parse().unwrap()).unwrap_err();
            assert_eq!(not_held.kind, RefusalKind::Conflict);
            assert_eq!(not_held.words, "orders #203: no limit holds it now");

            let empty_undo = Reports::learned_undo_typed(rt, "   ").unwrap_err();
            assert_eq!(empty_undo.kind, RefusalKind::BadInput);
            assert_eq!(empty_undo.words, "rev_id is required");

            let missing_undo = Reports::learned_undo_typed(rt, "no-such-rev").unwrap_err();
            assert_eq!(missing_undo.kind, RefusalKind::BadInput);
            assert_ne!(missing_undo.words, "");

            let empty_promote = Reports::learned_promote_typed(rt, "", true).unwrap_err();
            assert_eq!(empty_promote.kind, RefusalKind::BadInput);
            assert_eq!(empty_promote.words, "rev_id is required");

            let ack_none =
                Reports::acknowledge_typed(rt, &Acknowledge::These(vec!["none".into()])).unwrap();
            assert_eq!(ack_none.message.as_deref(), Some("Nothing to acknowledge"));
        });
    }

    #[test]
    fn part2_typed_answers_equal_recorded_window_structs() {
        with_recorded_world(|_, server| {
            let rt = &server.runtime;
            assert_eq!(
                prw_backend::cards::CardRoutes::my_prs_typed(
                    &rt.state_dir,
                    &rt.registry,
                    &*rt.parts,
                    Some(rt),
                )
                .unwrap(),
                prw_answers::myprs::MyPrs::parse(&server.get("/api/my-prs").body).unwrap()
            );
            assert_eq!(
                prw_backend::cards::CardRoutes::reviews_typed(
                    &rt.state_dir,
                    &rt.registry,
                    &*rt.parts,
                    Some(rt),
                )
                .unwrap(),
                prw_answers::reviews::Reviews::parse(&server.get("/api/reviews").body).unwrap()
            );
            assert_eq!(
                prw_backend::cards::CardRoutes::queue_typed(
                    &rt.state_dir,
                    &rt.registry,
                    &*rt.parts,
                    Some(rt),
                )
                .unwrap(),
                prw_answers::queue::QueueAnswer::parse(&server.get("/api/queue").body).unwrap()
            );
            assert_eq!(
                prw_backend::cards::CardRoutes::panel_typed(
                    &rt.state_dir,
                    &rt.registry,
                    &*rt.parts,
                    Some(rt),
                )
                .unwrap(),
                prw_answers::panel::PanelAnswer::parse(&server.get("/api/panel").body).unwrap()
            );
            assert_eq!(
                prw_backend::cards::CardRoutes::merged_typed(
                    &rt.state_dir,
                    &rt.registry,
                    &*rt.parts,
                    None,
                    None,
                )
                .unwrap(),
                prw_answers::merged::MergedAnswer::parse(&server.get("/api/merged").body).unwrap()
            );
            assert_eq!(
                prw_backend::cards::CardRoutes::recent_typed(
                    &rt.state_dir,
                    &rt.registry,
                    &*rt.parts,
                    Some(rt),
                    &prw_answers::recent::RecentAsk {
                        page: 1,
                        repo: None,
                    },
                )
                .unwrap(),
                prw_answers::recent::RecentAnswer::parse(&server.get("/api/recent").body).unwrap()
            );
            let pr_key: prw_types::prkey::PrKey = "orders#202".parse().unwrap();
            let stages_reply = server.get("/api/stages?repo=orders&number=202");
            assert_eq!(stages_reply.code, 404);
            assert_eq!(
                prw_backend::maproutes::MapRoutes::stages_typed(
                    &rt.state_dir,
                    &rt.registry,
                    &prw_answers::actions::StagesTarget::Pr(pr_key.clone()),
                )
                .unwrap_err(),
                prw_answers::refusal::Refusal::not_found(
                    stages_reply.json()["message"].as_str().unwrap()
                )
            );
            let picker =
                prw_backend::runs::RunPicker::did_picker_typed(&rt.state_dir, &pr_key).unwrap();
            assert_eq!(
                picker,
                prw_answers::did::DidPicker::parse(&server.get("/api/did?repo=orders&pr=202").body)
                    .unwrap()
            );
            if let Some(run) = picker.runs.first() {
                assert_eq!(
                    prw_backend::runs::RunPicker::did_panel_typed(&rt.state_dir, &pr_key, &run.at)
                        .unwrap(),
                    prw_answers::did::DidPanelWire::parse(
                        &server
                            .get(&format!("/api/did?repo=orders&pr=202&at={}", run.at))
                            .body
                    )
                    .unwrap()
                );
            }
        });
    }

    #[test]
    fn part2_refusals_keep_their_words() {
        use prw_answers::actions::{MapTarget, StagesTarget};
        use prw_answers::merged::{MergedPr, MergedPress};
        use prw_answers::refusal::RefusalKind;
        use prw_backend::maproutes::MapRoutes;
        use prw_backend::mergepress::MergePress;
        use prw_backend::reviewpress::ReviewPress;
        use prw_backend::runs::RunPicker;
        use prw_types::prkey::PrKey;
        use prw_types::PrNumber;

        with_recorded_world(|_, server| {
            let rt = &server.runtime;
            let missing_pr: PrKey = "orders#999".parse().unwrap();

            let map_miss = MapRoutes::map_typed(
                &rt.state_dir,
                &rt.registry,
                &MapTarget::Pr(missing_pr.clone()),
            )
            .unwrap_err();
            assert_eq!(map_miss.kind, RefusalKind::NotFound);
            assert_eq!(map_miss.words, "Nothing is kept for this PR.");

            let stages_miss = MapRoutes::stages_typed(
                &rt.state_dir,
                &rt.registry,
                &StagesTarget::Review(missing_pr.clone()),
            )
            .unwrap_err();
            assert_eq!(stages_miss.kind, RefusalKind::NotFound);
            assert_eq!(stages_miss.words, "Nothing is kept for this PR.");

            let bad_did_pr =
                RunPicker::did_picker_typed(&rt.state_dir, &PrKey::empty(PrNumber::new(1)))
                    .unwrap_err();
            assert_eq!(bad_did_pr.kind, RefusalKind::BadInput);
            assert_eq!(bad_did_pr.words, "no such repo or PR");

            let bad_did_at =
                RunPicker::did_panel_typed(&rt.state_dir, &"orders#202".parse().unwrap(), "")
                    .unwrap_err();
            assert_eq!(bad_did_at.kind, RefusalKind::BadInput);
            assert_eq!(bad_did_at.words, "no such time");

            let no_merged = MergePress::merged_press_typed(
                rt,
                &MergedPress::Branch(MergedPr {
                    repo: "orders".into(),
                    pr: PrNumber::new(999),
                }),
            )
            .unwrap_err();
            assert_eq!(no_merged.kind, RefusalKind::NotFound);
            assert_eq!(
                no_merged.words,
                "orders#999 is not a merged PR on this page"
            );

            let no_hold =
                MergePress::wait_met_typed(rt, &"orders#202".parse().unwrap(), 1).unwrap_err();
            assert_eq!(no_hold.kind, RefusalKind::BadInput);
            assert_eq!(no_hold.words, "orders#202 has no hold");

            let no_resume = ReviewPress::resume_typed(rt, missing_pr, false).unwrap_err();
            assert_eq!(no_resume.kind, RefusalKind::BadInput);
            assert_ne!(no_resume.words, "");
        });
    }

    #[test]
    fn part3_typed_answers_equal_recorded_window_structs() {
        with_recorded_world(|_, server| {
            let rt = &server.runtime;
            assert_eq!(
                prw_backend::tickets::TicketRoutes::tab_typed(&rt.state_dir, &*rt.parts).unwrap(),
                prw_answers::tickets::Tickets::parse(&server.get("/api/tickets").body).unwrap()
            );
            assert_eq!(
                prw_backend::tickets::TicketRoutes::groups_typed(
                    &rt.state_dir,
                    &*rt.parts,
                    &["ORD-1"],
                )
                .unwrap(),
                prw_answers::tickets::TicketGroupsAnswer::parse(
                    &server.get("/api/tickets/groups?keys=ORD-1").body
                )
                .unwrap()
            );
            assert_eq!(
                prw_backend::tickets::TicketRoutes::comments_typed(
                    &rt.state_dir,
                    &*rt.parts,
                    "ORD-1",
                )
                .unwrap(),
                prw_answers::tickets::Comments::parse(
                    &server.get("/api/tickets/comments?key=ORD-1").body
                )
                .unwrap()
            );
            assert_eq!(
                prw_backend::tickets::TicketRoutes::moves_typed(rt, false).unwrap(),
                prw_answers::tickets::StatusesAnswer::parse(
                    &server.get("/api/tickets/jiramoves").body
                )
                .unwrap()
            );
            assert_eq!(
                prw_backend::instructroutes::InstructRoutes::list_typed(&rt.state_dir).unwrap(),
                prw_answers::instructions::Instructions::parse(
                    &server.get("/api/tickets/instructions").body
                )
                .unwrap()
            );
            assert_eq!(
                prw_backend::chatroutes::ChatRoutes::draft_typed(&rt.state_dir, &*rt.parts, "c1")
                    .unwrap(),
                prw_answers::newticket::DraftRead::Missing
            );
            assert_eq!(
                prw_backend::chatroutes::ChatRoutes::needed_typed(&rt.state_dir, &*rt.parts)
                    .unwrap(),
                prw_answers::newticket::NeededAnswer::parse(
                    &server.get("/api/newticket/needed").body
                )
                .unwrap()
            );
        });
    }

    #[test]
    fn part3_refusals_keep_their_words() {
        use prw_answers::newticket::NeededHow;
        use prw_answers::refusal::RefusalKind;
        use prw_backend::chatroutes::ChatRoutes;
        use prw_backend::instructroutes::InstructRoutes;
        use prw_backend::tickets::TicketRoutes;

        with_recorded_world(|_, server| {
            let rt = &server.runtime;
            let miss_draft =
                InstructRoutes::draft_typed(&rt.state_dir, "ORD-1", "plan.md").unwrap_err();
            assert_eq!(miss_draft.kind, RefusalKind::NotFound);
            assert_eq!(miss_draft.words, "Draft not found: plan.md");

            let bad_claim = TicketRoutes::claim_ask_typed(&rt.state_dir, "NOPE-1").unwrap_err();
            assert_eq!(bad_claim.kind, RefusalKind::BadInput);
            assert_ne!(bad_claim.words, "");

            let bad_remove = InstructRoutes::remove_typed(rt, 999).unwrap_err();
            assert_eq!(bad_remove.refusal.kind, RefusalKind::BadInput);
            assert_ne!(bad_remove.refusal.words, "");

            let bad_needed =
                ChatRoutes::needed_open_typed(rt, "missing", NeededHow::Open).unwrap_err();
            assert_eq!(bad_needed.kind, RefusalKind::NotFound);
            assert_ne!(bad_needed.words, "");
        });
    }

    #[test]
    fn part4_typed_answers_equal_recorded_window_structs() {
        with_recorded_world(|_, server| {
            let rt = &server.runtime;
            assert_eq!(
                prw_backend::sessions::SessionRoutes::list_typed(&rt.state_dir, &*rt.parts, 1)
                    .unwrap(),
                prw_answers::sessions::SessionsAnswer::parse(&server.get("/api/sessions").body)
                    .unwrap()
            );
            assert_eq!(
                prw_backend::chatroutes::ChatRoutes::ticket_chats_typed(
                    &rt.state_dir,
                    &*rt.parts,
                    &["ORD-1"],
                )
                .unwrap(),
                prw_answers::chat::TicketChatsAnswer::parse(
                    &server.get("/api/ticketchat?keys=ORD-1").body
                )
                .unwrap()
            );
            let opened = prw_backend::chatroutes::ChatRoutes::press_typed(
                rt,
                &prw_answers::chat::ChatPress::Open {
                    args: json!({"key": "ORD-1"}),
                },
            )
            .unwrap();
            let chat_id = opened.chat_id.unwrap();
            assert_eq!(
                prw_backend::chatroutes::ChatRoutes::read_typed(
                    &rt.state_dir,
                    &*rt.parts,
                    &chat_id,
                    0,
                )
                .unwrap(),
                prw_answers::chat::ThreadAnswer::parse(
                    &server.get(&format!("/api/chat?id={chat_id}&since=0")).body
                )
                .unwrap()
            );
        });
    }

    #[test]
    fn part4_refusals_keep_their_words() {
        use prw_answers::refusal::RefusalKind;
        use prw_answers::sessions::ExportTarget;
        use prw_backend::chatroutes::ChatRoutes;
        use prw_backend::exportpress::ExportPress;
        use prw_backend::sessions::SessionRoutes;

        with_recorded_world(|_, server| {
            let rt = &server.runtime;
            let miss_chat = ChatRoutes::read_typed(&rt.state_dir, &*rt.parts, "c1", 0).unwrap_err();
            assert_eq!(miss_chat.kind, RefusalKind::NotFound);
            assert_eq!(miss_chat.words, "That chat is not there.");

            let miss_screen =
                SessionRoutes::screen_typed(&rt.state_dir, &*rt.parts, "s1", "").unwrap_err();
            assert_eq!(miss_screen.kind, RefusalKind::NotFound);
            assert_eq!(miss_screen.words, "No screen for this session.");

            let bad_keys = SessionRoutes::keys_typed(&*rt.parts, "s1", "").unwrap_err();
            assert_eq!(bad_keys.kind, RefusalKind::BadInput);
            assert_eq!(bad_keys.words, "keys: the keys typed, as text.");

            let miss_size = SessionRoutes::size_typed(&*rt.parts, "nobody", 80, 24).unwrap_err();
            assert_eq!(miss_size.kind, RefusalKind::NotFound);
            assert_eq!(miss_size.words, "No such session is running.");

            let miss_export = ExportPress::export_typed(
                &rt.state_dir,
                &ExportTarget {
                    session: "nobody".into(),
                    ..Default::default()
                },
            )
            .unwrap_err();
            assert_eq!(miss_export.kind, RefusalKind::NotFound);
            assert_eq!(
                miss_export.words,
                "nothing to reopen: no session was started for it"
            );
        });
    }

    #[test]
    fn part5_typed_answers_equal_recorded_window_structs() {
        with_recorded_world(|_, server| {
            let rt = &server.runtime;
            for _ in 0..50 {
                let first = prw_backend::accountspress::AccountRoutes::settings_typed(
                    &rt.state_dir,
                    &*rt.parts,
                    Some(&rt.sign_in),
                )
                .unwrap();
                if first
                    .provider
                    .agy
                    .as_ref()
                    .is_none_or(|login| login.signed_in || !login.why.is_empty())
                {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            assert_eq!(
                prw_backend::accountspress::AccountRoutes::settings_typed(
                    &rt.state_dir,
                    &*rt.parts,
                    Some(&rt.sign_in),
                )
                .unwrap(),
                serde_json::from_str::<prw_answers::accounts::Accounts>(
                    &server.get("/api/settings").body
                )
                .unwrap()
            );
            assert_eq!(
                prw_backend::accountspress::AccountRoutes::fields_typed(
                    &rt.state_dir,
                    &*rt.parts,
                    "",
                )
                .unwrap(),
                serde_json::from_str::<prw_answers::fields::Fields>(
                    &server.get("/api/settings/fields").body
                )
                .unwrap()
            );
            assert_eq!(
                prw_backend::toolspress::ToolRoutes::repos_typed(&rt.state_dir, &*rt.parts)
                    .unwrap(),
                serde_json::from_str::<prw_answers::repostool::ReposAnswer>(
                    &server.get("/api/settings/repos").body
                )
                .unwrap()
            );
            assert_eq!(
                prw_backend::toolspress::ToolRoutes::claude_typed(&rt.state_dir).unwrap(),
                serde_json::from_str::<prw_answers::claudetool::ClaudeAnswer>(
                    &server.get("/api/settings/ai-provider").body
                )
                .unwrap()
            );
            assert_eq!(
                prw_backend::toolspress::ToolRoutes::undo_typed(&rt.state_dir, &*rt.parts).unwrap(),
                serde_json::from_str::<prw_answers::undo::UndoList>(
                    &server.get("/api/settings/undo").body
                )
                .unwrap()
            );
            assert_eq!(
                prw_backend::keyspress::KeyRoutes::read_typed(&rt.state_dir).unwrap(),
                serde_json::from_str::<prw_answers::settings::KeysAnswer>(
                    &server.get("/api/keys").body
                )
                .unwrap()
            );
            assert_eq!(
                prw_backend::lookpress::LookPress::read_typed(&rt.state_dir),
                serde_json::from_str::<prw_answers::look::LookAnswer>(&server.get("/api/ui").body)
                    .unwrap()
            );
            assert_eq!(
                prw_backend::welcomepress::WelcomeRoutes::welcome_typed(&rt.state_dir, &*rt.parts)
                    .unwrap(),
                serde_json::from_str::<prw_answers::welcome::Welcome>(
                    &server.get("/api/welcome").body
                )
                .unwrap()
            );
            assert_eq!(
                prw_backend::updatepress::UpdatePress::line_typed(&rt.state_dir, &*rt.parts)
                    .unwrap(),
                serde_json::from_str::<prw_answers::updateline::UpdateLine>(
                    &server.get("/api/update/line").body
                )
                .unwrap()
            );
            assert_eq!(
                prw_backend::settingspress::SettingsPress::config_typed(&rt.state_dir, &*rt.parts)
                    .unwrap(),
                serde_json::from_str::<prw_answers::settings::ConfigAnswer>(
                    &server.get("/api/config").body
                )
                .unwrap()
            );
            assert_eq!(
                prw_backend::settingspress::SettingsPress::undo_preview_typed(
                    &rt.state_dir,
                    &*rt.parts
                )
                .unwrap(),
                serde_json::from_str::<prw_answers::settings::UndoPreview>(
                    &server.get("/api/config/undo").body
                )
                .unwrap()
            );
            assert_eq!(
                prw_backend::settingspress::SettingsPress::presets_list_typed(&rt.state_dir)
                    .unwrap(),
                serde_json::from_str::<prw_answers::settings::PresetsAnswer>(
                    &server.get("/api/presets").body
                )
                .unwrap()
            );
            assert_eq!(
                prw_backend::settingspress::SettingsPress::refs_list_typed(&rt.state_dir).unwrap(),
                serde_json::from_str::<prw_answers::settings::RefsAnswer>(
                    &server.get("/api/refs").body
                )
                .unwrap()
            );
        });
    }

    #[test]
    fn part5_refusals_keep_their_words() {
        use prw_answers::look::Look;
        use prw_answers::refusal::RefusalKind;
        use prw_backend::accountspress::AccountRoutes;
        use prw_backend::lookpress::LookPress;
        use prw_backend::toolspress::ToolRoutes;

        with_recorded_world(|_, server| {
            let rt = &server.runtime;
            let empty_look = LookPress::save_typed(rt, &Look::default()).unwrap_err();
            assert_eq!(empty_look.kind, RefusalKind::BadInput);
            assert_eq!(empty_look.words, "not kept: nothing given");

            let miss_how = ToolRoutes::how_typed(&rt.state_dir, "missing").unwrap_err();
            assert_eq!(miss_how.kind, RefusalKind::NotFound);
            assert_eq!(miss_how.words, "No text found for that skill.");

            let bad_switch = ToolRoutes::switch_typed(rt, "nope", true).unwrap_err();
            assert_eq!(bad_switch.kind, RefusalKind::BadInput);
            assert_eq!(bad_switch.words, "Which switch?");

            let bad_target = AccountRoutes::sign_in_target_typed(rt, "nope").unwrap_err();
            assert_eq!(bad_target.kind, RefusalKind::BadInput);
            assert_eq!(bad_target.words, "unknown sign-in target");
        });
    }
}

mod welcome_rows {
    use super::*;

    fn rows(server: &Server) -> Vec<String> {
        let reply = server.api("GET", "/api/welcome", &json!({}));
        assert_eq!(reply.code, 200, "{}", reply.body);
        reply.json()["rows"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|row| row["key"].as_str().unwrap_or_default().to_string())
            .collect()
    }

    #[test]
    fn the_welcome_lists_the_repo_row_until_a_repo_is_watched() {
        let s = Sandbox::new(PRW);
        let server = Server::start(&s, &[]);
        assert!(rows(&server).contains(&"repo".to_string()), "no repo yet");

        s.config(r#"{"repos": [{"repo": "acme/api"}]}"#);
        assert!(
            !rows(&server).contains(&"repo".to_string()),
            "a repo is watched"
        );
    }
}

#[test]
fn logs_spans_prints_the_kept_day_with_the_wire_version_the_finder_reads() {
    let sandbox = Sandbox::new(PRW);
    let none = sandbox.prw(&["logs", "spans", "--json"]);
    assert_eq!(none.code, 0, "{}", none.err);
    assert_eq!(none.json()["version"], 1);
    assert_eq!(none.json()["day"], Value::Null);

    let logs = sandbox.state().join("logs");
    std::fs::create_dir_all(&logs).unwrap();
    std::fs::write(
        logs.join("spans.log"),
        "2026-12-08T06:00:00Z {\"ms\":412.3,\"ok\":true,\"span\":\"check.round\"}\n",
    )
    .unwrap();
    assert_eq!(sandbox.prw_at("2026-12-09", &["logs", "rotate"]).code, 0);
    let kept = sandbox.prw(&["logs", "spans", "--json"]).json();
    assert_eq!(kept["version"], 1);
    assert_eq!(kept["day"], "2026-12-08");
    assert_eq!(kept["spans"][0]["span"], "check.round");
    assert!(kept["spans"][0]["p95_ms"].is_number());
}
