use serde_json::{json, Value};

use crate::facts::{PrSay, Review};

fn user(login: &str) -> Value {
    json!({"login": login, "__typename": "User"})
}

fn bot(login: &str) -> Value {
    json!({"login": login, "__typename": "Bot"})
}

fn raw(pull: Value) -> Value {
    let mut pull = pull;
    pull["author"] = user("dev-one");
    json!({"data": {"repository": {"pullRequest": pull}}})
}

fn thread(id: &str, last: &Value, more: &Value) -> Value {
    let mut comment = json!({"id": format!("C{id}"), "url": format!("https://github.example/c{id}"), "body": "Why null?"});
    merge(&mut comment, last);
    let mut t = json!({"id": format!("T{id}"), "isResolved": false, "path": "src/Invoice.kt", "line": 42,
            "originalLine": 40, "comments": {"nodes": [comment]}});
    merge(&mut t, more);
    t
}

fn merge(into: &mut Value, with: &Value) {
    for (key, value) in with.as_object().into_iter().flatten() {
        into[key] = value.clone();
    }
}

fn comment(id: &str, at: &str, author: &Value, body: &str, more: &Value) -> Value {
    let mut c = json!({"id": id, "url": format!("https://github.example/acme/acme-invoices/pull/152#issuecomment-{id}"),
            "createdAt": at, "body": body, "author": author});
    merge(&mut c, more);
    c
}

fn review(id: &str, state: &str, author: &Value, body: &str, at: &str) -> Value {
    json!({"id": id, "url": format!("https://github.example/r{id}"), "state": state, "body": body,
            "submittedAt": at, "author": author})
}

fn said(pull: Value) -> Vec<PrSay> {
    Review::of(&raw(pull)).said
}

fn keys(pull: Value) -> Vec<String> {
    said(pull).into_iter().map(|s| s.key).collect()
}

#[test]
fn a_review_thread_from_someone_else_is_news_one_the_author_answered_resolved_minimized_or_a_bot_wrote_is_not(
) {
    let pull = json!({"reviewThreads": {"nodes": [
        thread("1", &json!({"author": user("rev.one")}), &json!({})),
        thread("2", &json!({"author": user("dev-one")}), &json!({})),
        thread("3", &json!({"author": user("rev.one")}), &json!({"isResolved": true})),
        thread("4", &json!({"author": user("rev.one"), "isMinimized": true}), &json!({})),
        thread("5", &json!({"author": bot("ci[bot]")}), &json!({})),
        thread("6", &json!({"author": {"login": "sonar[bot]", "__typename": "User"}}), &json!({})),
    ]}});
    assert_eq!(keys(pull.clone()), ["C1"]);
    let review = Review::of(&raw(pull.clone()));
    assert_eq!((review.comments, review.threads), (1, 5));
    assert_eq!(
        said(pull)[0],
        PrSay {
            key: "C1".into(),
            id: "T1".into(),
            kind: "thread".into(),
            by: "rev.one".into(),
            place: "src/Invoice.kt:42".into(),
            text: "Why null?".into(),
            url: "https://github.example/c1".into()
        }
    );
    let outdated = json!({"reviewThreads": {"nodes": [thread("7", &json!({"author": user("rev.one")}), &json!({"line": null}))]}});
    assert_eq!(said(outdated)[0].place, "src/Invoice.kt:40");
    let reply = json!({"reviewThreads": {"nodes": [thread("8", &json!({"author": user("rev.one"), "id": "C9"}), &json!({}))]}});
    assert_eq!(keys(reply), ["C9"]);
    let bot_only = json!({"reviewThreads": {"nodes": [thread("9", &json!({"author": bot("ci[bot]")}), &json!({}))]}});
    let bot_review = Review::of(&raw(bot_only));
    assert_eq!((bot_review.comments, bot_review.threads), (0, 1));
}

#[test]
fn a_conversation_comment_is_news_unless_the_author_a_bot_pr_watch_or_a_later_reply_of_the_author_answered_it(
) {
    let ask = "Please add a test for this case";
    let none = json!({});
    let pull = json!({"comments": {"nodes": [
        comment("a", "2026-11-05T10:00:00Z", &user("rev.one"), ask, &none),
        comment("b", "2026-11-05T10:01:00Z", &user("dev-one"), ask, &none),
        comment("c", "2026-11-05T10:02:00Z", &bot("github-actions"), ask, &none),
        comment("d", "2026-11-05T10:03:00Z", &user("rev.two"), ask, &none),
        comment("e", "2026-11-05T10:04:00Z", &user("rev.two"), "Done?", &json!({"isMinimized": true})),
        comment("f", "2026-11-05T10:05:00Z", &user("rev.three"), "Note\n\n<!-- pr-watch:fix -->", &none),
        comment("g", "2026-11-05T10:06:00Z", &user("rev.four"), ask, &none),
        comment("h", "2026-11-05T10:07:00Z", &user("dev-one"), "Fixed, thanks", &none),
        comment("i", "2026-11-05T10:08:00Z", &user("rev.five"), "  Why   so\nlong?  ", &none),
    ]}});
    assert_eq!(keys(pull.clone()), ["i"]);
    let first = &said(pull)[0];
    assert_eq!(
        (
            first.kind.as_str(),
            first.id.as_str(),
            first.by.as_str(),
            first.place.as_str(),
            first.text.as_str()
        ),
        ("comment", "i", "rev.five", "", "Why so long?")
    );
    let long = "x".repeat(200);
    let big = json!({"comments": {"nodes": [comment("j", "1", &user("rev.one"), &long, &none)]}});
    assert_eq!(said(big)[0].text.len(), 160);
}

#[test]
fn a_review_that_asks_for_changes_is_news_a_comment_review_needs_5_words_an_approval_9_pending_dismissed_and_replaced_ones_are_not(
) {
    let nine = "Looks good to me, thanks for the careful fix!";
    let at = "2026-11-05T10:00:00Z";
    let pull = json!({"reviews": {"nodes": [
        review("a", "CHANGES_REQUESTED", &user("rev.one"), "", at),
        review("b", "COMMENTED", &user("rev.two"), "check comments", at),
        review("c", "COMMENTED", &user("rev.two"), "Some thoughts on the whole design, below", at),
        review("d", "APPROVED", &user("rev.three"), "Looks good to me", at),
        review("e", "APPROVED", &user("rev.four"), nine, at),
        review("f", "PENDING", &user("rev.five"), "a long text of many many words here", at),
        review("g", "DISMISSED", &user("rev.five"), "a long text of many many words here", at),
        review("h", "CHANGES_REQUESTED", &user("rev.six"), "Fix the tests", "2026-11-05T09:00:00Z"),
        review("i", "APPROVED", &user("rev.six"), "", "2026-11-05T09:30:00Z"),
        review("j", "CHANGES_REQUESTED", &user("dev-one"), "my own", at),
    ]}});
    assert_eq!(keys(pull.clone()), ["a", "c", "e"]);
    let kinds: Vec<String> = said(pull.clone()).into_iter().map(|s| s.kind).collect();
    assert_eq!(kinds, ["changes", "review", "review"]);
    let mut answered = pull;
    answered["comments"] = json!({"nodes": [comment("z", "2026-11-05T10:30:00Z", &user("dev-one"), "On it", &json!({}))]});
    assert_eq!(keys(answered), Vec::<String>::new());
}
