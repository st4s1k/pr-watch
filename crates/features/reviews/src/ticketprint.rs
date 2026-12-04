use std::collections::BTreeMap;
use std::fmt::Write as _;

use prw_core::jirarest::JiraRest;
use prw_core::keep;
use prw_core::story::Story;
use prw_core::wire::Failure;
use prw_jira::OwnComments;
use prw_pr::engine::{Ctx, PRIVATE};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::Error;

const READ: &str = "ticket-read";
pub const CHANGED: &str = "ticket-changed";
const DECIDED_AT: &str = "ticket-decided-at";
const FIELDS: [&str; 5] = ["summary", "description", "comment", "parent", "issuetype"];
const CHUNK: usize = 100;
const GONE: u16 = 400;

pub struct Decided {
    story: String,
    print: String,
}

impl Decided {
    pub fn at(conn: &prw_core::store::Connection, key: &str) -> Option<String> {
        keep::Keep::on(conn)
            .note_get(DECIDED_AT, key)
            .ok()
            .flatten()
    }

    fn mark(&self, ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        if let Some(head) = keep::Keep::on(ctx.conn).note_get(PRIVATE, key)? {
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

    fn changed(&self, conn: &prw_core::store::Connection, now: &Story) -> bool {
        self.story == now.key && self.print != TicketPrint::decisions_print(conn, now)
    }
}

type Read = (BTreeMap<String, Value>, Option<Decided>);

pub struct TicketPrint<'a> {
    jira: Option<&'a dyn JiraRest>,
}

impl<'a> TicketPrint<'a> {
    pub fn of(jira: Option<&'a dyn JiraRest>) -> Self {
        Self { jira }
    }

    pub(crate) fn short_hash(value: &Value) -> String {
        let sum = Sha256::digest(value.to_string().as_bytes());
        sum.iter().take(6).fold(String::new(), |mut out, byte| {
            let _ = write!(out, "{byte:02x}");
            out
        })
    }

