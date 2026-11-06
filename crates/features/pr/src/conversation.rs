//! A teammate's say on your PR that is on no line: a comment in its conversation, and a review's own text. Each is a
//! `Thread` of its own, its kind saying where it is, so the card, Mark, your session's word and the reply take it as a
//! line comment. Left out: yours, a bot's, one hidden on GitHub, PR Watch's own posts, a review that is pending or
//! dismissed, and a review's text of a few words ("check comments", "LGTM"; an approval's thanks run longer). A comment
//! of yours answers only the say it names (`named`).
use prw_core::footer;
use serde_json::Value;

use crate::named;
use crate::picture::Thread;

const AUTHOR: &str = "author { login __typename ... on User { name } }";

/// The fields of a conversation comment and of a review, as GitHub is asked for them (the check's read and the read
/// just before a post ask for the same).
pub fn fields() -> String {
    format!(
        "comments(last: 100) {{ nodes {{ id url createdAt body isMinimized {AUTHOR} }} }} \
         reviews(last: 100) {{ nodes {{ id url state body submittedAt createdAt {AUTHOR} commit {{ oid }} }} }} "
    )
}

/// A review's text this short or shorter is no say, by its state.
fn few(state: &str) -> Option<usize> {
    match state {
        "COMMENTED" | "CHANGES_REQUESTED" => Some(4),
        "APPROVED" => Some(8),
        _ => None,
    }
}

pub(crate) fn text<'a>(node: &'a Value, key: &str) -> &'a str {
    node[key].as_str().unwrap_or("")
}

pub(crate) fn login(node: &Value) -> &str {
    node["author"]["login"].as_str().unwrap_or("")
}

/// PR Watch wrote a note: its mark.
fn marked(body: &str) -> bool {
    body.contains("<!-- pr-watch:")
}

/// PR Watch wrote it: its mark, or the AI line it ends every post with.
fn own(body: &str) -> bool {
    let body = body.trim_end();
    marked(body)
        || [footer::SHORT, footer::INLINE]
            .iter()
            .any(|line| body.ends_with(line))
}

pub(crate) fn bot(node: &Value) -> bool {
    node["author"]["__typename"] == "Bot" || login(node).ends_with("[bot]")
}

pub(crate) fn mine(node: &Value, me: &str) -> bool {
    login(node).eq_ignore_ascii_case(me)
}

pub(crate) fn teammate(node: &Value, me: &str) -> bool {
    !mine(node, me) && !bot(node) && !own(text(node, "body"))
}

fn say(node: &Value, (kind, at): (&str, &str), approved: bool) -> Thread {
    Thread {
        id: text(node, "id").into(),
        by: login(node).into(),
        name: node["author"]["name"].as_str().unwrap_or("").into(),
        body: text(node, "body").into(),
        url: text(node, "url").into(),
        at: at.into(),
        kind: kind.into(),
        approved,
        ..Thread::default()
    }
}

pub(crate) fn nodes<'a>(pull: &'a Value, field: &str) -> &'a [Value] {
    pull[field]["nodes"].as_array().map_or(&[], Vec::as_slice)
}

/// Each teammate's say of the PR (its node, with `fields()`), oldest first, `answered` by a comment of yours: a
/// reply PR Watch posted for you counts, a note of its own (marked) does not.
pub fn threads(pull: &Value, me: &str) -> Vec<Thread> {
    let comments = nodes(pull, "comments")
        .iter()
        .filter(|c| c["isMinimized"] != true);
    let mut found: Vec<Thread> = comments
        .filter(|c| teammate(c, me))
        .map(|c| say(c, ("conversation", text(c, "createdAt")), false))
        .collect();
    for review in nodes(pull, "reviews") {
        let state = text(review, "state");
        let Some(few) = few(state) else { continue };
        if !teammate(review, me) || text(review, "body").split_whitespace().count() <= few {
            continue;
        }
        let at = [text(review, "submittedAt"), text(review, "createdAt")]
            .into_iter()
            .find(|at| !at.is_empty())
            .unwrap_or("");
        found.push(say(review, ("review", at), state == "APPROVED"));
    }
    found.sort_by(|a, b| a.at.cmp(&b.at));
    for reply in nodes(pull, "comments")
        .iter()
        .filter(|c| mine(c, me) && !marked(text(c, "body")))
    {
        for id in named::answers(text(reply, "createdAt"), text(reply, "body"), &found) {
            if let Some(one) = found.iter_mut().find(|one| one.id == id) {
                one.answered = true;
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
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
        let ids: Vec<String> = threads(&pull, "me").into_iter().map(|t| t.id).collect();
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
            threads(&pull(&reply), "me")[0].answered,
            "a posted reply names the review by its link"
        );
        let note = format!("<!-- pr-watch:push-note -->\n{reply}");
        assert!(
            !threads(&pull(&note), "me")[0].answered,
            "a marked note of PR Watch answers nothing"
        );
    }
}
