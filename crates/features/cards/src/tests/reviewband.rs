use prw_types::{clock, PrNumber};
use serde_json::Value;

use super::ReviewBand;
use crate::pageheader::PageHeader;
use crate::section::Section;
use crate::tag::Tag;
use crate::teammate::{RepoState, TeammateCard};

fn now() -> i64 {
    clock::parse("2026-11-23T12:00:00Z").unwrap()
}

fn pr(number: u64, section: Section, tag: Option<Tag>, needs: bool, active: &str) -> TeammateCard {
    TeammateCard {
        number: PrNumber::new(number),
        title: format!("PR {number}"),
        url: format!("https://github.com/acme/api/pull/{number}"),
        section,
        tag,
        needs_you: needs,
        can_move: matches!(section, Section::ReviewRequested | Section::InReview),
        reason: "waits".into(),
        active_at: clock::parse(active),
        ..TeammateCard::calm()
    }
}

fn answer(prs: Vec<TeammateCard>) -> Vec<RepoState> {
    vec![RepoState {
        name: "api".into(),
        prs,
        ..RepoState::default()
    }]
}

fn window_json(repos: &[RepoState]) -> Value {
    window_with(&PageHeader::calm(), repos)
}

fn window_with(header: &PageHeader, repos: &[RepoState]) -> Value {
    serde_json::to_value(ReviewBand::window(header, repos, now())).unwrap()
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
        pr(5, Section::NotReviewed, None, false, "2026-11-23T09:00:00Z"),
        pr(4, Section::Draft, None, false, "2026-11-23T09:00:00Z"),
        pr(3, Section::Approved, None, false, "2026-11-23T09:00:00Z"),
        pr(
            2,
            Section::InReview,
            Some(Tag::AsksYou),
            true,
            "2026-11-23T09:00:00Z",
        ),
    ];
    let window = window_json(&answer(prs));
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
    assert_eq!(requested["empty"], "Nobody asks you for a review right now");
    assert_eq!(requested["title"], "Review requested");

    let in_review = band(&window, "in_review");
    assert_eq!(in_review["count"], 1);
    assert_eq!(in_review["needs"], 1);
    assert_eq!(in_review["title"], "In review");
}

#[test]
fn a_band_says_what_it_holds_while_folded() {
    let prs = vec![
        pr(2, Section::Approved, None, false, "2026-11-23T09:00:00Z"),
        pr(3, Section::Draft, None, false, "2026-11-23T09:00:00Z"),
        pr(4, Section::NotReviewed, None, false, "2026-11-23T09:00:00Z"),
    ];
    let window = window_json(&answer(prs));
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
        pr(
            1,
            Section::ReviewRequested,
            None,
            false,
            "2026-11-23T08:00:00Z",
        ),
        pr(
            2,
            Section::ReviewRequested,
            None,
            false,
            "2026-11-23T11:00:00Z",
        ),
        pr(
            3,
            Section::ReviewRequested,
            None,
            false,
            "2026-11-23T09:30:00Z",
        ),
        pr(
            4,
            Section::InReview,
            Some(Tag::AsksYou),
            true,
            "2026-11-22T09:30:00Z",
        ),
        pr(
            5,
            Section::InReview,
            Some(Tag::ReadyToApprove),
            true,
            "2026-11-23T09:30:00Z",
        ),
    ];
    let window = window_json(&answer(prs));
    assert_eq!(numbers(&window, "review_requested"), [2, 3, 1]);
    assert_eq!(numbers(&window, "in_review"), [5, 4]);
}

#[test]
fn in_review_puts_needs_you_first_then_newest_first() {
    let prs = vec![
        pr(
            1,
            Section::InReview,
            Some(Tag::ChangesAsked),
            false,
            "2026-11-23T11:30:00Z",
        ),
        pr(
            2,
            Section::InReview,
            Some(Tag::AsksYou),
            true,
            "2026-11-23T09:00:00Z",
        ),
        pr(
            3,
            Section::InReview,
            Some(Tag::Stopped),
            true,
            "2026-11-23T10:00:00Z",
        ),
        pr(
            4,
            Section::InReview,
            Some(Tag::Reviewing),
            false,
            "2026-11-23T11:45:00Z",
        ),
    ];
    let window = window_json(&answer(prs));
    assert_eq!(numbers(&window, "in_review"), [3, 2, 4, 1]);
    assert_eq!(band(&window, "in_review")["needs"], 2);
}

#[test]
fn a_pr_with_no_known_time_goes_last() {
    let mut unknown = pr(1, Section::ReviewRequested, None, false, "");
    unknown.active_at = None;
    let prs = vec![
        unknown,
        pr(
            2,
            Section::ReviewRequested,
            None,
            false,
            "2026-11-23T08:00:00Z",
        ),
    ];
    let window = window_json(&answer(prs));
    assert_eq!(numbers(&window, "review_requested"), [2, 1]);
}

#[test]
fn approved_draft_and_not_reviewed_start_folded() {
    let prs = vec![
        pr(1, Section::InReview, None, false, "2026-11-23T08:00:00Z"),
        pr(2, Section::Approved, None, false, "2026-11-23T08:00:00Z"),
        pr(3, Section::Draft, None, false, "2026-11-23T08:00:00Z"),
        pr(4, Section::NotReviewed, None, false, "2026-11-23T08:00:00Z"),
    ];
    let window = window_json(&answer(prs));
    assert_eq!(band(&window, "review_requested")["folded"], false);
    assert_eq!(band(&window, "in_review")["folded"], false);
    assert_eq!(band(&window, "approved")["folded"], true);
    assert_eq!(band(&window, "draft")["folded"], true);
    assert_eq!(band(&window, "not_reviewed")["folded"], true);
}

#[test]
fn no_watched_repo_says_how_to_add_one() {
    let window = window_json(&[]);
    assert_eq!(
        window["none"],
        "No repos watched yet. Add one with + on the Repos line."
    );

    let window = window_json(&answer(Vec::new()));
    assert!(window["none"].is_null(), "a watched repo with no PR");
}

#[test]
fn before_the_first_check_it_says_why_there_is_nothing() {
    let empty = answer(Vec::new());
    let mut header = PageHeader::calm();
    header.loading = true;
    header.watcher.checking = true;
    let window = window_with(&header, &empty);
    assert_eq!(window["loading"], "Checking GitHub for the first time…");

    let mut header = PageHeader::calm();
    header.loading = true;
    header.watcher.manual = true;
    let window = window_with(&header, &empty);
    assert_eq!(window["loading"], "No cards yet · press Check now");

    let mut header = PageHeader::calm();
    header.loading = true;
    let window = window_with(&header, &empty);
    assert_eq!(
        window["loading"],
        "No cards yet · they come with the first check"
    );

    let window = window_json(&empty);
    assert!(window["loading"].is_null());
}

#[test]
fn a_row_of_a_band_carries_its_card_from_the_status() {
    let prs = vec![pr(
        1,
        Section::InReview,
        Some(Tag::ReadyToApprove),
        true,
        "2026-11-23T11:00:00Z",
    )];
    let shown = window_json(&answer(prs));
    let row = &band(&shown, "in_review")["rows"][0];
    assert_eq!(row["card"]["approve"]["words"], "Approve");
}
