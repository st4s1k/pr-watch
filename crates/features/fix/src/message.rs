use prw_core::git::Git;
use prw_core::log;
use prw_pr::engine::Ctx;
use prw_pr::look::Reads;
use prw_pr::moves::WHAT;
use prw_pr::picture::{Picture, Thread};
use prw_store::keep;
use prw_store::story::Story;
use prw_types::failure::Failure;
use prw_types::outside::Outside;

use prw_pr::items::{ItemRow, PrItem};

use prw_sessions::owner::Owner;
use prw_sessions::record::Record;

use crate::finding::Finding;

pub(crate) const OPEN: [&str; 3] = ["open", "asked", "agreed"];

#[derive(Clone)]
pub struct OpenItem {
    pub id: String,
    pub kind: String,
    pub mark: String,
}

#[derive(Clone)]
pub struct Open {
    pub items: Vec<OpenItem>,
    pub threads: Vec<Thread>,
}

impl Open {
    pub fn read(ctx: &Ctx, key: &str, picture: &Picture) -> Result<Open, Failure> {
        let items = ItemRow::list(ctx, key)?
            .into_iter()
            .filter(|row| OPEN.contains(&row.state.as_str()))
            .map(|row| {
                let mark = PrItem::of(key, &row.item).mark(ctx.conn);
                OpenItem {
                    id: row.item,
                    kind: row.kind,
                    mark,
                }
            })
            .collect();
        Ok(Open {
            items,
            threads: Self::unanswered(&picture.threads),
        })
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty() && self.threads.is_empty()
    }

    #[must_use]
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

    pub fn only_already_there(&self, ctx: &Ctx, key: &str) -> bool {
        self.threads.is_empty() && self.items.iter().all(|item| ctx.existing(key, &item.id))
    }

    pub fn ids(&self) -> String {
        let mut ids: Vec<&str> = self.items.iter().map(|item| item.id.as_str()).collect();
        ids.extend(self.threads.iter().map(|thread| thread.id.as_str()));
        ids.sort_unstable();
        ids.join(",")
    }

    pub fn marks(&self) -> Vec<String> {
        let mut ids: Vec<String> = self.items.iter().map(|item| item.mark.clone()).collect();
        ids.extend(self.threads.iter().map(Thread::mark));
        ids
    }

    pub fn heard(&self) -> String {
        let mut ids = self.marks();
        ids.sort_unstable();
        ids.join(",")
    }

    #[must_use]
    pub fn only(mut self, ids: &[impl AsRef<str>], picture: &Picture) -> Open {
        let named = |id: &str| ids.iter().any(|named| named.as_ref() == id);
        self.items
            .retain(|item| named(&item.id) || named(&item.mark));
        self.threads.retain(|thread| {
            named(&thread.id) || named(&thread.mark()) || named(&picture.label(&thread.id))
        });
        self
    }

    pub(crate) fn unanswered(threads: &[Thread]) -> Vec<Thread> {
        threads
            .iter()
            .filter(|thread| thread.open())
            .cloned()
            .collect()
    }

    pub(crate) fn fold(text: &str) -> String {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    pub(crate) fn later(thread: &Thread) -> impl Iterator<Item = String> + '_ {
        thread
            .comments
            .iter()
            .filter(|say| say.url != thread.url)
            .map(|say| {
                format!(
                    "{} {} at {}: {}",
                    say.id,
                    Outside::wrap("PR author", None, say.who()),
                    Outside::escape_attr(&say.at),
                    Outside::wrap("PR comment", Some(say.who()), &Self::fold(&say.text))
                )
            })
    }

    pub(crate) fn author(thread: &Thread) -> &str {
        if thread.name.is_empty() {
            &thread.by
        } else {
            &thread.name
        }
    }

    pub(crate) fn comment(thread: &Thread) -> String {
        let mut line = format!(
            "{} by {} at {} on {}:{}: {}",
            Outside::escape_attr(&thread.id),
            Outside::wrap("PR author", None, Self::author(thread)),
            Outside::escape_attr(&thread.at),
            Outside::wrap("PR path", None, &thread.path),
            thread.line,
            Outside::wrap(
                "PR comment",
                Some(Self::author(thread)),
                &Self::fold(&thread.body)
            )
        );
        for later in Self::later(thread) {
            line.push_str("; then ");
            line.push_str(&later);
        }
        line
    }

