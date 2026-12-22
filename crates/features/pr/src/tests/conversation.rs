use super::*;
use prw_core::githost::remotepr::RemotePr;
use serde_json::{json, Value};

fn pull(fields: &Value) -> RemotePr {
    let mut node = testkit::Whole::pr();
    for list in ["comments", "reviews", "reviewThreads"] {
        node[list] = json!({"totalCount": 0, "nodes": []});
    }
    for (name, given) in fields.as_object().expect("fields") {
        let nodes: Vec<Value> = given["nodes"]
            .as_array()
            .expect("nodes")
            .iter()
            .map(|one| filled(name, one))
            .collect();
        node[name] = counted(&nodes);
    }
    RemotePr::read(&node).expect("a whole node")
}

fn counted(nodes: &[Value]) -> Value {
    json!({"totalCount": nodes.len(), "nodes": nodes})
}

fn over(mut whole: Value, given: &Value) -> Value {
    for (name, value) in given.as_object().expect("an object") {
        whole[name] = value.clone();
    }
    if let Some(author) = whole["author"].as_object_mut() {
        author.entry("__typename").or_insert("User".into());
        author.entry("name").or_insert(Value::Null);
    }
    whole
}

fn said(given: &Value) -> Value {
    let whole = json!({"databaseId": null, "author": null, "body": "", "url": "", "createdAt": "", "publishedAt": null});
    over(whole, given)
}

fn filled(list: &str, given: &Value) -> Value {
    let whole = json!({"id": "", "url": "", "createdAt": "", "body": "", "author": null});
    match list {
        "comments" => over(over(whole, &json!({"isMinimized": false})), given),
        "reviews" => {
            let more = json!({"state": "", "submittedAt": null, "commit": null});
            over(over(whole, &more), given)
        }
        _ => {
            let mut thread = json!({"id": "", "isResolved": false, "isOutdated": false, "path": "",
                "line": null, "resolvedBy": null});
            for (name, value) in given.as_object().expect("a thread") {
                thread[name] = value.clone();
            }
            for (name, first) in [("comments", true), ("last", false)] {
                let mut says: Vec<Value> = given[name]["nodes"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(said)
                    .collect();
                says.truncate(if first { 1 } else { 3 });
                thread[name] = counted(&says);
            }
            thread
        }
    }
}

fn conversation(pull: &RemotePr) -> Conversation<'_> {
    Conversation::of(&pull.talk, &pull.review_threads.nodes, "me")
}

#[test]
fn a_say_of_yours_a_bot_or_pr_watch_is_no_teammates_and_a_short_review_is_no_say() {
    let user = |login: &str| json!({"login": login, "__typename": "User"});
    let pull = pull(&json!({
        "comments": {"nodes": [
            {"id": "a", "body": "Hi there", "createdAt": "1", "author": user("me")},
            {"id": "b", "body": "Hi there", "createdAt": "2", "author": {"login": "ci[bot]", "__typename": "Bot"}},
            {"id": "c", "body": "Hi\n\n<sub>🤖 Written by AI. It can be wrong.</sub>", "createdAt": "3", "author": user("ann")},
            {"id": "d", "body": "Hi there", "createdAt": "4", "isMinimized": true, "author": user("ann")},
            {"id": "e", "body": "Hi there", "createdAt": "5", "author": user("ann")},
        ]},
        "reviews": {"nodes": [
            {"id": "f", "state": "COMMENTED", "body": "check comments", "author": user("ann")},
            {"id": "g", "state": "PENDING", "body": "a long text of many many words here", "author": user("ann")},
            {"id": "h", "state": "APPROVED", "body": "Looks good to me, thanks!", "submittedAt": "6", "author": user("ann")},
        ]},
    }));
    let ids: Vec<String> = conversation(&pull)
        .threads()
        .into_iter()
        .map(|t| t.id)
        .collect();
    assert_eq!(ids, ["e"], "an approval of 5 words is short: {ids:?}");
}

