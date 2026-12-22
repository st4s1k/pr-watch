use std::collections::BTreeMap;

use prw_core::jira::ticket::Ticket;
use prw_core::ticketboard::{RoundMe, RoundUpdated, TicketBoard, TicketScope};
use prw_jira::OwnComments;
use prw_pr::engine::{Ctx, PrivateHead};
use prw_store::keep;
use prw_store::shell::{Shell, ShellError};
use prw_store::story::Story;
use prw_types::failure::Failure;
use prw_types::TicketKey;
use serde_json::{json, Value};

use crate::rules::ticketprint::{ComparedStamp, DuePr, TicketPrintRule};
use crate::ticketmark::{TicketMark, Why};
use crate::Error;

const READ: &str = "ticket-read";
const STAGED: &str = "ticket-staged";
const UPDATED: &str = "ticket-print-updated";
const NOTHING: &str = "null";

struct Decided {
    story: String,
    print: String,
}

impl Decided {
    fn kept(note: &Value) -> Option<Self> {
        Some(Decided {
            story: note["story"].as_str()?.into(),
            print: note["decisions"].as_str()?.into(),
        })
    }

    fn changed(&self, conn: &prw_store::store::Db, now: &Story) -> bool {
        self.story == now.key.as_str() && self.print != TicketPrint::decisions_print(conn, now)
    }
}

struct Watched {
    pr: DuePr,
    reviewed: String,
    decided: Option<Decided>,
}

impl Watched {
    fn mark(&self, ctx: &mut Ctx, said: &str, why: Why) -> Result<(), Failure> {
        let key = &self.pr.key;
        Shell {
            reg: ctx.reg,
            now: ctx.now,
        }
        .apply_changes(ctx.conn, &TicketMark::put(key, said, why, &self.reviewed))
        .map_err(ShellError::into_failure)?;
        prw_core::log::action(&format!("{key}: private review out of date ({said})"));
        Ok(())
    }
}

pub struct TicketPrint<'a> {
    board: Option<&'a dyn TicketBoard>,
    me: Option<&'a RoundMe>,
    updated: Option<&'a RoundUpdated>,
}

impl<'a> TicketPrint<'a> {
    pub fn of(board: Option<&'a dyn TicketBoard>) -> Self {
        Self {
            board,
            me: None,
            updated: None,
        }
    }

    #[must_use]
    pub fn with_me(mut self, me: Option<&'a RoundMe>) -> Self {
        self.me = me;
        self
    }

    #[must_use]
    pub fn with_updated(mut self, updated: Option<&'a RoundUpdated>) -> Self {
        self.updated = updated;
        self
    }

    pub(crate) fn short_hash(value: &Value) -> String {
        TicketPrintRule::short_hash(value)
    }

    fn print_of(ticket: &Ticket, own: &OwnComments) -> Value {
        let kept: Vec<Value> = ticket
            .comments
            .iter()
            .filter(|one| !own.is_own(one))
            .map(|one| json!([one.id, one.updated]))
            .collect();
        let total = ticket
            .comment_total
            .unwrap_or(i64::try_from(ticket.comments.len()).unwrap_or(i64::MAX));
        let count = total - i64::try_from(ticket.comments.len() - kept.len()).unwrap_or(i64::MAX);
        let parent = if ticket.issue_type.subtask {
            json!(ticket.parent.as_ref().map(|one| one.key.as_str()))
        } else {
            Value::Null
        };
        json!({
            "text": Self::short_hash(&json!([ticket.summary, ticket.description])),
            "comments": Self::short_hash(&json!([count, kept])),
            "count": count,
            "parent": parent,
        })
    }

    fn prints(
        board: &dyn TicketBoard,
        keys: &[TicketKey],
        own: &OwnComments,
    ) -> Result<BTreeMap<String, Value>, Error> {
        let mut found = BTreeMap::new();
        for item in board.read_tickets(keys, TicketScope::Print) {
            match item.result {
                Ok(Some(ticket)) => {
                    found.insert(ticket.key.to_string(), Self::print_of(&ticket, own));
                }
                Ok(None) => {}
                Err(fail) if matches!(fail.status(), Some(400 | 403 | 404)) => {}
                Err(fail) => return Err(Error::Jira(fail)),
            }
        }
        Ok(found)
    }

    fn board_for(&self) -> Option<(&'a dyn TicketBoard, String)> {
        let board = self.board?;
        let fetched = match self.me {
            Some(me) => me.get(board),
            None => board.me(),
        };
        let me = fetched
            .ok()
            .and_then(|me| me.account_id)
            .map(|id| id.to_string())
            .unwrap_or_default();
        Some((board, me))
    }

    fn read_tickets(&self, ctx: &Ctx, ticket: &str) -> BTreeMap<String, Value> {
        let Some((board, me)) = self.board_for() else {
            return BTreeMap::new();
        };
        let own = OwnComments::of(ctx.conn, &me);
        let Ok(ticket_key) = ticket.parse::<TicketKey>() else {
            return BTreeMap::new();
        };
        let Ok(mut found) = Self::prints(board, &[ticket_key], &own) else {
            return BTreeMap::new();
        };
        if let Some(story) = found
            .get(ticket)
            .and_then(|one| one["parent"].as_str())
            .and_then(|one| one.parse::<TicketKey>().ok())
        {
            if let Ok(more) = Self::prints(board, &[story], &own) {
                found.extend(more);
            }
        }
        found
    }