    fn print_of(fields: &Value, own: &OwnComments) -> Value {
        let listed = fields["comment"]["comments"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let kept: Vec<Value> = listed
            .iter()
            .filter(|one| !own.is_own(one))
            .map(|one| json!([one["id"], one["updated"]]))
            .collect();
        let total = fields["comment"]["total"]
            .as_i64()
            .unwrap_or(i64::try_from(listed.len()).unwrap_or(i64::MAX));
        let count = total - i64::try_from(listed.len() - kept.len()).unwrap_or(i64::MAX);
        let parent = if fields["issuetype"]["subtask"] == true {
            fields["parent"]["key"].clone()
        } else {
            Value::Null
        };
        json!({
            "text": Self::short_hash(&json!([fields["summary"].as_str().unwrap_or(""), fields["description"]])),
            "comments": Self::short_hash(&json!([count, kept])), "count": count, "parent": parent,
        })
    }

    fn prints(
        jira: &dyn JiraRest,
        keys: &[String],
        own: &OwnComments,
    ) -> Result<BTreeMap<String, Value>, Error> {
        let mut found = BTreeMap::new();
        for part in keys.chunks(CHUNK) {
            let body = json!({"jql": format!("key in ({})", part.join(", ")), "fields": FIELDS, "maxResults": 100});
            match jira.search(&body) {
                Ok(page) => {
                    for issue in page["issues"].as_array().into_iter().flatten() {
                        if let Some(key) = issue["key"].as_str() {
                            found.insert(key.into(), Self::print_of(&issue["fields"], own));
                        }
                    }
                }
                Err(fail) if fail.status() == Some(GONE) && part.len() > 1 => {
                    for key in part {
                        found.extend(Self::prints(jira, std::slice::from_ref(key), own)?);
                    }
                }
                Err(fail) if fail.status() == Some(GONE) => {}
                Err(fail) => return Err(Error::Jira(fail)),
            }
        }
        Ok(found)
    }

    fn jira_for(&self) -> Option<(&'a dyn JiraRest, String)> {
        let jira = self.jira?;
        let me = jira
            .get("/rest/api/3/myself")
            .ok()
            .and_then(|body| body["accountId"].as_str().map(String::from))
            .unwrap_or_default();
        Some((jira, me))
    }

    fn read_tickets(&self, ctx: &Ctx, ticket: &str) -> BTreeMap<String, Value> {
        let Some((jira, me)) = self.jira_for() else {
            return BTreeMap::new();
        };
        let own = OwnComments::of(ctx.conn, &me);
        let Ok(mut found) = Self::prints(jira, &[ticket.into()], &own) else {
            return BTreeMap::new();
        };
        if let Some(story) = found
            .get(ticket)
            .and_then(|one| one["parent"].as_str().map(String::from))
        {
            if let Ok(more) = Self::prints(jira, &[story], &own) {
                found.extend(more);
            }
        }
        found
    }

    fn decisions_print(conn: &prw_core::store::Connection, story: &Story) -> String {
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

    pub fn take(&self, ctx: &mut Ctx, key: &str, ticket: &str) -> Result<(), Failure> {
        keep::Keep::on(ctx.conn).note_del(CHANGED, key)?;
        keep::Keep::on(ctx.conn).note_del(DECIDED_AT, key)?;
        keep::Keep::on(ctx.conn).note_del(READ, key)?;
        if ticket.is_empty() {
            return Ok(());
        }
        let found = self.read_tickets(ctx, ticket);
        let story = Story::of(ctx.conn, ticket);
        let decisions = Self::decisions_print(ctx.conn, &story);
        if found.is_empty() && decisions.is_empty() {
            return Ok(());
        }
        let read = json!({"keys": found, "decisions": decisions, "story": story.key});
        keep::Keep::on(ctx.conn).note_put(READ, key, &read.to_string())
    }

    fn changes(read: &BTreeMap<String, Value>, now: &BTreeMap<String, Value>) -> String {
        let mut said = Vec::new();
        for (key, was) in read {
            let Some(found) = now.get(key) else { continue };
            if found["text"] != was["text"] {
                said.push(format!("{key} edited"));
            } else if found["count"].as_i64() > was["count"].as_i64() {
                said.push(format!("{key} new comment"));
            } else if found["comments"] != was["comments"] {
                said.push(format!("{key} comment changed"));
            }
        }
        said.join(", ")
    }

    pub fn marked(conn: &prw_core::store::Connection, key: &str) -> Option<String> {
        keep::Keep::on(conn).note_get(CHANGED, key).ok().flatten()
    }

    fn mark(ctx: &mut Ctx, key: &str, said: &str) -> Result<(), Failure> {
        keep::Keep::on(ctx.conn).note_put(CHANGED, key, said)?;
        keep::Keep::on(ctx.conn).note_del(PRIVATE, key)?;
        prw_core::log::action(&format!("{key}: private review out of date ({said})"));
        Ok(())
    }

    pub fn watch(&self, ctx: &mut Ctx) -> Result<(), Failure> {
        let mut due: Vec<(String, Read)> = Vec::new();
        for (key, text) in keep::Keep::on(ctx.conn).notes(READ)? {
            let reviewed = keep::Keep::on(ctx.conn).note_get(PRIVATE, &key)?;
            let picture = ctx.picture(&key);
            let current = picture
                .is_ok_and(|p| !p.head.is_empty() && reviewed.as_deref() == Some(p.head.as_str()));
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
            let ticket = ctx.picture(&key).map(|p| p.ticket).unwrap_or_default();
            let story = Story::of(ctx.conn, &ticket);
            match decisions.filter(|was| was.changed(ctx.conn, &story)) {
                Some(was) => was.mark(ctx, &key)?,
                None => by_jira.push((key, read)),
            }
        }
        if by_jira.is_empty() {
            return Ok(());
        }
        let Some((jira, me)) = self.jira_for() else {
            return Ok(());
        };
        let mut keys: Vec<String> = by_jira
            .iter()
            .flat_map(|(_, read)| read.keys().cloned())
            .collect();
        keys.sort();
        keys.dedup();
        let Ok(now) = Self::prints(jira, &keys, &OwnComments::of(ctx.conn, &me)) else {
            return Ok(());
        };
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
