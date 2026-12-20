use std::collections::{BTreeMap, HashMap};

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

use crate::rules::ticketprint::TicketPrintRule;
use crate::Error;

const READ: &str = "ticket-read";
pub const CHANGED: &str = crate::rules::ticketprint::CHANGED;
const DECIDED_AT: &str = "ticket-decided-at";
const STAGED: &str = "ticket-staged";
const UPDATED: &str = "ticket-print-updated";
const NOTHING: &str = "null";

pub struct Decided {
    story: String,
    print: String,
}

impl Decided {
    pub fn at(conn: &prw_store::store::Db, key: &str) -> Option<String> {
        keep::Keep::on(conn)
            .note_get(DECIDED_AT, key)
            .ok()
            .flatten()
    }

    fn mark(&self, ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        if let Some(head) = PrivateHead::get(ctx.conn, key)? {
            keep::Keep::on(ctx.conn).note_put(DECIDED_AT, key, &head)?;
        }
        TicketPrint::mark(ctx, key, &format!("{}'s decisions changed", self.story))
    }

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

type Read = (BTreeMap<String, Value>, Option<Decided>);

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
        match notes.note_get(STAGED, key)?.as_deref() {
            None => return Ok(()),
            Some(NOTHING) => notes.note_del(READ, key)?,
            Some(staged) => notes.note_put(READ, key, staged)?,
        }
        for kind in [CHANGED, DECIDED_AT, STAGED] {
            notes.note_del(kind, key)?;
        }
        Ok(())
    }

    fn changes(read: &BTreeMap<String, Value>, now: &BTreeMap<String, Value>) -> String {
        TicketPrintRule::changes(read, now)
    }

    pub fn marked(conn: &prw_store::store::Db, key: &str) -> Option<String> {
        keep::Keep::on(conn).note_get(CHANGED, key).ok().flatten()
    }

    fn mark(ctx: &mut Ctx, key: &str, said: &str) -> Result<(), Failure> {
        let decision = TicketPrintRule::mark_decision(key, said, false);
        Shell {
            reg: ctx.reg,
            now: ctx.now,
        }
        .apply_changes(ctx.conn, &decision.changes)
        .map_err(ShellError::into_failure)?;
        prw_core::log::action(&format!("{key}: private review out of date ({said})"));
        Ok(())
    }

    pub fn watch(&self, ctx: &mut Ctx) -> Result<(), Failure> {
        let _part = tracing::info_span!(
            target: "spans",
            "check.part",
            step = "act",
            part = "ticket_print"
        )
        .entered();
        let mut due: Vec<(String, Read)> = Vec::new();
        for (key, text) in keep::Keep::on(ctx.conn).notes(READ)? {
            let reviewed = PrivateHead::get(ctx.conn, &key)?;
            let picture = ctx.picture(&key);
            let current = picture.is_ok_and(|p| {
                !p.head_str().is_empty() && reviewed.as_deref() == Some(p.head_str())
            });
            let one = serde_json::from_str::<Value>(&text).ok();
            let read = one.as_ref().and_then(|one| {
                serde_json::from_value::<BTreeMap<String, Value>>(one["keys"].clone()).ok()
            });
            let decisions = one.as_ref().and_then(Decided::kept);
            match read {
                Some(read) if current && Self::marked(ctx.conn, &key).is_none() => {
                    due.push((key, (read, decisions)));
                }
                _ => {}
            }
        }
        let mut by_jira: Vec<(String, BTreeMap<String, Value>)> = Vec::new();
        for (key, (read, decisions)) in due {
            let Some(ticket) = ctx.picture(&key).ok().and_then(|p| p.ticket) else {
                by_jira.push((key, read));
                continue;
            };
            let story = Story::of(ctx.conn, &ticket);
            match decisions.filter(|was| was.changed(ctx.conn, &story)) {
                Some(was) => was.mark(ctx, &key)?,
                None => by_jira.push((key, read)),
            }
        }
        if by_jira.is_empty() {
            return Ok(());
        }
        let mut keys: Vec<TicketKey> = by_jira
            .iter()
            .flat_map(|(_, read)| read.keys())
            .filter_map(|key| key.parse().ok())
            .collect();
        keys.sort();
        keys.dedup();
        let updated_map = self.updated.and_then(RoundUpdated::get);
        let kept: HashMap<String, String> = if updated_map.is_some() {
            keys.iter()
                .filter_map(|key| {
                    let stamp = keep::Keep::on(ctx.conn)
                        .note_get(UPDATED, key.as_str())
                        .ok()
                        .flatten()?;
                    Some((key.to_string(), stamp))
                })
                .collect()
        } else {
            HashMap::new()
        };
        let (keys, to_record) = TicketPrintRule::keys_to_read(&keys, updated_map, &kept);
        if keys.is_empty() {
            return Ok(());
        }
        let Some((board, me)) = self.board_for() else {
            return Ok(());
        };
        let Ok(now) = Self::prints(board, &keys, &OwnComments::of(ctx.conn, &me)) else {
            return Ok(());
        };
        for (key, stamp) in to_record {
            keep::Keep::on(ctx.conn).note_put(UPDATED, key.as_str(), &stamp)?;
        }
        for (key, read) in by_jira {
            let said = Self::changes(&read, &now);
            if !said.is_empty() {
                Self::mark(ctx, &key, &said)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/ticketprint.rs"]
mod tests;
