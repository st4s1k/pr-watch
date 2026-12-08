use proptest::prelude::*;
use serde_json::json;
use testkit::Whole;

use super::StateAnswer;
use prw_core::githost::PrState;

#[test]
fn each_word_of_github_is_one_state() {
    let parse = |state: &str| StateAnswer::parse(&json!({"state": state}));
    assert_eq!(parse("OPEN"), PrState::Open);
    assert_eq!(parse("CLOSED"), PrState::Closed);
    assert_eq!(parse("DRAFT"), PrState::Unknown);
    assert_eq!(StateAnswer::parse(&json!({})), PrState::Unknown);
}

#[test]
fn a_merge_carries_its_commit_when_github_names_one() {
    let merged = json!({"state": "MERGED", "mergeCommit": {"oid": "1a2b3c4d5e6f"}});
    assert_eq!(
        StateAnswer::parse(&merged),
        PrState::Merged {
            sha: "1a2b3c4d5e6f".into()
        }
    );
    let none = StateAnswer::parse(&json!({"state": "MERGED", "mergeCommit": null}));
    assert_eq!(none, PrState::Merged { sha: String::new() });
}

#[test]
fn a_merge_with_its_commit_cut_off_is_unknown() {
    assert_eq!(
        StateAnswer::parse(&json!({"state": "MERGED"})),
        PrState::Unknown
    );
}

fn merged() -> Whole {
    Whole::of(json!({"state": "MERGED", "mergeCommit": {"oid": "1a2b3c4d5e6f"}}))
}

fn read(text: &str) -> PrState {
    serde_json::from_str(text).map_or(PrState::Unknown, |pr| StateAnswer::parse(&pr))
}

proptest! {
    #[test]
    fn a_broken_merge_is_unknown_or_the_whole_merge(text in merged().broken()) {
        let read = read(&text);
        prop_assert!(read == PrState::Unknown || read == self::read(merged().text()), "{read:?} from {text}");
    }
}
