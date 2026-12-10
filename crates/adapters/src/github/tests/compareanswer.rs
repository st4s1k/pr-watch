use proptest::prelude::*;
use serde_json::json;
use testkit::Whole;

use super::CompareAnswer;

fn compare() -> Whole {
    Whole::of(json!({"behind_by": 3, "merge_base_commit": {"sha": "abcdef1234"}}))
}

proptest! {
    #[test]
    fn broken_compares_are_an_error_or_the_whole_one(text in compare().broken()) {
        let truth = CompareAnswer::read(compare().text()).ok();
        let read = CompareAnswer::read(&text).ok();
        prop_assert!(read.is_none() || read == truth, "{read:?} from {text:?}");
    }
}
