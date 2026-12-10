use proptest::prelude::*;
use serde_json::json;
use testkit::Whole;

use super::ReviewAnswer;
use prw_core::githost::Standing;

fn facts() -> Whole {
    Whole::of(json!({
        "state": "open",
        "head": {"sha": "1a2b3c4d"},
        "user": {"login": "ann"},
        "base": {"ref": "release", "repo": {"default_branch": "main"}}
    }))
}

fn standing() -> Whole {
    Whole::of(json!({"state": "DISMISSED"}))
}

fn reviews() -> Whole {
    Whole::of(json!([
        {"user": {"login": "ann"}, "state": "APPROVED", "commit_id": "abcdef0"},
        {"user": {"login": "me"}, "state": "COMMENTED", "commit_id": "0123456"},
        {"user": {"login": "me"}, "state": "APPROVED", "commit_id": "abcdef0"},
        {"user": {"login": "me"}, "state": "PENDING", "commit_id": null}
    ]))
}

fn approved(text: &str) -> Option<bool> {
    let me = "me".parse().unwrap();
    ReviewAnswer::read(text)
        .ok()
        .map(|reviews| ReviewAnswer::approved_at(&reviews, &me, &"abcdef0".parse().unwrap()))
}

proptest! {
    #[test]
    fn broken_reviews_are_an_error_or_the_whole_approval(text in reviews().broken()) {
        let read = approved(&text);
        prop_assert!(read.is_none() || read == Some(true), "{read:?} from {text:?}");
    }

    #[test]
    fn broken_facts_are_an_error_or_the_whole_facts(text in facts().broken()) {
        let truth = ReviewAnswer::facts(facts().text()).ok();
        let read = ReviewAnswer::facts(&text).ok();
        prop_assert!(read.is_none() || read == truth, "{read:?} from {text:?}");
    }

    #[test]
    fn a_broken_standing_is_an_error_or_the_whole_standing(text in standing().broken()) {
        let truth = ReviewAnswer::standing(standing().text()).ok();
        let read = ReviewAnswer::standing(&text).ok();
        prop_assert!(read.is_none() || read == truth, "{read:?} from {text:?}");
    }
}

#[test]
fn the_whole_facts_name_an_open_pr_and_its_branches() {
    let read = ReviewAnswer::facts(facts().text()).expect("the facts");
    assert!(read.open);
    assert_eq!(
        (
            read.head.as_str(),
            read.base.as_str(),
            read.default_branch.as_str()
        ),
        ("1a2b3c4d", "release", "main")
    );
}

#[test]
fn empty_facts_are_an_error_not_a_closed_pr() {
    assert!(ReviewAnswer::facts("").is_err());
}

#[test]
fn an_empty_standing_is_an_error_not_an_active_review() {
    assert!(ReviewAnswer::standing("").is_err());
    assert_eq!(
        ReviewAnswer::standing(r#"{"state":"DISMISSED"}"#).ok(),
        Some(Standing::Dismissed)
    );
    assert_eq!(
        ReviewAnswer::standing(r#"{"state":"APPROVED"}"#).ok(),
        Some(Standing::Active)
    );
}

#[test]
fn the_whole_reviews_say_approved_at_the_head() {
    assert_eq!(approved(reviews().text()), Some(true));
}

#[test]
fn a_review_with_no_commit_id_is_an_error_not_unapproved() {
    let text = r#"[{"user": {"login": "me"}, "state": "APPROVED"}]"#;
    assert_eq!(approved(text), None);
}

#[test]
fn a_review_with_no_user_is_an_error_not_an_older_approval() {
    let text = r#"[{"user": {"login": "me"}, "state": "APPROVED", "commit_id": "abcdef0"},
        {"state": "CHANGES_REQUESTED", "commit_id": "abcdef0"}]"#;
    assert_eq!(approved(text), None);
}