    fn what(ctx: &Ctx, key: &str, id: &str, kind: &str) -> Option<String> {
        if kind == "finding" {
            return Finding::text(ctx, key, id);
        }
        keep::Keep::on(ctx.conn)
            .note_get(WHAT, &format!("{key}/{id}"))
            .ok()?
    }

    pub fn work(&self, ctx: &Ctx, key: &str, picture: &Picture, folder: Option<&str>) -> String {
        let mut text = format!(
            "PR Watch: {key} ({}) has work for you.",
            Outside::wrap("PR title", None, &picture.title)
        );
        if let Some(folder) = folder {
            text.push_str(" Work in ");
            text.push_str(folder);
            text.push('.');
        }
        for (kind, label) in [
            ("finding", "Findings"),
            ("check", "Failing checks"),
            ("change", "Changes handed to you"),
        ] {
            let of_kind: Vec<String> = self
                .items
                .iter()
                .filter(|item| item.kind == kind)
                .map(|item| match Self::what(ctx, key, &item.id, kind) {
                    Some(what) => format!(
                        "{} ({})",
                        Outside::escape_attr(&item.id),
                        Outside::wrap(kind, None, &what)
                    ),
                    None => Outside::escape_attr(&item.id),
                })
                .collect();
            if !of_kind.is_empty() {
                text.push(' ');
                text.push_str(label);
                text.push_str(": ");
                text.push_str(&of_kind.join(", "));
                text.push('.');
            }
        }
        if !self.threads.is_empty() {
            let comments: Vec<String> = self.threads.iter().map(Self::comment).collect();
            text.push_str(" Teammates' comments: ");
            text.push_str(&comments.join("; "));
            text.push('.');
        }
        text
    }

    pub fn first_prompt(
        &self,
        ctx: &Ctx,
        key: &str,
        picture: &Picture,
        folder: Option<&str>,
        git: Option<&dyn Git>,
    ) -> String {
        let mut text = self.work(ctx, key, picture, folder);
        let decisions = picture
            .ticket
            .as_ref()
            .map(|ticket| Story::of(ctx.conn, ticket).lines(ctx.conn))
            .unwrap_or_default();
        if !decisions.is_empty() {
            match picture.ticket.as_ref() {
                Some(ticket) => {
                    text.push_str("\nThe story's decisions (notes folder: ");
                    text.push_str(&ctx.state_dir.ticket_work(ticket).display().to_string());
                    text.push_str("): work by each, never against one:\n");
                }
                None => {
                    text.push_str("\nThe story's decisions: work by each, never against one:\n");
                }
            }
            text.push_str(&decisions.join("\n"));
        }
        match Self::answers_to(ctx, key, picture, git) {
            Ok(Some(name)) => {
                text.push_str("\nYou answer to ");
                text.push_str(&name);
                text.push('.');
            }
            Ok(None) => {}
            Err(why) => log::action(&format!(
                "{key}: its fix session is not told who it answers to: {}",
                why.line
            )),
        }
        text
    }

    pub(crate) fn answers_to(
        ctx: &Ctx,
        key: &str,
        picture: &Picture,
        git: Option<&dyn Git>,
    ) -> Result<Option<String>, Failure> {
        let Some(own) = picture.ticket.as_ref() else {
            return Ok(None);
        };
        let yours =
            Owner::of(key, Some(own), &picture.branch, git).session(ctx.conn, ctx.state_dir)?;
        if yours.is_some() {
            return Ok(yours);
        }
        for ticket in [&Story::of(ctx.conn, own).key, own] {
            if let Some(record) = Record::story_of(ctx.conn, ticket).map_err(Owner::unread)? {
                return Ok(Some(record.id.to_string()));
            }
        }
        Ok(None)
    }

    pub fn merged(key: &str, picture: &Picture) -> String {
        let comments: Vec<String> = picture.threads.iter().map(Self::comment).collect();
        format!(
            "PR Watch: {key} ({}) is MERGED. A teammate commented after the merge: {}. Ask your user first: the PR is merged, change nothing before they answer.",
            Outside::wrap("PR title", None, &picture.title),
            comments.join("; ")
        )
    }
}

#[cfg(test)]
#[path = "tests/message.rs"]
mod tests;
