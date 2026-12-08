use proptest::prelude::*;
use serde_json::{json, Value};
use testkit::Whole;

use super::ThreadAnswer;

fn threads() -> Value {
    json!({"data": {"repository": {"pullRequest": {"reviewThreads": {"totalCount": 2, "nodes": [
        {"id": "T1", "isResolved": true, "isOutdated": true, "path": "a.rs", "line": 3,
         "resolvedBy": {"login": "ann"},
         "comments": {"totalCount": 2, "nodes": [
            {"author": {"login": "bob"}, "body": "first\nsecond", "url": "https://x/pull/1#discussion_r1"},
            {"author": {"login": "ann"}, "body": "done", "url": "https://x/pull/1#discussion_r2"}]}},
        {"id": "T2", "isResolved": false, "isOutdated": false, "path": "b.rs", "line": null,
         "resolvedBy": null,
         "comments": {"totalCount": 1, "nodes": [
            {"author": {"login": "me"}, "body": "why?", "url": "https://x/pull/1#discussion_r3"}]}}
    ]}}}}})
}

fn whole() -> Whole {
    Whole::of(threads())
}

proptest! {
    #[test]
    fn broken_threads_are_an_error_or_the_whole_threads(text in whole().broken()) {
        let truth = ThreadAnswer::list(whole().text()).ok();
        let read = ThreadAnswer::list(&text).ok();
        prop_assert!(read.is_none() || read == truth, "{read:?} from {text:?}");
    }
}

#[test]
fn the_whole_threads_name_the_resolver_the_place_and_the_first_link() {
    let read = ThreadAnswer::list(whole().text()).expect("the threads");
    assert_eq!(
        read[0]
            .resolved_by
            .as_ref()
            .map(prw_types::GitLogin::as_str),
        Some("ann")
    );
    assert_eq!(read[0].link, "https://x/pull/1#discussion_r1");
    assert_eq!(read[1].resolved_by, None);
    assert_eq!(read[1].place, "b.rs:0");
}

#[test]
fn an_empty_object_is_an_error_not_no_threads() {
    assert!(ThreadAnswer::list("{}").is_err());
}

#[test]
fn an_emptied_thread_list_is_an_error_not_all_resolved() {
    let mut answer = threads();
    answer["data"]["repository"]["pullRequest"]["reviewThreads"]["nodes"] = json!([]);
    assert!(ThreadAnswer::list(&answer.to_string()).is_err());
}

#[test]
fn a_thread_with_no_url_is_an_error() {
    let mut answer = threads();
    answer["data"]["repository"]["pullRequest"]["reviewThreads"]["nodes"][0]["comments"]["nodes"]
        [0]
    .as_object_mut()
    .expect("a comment")
    .remove("url");
    assert!(ThreadAnswer::list(&answer.to_string()).is_err());
}