    fn decisions_print(conn: &prw_store::store::Db, story: &Story) -> String {
        let found: Vec<Value> = story
            .standing(conn)
            .iter()
            .map(|one| json!([one["id"], one["link"], one["text"]]))
            .collect();
        if found.is_empty() {
            String::new()
        } else {
            Self::short_hash(&Value::Array(found))
        }
    }

    pub fn take(&self, ctx: &mut Ctx, key: &str, ticket: &str, short: bool) -> Result<(), Failure> {
        if short {
            return keep::Keep::on(ctx.conn).note_del(STAGED, key);
        }
        let staged = self.read_of(ctx, ticket).unwrap_or_else(|| NOTHING.into());
        keep::Keep::on(ctx.conn).note_put(STAGED, key, &staged)
    }

    fn read_of(&self, ctx: &Ctx, ticket: &str) -> Option<String> {
        let parsed = ticket.parse::<TicketKey>().ok()?;
        let found = self.read_tickets(ctx, ticket);
        let story = Story::of(ctx.conn, &parsed);
        let decisions = Self::decisions_print(ctx.conn, &story);
        if found.is_empty() && decisions.is_empty() {
            return None;
        }
        Some(json!({"keys": found, "decisions": decisions, "story": story.key}).to_string())
    }

    pub fn finish(ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        let notes = keep::Keep::on(ctx.conn);
        let Some(staged) = notes.note_get(STAGED, key)? else {
            return Ok(());
        };
        notes.note_del_under(UPDATED, &Self::stamp_key(key, ""))?;
        if staged == NOTHING {
            notes.note_del(READ, key)?;
        } else {
            notes.note_put(READ, key, &staged)?;
        }
        notes.note_del(STAGED, key)?;
        TicketMark::forget(ctx.conn, key)
    }

    fn changes(read: &BTreeMap<String, Value>, now: &BTreeMap<String, Value>) -> String {
        TicketPrintRule::changes(read, now)
    }

    fn stamp_key(pr: &str, ticket: &str) -> String {
        format!("{pr}/{ticket}")
    }

    fn due_pr(
        conn: &prw_store::store::Db,
        key: String,
        read: BTreeMap<String, Value>,
    ) -> Result<DuePr, Failure> {
        let mut pr = DuePr {
            key,
            read,
            compared: BTreeMap::new(),
        };
        for ticket in pr.tickets().collect::<Vec<_>>() {
            let stamp_key = Self::stamp_key(&pr.key, ticket.as_str());
            if let Some(stamp) = keep::Keep::on(conn).note_get(UPDATED, &stamp_key)? {
                pr.compared.insert(ticket, stamp);
            }
        }
        Ok(pr)
    }

    pub fn watch(&self, ctx: &mut Ctx) -> Result<(), Failure> {
        let _part = tracing::info_span!(
            target: "spans",
            "check.part",
            step = "act",
            part = "ticket_print"
        )
        .entered();
        let mut due: Vec<Watched> = Vec::new();
        for (key, text) in keep::Keep::on(ctx.conn).notes(READ)? {
            let Some(reviewed) = PrivateHead::get(ctx.conn, &key)? else {
                continue;
            };
            let current = ctx
                .picture(&key)
                .is_ok_and(|p| !p.head_str().is_empty() && reviewed == p.head_str());
            let one = serde_json::from_str::<Value>(&text).ok();
            let read = one.as_ref().and_then(|one| {
                serde_json::from_value::<BTreeMap<String, Value>>(one["keys"].clone()).ok()
            });
            let decided = one.as_ref().and_then(Decided::kept);
            match read {
                Some(read) if current && !TicketMark::stands(ctx.conn, &key)? => {
                    due.push(Watched {
                        pr: Self::due_pr(ctx.conn, key, read)?,
                        reviewed,
                        decided,
                    });
                }
                _ => {}
            }
        }
        let mut by_jira: Vec<Watched> = Vec::new();
        for one in due {
            let ticket = ctx.picture(&one.pr.key).ok().and_then(|p| p.ticket);
            let story = ticket.map(|ticket| Story::of(ctx.conn, &ticket));
            let decided = one
                .decided
                .as_ref()
                .filter(|was| story.is_some_and(|now| was.changed(ctx.conn, &now)));
            match decided {
                Some(was) => {
                    let said = format!("{}'s decisions changed", was.story);
                    one.mark(ctx, &said, Why::Decided)?;
                }
                None => by_jira.push(one),
            }
        }
        let to_read = TicketPrintRule::tickets_to_read(
            by_jira.iter().map(|one| &one.pr),
            self.updated.and_then(RoundUpdated::get),
        );
        if to_read.tickets.is_empty() {
            return Ok(());
        }
        let Some((board, me)) = self.board_for() else {
            return Ok(());
        };
        let tickets: Vec<TicketKey> = to_read.tickets.into_iter().collect();
        let Ok(now) = Self::prints(board, &tickets, &OwnComments::of(ctx.conn, &me)) else {
            return Ok(());
        };
        for one in &by_jira {
            let said = Self::changes(&one.pr.read, &now);
            if !said.is_empty() {
                one.mark(ctx, &said, Why::Edited)?;
            }
        }
        for ComparedStamp { pr, ticket, stamp } in to_read.stamps {
            let stamp_key = Self::stamp_key(&pr, ticket.as_str());
            keep::Keep::on(ctx.conn).note_put(UPDATED, &stamp_key, &stamp)?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/ticketprint.rs"]
mod tests;
