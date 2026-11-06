//! What a session hears about a PR, in one line: its open findings, the changes handed to it and the teammates'
//! comments. A session of PR Watch hears only about its own PR.
use prw_core::keep;
use prw_core::wire::Failure;
use prw_pr::engine::Ctx;
use prw_pr::items;
use prw_pr::moves::WHAT;
use prw_pr::picture::{Picture, Thread};

use crate::finding;

/// The states of an item that still wait for the fix session. A finding in Debating waits for the review.
pub(crate) const OPEN: [&str; 3] = ["open", "asked", "agreed"];

/// The work of a PR that is not done: items by id and kind, and the open comments of teammates.
#[derive(Clone)]
pub struct Open {
    pub items: Vec<(String, String)>,
    pub threads: Vec<Thread>,
}

impl Open {
    pub fn read(ctx: &Ctx, key: &str, picture: &Picture) -> Result<Open, Failure> {
        let items = items::list(ctx, key)?
            .into_iter()
            .filter(|row| OPEN.contains(&row.state.as_str()))
            .map(|row| (row.item, row.kind))
            .collect();
        Ok(Open {
            items,
            threads: unanswered(&picture.threads),
        })
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty() && self.threads.is_empty()
    }

    /// The same work without the comments the session already gave a word (`prw comment`, or `prw not-mine` with the
    /// comment's id), posted or not: the automatic telling and the reminder leave them out. The card's Send does not.
    pub fn unsaid(&self, ctx: &Ctx, key: &str) -> Open {
        let said = |thread: &Thread| {
            keep::note_get(ctx.conn, "said", &format!("{key}/{}", thread.id))
                .is_ok_and(|said| said.is_some())
        };
        Open {
            items: self.items.clone(),
            threads: self.threads.iter().filter(|t| !said(t)).cloned().collect(),
        }
    }

    /// The ids of the work, to tell a session only what it has not heard.
    pub fn ids(&self) -> String {
        let mut ids: Vec<&str> = self.items.iter().map(|(id, _)| id.as_str()).collect();
        ids.extend(self.threads.iter().map(|thread| thread.id.as_str()));
        ids.sort_unstable();
        ids.join(",")
    }

    /// The same work, narrowed to the ids asked: a comment goes by its thread's id or by the card's label (`c1`).
    pub fn only(mut self, ids: &[String], picture: &Picture) -> Open {
        self.items.retain(|(id, _)| ids.contains(id));
        self.threads
            .retain(|thread| ids.contains(&thread.id) || ids.contains(&picture.label(&thread.id)));
        self
    }
}

/// The comments whose last word is not ours: one our own reply ends is not work for a session.
fn unanswered(threads: &[Thread]) -> Vec<Thread> {
    threads
        .iter()
        .filter(|thread| !thread.answered)
        .cloned()
        .collect()
}

fn comment(thread: &Thread) -> String {
    let who = if thread.name.is_empty() {
        &thread.by
    } else {
        &thread.name
    };
    let body = thread.body.split_whitespace().collect::<Vec<_>>().join(" ");
    format!(
        "{} by {who} on {}:{}: {body}",
        thread.id, thread.path, thread.line
    )
}

/// What a finding says, or what a change asks.
fn what(ctx: &Ctx, key: &str, id: &str, kind: &str) -> Option<String> {
    if kind == "finding" {
        return finding::text(ctx, key, id);
    }
    keep::note_get(ctx.conn, WHAT, &format!("{key}/{id}")).ok()?
}

/// What the fix session is told: the work, and the folder it is done in.
pub fn work(ctx: &Ctx, key: &str, picture: &Picture, open: &Open, folder: Option<&str>) -> String {
    let mut text = format!("PR Watch: {key} ({}) has work for you.", picture.title);
    if let Some(folder) = folder {
        text.push_str(&format!(" Work in {folder}."));
    }
    for (kind, label) in [
        ("finding", "Findings"),
        ("check", "Failing checks"),
        ("change", "Changes handed to you"),
    ] {
        let of_kind: Vec<String> = open
            .items
            .iter()
            .filter(|(_, item_kind)| item_kind == kind)
            .map(|(id, _)| match what(ctx, key, id, kind) {
                Some(what) => format!("{id} ({what})"),
                None => id.clone(),
            })
            .collect();
        if !of_kind.is_empty() {
            text.push_str(&format!(" {label}: {}.", of_kind.join(", ")));
        }
    }
    if !open.threads.is_empty() {
        let comments: Vec<String> = open.threads.iter().map(comment).collect();
        text.push_str(&format!(" Teammates' comments: {}.", comments.join("; ")));
    }
    text
}

/// What a session is told of comments that came after the PR merged.
pub fn merged(key: &str, picture: &Picture) -> String {
    let comments: Vec<String> = picture.threads.iter().map(comment).collect();
    format!(
        "PR Watch: {key} ({}) is MERGED. A teammate commented after the merge: {}. Ask your user first: the PR is merged, change nothing before they answer.",
        picture.title,
        comments.join("; ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thread(id: &str, answered: bool) -> Thread {
        Thread {
            id: id.into(),
            answered,
            ..Thread::default()
        }
    }

    #[test]
    fn a_thread_our_reply_ends_is_not_work_for_a_new_session() {
        let threads = [thread("a", true), thread("b", false)];
        let ids: Vec<String> = unanswered(&threads).into_iter().map(|t| t.id).collect();
        assert_eq!(ids, ["b"]);
    }
}
