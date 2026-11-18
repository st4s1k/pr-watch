use super::*;
use serde_json::json;

#[test]
fn a_say_of_yours_a_bot_or_pr_watch_is_no_teammates_and_a_short_review_is_no_say() {
    let user = |login: &str| json!({"login": login, "__typename": "User"});
    let pull = json!({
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
    });
    let ids: Vec<String> = Conversation::of(&pull, "me")
        .threads()
        .into_iter()
        .map(|t| t.id)
        .collect();
    assert_eq!(ids, ["e"], "an approval of 5 words is short: {ids:?}");
}
#[test]
fn a_reply_pr_watch_posted_with_its_footer_answers_the_review_it_names() {
    let user = |login: &str| json!({"login": login, "__typename": "User"});
    let url = "https://h/o/r/pull/1#pullrequestreview-9";
    let pull = |reply: &str| {
        json!({
            "comments": {"nodes": [
                {"id": "c", "body": reply, "createdAt": "2026-11-05T20:37:00Z", "author": user("me")},
            ]},
            "reviews": {"nodes": [
                {"id": "R", "url": url, "state": "CHANGES_REQUESTED", "body": "## Review: a text of many words here",
                 "submittedAt": "2026-11-05T17:00:06Z", "author": user("ann")},
            ]},
        })
    };
    let reply = format!("> [ann]({url}): ## Review\n\nFixed in 5e7c123.\n\n<sub>🤖 Written by AI. It can be wrong.</sub>");
    assert!(
        Conversation::of(&pull(&reply), "me").threads()[0].answered,
        "a posted reply names the review by its link"
    );
    let note = format!("<!-- pr-watch:push-note -->\n{reply}");
    assert!(
        !Conversation::of(&pull(&note), "me").threads()[0].answered,
        "a marked note of PR Watch answers nothing"
    );
}

#[test]
fn a_word_of_someone_else_counts_and_yours_a_bots_and_a_bare_approval_do_not() {
    let pull = json!({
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
    });
    let said = Conversation::of(&pull, "me").said();
    let found: Vec<(&str, &str)> = said
        .iter()
        .map(|s| (s.by.as_str(), s.at.as_str()))
        .collect();
    assert_eq!(found, [("eve", "2"), ("bob", "5"), ("eve", "6")]);
}

#[test]
fn a_thread_of_yours_someone_else_resolved_is_listed_with_who() {
    let pull = json!({"reviewThreads": {"nodes": [
        {"id": "a", "isResolved": true, "resolvedBy": {"login": "eve"}, "comments": {"nodes": [{"author": {"login": "me"}}]}},
        {"id": "b", "isResolved": true, "resolvedBy": {"login": "me"}, "comments": {"nodes": [{"author": {"login": "me"}}]}},
        {"id": "c", "isResolved": true, "comments": {"nodes": [{"author": {"login": "me"}}]}},
        {"id": "d", "isResolved": true, "resolvedBy": {"login": "eve"}, "comments": {"nodes": [{"author": {"login": "bob"}}]}},
        {"id": "e", "isResolved": false, "comments": {"nodes": [{"author": {"login": "me"}}]}},
    ]}});
    let found: Vec<(String, String)> = Conversation::of(&pull, "me")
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
    let pull = json!({"reviewThreads": {"nodes": [
        {"id": "a", "isResolved": true, "resolvedBy": {"login": "eve"}, "comments": {"nodes": [{"author": {"login": "bob"}}]}},
        {"id": "b", "isResolved": true, "resolvedBy": {"login": "eve"}, "comments": {"nodes": [{"author": {"login": "x[bot]", "__typename": "Bot"}}]}},
    ]}});
    let found: Vec<String> = Conversation::of(&pull, "me")
        .others_resolved()
        .into_iter()
        .map(|one| one.id)
        .collect();
    assert_eq!(found, ["a", "b"]);
}
