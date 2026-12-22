use proptest::prelude::*;
use prw_types::CommitSha;
use serde_json::json;
use testkit::Whole;

use super::TipAnswer;
use crate::github::compareanswer::CompareAnswer;

fn names() -> Vec<String> {
    vec!["main".into()]
}

fn tip() -> Whole {
    Whole::of(json!({"data": {"repository": {"b0": {"target": {"oid": "aaaa1111234"}}}}}))
}

proptest! {
    #[test]
    fn broken_tips_are_an_error_or_the_whole_sha(text in tip().broken()) {
        let read = TipAnswer::read(&text, &names())
            .ok()
            .and_then(|mut all| all.remove(0).result.ok().flatten());
        prop_assert!(read.is_none() || read.as_ref().map(CommitSha::as_str) == Some("aaaa1111234"), "{read:?} from {text:?}");
    }
}

#[test]
fn an_empty_answer_is_neither_a_compare_nor_a_tip() {
    assert!(CompareAnswer::read("").is_err());
    assert!(TipAnswer::read("", &names()).is_err());
}

#[test]
fn a_branch_the_answer_leaves_out_is_an_error_and_only_a_null_is_gone() {
    let read = |repository: serde_json::Value| {
        let text = json!({"data": {"repository": repository}}).to_string();
        TipAnswer::read(&text, &names()).unwrap().remove(0).result
    };
    assert!(read(json!({})).is_err());
    assert_eq!(read(json!({"b0": null})).unwrap(), None);
}

#[test]
fn each_branch_is_a_variable_with_its_full_ref_name() {
    let variables = TipAnswer::variables(&["main".into(), "feature/x".into()]);
    assert_eq!(variables["b0"], "refs/heads/main");
    assert_eq!(variables["b1"], "refs/heads/feature/x");
}
