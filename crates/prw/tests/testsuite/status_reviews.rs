//! The review queue's parts of /api/status (the switch, part 3): what the page reads of the background reviews
//! (`background`: whether they start by themselves, who runs, the workers), of a PR of someone else in the queue (`turn`
//! queued or reviewing, its place in its own queue, your order, Review now, a pause) and of a review that offers its
//! approval (`turn` ready, which draws Approve). `prw` runs as a program with the fake gh and the fake claude.
use crate::common;

use common::reviewsworld::{check, github, map_now, CONFIG, T1, T2};
use common::server::Server;
use common::shape::reads;
use common::{tag_env, World};
use prw_core::clock;
use serde_json::{json, Value};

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

/// The card of PR `number` of orders, as the page reads it.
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

    // who runs, who waits, and the workers the page draws its steppers from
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
    assert_eq!(running["turn"], "reviewing", "{running}");
    assert_eq!(running["background"]["phase"], "reviewing");
    assert_eq!(running["background"].get("paused"), None);
    assert_eq!(next["turn"], "queued", "{next}");
    // the Stages map says the same as the bands
    assert_eq!(map_now(&server, "orders", 201)["state"], "Reviewing now");
    assert_eq!(map_now(&server, "orders", 202)["state"], "Queued");
    // a full review carries none of a short pass's marks
    for kind in ["checks", "conflict"] {
        assert_eq!(running["background"].get(kind), None, "{running}");
        assert_eq!(next["queued"].get(kind), None, "{next}");
    }
    assert_eq!(next["queued"]["why"], "auto");
    assert_eq!(next["queued"]["place"], 1, "its place in its own queue");
    assert_eq!(after["queued"]["place"], 2);
    assert_eq!(next["queued"].get("placed"), None, "no order of yours yet");

    // your order: placed, each one's index in it, the places follow
    press(
        &server,
        json!({"action": "queue-order", "order": ["orders#204", "orders#202"]}),
    );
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
    press(&server, json!({"action": "queue-order", "reset": true}));
    let state = status(&server);
    assert_eq!(
        pr(&state, 204)["queued"].get("placed"),
        None,
        "back to the automatic order"
    );
    assert_eq!(pr(&state, 204)["queued"].get("order"), None);

    // Review now sends it ahead: asked
    press(
        &server,
        json!({"action": "review-now", "repo": "orders", "pr": 204}),
    );
    let state = status(&server);
    assert_eq!(
        pr(&state, 204)["queued"]["asked"],
        true,
        "{}",
        pr(&state, 204)
    );
    assert_eq!(pr(&state, 204)["queued"]["place"], 1);

    // a pause: still reviewing for the page, with the time it paused and that it goes on next
    press(
        &server,
        json!({"action": "review-pause", "repo": "orders", "pr": 201}),
    );
    let state = status(&server);
    let paused = pr(&state, 201);
    assert_eq!(paused["turn"], "reviewing");
    assert_eq!(paused["background"]["phase"], "reviewing", "{paused}");
    assert!(paused["background"]["paused"].is_string(), "{paused}");
    assert_eq!(
        state["background"]["running"],
        json!(["orders#204"]),
        "a paused pass does not run: the one sent ahead took its worker"
    );
    press(
        &server,
        json!({"action": "review-resume", "repo": "orders", "pr": 201}),
    );
    server.stop();

    // outside the working hours the entry says so and has no place; Review now ignores the hours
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
    let session = [("PR_WATCH_BACKGROUND", "orders-201-review")];
    let claimed = w.run(&session, "", &["review", "start-pass", "orders", "201"]);
    assert_eq!(claimed.code, 0, "{}", claimed.err);
    let mid = serve(&w, T1);
    assert_eq!(pr(&status(&mid), 201)["liveLock"], true);
    mid.stop();
    let ended = w.run(
        &session,
        "",
        &[
            "review",
            "end-pass",
            "orders",
            "201",
            "--head",
            "h201",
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
    assert_eq!(offered["turn"], "ready", "{offered}");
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
            .contains("ready for your approval"),
        "{offered}"
    );
    server.stop();
}
