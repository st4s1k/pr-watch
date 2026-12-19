use serde_json::{json, Value};

use prw_pr::picture::{Review, Say, Thread};

use crate::card::Card;

fn first_line(body: &str) -> String {
    let lines: Vec<&str> = body
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let fence = |line: &&str| line.starts_with("```") || line.starts_with("~~~");
    let Some(first) = lines.first() else {
        return String::new();
    };
    if !fence(first) {
        return first.to_string();
    }
    let code = lines.iter().skip(1).find(|line| !fence(line)).copied();
    match (first.contains("suggestion"), code) {
        (true, Some(code)) => format!("Suggested change: {code}"),
        (true, None) => "Suggested change".into(),
        (false, code) => code.unwrap_or_default().to_string(),
    }
}

fn comment(t: &Thread, resolved: bool) -> Value {
    let said = |one: &Say| json!({"by": one.by, "mine": one.mine, "text": one.text, "at": one.at, "url": one.url});
    let comments: Vec<Value> = if t.comments.is_empty() {
        vec![json!({"by": t.by, "mine": false, "text": t.body, "at": t.at, "url": t.url})]
    } else {
        t.comments.iter().map(said).collect()
    };
    json!({
        "id": t.id, "path": t.path, "line": t.line, "by": t.by, "name": t.name,
        "url": t.url, "kind": t.kind, "resolved": resolved,
        "outdated": t.flags.outdated, "answered": t.answered, "open": !resolved && t.open(), "mark": t.marked, "heard": t.mark(),
        "noted": t.closed && t.marked.is_empty(),
        "unread": (!t.unread.is_empty()).then_some(&t.unread),
        "comments": comments,
        "words": first_line(&t.body),
    })
}

pub(crate) struct Team<'a> {
    card: &'a Card,
}

impl<'a> Team<'a> {
    pub(crate) fn new(card: &'a Card) -> Self {
        Self { card }
    }

    fn changes_asked(&self) -> Vec<&str> {
        let mut last: Vec<&Review> = Vec::new();
        for review in
            self.card.pic.reviews.iter().filter(|r| {
                ["APPROVED", "CHANGES_REQUESTED", "DISMISSED"].contains(&r.state.as_str())
            })
        {
            last.retain(|prev| !prev.by.eq_ignore_ascii_case(&review.by));
            last.push(review);
        }
        let head = self.card.pic.head_str();
        last.into_iter()
            .filter(|review| review.state == "CHANGES_REQUESTED")
            .filter(|review| !self.stale_changes_asked(review, head))
            .map(|review| review.by.as_str())
            .collect()
    }

    fn stale_changes_asked(&self, review: &Review, head: &str) -> bool {
        let old_head = !head.is_empty()
            && review
                .head
                .as_ref()
                .is_some_and(|commit| commit.as_str() != head);
        let no_open_threads = !self
            .card
            .pic
            .threads
            .iter()
            .any(|t| t.open() && t.by.eq_ignore_ascii_case(&review.by));
        let rerequested = self
            .card
            .pic
            .requested
            .iter()
            .any(|login| login.eq_ignore_ascii_case(&review.by));
        old_head && no_open_threads && rerequested
    }

    fn groups(&self) -> Vec<Value> {
        let mut found: Vec<(&str, &str, Vec<&str>)> = Vec::new();
        for thread in &self.card.pic.threads {
            match found.iter_mut().find(|(by, ..)| *by == thread.by) {
                Some((.., ids)) => ids.push(&thread.id),
                None => found.push((&thread.by, &thread.name, vec![&thread.id])),
            }
        }
        found
            .into_iter()
            .map(|(by, name, ids)| json!({"by": by, "name": name, "count": ids.len(), "ids": ids}))
            .collect()
    }

    pub(crate) fn json(&self) -> Value {
        let threads: Vec<Value> = self
            .card
            .pic
            .threads
            .iter()
            .map(|t| {
                let mut found = comment(t, false);
                found["label"] = json!(self.card.pic.label(&t.id));
                found["said"] = self.card.said[&t.id].clone();
                found
            })
            .chain(
                self.card
                    .pic
                    .resolved_threads
                    .iter()
                    .map(|t| comment(t, true)),
            )
            .collect();
        json!({
            "count": self.card.pic.teammate_comments, "items": self.card.items.comments(), "changesRequested": self.changes_asked(),
            "threads": threads, "groups": self.groups(),
        })
    }
}

#[cfg(test)]
#[path = "tests/team.rs"]
mod tests;
