//! The comments of someone else on a PR that wait for an answer, from GraphQL's pullRequest (ci.rs's `PR_QUERY`): a
//! review thread, a conversation comment, a review that asks for changes or has text. Left out: the PR author's own, a
//! bot's, a hidden one, a resolved thread, PR Watch's own posts, one the author answered, a review that is pending,
//! dismissed or replaced by the same person's later one, and a review's text of a few words (the same limits as PR
//! Watch's, in crates/features/pr/src/conversation.rs). Pure.
use serde_json::Value;

use crate::facts::{nodes, str_of, PrSay};

/// The says of one pull request: the comments of others that wait for the author.
pub struct Says<'a> {
    pull: &'a Value,
    me: &'a str,
}

impl<'a> Says<'a> {
    pub fn of(pull: &'a Value) -> Self {
        Self {
            pull,
            me: Self::login(pull),
        }
    }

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
            .take(Self::SHOWN)
            .collect()
    }

    /// Someone else's, and said by a person: not the PR author's, not a bot's, not hidden, not PR Watch's mark.
    fn person(&self, n: &Value) -> bool {
        !Self::login(n).is_empty()
            && Self::login(n) != self.me
            && str_of(&n["author"], "__typename") != "Bot"
            && !Self::login(n).ends_with("[bot]")
            && n["isMinimized"].as_bool() != Some(true)
            && !str_of(n, "body").contains("<!-- pr-watch:")
    }

    pub fn all(&self) -> Vec<PrSay> {
        let (pull, me) = (self.pull, self.me);
        let mine: Vec<&str> = nodes(&pull["comments"])
            .into_iter()
            .filter(|c| Self::login(c) == me)
            .map(|c| str_of(c, "createdAt"))
            .collect();
        let after = |at: &str| mine.iter().any(|m| *m > at); // the author wrote in the conversation since
        let mut out = Vec::new();
        for t in nodes(&pull["reviewThreads"]) {
            let Some(last) = nodes(&t["comments"]).last().copied() else {
                continue;
            };
            if t["isResolved"].as_bool() == Some(true) || !self.person(last) {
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
                by: Self::login(last).into(),
                place,
                text: Self::squash(str_of(last, "body")),
                url: str_of(last, "url").into(),
            });
        }
        for c in nodes(&pull["comments"]) {
            if self.person(c) && !after(str_of(c, "createdAt")) {
                out.push(PrSay {
                    key: str_of(c, "id").into(),
                    id: str_of(c, "id").into(),
                    kind: "comment".into(),
                    by: Self::login(c).into(),
                    place: String::new(),
                    text: Self::squash(str_of(c, "body")),
                    url: str_of(c, "url").into(),
                });
            }
        }
        let reviews = nodes(&pull["reviews"]);
        for (i, r) in reviews.iter().enumerate() {
            let state = str_of(r, "state");
            let words = str_of(r, "body").split_whitespace().count();
            let asks = state == "CHANGES_REQUESTED";
            let says = asks || Self::few(state).is_some_and(|n| words > n);
            if !self.person(r) || !says || after(str_of(r, "submittedAt")) {
                continue;
            }
            let replaced = reviews[i + 1..].iter().any(|x| {
                Self::login(x) == Self::login(r)
                    && ["APPROVED", "CHANGES_REQUESTED", "DISMISSED"].contains(&str_of(x, "state"))
            });
            if replaced {
                continue;
            }
            out.push(PrSay {
                key: str_of(r, "id").into(),
                id: str_of(r, "id").into(),
                kind: if asks { "changes" } else { "review" }.into(),
                by: Self::login(r).into(),
                place: String::new(),
                text: Self::squash(str_of(r, "body")),
                url: str_of(r, "url").into(),
            });
        }
        out
    }
}

#[cfg(test)]
#[path = "tests/says.rs"]
mod tests;
