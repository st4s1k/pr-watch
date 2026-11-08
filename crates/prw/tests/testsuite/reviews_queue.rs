//! Reviews in prw, part 1 end to end: when passes start and in what order. `prw` runs as a program with the fake gh and
//! the fake claude. One scenario: a PR with a head not reviewed starts one pass inside the working hours and none
//! outside; one over the size limit says why; with one worker at once the second PR waits, in the automatic order or
//! yours; Stop frees the worker and is no try; the daily limit and the hours hold a pass, the one that ends last is
//! named on the card; Review now starts at any hour; the page's presses (Pause, Resume, the busy question, how many at
//! once, Stop) do the same.
use crate::common;

use common::reviewsworld::{check, github, prw, CONFIG, T1, T1_10, T1_5, T2, T3};
use common::server::Server;
use common::{tag_env, World};
use serde_json::{json, Value};
use testkit::Run;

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

fn card(w: &World, key: &str) -> Value {
    let cards = w.s.prw(&["cards", "--json"]).json();
    let found = cards["cards"]
        .as_array()
        .unwrap()
        .iter()
        .find(|card| card["key"] == key)
        .cloned();
    found.unwrap_or_else(|| panic!("no card {key}"))
}

/// The ids of the review sessions that run.
fn running(w: &World) -> Vec<String> {
    let mut ids: Vec<String> = w
        .sessions()
        .iter()
        .filter(|one| one["kind"] == "review")
        .map(|one| one["id"].as_str().unwrap().to_string())
        .collect();
    ids.sort();
    ids
}

fn at_once(w: &World) -> Value {
    let text = std::fs::read_to_string(w.s.state().join("config.json")).unwrap();
    serde_json::from_str::<Value>(&text).unwrap()["auto_review"]["at_once"]["prs"].clone()
}

fn press(server: &Server, body: Value) -> (u16, Value) {
    let reply = server.api("POST", "/api/action", &body);
    (reply.code, reply.json())
}

