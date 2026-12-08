use prw_types::clock;
use serde_json::{json, Value};

use super::ReviewBand;

fn now() -> i64 {
    clock::parse("2026-11-23T12:00:00Z").unwrap()
}

fn pr(number: u32, section: &str, tag: Option<(&str, &str)>, needs: bool, active: &str) -> Value {
    json!({
        "repo": "api", "number": number, "title": format!("PR {number}"),
        "url": format!("https://github.com/acme/api/pull/{number}"), "section": section,
        "tag": tag.map(|(words, tone)| json!({"words": words, "tone": tone})),
        "needsYou": needs, "opens": needs || (section == "review_requested" && tag.is_none()),
        "move": matches!(section, "review_requested" | "in_review"),
        "reason": "waits", "activeAt": active, "author": "lena", "authorName": "Lena Kim",
        "lines": 40, "ci": {"state": "green"}, "queued": null, "background": null, "lock": null,
        "liveLock": false,
    })
}

fn answer(prs: &[Value]) -> Value {
    json!({"loading": false, "repos": [{"name": "api", "prs": prs}]})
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
        pr(5, "not_reviewed", None, false, "2026-11-23T09:00:00Z"),
        pr(4, "draft", None, false, "2026-11-23T09:00:00Z"),
        pr(3, "approved", None, false, "2026-11-23T09:00:00Z"),
        pr(
            2,
            "in_review",
            Some(("Asks you", "amber")),
            true,
            "2026-11-23T09:00:00Z",
        ),
    ];
    let window = ReviewBand::window(&answer(&prs), now());
    assert_eq!(
        names(&window),
        [
            "review_requested",
            "in_review",
            "approved",
            "draft",
            "not_reviewed"
        ]
    );

    let requested = band(&window, "review_requested");
    assert_eq!(requested["count"], 0);
    assert_eq!(requested["empty"], "Nothing needs you right now");
    assert_eq!(requested["title"], "Review requested");

    let in_review = band(&window, "in_review");
    assert_eq!(in_review["count"], 1);
    assert_eq!(in_review["needs"], 1);
    assert_eq!(in_review["title"], "In review");
}

#[test]
fn a_band_says_what_it_holds_while_folded() {
    let prs = vec![
        pr(2, "approved", None, false, "2026-11-23T09:00:00Z"),
        pr(3, "draft", None, false, "2026-11-23T09:00:00Z"),
        pr(4, "not_reviewed", None, false, "2026-11-23T09:00:00Z"),
    ];
    let window = ReviewBand::window(&answer(&prs), now());
    assert_eq!(band(&window, "approved")["said"], "nothing needs you");
    assert_eq!(band(&window, "draft")["said"], "nothing needs you");
    assert_eq!(band(&window, "not_reviewed")["said"], "no review yet");
    assert_eq!(
        band(&window, "review_requested")["said"],
        "nothing needs you",
        "an empty band says it too"
    );
}

#[test]
fn each_band_is_newest_first() {
    let prs = vec![
        pr(1, "review_requested", None, false, "2026-11-23T08:00:00Z"),
        pr(2, "review_requested", None, false, "2026-11-23T11:00:00Z"),
        pr(3, "review_requested", None, false, "2026-11-23T09:30:00Z"),
        pr(
            4,
            "in_review",
            Some(("Asks you", "amber")),
            true,
            "2026-11-22T09:30:00Z",
        ),
        pr(
            5,
            "in_review",
            Some(("Ready to approve", "green")),
            true,
            "2026-11-23T09:30:00Z",
        ),
    ];
    let window = ReviewBand::window(&answer(&prs), now());
    assert_eq!(numbers(&window, "review_requested"), [2, 3, 1]);
    assert_eq!(numbers(&window, "in_review"), [5, 4]);
}

#[test]
fn in_review_puts_needs_you_first_then_newest_first() {
    let prs = vec![
        pr(
            1,
            "in_review",
            Some(("Changes asked", "muted")),
            false,
            "2026-11-23T11:30:00Z",
        ),
        pr(
            2,
            "in_review",
            Some(("Asks you", "amber")),
            true,
            "2026-11-23T09:00:00Z",
        ),
        pr(
            3,
            "in_review",
            Some(("Stopped", "red")),
            true,
            "2026-11-23T10:00:00Z",
        ),
        pr(
            4,
            "in_review",
            Some(("Reviewing", "blue")),
            false,
            "2026-11-23T11:45:00Z",
        ),
    ];
    let window = ReviewBand::window(&answer(&prs), now());
    assert_eq!(numbers(&window, "in_review"), [3, 2, 4, 1]);
    assert_eq!(band(&window, "in_review")["needs"], 2);
}

