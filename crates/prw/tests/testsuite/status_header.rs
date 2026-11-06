//! The header's parts of /api/status (the switch, part 2): the watcher's chip and picker, the Auto review switch with its
//! limits and hours, Auto-rebase and Private review, each repo's Automatic review, the Errors and Sessions badges, the
//! look and What's new. Every press of the page is answered with the whole status, which the page puts in place of its
//! own. `prw` runs as a program with the testkit's fake tools.
use crate::common;

use common::server::Server;
use common::shape::reads;
use common::World;
use serde_json::{json, Value};

const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "after_hours_interval": 1800,
    "working_hours": {"on": true, "from": "08:00", "to": "19:00"},
    "auto_review": {"max_lines": 400, "max_per_day": 5, "mine": {"on": false}}, "auto_rebase": {"on": true},
    "repos": [{"repo": "acme/orders", "name": "orders"}, {"repo": "acme/billing", "name": "billing", "auto_review": false}]}"#;

/// A time inside the working hours, so a Manual interval stays Manual whatever the hour the test runs at.
const WORKING: [(&str, &str); 2] = [
    ("PRW_NOW", "2026-11-02T12:00:00Z"),
    ("PRW_ZONE_OFFSET_MINUTES", "0"),
];

fn status(server: &Server) -> Value {
    let said = server.api("GET", "/api/status", &json!({}));
    assert_eq!(said.code, 200, "{}", said.body);
    said.json()
}

fn press(server: &Server, body: Value) -> Value {
    let said = server.api("POST", "/api/action", &body);
    assert_eq!(said.code, 200, "{body}: {}", said.body);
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
        "API-1",
        "--folder",
        folder.to_str().unwrap(),
    ];
    w.start("badge", "fix", &flags);
    let seen = server.api(
        "POST",
        "/api/ui",
        &json!({"theme": "cosmic", "whatsNewSeen": "1.2.3"}),
    );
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
    let w = World::new(CONFIG);
    let server = Server::start(&w.s, &WORKING);

    let off = press(&server, json!({"action": "shutdown"}));
    reads(&off["status"], "status");
    assert_eq!(off["status"]["watcher"]["running"], false);
    assert!(off["status"]["watcher"]["off"]["since"].is_string());
    assert_eq!(off["status"]["health"]["kind"], "off");
    assert_eq!(off["status"]["watcher"]["power"], "shut down");

    let on = press(&server, json!({"action": "power-on"}));
    assert_eq!(on["status"]["watcher"]["running"], true);
    assert_eq!(on["status"]["watcher"]["off"], Value::Null);

    let every = press(&server, json!({"action": "interval", "seconds": 300}));
    assert_eq!(every["status"]["watcher"]["interval"], 300, "{every}");
    assert!(every["status"]["repos"].is_array(), "the whole state");

    let after = press(
        &server,
        json!({"action": "interval", "seconds": 900, "after": true}),
    );
    assert_eq!(after["status"]["autoReview"]["hours"]["afterEvery"], 900);

    let switch = press(&server, json!({"action": "auto-rebase-off"}));
    assert_eq!(switch["status"]["autoRebase"]["on"], false, "{switch}");
    let mine = press(&server, json!({"action": "mine-review-on"}));
    assert_eq!(mine["status"]["mineReview"]["on"], true, "{mine}");
    let repo = press(
        &server,
        json!({"action": "repo-auto-review-on", "repo": "billing"}),
    );
    assert_eq!(repo["status"]["repos"][1]["autoReview"], true, "{repo}");

    let asked = press(&server, json!({"action": "status"}));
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
fn auto_rebase_running_lists_each_pr_whose_conflict_session_lives() {
    let w = World::new(CONFIG);
    let one = json!({"key": "orders#172", "mine": true, "head": "h1", "base": "main", "branch": "feature/API-4791",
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
        "API-4791",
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

    for round in 0..2 {
        w.s.prw(&["send", &id, "quit"]);
        assert!(
            common::wait(|| w.sessions().iter().all(|one| one["id"] != id)),
            "{round}"
        );
        assert_eq!(w.event("conflict", &id, "end", "").code, 0);
    }
    assert_eq!(status(&server)["autoRebase"]["running"], json!([]));
}

/// The old server's numbers (`LOCK_SLOW`, `LOCK_STUCK`, `AGE_OLD`): a quiet review lock is slow after 5 minutes and
/// stuck after 10, a card's age turns amber after 3 hours.
#[test]
fn the_status_sends_the_old_server_s_limits() {
    let w = World::new(CONFIG);
    let server = Server::start(&w.s, &WORKING);
    let limits = &status(&server)["limits"];
    assert_eq!(limits["lockSlow"], 300, "{limits}");
    assert_eq!(limits["lockStuck"], 600, "{limits}");
    assert_eq!(limits["ageOld"], 10800, "{limits}");
}
