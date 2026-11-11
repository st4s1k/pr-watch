//! The comments of someone else on a PR that wait for an answer, from GraphQL's pullRequest (ci.rs's `PR_QUERY`): a
//! review thread, a conversation comment, a review that asks for changes or has text. Left out: the PR author's own, a
//! bot's, a hidden one, a resolved thread, PR Watch's own posts, one the author answered, a review that is pending,
//! dismissed or replaced by the same person's later one, and a review's text of a few words (the same limits as PR
//! Watch's, in crates/features/pr/src/conversation.rs). Pure.
use serde_json::Value;

use crate::facts::{nodes, str_of, PrSay};

/// A review's text this short or shorter is no say: a comment review 4 words, an approval 8.
fn few(state: &str) -> Option<usize> {
    match state {
        "COMMENTED" => Some(4),
        "APPROVED" => Some(8),
        _ => None,
    }
}

const SHOWN: usize = 160;

fn login(n: &Value) -> &str {
    str_of(&n["author"], "login")
}

/// One line of at most `SHOWN` characters.
fn squash(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(SHOWN)
        .collect()
}

/// Someone else's, and said by a person: not the PR author's, not a bot's, not hidden, not PR Watch's mark.
fn person(n: &Value, me: &str) -> bool {
    !login(n).is_empty()
        && login(n) != me
        && str_of(&n["author"], "__typename") != "Bot"
        && !login(n).ends_with("[bot]")
        && n["isMinimized"].as_bool() != Some(true)
        && !str_of(n, "body").contains("<!-- pr-watch:")
}

pub fn pr_says(pull: &Value) -> Vec<PrSay> {
    let me = login(pull);
    let mine: Vec<&str> = nodes(&pull["comments"])
        .into_iter()
        .filter(|c| login(c) == me)
        .map(|c| str_of(c, "createdAt"))
        .collect();
    let after = |at: &str| mine.iter().any(|m| *m > at); // the author wrote in the conversation since
    let mut out = Vec::new();
    for t in nodes(&pull["reviewThreads"]) {
        let Some(last) = nodes(&t["comments"]).last().copied() else {
            continue;
        };
        if t["isResolved"].as_bool() == Some(true) || !person(last, me) {
            continue; // the last word decides: a reply of the author's answers it
        }
        let path = str_of(t, "path");
        let line = t["line"]
            .as_i64()
            .or_else(|| t["originalLine"].as_i64())
            .filter(|n| *n != 0);
        let place = match line {
            Some(n) if !path.is_empty() => format!("{path}:{n}"),
            _ => path.to_string(),
        };
        out.push(PrSay {
            key: str_of(last, "id").into(),
            id: str_of(t, "id").into(),
            kind: "thread".into(),
            by: login(last).into(),
            place,
            text: squash(str_of(last, "body")),
            url: str_of(last, "url").into(),
        });
    }
    for c in nodes(&pull["comments"]) {
        if person(c, me) && !after(str_of(c, "createdAt")) {
            out.push(PrSay {
                key: str_of(c, "id").into(),
                id: str_of(c, "id").into(),
                kind: "comment".into(),
                by: login(c).into(),
                place: String::new(),
                text: squash(str_of(c, "body")),
                url: str_of(c, "url").into(),
            });
        }
    }
    let reviews = nodes(&pull["reviews"]);
    for (i, r) in reviews.iter().enumerate() {
        let state = str_of(r, "state");
        let words = str_of(r, "body").split_whitespace().count();
        let asks = state == "CHANGES_REQUESTED";
        let says = asks || few(state).is_some_and(|n| words > n);
        if !person(r, me) || !says || after(str_of(r, "submittedAt")) {
            continue;
        }
        let replaced = reviews[i + 1..].iter().any(|x| {
            login(x) == login(r)
                && ["APPROVED", "CHANGES_REQUESTED", "DISMISSED"].contains(&str_of(x, "state"))
        });
        if replaced {
            continue;
        }
        out.push(PrSay {
            key: str_of(r, "id").into(),
            id: str_of(r, "id").into(),
            kind: if asks { "changes" } else { "review" }.into(),
            by: login(r).into(),
            place: String::new(),
            text: squash(str_of(r, "body")),
            url: str_of(r, "url").into(),
        });
    }
    out
}

#[cfg(test)]
mod tests {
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

    fn thread(id: &str, last: Value, more: Value) -> Value {
        let mut comment = json!({"id": format!("C{id}"), "url": format!("https://github.example/c{id}"), "body": "Why null?"});
        merge(&mut comment, &last);
        let mut t = json!({"id": format!("T{id}"), "isResolved": false, "path": "src/Invoice.kt", "line": 42,
            "originalLine": 40, "comments": {"nodes": [comment]}});
        merge(&mut t, &more);
        t
    }

    fn merge(into: &mut Value, with: &Value) {
        for (key, value) in with.as_object().into_iter().flatten() {
            into[key] = value.clone();
        }
    }

