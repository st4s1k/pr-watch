use prw_core::clock;
use serde_json::{json, Value};

use super::ReviewBand;

fn now() -> i64 {
    clock::parse("2026-11-23T12:00:00Z").unwrap()
}

/// An open PR of someone else in `turn`, last moved at `active`.
fn pr(number: u32, turn: &str, active: &str) -> Value {
    json!({
        "repo": "api", "number": number, "title": format!("PR {number}"),
        "url": format!("https://github.com/acme/api/pull/{number}"), "turn": turn,
        "reason": "waits", "activeAt": active, "author": "lena", "authorName": "Lena Kim",
        "lines": 40, "ci": {"state": "green"}, "queued": null, "background": null, "lock": null,
        "liveLock": false,
    })
}

/// A queued PR with the `queued` note a check keeps.
fn queued(number: u32, note: Value) -> Value {
    let mut one = pr(number, "queued", "2026-11-23T10:00:00Z");
    one["queued"] = note;
    one
}

fn answer(prs: Vec<Value>) -> Value {
    json!({"loading": false, "repos": [{"name": "api", "prs": prs}]})
}

fn never(_: &str) -> Option<bool> {
    None
}

fn names(band: &Value) -> Vec<&str> {
    let bands = band["bands"].as_array().unwrap();
    bands
        .iter()
        .map(|one| one["name"].as_str().unwrap())
        .collect()
}

fn numbers(band: &Value, name: &str) -> Vec<u64> {
    let bands = band["bands"].as_array().unwrap();
    let one = bands.iter().find(|one| one["name"] == name).unwrap();
    let rows = one["rows"].as_array().unwrap();
    rows.iter()
        .map(|row| row["number"].as_u64().unwrap())
        .collect()
}

fn band<'a>(window: &'a Value, name: &str) -> &'a Value {
    let bands = window["bands"].as_array().unwrap();
    bands.iter().find(|one| one["name"] == name).unwrap()
}

#[test]
fn bands_stand_in_order_and_empty_ones_go() {
    let prs = vec![
        pr(3, "done", "2026-11-23T09:00:00Z"),
        pr(2, "author", "2026-11-23T09:00:00Z"),
    ];
    let window = ReviewBand::window(&answer(prs), &never, now());
    assert_eq!(
        names(&window),
        ["me", "author", "done"],
        "no ready, no queue"
    );

    let me = band(&window, "me");
    assert_eq!(me["count"], 0);
    assert_eq!(me["empty"], "Nothing needs you right now");
    assert_eq!(me["title"], "Your turn");
    assert_eq!(band(&window, "author")["count"], 1);
}

#[test]
fn a_band_says_what_it_holds_while_folded() {
    let prs = vec![pr(2, "author", "2026-11-23T09:00:00Z")];
    let window = ReviewBand::window(&answer(prs), &never, now());
    assert_eq!(band(&window, "author")["said"], "nothing needs you");
    assert_eq!(
        band(&window, "me")["said"],
        "nothing needs you",
        "an empty band says it too"
    );

    let prs = vec![pr(2, "skipped", "2026-11-23T09:00:00Z")];
    let window = ReviewBand::window(&answer(prs), &never, now());
    assert_eq!(
        band(&window, "skipped")["said"],
        "a rule in Settings leaves them out"
    );
}

#[test]
fn each_band_is_newest_first() {
    let prs = vec![
        pr(1, "author", "2026-11-23T08:00:00Z"),
        pr(2, "author", "2026-11-23T11:00:00Z"),
        pr(3, "author", "2026-11-23T09:30:00Z"),
        pr(4, "me", "2026-11-22T09:30:00Z"),
        pr(5, "me", "2026-11-23T09:30:00Z"),
    ];
    let window = ReviewBand::window(&answer(prs), &never, now());
    assert_eq!(numbers(&window, "author"), [2, 3, 1]);
    assert_eq!(numbers(&window, "me"), [5, 4]);
}

#[test]
fn a_pr_with_no_known_time_goes_last() {
    let mut unknown = pr(1, "author", "");
    unknown["activeAt"] = Value::Null;
    let prs = vec![unknown, pr(2, "author", "2026-11-23T08:00:00Z")];
    let window = ReviewBand::window(&answer(prs), &never, now());
    assert_eq!(numbers(&window, "author"), [2, 1]);
}

#[test]
fn queued_is_in_queue_order() {
    let ordered = vec![
        queued(1, json!({"order": 2})),
        queued(2, json!({"order": 0})),
        queued(3, json!({"order": 1})),
        queued(4, json!({})),
    ];
    let window = ReviewBand::window(&answer(ordered), &never, now());
    assert_eq!(
        numbers(&window, "queued"),
        [2, 3, 1, 4],
        "your order, the ones with none last"
    );

    let placed = vec![
        queued(1, json!({"retried": true})),
        queued(2, json!({"quietUntil": "2026-11-23T13:00:00Z"})),
        queued(3, json!({"place": 2})),
        queued(4, json!({"quietUntil": "2026-11-23T12:30:00Z"})),
        queued(5, json!({"place": 1})),
        queued(6, json!({})),
    ];
    let window = ReviewBand::window(&answer(placed), &never, now());
    assert_eq!(
        numbers(&window, "queued"),
        [5, 3, 4, 2, 6, 1],
        "by place, then the ones that wait for their author soonest first, then the rest, a retry last"
    );
}