#[test]
fn reviews_part_one_when_passes_start_and_in_what_order() {
    let w = World::new(CONFIG);
    github(&w);

    // inside the hours the smallest PR starts; the next waits; the one over the limit says why
    check(&w, T1);
    assert_eq!(running(&w), ["orders-201-review"]);
    assert_eq!(card(&w, "orders#201")["background"]["phase"], "reviewing");
    let waiting = card(&w, "orders#202");
    assert_eq!(waiting["queued"]["place"], 1);
    assert_eq!(waiting["queued"]["why"], "auto");
    assert_eq!(card(&w, "orders#204")["queued"]["place"], 2);
    let big = card(&w, "orders#203");
    assert!(big["queued"].is_null());
    let said = big["notStarted"].as_str().unwrap();
    assert!(said.contains("500") && said.contains("100"), "{said}");
    let over = refused(&prw(&w, T1, &["review-now", "orders", "203"]));
    assert!(over.contains("500") && over.contains("100"), "{over}");

    // your order wins; back to the automatic one
    one_line(&prw(&w, T1, &["queue-order", "orders#204", "orders#202"]));
    assert_eq!(card(&w, "orders#204")["queued"]["place"], 1);
    assert_eq!(card(&w, "orders#202")["queued"]["place"], 2);
    assert_eq!(
        prw(&w, T1, &["queue-order"]).out,
        "orders#204\norders#202\n"
    );
    one_line(&prw(&w, T1, &["queue-order", "--auto"]));
    assert_eq!(card(&w, "orders#202")["queued"]["place"], 1);
    one_line(&prw(&w, T1, &["queue-order", "orders#204", "orders#202"]));

    // Stop ends the pass and frees its worker; the stopped head does not start again by itself
    one_line(&prw(&w, T1, &["review-stop", "orders", "201"]));
    assert_eq!(w.state_of("orders-201-review"), "ended");
    assert!(card(&w, "orders#201")["background"].is_null());
    check(&w, T1_5);
    assert_eq!(
        running(&w),
        ["orders-204-review"],
        "yours first, 201 not again"
    );

    // the daily limit holds the third pass
    check(&w, T1_10);
    let held = &card(&w, "orders#202")["queued"]["held"];
    assert_eq!(held["reason"], "limit");
    assert_eq!(held["until"], "2026-11-03T00:00:00Z");
    one_line(&prw(&w, T1_10, &["review-stop", "orders", "204"]));

    // outside the hours two holds end at different times; the one that ends last is named
    check(&w, T2);
    assert!(running(&w).is_empty(), "20:00 is outside the hours");
    let queued = &card(&w, "orders#202")["queued"];
    assert_eq!(queued["held"]["reason"], "hours");
    assert_eq!(queued["held"]["until"], "2026-11-03T09:00:00Z");
    let reasons: Vec<&str> = queued["holds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|hold| hold["reason"].as_str().unwrap())
        .collect();
    assert_eq!(reasons, ["hours", "limit"]);

    // a new day resets the limit; the hours still hold; Review now ignores the hours
    check(&w, T3);
    assert!(running(&w).is_empty());
    let queued = &card(&w, "orders#202")["queued"];
    assert_eq!(queued["held"]["reason"], "hours");
    assert_eq!(queued["held"]["until"], "2026-11-03T09:00:00Z");
    one_line(&prw(&w, T3, &["review-now", "orders", "202"]));
    assert_eq!(running(&w), ["orders-202-review"]);

    // the page's presses
    let (args, log) = (w.log("rev-args"), w.log("rev"));
    let mut env = tag_env(&args, &log).to_vec();
    env.extend([("PRW_NOW", T3), ("PRW_ZONE_OFFSET_MINUTES", "0")]);
    let server = Server::start(&w.s, &env);
    let target = json!({"repo": "orders", "pr": 202});
    let with = |action: &str, more: Value| {
        let mut body = target.clone();
        body["action"] = json!(action);
        for (name, value) in more.as_object().unwrap() {
            body[name] = value.clone();
        }
        body
    };
    let (code, paused) = press(&server, with("review-pause", json!({})));
    assert_eq!((code, &paused["ok"]), (200, &json!(true)), "{paused}");
    let paused = card(&w, "orders#202");
    assert_eq!(
        paused["background"]["phase"], "reviewing",
        "a pause is a reviewing pass that is paused"
    );
    assert!(paused["background"]["paused"].is_string(), "{paused}");
    let (code, resumed) = press(&server, with("review-resume", json!({})));
    assert_eq!((code, &resumed["ok"]), (200, &json!(true)), "{resumed}");
    assert_eq!(card(&w, "orders#202")["background"]["phase"], "reviewing");

    // a higher number asks first; a yes keeps it; a lower one asks nothing
    let (_, ask) = press(
        &server,
        json!({"action": "at-once", "queue": "prs", "n": 2}),
    );
    assert!(ask["ask"].is_object(), "{ask}");
    assert_eq!(at_once(&w), json!(1));
    let (_, kept) = press(
        &server,
        json!({"action": "at-once", "queue": "prs", "n": 2, "ack": true}),
    );
    assert_eq!(kept["ok"], true, "{kept}");
    assert_eq!(at_once(&w), json!(2));
    let (_, lower) = press(
        &server,
        json!({"action": "at-once", "queue": "prs", "n": 1}),
    );
    assert_eq!(lower["ok"], true, "{lower}");
    assert_eq!(at_once(&w), json!(1));

    // the busy question: a PR sent to the front of a full queue asks how; Pause frees the worker and starts it
    let (code, busy) = press(
        &server,
        json!({"action": "review-now", "repo": "orders", "pr": 204}),
    );
    assert_eq!((code, &busy["ok"]), (200, &json!(true)), "{busy}");
    // the fields the page reads (dashboard/ui/busyask/busyask.js): the title and sub, and each answer's title and text
    let asked = &busy["busy"];
    assert_eq!(asked["title"], "The PR-review worker is busy", "{busy}");
    assert_eq!(asked["sub"], "Start orders #204 now?", "{busy}");
    assert_eq!(asked["queue"], "prs", "{busy}");
    assert_eq!(asked["key"], "orders#204", "{busy}");
    assert_eq!(
        asked["pause"]["title"], "Pause orders #202 and start it",
        "{busy}"
    );
    assert!(
        asked["pause"]["text"]
            .as_str()
            .unwrap()
            .contains("orders #202, the one you asked for first, started at 07:00"),
        "{busy}"
    );
    assert_eq!(asked["add"]["title"], "Add another worker and start it");
    assert_eq!(
        asked["add"]["text"],
        "2 reviews at the same time: more of your usage at once."
    );
    assert_eq!(asked["wait"]["title"], "Wait at the front");
    assert_eq!(asked["wait"]["text"], "It starts when a worker is free.");
    assert!(asked["kept"].is_null(), "{busy}");
    assert_eq!(running(&w), ["orders-202-review"]);
    let (_, how) = press(
        &server,
        json!({"action": "review-busy", "repo": "orders", "pr": 204, "how": "pause"}),
    );
    assert_eq!(how["ok"], true, "{how}");
    assert!(card(&w, "orders#202")["background"]["paused"].is_string());
    assert_eq!(card(&w, "orders#204")["background"]["phase"], "reviewing");

    // Stop from the page; the paused pass goes on first at the next free worker
    let (_, stopped) = press(
        &server,
        json!({"action": "review-stop", "repo": "orders", "pr": 204}),
    );
    assert_eq!(stopped["ok"], true, "{stopped}");
    check(&w, T3);
    assert_eq!(card(&w, "orders#202")["background"]["phase"], "reviewing");
    let (code, order) = press(
        &server,
        json!({"action": "queue-order", "order": ["orders#999"]}),
    );
    assert_eq!((code, &order["ok"]), (400, &json!(false)), "{order}");
    server.stop();

    // Review now also runs on a PR reviewed at its head with nothing new since, and counts toward the day's limit
    refused(&prw(&w, T3, &["review-now", "orders", "205"]));
    w.s.config(&CONFIG.replace("\"max_per_day\": 2", "\"max_per_day\": 5"));
    one_line(&prw(&w, T3, &["review-stop", "orders", "202"]));
    one_line(&prw(&w, T3, &["review-now", "orders", "205"]));
    assert_eq!(running(&w), ["orders-205-review"]);
}

#[test]
fn a_pr_held_by_its_fix_session_waits_and_asks_nothing_while_a_worker_is_free() {
    let w = World::new(
        &CONFIG
            .replace("\"prs\": 1", "\"prs\": 4")
            .replace("\"max_per_day\": 2", "\"max_per_day\": 9"),
    );
    github(&w);
    let folder = w.folder("fix");
    w.start(
        "fix",
        "fix",
        &[
            "--repo",
            "orders",
            "--pr",
            "202",
            "--ticket",
            "ORD-5",
            "--folder",
            folder.to_str().unwrap(),
        ],
    );
    let fix = w
        .sessions()
        .iter()
        .find(|one| one["kind"] == "fix")
        .map(|one| one["id"].as_str().unwrap().to_string())
        .expect("the fix session");
    check(&w, T1);
    assert_eq!(running(&w), ["orders-201-review", "orders-204-review"]);
    let (args, log) = (w.log("rev-args"), w.log("rev"));
    let mut env = tag_env(&args, &log).to_vec();
    env.extend([("PRW_NOW", T1), ("PRW_ZONE_OFFSET_MINUTES", "0")]);
    let server = Server::start(&w.s, &env);
    // 4 workers: two reviews and the fix session hold three, one is free: no question
    let (code, said) = press(
        &server,
        json!({"action": "review-now", "repo": "orders", "pr": 202}),
    );
    assert_eq!((code, &said["ok"]), (200, &json!(true)), "{said}");
    assert!(
        said["busy"].is_null(),
        "no question with a worker free: {said}"
    );
    assert_eq!(
        said["message"],
        format!("orders #202: queued, waits for {fix} to close"),
        "{said}"
    );
    server.stop();
}