    fn comment(id: &str, at: &str, author: Value, body: &str, more: Value) -> Value {
        let mut c = json!({"id": id, "url": format!("https://github.example/acme/acme-invoices/pull/152#issuecomment-{id}"),
            "createdAt": at, "body": body, "author": author});
        merge(&mut c, &more);
        c
    }

    fn review(id: &str, state: &str, author: Value, body: &str, at: &str) -> Value {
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
            thread("1", json!({"author": user("rev.one")}), json!({})),
            thread("2", json!({"author": user("dev-one")}), json!({})), // the last word is the PR author's: answered
            thread("3", json!({"author": user("rev.one")}), json!({"isResolved": true})),
            thread("4", json!({"author": user("rev.one"), "isMinimized": true}), json!({})),
            thread("5", json!({"author": bot("ci[bot]")}), json!({})),
            thread("6", json!({"author": {"login": "sonar[bot]", "__typename": "User"}}), json!({})),
        ]}});
        assert_eq!(keys(pull.clone()), ["C1"]);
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
        let outdated = json!({"reviewThreads": {"nodes": [thread("7", json!({"author": user("rev.one")}), json!({"line": null}))]}});
        assert_eq!(said(outdated)[0].place, "src/Invoice.kt:40"); // outdated: the old line
        let reply = json!({"reviewThreads": {"nodes": [thread("8", json!({"author": user("rev.one"), "id": "C9"}), json!({}))]}});
        assert_eq!(keys(reply), ["C9"]); // a reply is a new key, the thread id stays
    }

    #[test]
    fn a_conversation_comment_is_news_unless_the_author_a_bot_pr_watch_or_a_later_reply_of_the_author_answered_it(
    ) {
        let ask = "Please add a test for this case";
        let none = json!({});
        let pull = json!({"comments": {"nodes": [
            comment("a", "2026-11-05T10:00:00Z", user("rev.one"), ask, none.clone()),
            comment("b", "2026-11-05T10:01:00Z", user("dev-one"), ask, none.clone()),
            comment("c", "2026-11-05T10:02:00Z", bot("github-actions"), ask, none.clone()),
            comment("d", "2026-11-05T10:03:00Z", user("rev.two"), ask, none.clone()),
            comment("e", "2026-11-05T10:04:00Z", user("rev.two"), "Done?", json!({"isMinimized": true})),
            comment("f", "2026-11-05T10:05:00Z", user("rev.three"), "Note\n\n<!-- pr-watch:fix -->", none.clone()),
            comment("g", "2026-11-05T10:06:00Z", user("rev.four"), ask, none.clone()),
            comment("h", "2026-11-05T10:07:00Z", user("dev-one"), "Fixed, thanks", none.clone()), // answers a, d and g
            comment("i", "2026-11-05T10:08:00Z", user("rev.five"), "  Why   so\nlong?  ", none.clone()),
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
        let big = json!({"comments": {"nodes": [comment("j", "1", user("rev.one"), &long, none)]}});
        assert_eq!(said(big)[0].text.len(), 160);
    }

    #[test]
    fn a_review_that_asks_for_changes_is_news_a_comment_review_needs_5_words_an_approval_9_pending_dismissed_and_replaced_ones_are_not(
    ) {
        let nine = "Looks good to me, thanks for the careful fix!";
        let at = "2026-11-05T10:00:00Z";
        let pull = json!({"reviews": {"nodes": [
            review("a", "CHANGES_REQUESTED", user("rev.one"), "", at),
            review("b", "COMMENTED", user("rev.two"), "check comments", at),
            review("c", "COMMENTED", user("rev.two"), "Some thoughts on the whole design, below", at),
            review("d", "APPROVED", user("rev.three"), "Looks good to me", at),
            review("e", "APPROVED", user("rev.four"), nine, at),
            review("f", "PENDING", user("rev.five"), "a long text of many many words here", at),
            review("g", "DISMISSED", user("rev.five"), "a long text of many many words here", at),
            review("h", "CHANGES_REQUESTED", user("rev.six"), "Fix the tests", "2026-11-05T09:00:00Z"),
            review("i", "APPROVED", user("rev.six"), "", "2026-11-05T09:30:00Z"), // rev.six came round
            review("j", "CHANGES_REQUESTED", user("dev-one"), "my own", at),
        ]}});
        assert_eq!(keys(pull.clone()), ["a", "c", "e"]);
        let kinds: Vec<String> = said(pull.clone()).into_iter().map(|s| s.kind).collect();
        assert_eq!(kinds, ["changes", "review", "review"]);
        let mut answered = pull;
        answered["comments"] = json!({"nodes": [comment("z", "2026-11-05T10:30:00Z", user("dev-one"), "On it", json!({}))]});
        assert!(keys(answered).is_empty()); // all submitted at 10:00, the author wrote after
    }
}