#[test]
fn queued_with_no_place_goes_by_size() {
    let mut big = queued(1, json!({}));
    big["lines"] = json!(900);
    let mut small = queued(2, json!({}));
    small["lines"] = json!(12);
    let window = ReviewBand::window(&answer(vec![big, small]), &never, now());
    assert_eq!(numbers(&window, "queued"), [2, 1], "fewer lines first");
}

#[test]
fn a_kept_fold_wins_over_the_start() {
    let prs = vec![
        pr(1, "done", "2026-11-23T08:00:00Z"),
        pr(2, "author", "2026-11-23T08:00:00Z"),
    ];
    let window = ReviewBand::window(&answer(prs.clone()), &never, now());
    assert_eq!(band(&window, "done")["folded"], true, "Quiet starts folded");
    assert_eq!(band(&window, "author")["folded"], false);

    let kept = |name: &str| match name {
        "done" => Some(true),
        "author" => Some(false),
        _ => None,
    };
    let window = ReviewBand::window(&answer(prs.clone()), &kept, now());
    assert_eq!(band(&window, "done")["folded"], false, "kept open");

    let kept = |name: &str| (name == "author").then_some(false);
    let window = ReviewBand::window(&answer(prs), &kept, now());
    assert_eq!(band(&window, "author")["folded"], true, "kept closed");
}

#[test]
fn no_watched_repo_says_how_to_add_one() {
    let none = json!({"loading": false, "repos": []});
    let window = ReviewBand::window(&none, &never, now());
    assert_eq!(
        window["none"],
        "No repos watched yet. Add one with + on the Repos line."
    );

    let window = ReviewBand::window(&answer(vec![]), &never, now());
    assert!(window["none"].is_null(), "a watched repo with no PR");
}

#[test]
fn before_the_first_check_it_says_why_there_is_nothing() {
    let waiting = json!({
        "loading": true, "repos": [{"name": "api", "prs": []}],
        "watcher": {"checking": true, "interval": 60},
    });
    let window = ReviewBand::window(&waiting, &never, now());
    assert_eq!(window["loading"], "Checking GitHub for the first time…");

    let waiting = json!({
        "loading": true, "repos": [{"name": "api", "prs": []}],
        "watcher": {"checking": false, "interval": 0},
    });
    let window = ReviewBand::window(&waiting, &never, now());
    assert_eq!(window["loading"], "No cards yet · press Check now");

    let waiting = json!({
        "loading": true, "repos": [{"name": "api", "prs": []}],
        "watcher": {"checking": false, "interval": 60},
    });
    let window = ReviewBand::window(&waiting, &never, now());
    assert_eq!(
        window["loading"],
        "No cards yet · they come with the first check"
    );

    let window = ReviewBand::window(&answer(vec![]), &never, now());
    assert!(window["loading"].is_null());
}

#[test]
fn only_the_bands_of_the_table_have_a_fold() {
    for name in [
        "me",
        "ready",
        "reviewing",
        "queued",
        "author",
        "done",
        "skipped",
    ] {
        assert!(ReviewBand::has(name), "{name}");
    }
    assert!(!ReviewBand::has("mine"));
    assert!(!ReviewBand::has(""));
}

#[test]
fn only_your_turn_and_ready_open_their_cards() {
    let prs = vec![
        pr(1, "me", "2026-11-23T11:00:00Z"),
        pr(2, "ready", "2026-11-23T11:00:00Z"),
        pr(3, "reviewing", "2026-11-23T11:00:00Z"),
        queued(4, json!({"why": "auto"})),
        pr(5, "author", "2026-11-23T11:00:00Z"),
        pr(6, "done", "2026-11-23T11:00:00Z"),
        pr(7, "skipped", "2026-11-23T11:00:00Z"),
    ];
    let shown = ReviewBand::window(&answer(prs), &never, now());
    let closed = |name: &str| band(&shown, name)["closed"].clone();
    assert_eq!(closed("me"), false, "Your turn shows its cards");
    assert_eq!(closed("ready"), false, "Ready shows its cards");
    for name in ["reviewing", "queued", "author", "done", "skipped"] {
        assert_eq!(
            closed(name),
            true,
            "{name} shows each PR closed until you open it"
        );
    }
}

#[test]
fn a_row_of_a_band_carries_its_card_from_the_status() {
    let prs = vec![pr(1, "ready", "2026-11-23T11:00:00Z")];
    let shown = ReviewBand::window(&answer(prs), &never, now());
    let row = &band(&shown, "ready")["rows"][0];
    assert_eq!(row["card"]["approve"]["words"], "Approve");
}
