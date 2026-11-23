//! What a session hears about a PR, in one line: its open findings, the changes handed to it and the teammates'
//! comments. A session of PR Watch hears only about its own PR.
use prw_core::keep;
use prw_core::story::Story;
use prw_core::wire::Failure;
use prw_pr::engine::Ctx;
use prw_pr::moves::WHAT;
use prw_pr::picture::{Picture, Thread};

use prw_pr::items::ItemRow;

use prw_sessions::owner::Owner;
use prw_sessions::record::Record;

use crate::finding::Finding;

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
        let items = ItemRow::list(ctx, key)?
            .into_iter()
            .filter(|row| OPEN.contains(&row.state.as_str()))
            .map(|row| (row.item, row.kind))
            .collect();
        Ok(Open {
            items,
            threads: Self::unanswered(&picture.threads),
        })
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty() && self.threads.is_empty()
    }

    /// The same work without the comments the session already gave a word (`prw settled` or `prw your-call`, with the
    /// comment's id), posted or not: the automatic start, telling and reminder leave them out. The card's Send does not.
    pub fn unsaid(&self, ctx: &Ctx, key: &str) -> Open {
        Open {
            items: self.items.clone(),
            threads: self
                .threads
                .iter()
                .filter(|thread| !thread.said_holds(ctx.conn, key))
                .cloned()
                .collect(),
        }
    }

    /// The ids of the work, to tell a session only what it has not heard.
    pub fn ids(&self) -> String {
        let mut ids: Vec<&str> = self.items.iter().map(|(id, _)| id.as_str()).collect();
        ids.extend(self.threads.iter().map(|thread| thread.id.as_str()));
        ids.sort_unstable();
        ids.join(",")
    }

    /// The ids of the work as a session hears them: a comment by its mark, so a newer reply is work again.
    pub fn marks(&self) -> Vec<String> {
        let mut ids: Vec<String> = self.items.iter().map(|(id, _)| id.clone()).collect();
        ids.extend(self.threads.iter().map(Thread::mark));
        ids
    }

    /// The marks, sorted and joined: what a session was told.
    pub fn heard(&self) -> String {
        let mut ids = self.marks();
        ids.sort_unstable();
        ids.join(",")
    }

    /// The same work, narrowed to the ids asked: a comment goes by its thread's id, its mark or the card's label (`c1`).
    pub fn only(mut self, ids: &[impl AsRef<str>], picture: &Picture) -> Open {
        let named = |id: &str| ids.iter().any(|named| named.as_ref() == id);
        self.items.retain(|(id, _)| named(id));
        self.threads.retain(|thread| {
            named(&thread.id) || named(&thread.mark()) || named(&picture.label(&thread.id))
        });
        self
    }

    /// The comments whose last word is not ours: one our own reply ends, or you closed here, is not work for a session.
    pub(crate) fn unanswered(threads: &[Thread]) -> Vec<Thread> {
        threads
            .iter()
            .filter(|thread| thread.open())
            .cloned()
            .collect()
    }

    /// A comment's text as one line.
    pub(crate) fn fold(text: &str) -> String {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// The later comments of a thread (its first one is not among them), each as `<id> <who> at <when>: <text>`.
    pub(crate) fn later(thread: &Thread) -> impl Iterator<Item = String> + '_ {
        thread
            .comments
            .iter()
            .filter(|say| say.url != thread.url)
            .map(|say| {
                format!(
                    "{} {} at {}: {}",
                    say.id,
                    say.who(),
                    say.at,
                    Self::fold(&say.text)
                )
            })
    }

    /// The one who wrote the first comment of a thread.
    pub(crate) fn author(thread: &Thread) -> &str {
        if thread.name.is_empty() {
            &thread.by
        } else {
            &thread.name
        }
    }

    /// A thread as one line: its first comment with who and when, then the later ones.
    pub(crate) fn comment(thread: &Thread) -> String {
        let mut line = format!(
            "{} by {} at {} on {}:{}: {}",
            thread.id,
            Self::author(thread),
            thread.at,
            thread.path,
            thread.line,
            Self::fold(&thread.body)
        );
        for later in Self::later(thread) {
            line.push_str(&format!("; then {later}"));
        }
        line
    }

    /// What a finding says, or what a change asks.
    fn what(ctx: &Ctx, key: &str, id: &str, kind: &str) -> Option<String> {
        if kind == "finding" {
            return Finding::text(ctx, key, id);
        }
        keep::Keep::on(ctx.conn)
            .note_get(WHAT, &format!("{key}/{id}"))
            .ok()?
    }

    /// What the fix session is told: the work, and the folder it is done in.
    pub fn work(&self, ctx: &Ctx, key: &str, picture: &Picture, folder: Option<&str>) -> String {
        let mut text = format!("PR Watch: {key} ({}) has work for you.", picture.title);
        if let Some(folder) = folder {
            text.push_str(&format!(" Work in {folder}."));
        }
        for (kind, label) in [
            ("finding", "Findings"),
            ("check", "Failing checks"),
            ("change", "Changes handed to you"),
        ] {
            let of_kind: Vec<String> = self
                .items
                .iter()
                .filter(|(_, item_kind)| item_kind == kind)
                .map(|(id, _)| match Self::what(ctx, key, id, kind) {
                    Some(what) => format!("{id} ({what})"),
                    None => id.clone(),
                })
                .collect();
            if !of_kind.is_empty() {
                text.push_str(&format!(" {label}: {}.", of_kind.join(", ")));
            }
        }
        if !self.threads.is_empty() {
            let comments: Vec<String> = self.threads.iter().map(Self::comment).collect();
            text.push_str(&format!(" Teammates' comments: {}.", comments.join("; ")));
        }
        text
    }

    /// The fix session's first words: the work, then the story's kept decisions and the session it answers to, each only
    /// when there is one.
    pub fn first_prompt(
        &self,
        ctx: &Ctx,
        key: &str,
        picture: &Picture,
        folder: Option<&str>,
    ) -> String {
        let mut text = self.work(ctx, key, picture, folder);
        let decisions = Story::of(ctx.conn, &picture.ticket).lines(ctx.conn);
        if !decisions.is_empty() {
            text.push_str("\nThe story's decisions: work by each, never against one:\n");
            text.push_str(&decisions.join("\n"));
        }
        if let Some(name) = Self::answers_to(ctx, key, picture) {
            text.push_str(&format!("\nYou answer to {name}."));
        }
        text
    }

    /// The story's session the fix session answers to: your session on the ticket, else PR Watch's plan or build session
    /// of the story, else of the ticket. None for a PR with no ticket or no such session.
    fn answers_to(ctx: &Ctx, key: &str, picture: &Picture) -> Option<String> {
        if picture.ticket.is_empty() {
            return None;
        }
        let yours =
            Owner::of(key, &picture.ticket, &picture.branch).session(ctx.conn, ctx.state_dir);
        yours.or_else(|| {
            let story = Story::of(ctx.conn, &picture.ticket).key;
            let own = picture.ticket.clone();
            [story, own]
                .iter()
                .find_map(|ticket| Record::story_of(ctx.conn, ticket).ok().flatten())
                .map(|record| record.id)
        })
    }

    /// What a session is told of comments that came after the PR merged.
    pub fn merged(key: &str, picture: &Picture) -> String {
        let comments: Vec<String> = picture.threads.iter().map(Self::comment).collect();
        format!(
            "PR Watch: {key} ({}) is MERGED. A teammate commented after the merge: {}. Ask your user first: the PR is merged, change nothing before they answer.",
            picture.title,
            comments.join("; ")
        )
    }
}

#[cfg(test)]
#[path = "tests/message.rs"]
mod tests;
