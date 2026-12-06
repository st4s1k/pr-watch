use proptest::prelude::*;
use serde_json::json;
use testkit::Whole;

use super::{Facts, Review, Standing};

fn facts() -> Whole {
    Whole::of(json!({
        "state": "open",
        "head": "1a2b3c4d",
        "author": "ann",
        "base": "release",
        "default_branch": "main"
    }))
}

fn standing() -> Whole {
    Whole::line("DISMISSED\n")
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
    Review::read(text)
        .ok()
        .map(|reviews| Review::approved_at(&reviews, &me, &"abcdef0".parse().unwrap()))
}

proptest! {
    #[test]
    fn broken_reviews_are_an_error_or_the_whole_approval(text in reviews().broken()) {
        let read = approved(&text);
        prop_assert!(read.is_none() || read == Some(true), "{read:?} from {text:?}");
    }

    #[test]
    fn broken_facts_are_an_error_or_the_whole_facts(text in facts().broken()) {
        let truth = Facts::read(facts().text()).ok();
        let read = Facts::read(&text).ok();
        prop_assert!(read.is_none() || read == truth, "{read:?} from {text:?}");
    }

    #[test]
    fn a_broken_standing_is_an_error_or_the_whole_standing(text in standing().broken()) {
        let truth = Standing::read(standing().text()).ok();
        let read = Standing::read(&text).ok();
        prop_assert!(read.is_none() || read == truth, "{read:?} from {text:?}");
    }
}

#[test]
fn the_whole_facts_name_an_open_pr_and_its_branches() {
    let read = Facts::read(facts().text()).expect("the facts");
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
    assert!(Facts::read("").is_err());
}

#[test]
fn an_empty_standing_is_an_error_not_an_active_review() {
    assert!(Standing::read("").is_err());
    assert_eq!(
        Standing::read("DISMISSED\n").ok(),
        Some(Standing::Dismissed)
    );
    assert_eq!(Standing::read("APPROVED\n").ok(), Some(Standing::Active));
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