#[test]
fn a_pr_with_no_known_time_goes_last() {
    let mut unknown = pr(1, "review_requested", None, false, "");
    unknown["activeAt"] = Value::Null;
    let prs = vec![
        unknown,
        pr(2, "review_requested", None, false, "2026-11-23T08:00:00Z"),
    ];
    let window = ReviewBand::window(&answer(&prs), now());
    assert_eq!(numbers(&window, "review_requested"), [2, 1]);
}

#[test]
fn approved_draft_and_not_reviewed_start_folded() {
    let prs = vec![
        pr(1, "in_review", None, false, "2026-11-23T08:00:00Z"),
        pr(2, "approved", None, false, "2026-11-23T08:00:00Z"),
        pr(3, "draft", None, false, "2026-11-23T08:00:00Z"),
        pr(4, "not_reviewed", None, false, "2026-11-23T08:00:00Z"),
    ];
    let window = ReviewBand::window(&answer(&prs), now());
    assert_eq!(band(&window, "review_requested")["folded"], false);
    assert_eq!(band(&window, "in_review")["folded"], false);
    assert_eq!(band(&window, "approved")["folded"], true);
    assert_eq!(band(&window, "draft")["folded"], true);
    assert_eq!(band(&window, "not_reviewed")["folded"], true);
}

#[test]
fn no_watched_repo_says_how_to_add_one() {
    let none = json!({"loading": false, "repos": []});
    let window = ReviewBand::window(&none, now());
    assert_eq!(
        window["none"],
        "No repos watched yet. Add one with + on the Repos line."
    );

    let window = ReviewBand::window(&answer(&[]), now());
    assert!(window["none"].is_null(), "a watched repo with no PR");
}

#[test]
fn before_the_first_check_it_says_why_there_is_nothing() {
    let waiting = json!({
        "loading": true, "repos": [{"name": "api", "prs": []}],
        "watcher": {"checking": true, "interval": 60},
    });
    let window = ReviewBand::window(&waiting, now());
    assert_eq!(window["loading"], "Checking GitHub for the first time…");

    let waiting = json!({
        "loading": true, "repos": [{"name": "api", "prs": []}],
        "watcher": {"checking": false, "interval": 0},
    });
    let window = ReviewBand::window(&waiting, now());
    assert_eq!(window["loading"], "No cards yet · press Check now");

    let waiting = json!({
        "loading": true, "repos": [{"name": "api", "prs": []}],
        "watcher": {"checking": false, "interval": 60},
    });
    let window = ReviewBand::window(&waiting, now());
    assert_eq!(
        window["loading"],
        "No cards yet · they come with the first check"
    );

    let window = ReviewBand::window(&answer(&[]), now());
    assert!(window["loading"].is_null());
}

#[test]
fn cards_in_bands_mark_which_open_by_themselves() {
    let prs = vec![
        pr(
            1,
            "in_review",
            Some(("Asks you", "amber")),
            true,
            "2026-11-23T11:00:00Z",
        ),
        pr(
            2,
            "in_review",
            Some(("Reviewing", "blue")),
            false,
            "2026-11-23T10:30:00Z",
        ),
        pr(3, "review_requested", None, false, "2026-11-23T11:00:00Z"),
    ];
    let shown = ReviewBand::window(&answer(&prs), now());
    let in_review = &band(&shown, "in_review")["rows"];
    assert_eq!(in_review[0]["opens"], true);
    assert_eq!(in_review[1]["opens"], false);
    assert_eq!(band(&shown, "review_requested")["rows"][0]["opens"], true);
}

#[test]
fn a_row_of_a_band_carries_its_card_from_the_status() {
    let prs = vec![pr(
        1,
        "in_review",
        Some(("Ready to approve", "green")),
        true,
        "2026-11-23T11:00:00Z",
    )];
    let shown = ReviewBand::window(&answer(&prs), now());
    let row = &band(&shown, "in_review")["rows"][0];
    assert_eq!(row["card"]["approve"]["words"], "Approve");
}
