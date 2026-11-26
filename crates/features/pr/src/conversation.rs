use prw_core::footer::Footer;
use serde_json::Value;

use crate::named::Comment;
use crate::picture::{Resolved, Said, Thread};

const AUTHOR: &str = "author { login __typename ... on User { name } }";

fn few(state: &str) -> Option<usize> {
    match state {
        "COMMENTED" | "CHANGES_REQUESTED" => Some(4),
        "APPROVED" => Some(8),
        _ => None,
    }
}

fn text<'a>(node: &'a Value, key: &str) -> &'a str {
    node[key].as_str().unwrap_or("")
}

fn login(node: &Value) -> &str {
    node["author"]["login"].as_str().unwrap_or("")
}

fn marked(body: &str) -> bool {
    body.contains("<!-- pr-watch:")
}

fn own(body: &str) -> bool {
    let body = body.trim_end();
    marked(body)
        || Footer::ALL
            .iter()
            .any(|footer| body.ends_with(footer.text()))
}

fn bot(node: &Value) -> bool {
    node["author"]["__typename"] == "Bot" || login(node).ends_with("[bot]")
}

fn mine(node: &Value, me: &str) -> bool {
    login(node).eq_ignore_ascii_case(me)
}

fn teammate(node: &Value, me: &str) -> bool {
    !mine(node, me) && !bot(node) && !own(text(node, "body"))
}

fn nodes<'a>(pull: &'a Value, field: &str) -> &'a [Value] {
    pull[field]["nodes"].as_array().map_or(&[], Vec::as_slice)
}

fn wordless(review: &Value) -> bool {
    matches!(text(review, "state"), "APPROVED" | "DISMISSED")
        && text(review, "body").trim().is_empty()
}

struct Place<'a> {
    kind: &'a str,
    at: &'a str,
}

fn say(node: &Value, place: Place, approved: bool) -> Thread {
    Thread {
        id: text(node, "id").into(),
        by: login(node).into(),
        name: node["author"]["name"].as_str().unwrap_or("").into(),
        body: text(node, "body").into(),
        url: text(node, "url").into(),
        at: place.at.into(),
        kind: place.kind.into(),
        approved,
        ..Thread::default()
    }
}

pub struct Conversation<'a> {
    pull: &'a Value,
    me: &'a str,
}

impl<'a> Conversation<'a> {
    pub fn of(pull: &'a Value, me: &'a str) -> Conversation<'a> {
        Conversation { pull, me }
    }

    pub fn fields() -> String {
        format!(
            "comments(last: 100) {{ nodes {{ id url createdAt body isMinimized {AUTHOR} }} }} \
             reviews(last: 100) {{ nodes {{ id url state body submittedAt createdAt {AUTHOR} commit {{ oid }} }} }} "
        )
    }

    pub fn marked(&self, markers: &[&str]) -> Vec<(String, String)> {
        nodes(self.pull, "comments")
            .iter()
            .filter(|c| mine(c, self.me))
            .filter_map(|c| {
                let id = text(c, "url").rsplit_once("issuecomment-")?.1;
                let body = text(c, "body");
                let marker = markers
                    .iter()
                    .find(|marker| body.lines().any(|line| line.trim() == **marker))?;
                Some((id.to_string(), (*marker).to_string()))
            })
            .collect()
    }

    pub fn threads(&self) -> Vec<Thread> {
        let (pull, me) = (self.pull, self.me);
        let comments = nodes(pull, "comments")
            .iter()
            .filter(|c| c["isMinimized"] != true);
        let mut found: Vec<Thread> = comments
            .filter(|c| teammate(c, me))
            .map(|c| {
                let place = Place {
                    kind: "conversation",
                    at: text(c, "createdAt"),
                };
                say(c, place, false)
            })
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
            found.push(say(
                review,
                Place { kind: "review", at },
                state == "APPROVED",
            ));
        }
        found.sort_by(|a, b| a.at.cmp(&b.at));
        for reply in nodes(pull, "comments")
            .iter()
            .filter(|c| mine(c, me) && !marked(text(c, "body")))
        {
            let comment = Comment::of(text(reply, "createdAt"), text(reply, "body"));
            for id in comment.answers(&found) {
                if let Some(one) = found.iter_mut().find(|one| one.id == id) {
                    one.answered = true;
                }
            }
        }
        found
    }

    pub fn said(&self) -> Vec<Said> {
        let (pull, me) = (self.pull, self.me);
        let mut found = Vec::new();
        let mut note = |node: &Value, kind: &str, at: &str| {
            found.push(Said {
                by: login(node).to_string(),
                at: at.to_string(),
                kind: kind.to_string(),
                url: text(node, "url").to_string(),
            });
        };
        for comment in nodes(pull, "comments") {
            if comment["isMinimized"] != true && teammate(comment, me) {
                note(comment, "comment", text(comment, "createdAt"));
            }
        }
        for review in nodes(pull, "reviews") {
            if text(review, "state") != "PENDING" && teammate(review, me) && !wordless(review) {
                let at = [text(review, "submittedAt"), text(review, "createdAt")]
                    .into_iter()
                    .find(|at| !at.is_empty());
                note(review, "review", at.unwrap_or(""));
            }
        }
        for thread in nodes(pull, "reviewThreads") {
            let first = &thread["comments"]["nodes"][0]["databaseId"];
            for node in thread["last"]["nodes"].as_array().into_iter().flatten() {
                if !login(node).is_empty() && teammate(node, me) {
                    let own_first = !first.is_null() && node["databaseId"] == *first;
                    note(
                        node,
                        if own_first { "comment" } else { "reply" },
                        text(node, "createdAt"),
                    );
                }
            }
        }
        found.sort_by(|a, b| a.at.cmp(&b.at));
        found
    }

    pub fn resolved(&self) -> Vec<Resolved> {
        self.resolved_where(true)
    }

    pub fn others_resolved(&self) -> Vec<Resolved> {
        self.resolved_where(false)
    }

    fn resolved_where(&self, yours: bool) -> Vec<Resolved> {
        let me = self.me;
        nodes(self.pull, "reviewThreads")
            .iter()
            .filter(|thread| thread["isResolved"] == true)
            .filter(|thread| mine(&thread["comments"]["nodes"][0], me) == yours)
            .map(|thread| Resolved {
                id: text(thread, "id").into(),
                by: thread["resolvedBy"]["login"]
                    .as_str()
                    .filter(|by| !by.is_empty())
                    .unwrap_or("someone")
                    .into(),
                text: text(&thread["comments"]["nodes"][0], "body").into(),
                url: text(&thread["comments"]["nodes"][0], "url").into(),
            })
            .filter(|one| !one.by.eq_ignore_ascii_case(me))
            .collect()
    }
}

#[cfg(test)]
#[path = "tests/conversation.rs"]
mod tests;
