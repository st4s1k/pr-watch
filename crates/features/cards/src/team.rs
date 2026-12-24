use serde_json::{json, Map, Value};

use prw_pr::picture::{Review, Say, Thread};

use crate::card::{Card, ThreadSaid};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ThreadComment {
    pub by: String,
    pub mine: bool,
    pub text: String,
    pub at: String,
    pub url: String,
}

impl ThreadComment {
    pub fn json(&self) -> Value {
        json!({
            "by": self.by,
            "mine": self.mine,
            "text": self.text,
            "at": self.at,
            "url": self.url,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ThreadLifecycle {
    pub resolved: bool,
    pub open: bool,
    pub noted: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReviewerThread {
    pub id: String,
    pub path: String,
    pub line: u32,
    pub by: String,
    pub name: String,
    pub url: String,
    pub kind: String,
    pub lifecycle: ThreadLifecycle,
    pub outdated: bool,
    pub answered: bool,
    pub mark: String,
    pub heard: String,
    pub unread: Option<String>,
    pub comments: Vec<ThreadComment>,
    pub words: String,
    pub label: Option<String>,
    pub said: Option<ThreadSaid>,
}

impl ReviewerThread {
    pub fn json(&self) -> Value {
        let mut map = Map::new();
        map.insert("id".into(), json!(self.id));
        map.insert("path".into(), json!(self.path));
        map.insert("line".into(), json!(self.line));
        map.insert("by".into(), json!(self.by));
        map.insert("name".into(), json!(self.name));
        map.insert("url".into(), json!(self.url));
        map.insert("kind".into(), json!(self.kind));
        map.insert("resolved".into(), json!(self.lifecycle.resolved));
        map.insert("outdated".into(), json!(self.outdated));
        map.insert("answered".into(), json!(self.answered));
        map.insert("open".into(), json!(self.lifecycle.open));
        map.insert("mark".into(), json!(self.mark));
        map.insert("heard".into(), json!(self.heard));
        map.insert("noted".into(), json!(self.lifecycle.noted));
        map.insert("unread".into(), json!(self.unread));
        map.insert(
            "comments".into(),
            Value::Array(self.comments.iter().map(ThreadComment::json).collect()),
        );
        map.insert("words".into(), json!(self.words));
        if !self.lifecycle.resolved {
            map.insert("label".into(), json!(self.label));
            map.insert(
                "said".into(),
                self.said.as_ref().map_or(Value::Null, ThreadSaid::json),
            );
        }
        Value::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewerGroup {
    pub by: String,
    pub name: String,
    pub count: usize,
    pub ids: Vec<String>,
}

impl ReviewerGroup {
    pub fn json(&self) -> Value {
        json!({
            "by": self.by,
            "name": self.name,
            "count": self.count,
            "ids": self.ids,
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FromReviewers {
    pub count: u32,
    pub items: usize,
    pub changes_requested: Vec<String>,
    pub threads: Vec<ReviewerThread>,
    pub groups: Vec<ReviewerGroup>,
}

impl FromReviewers {
    pub fn json(&self) -> Value {
        json!({
            "count": self.count,
            "items": self.items,
            "changesRequested": self.changes_requested,
            "threads": self.threads.iter().map(ReviewerThread::json).collect::<Vec<_>>(),
            "groups": self.groups.iter().map(ReviewerGroup::json).collect::<Vec<_>>(),
        })
    }
}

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

fn comment(
    t: &Thread,
    resolved: bool,
    label: Option<String>,
    said: Option<ThreadSaid>,
) -> ReviewerThread {
    let said_one = |one: &Say| ThreadComment {
        by: one.by.clone(),
        mine: one.mine,
        text: one.text.clone(),
        at: one.at.clone(),
        url: one.url.clone(),
    };
    let comments: Vec<ThreadComment> = if t.comments.is_empty() {
        vec![ThreadComment {
            by: t.by.clone(),
            mine: false,
            text: t.body.clone(),
            at: t.at.clone(),
            url: t.url.clone(),
        }]
    } else {
        t.comments.iter().map(said_one).collect()
    };
    ReviewerThread {
        id: t.id.clone(),
        path: t.path.clone(),
        line: t.line,
        by: t.by.clone(),
        name: t.name.clone(),
        url: t.url.clone(),
        kind: t.kind.clone(),
        lifecycle: ThreadLifecycle {
            resolved,
            open: !resolved && t.open(),
            noted: t.closed && t.marked.is_empty(),
        },
        outdated: t.flags.outdated,
        answered: t.answered,
        mark: t.marked.clone(),
        heard: t.mark(),
        unread: (!t.unread.is_empty()).then(|| t.unread.clone()),
        comments,
        words: first_line(&t.body),
        label,
        said,
    }
}

pub(crate) struct Team<'a> {
    card: &'a Card,
}

impl<'a> Team<'a> {
    pub(crate) fn new(card: &'a Card) -> Self {
        Self { card }
    }

    fn changes_asked(&self) -> Vec<String> {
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
            .filter(|review| review.state == "CHANGES_REQUESTED" && review.lock.is_none())
            .filter(|review| !self.stale_changes_asked(review, head))
            .map(|review| review.by.clone())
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

    fn groups(&self) -> Vec<ReviewerGroup> {
        let mut found: Vec<ReviewerGroup> = Vec::new();
        for thread in &self.card.pic.threads {
            match found.iter_mut().find(|group| group.by == thread.by) {
                Some(group) => {
                    group.ids.push(thread.id.clone());
                    group.count = group.ids.len();
                }
                None => found.push(ReviewerGroup {
                    by: thread.by.clone(),
                    name: thread.name.clone(),
                    count: 1,
                    ids: vec![thread.id.clone()],
                }),
            }
        }
        found
    }

    pub(crate) fn build(&self) -> FromReviewers {
        let threads: Vec<ReviewerThread> = self
            .card
            .pic
            .threads
            .iter()
            .map(|t| {
                comment(
                    t,
                    false,
                    Some(self.card.pic.label(&t.id)),
                    self.card.said.get(&t.id).cloned(),
                )
            })
            .chain(
                self.card
                    .pic
                    .resolved_threads
                    .iter()
                    .map(|t| comment(t, true, None, None)),
            )
            .collect();
        FromReviewers {
            count: self.card.pic.teammate_comments,
            items: self.card.items.comments(),
            changes_requested: self.changes_asked(),
            threads,
            groups: self.groups(),
        }
    }

    #[cfg(test)]
    pub(crate) fn json(&self) -> Value {
        self.build().json()
    }
}

#[cfg(test)]
#[path = "tests/team.rs"]
mod tests;