#[test]
fn a_reviews_own_text_is_a_say_past_4_words_and_an_approvals_past_8() {
    for (state, words, is_say) in [
        ("COMMENTED", 4, false),
        ("COMMENTED", 5, true),
        ("CHANGES_REQUESTED", 4, false),
        ("CHANGES_REQUESTED", 5, true),
        ("APPROVED", 8, false),
        ("APPROVED", 9, true),
    ] {
        let pull = pull(&json!({"reviews": {"nodes": [
            {"id": "R", "state": state, "body": vec!["word"; words].join(" "), "submittedAt": "1",
             "author": {"login": "ann"}},
        ]}}));
        assert_eq!(
            !conversation(&pull).threads().is_empty(),
            is_say,
            "{state} of {words} words"
        );
    }
}

#[test]
fn a_reply_pr_watch_posted_with_its_footer_answers_the_review_it_names() {
    let user = |login: &str| json!({"login": login, "__typename": "User"});
    let url = "https://h/o/r/pull/1#pullrequestreview-9";
    let pulled = |reply: &str| {
        pull(&json!({
            "comments": {"nodes": [
                {"id": "c", "body": reply, "createdAt": "2026-11-05T20:37:00Z", "author": user("me")},
            ]},
            "reviews": {"nodes": [
                {"id": "R", "url": url, "state": "CHANGES_REQUESTED", "body": "## Review: a text of many words here",
                 "submittedAt": "2026-11-05T17:00:06Z", "author": user("ann")},
            ]},
        }))
    };
    let reply = format!("> [ann]({url}): ## Review\n\nFixed in 0ef3137.\n\n<sub>🤖 Written by AI. It can be wrong.</sub>");
    assert!(
        conversation(&pulled(&reply)).threads()[0].answered,
        "a posted reply names the review by its link"
    );
    let note = format!("<!-- pr-watch:push-note -->\n{reply}");
    assert!(
        !conversation(&pulled(&note)).threads()[0].answered,
        "a marked note of PR Watch answers nothing"
    );
}

#[test]
fn a_word_of_someone_else_counts_and_yours_a_bots_and_a_bare_approval_do_not() {
    let pull = pull(&json!({
        "comments": {"nodes": [
            {"createdAt": "2", "body": "done", "author": {"login": "eve"}},
            {"createdAt": "9", "body": "mine", "author": {"login": "me"}},
            {"createdAt": "8", "body": "built", "author": {"login": "ci[bot]", "__typename": "Bot"}},
        ]},
        "reviews": {"nodes": [
            {"state": "APPROVED", "body": "", "submittedAt": "7", "author": {"login": "ann"}},
            {"state": "COMMENTED", "body": "", "submittedAt": "5", "author": {"login": "bob"}},
        ]},
        "reviewThreads": {"nodes": [
            {"last": {"nodes": [{"author": {"login": "eve"}, "createdAt": "6"}]}},
        ]},
    }));
    let said = conversation(&pull).said();
    let found: Vec<(&str, &str)> = said
        .iter()
        .map(|s| (s.by.as_str(), s.at.as_str()))
        .collect();
    assert_eq!(found, [("eve", "2"), ("bob", "5"), ("eve", "6")]);
}

#[test]
fn a_reply_written_in_a_review_is_said_when_the_review_was_sent() {
    let pull = pull(&json!({"reviewThreads": {"nodes": [{"last": {"nodes": [
        {"author": {"login": "dana"}, "createdAt": "2026-11-02T10:00:00Z", "publishedAt": "2026-11-02T10:30:00Z"},
        {"author": {"login": "omar"}, "createdAt": "2026-11-02T10:15:00Z", "publishedAt": "2026-11-02T10:15:00Z"},
    ]}}]}}));
    let said = conversation(&pull).said();
    let found: Vec<(&str, &str)> = said
        .iter()
        .map(|s| (s.by.as_str(), s.at.as_str()))
        .collect();
    assert_eq!(
        found,
        [
            ("omar", "2026-11-02T10:15:00Z"),
            ("dana", "2026-11-02T10:30:00Z")
        ]
    );
}

#[test]
fn a_thread_of_yours_someone_else_resolved_is_listed_with_who() {
    let pull = pull(&json!({"reviewThreads": {"nodes": [
        {"id": "a", "isResolved": true, "resolvedBy": {"login": "eve"}, "comments": {"nodes": [{"author": {"login": "me"}}]}},
        {"id": "b", "isResolved": true, "resolvedBy": {"login": "me"}, "comments": {"nodes": [{"author": {"login": "me"}}]}},
        {"id": "c", "isResolved": true, "comments": {"nodes": [{"author": {"login": "me"}}]}},
        {"id": "d", "isResolved": true, "resolvedBy": {"login": "eve"}, "comments": {"nodes": [{"author": {"login": "bob"}}]}},
        {"id": "e", "isResolved": false, "comments": {"nodes": [{"author": {"login": "me"}}]}},
    ]}}));
    let found: Vec<(String, String)> = conversation(&pull)
        .resolved()
        .into_iter()
        .map(|one| (one.id, one.by))
        .collect();
    assert_eq!(
        found,
        [
            ("a".to_string(), "eve".to_string()),
            ("c".to_string(), "someone".to_string())
        ]
    );
}

#[test]
fn a_thread_a_bot_opened_is_listed_when_a_teammate_resolves_it() {
    let pull = pull(&json!({"reviewThreads": {"nodes": [
        {"id": "a", "isResolved": true, "resolvedBy": {"login": "eve"}, "comments": {"nodes": [{"author": {"login": "bob"}}]}},
        {"id": "b", "isResolved": true, "resolvedBy": {"login": "eve"}, "comments": {"nodes": [{"author": {"login": "x[bot]", "__typename": "Bot"}}]}},
    ]}}));
    let found: Vec<String> = conversation(&pull)
        .others_resolved()
        .into_iter()
        .map(|one| one.id)
        .collect();
    assert_eq!(found, ["a", "b"]);
}

fn approval_with_inline(body: &str, threads: &Value) -> Vec<String> {
    let user = |login: &str| json!({"login": login, "__typename": "User"});
    let pull = pull(&json!({
        "reviews": {"nodes": [
            {"id": "R-1", "state": "APPROVED", "body": body, "submittedAt": "5", "author": user("ann")},
        ]},
        "reviewThreads": {"nodes": threads},
    }));
    conversation(&pull)
        .threads()
        .into_iter()
        .map(|say| say.id)
        .collect()
}

fn inline(id: &str, resolved: bool, last_by: &str) -> Value {
    let user = |login: &str| json!({"login": login, "__typename": "User"});
    json!({"id": id, "isResolved": resolved,
        "comments": {"nodes": [{"author": user("ann"), "body": "rename this", "pullRequestReview": {"id": "R-1"}}]},
        "last": {"nodes": [{"author": user(last_by), "body": "a word"}]}})
}

const SUMMARY: &str = "Approved with two small things left to read, see the lines below please";

#[test]
fn an_approval_whose_inline_comments_are_all_answered_or_resolved_is_no_say() {
    let ids = approval_with_inline(
        SUMMARY,
        &json!([inline("t-1", true, "ann"), inline("t-2", false, "me")]),
    );
    assert!(ids.is_empty(), "{ids:?}");
}

#[test]
fn an_approval_with_one_inline_comment_unanswered_stays_a_say() {
    let ids = approval_with_inline(
        SUMMARY,
        &json!([inline("t-1", true, "ann"), inline("t-2", false, "ann")]),
    );
    assert_eq!(ids, ["R-1"]);
}

#[test]
fn an_approval_with_text_and_no_inline_comment_stays_a_say() {
    assert_eq!(approval_with_inline(SUMMARY, &json!([])), ["R-1"]);
}

#[test]
fn a_reply_that_carries_its_marker_still_answers_the_comment() {
    let user = |login: &str| json!({"login": login, "__typename": "User"});
    let reply = format!("{}\nIt is in the head.", keep::Say::marker(7));
    let pull = pull(&json!({
        "comments": {"nodes": [
            {"id": "a", "body": "Where is the test?", "createdAt": "1", "author": user("ann")},
            {"id": "b", "body": reply, "createdAt": "2", "author": user("me")},
        ]},
    }));

    let threads = conversation(&pull).threads();

    assert!(threads[0].answered);
}
