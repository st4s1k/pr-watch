//! The ticket a private review read, and what changed in Jira since (bin/myprs/ticketchange.py is the reference). The
//! pass keeps a print of its ticket and the ticket's story at its start: a short hash of the text (summary and
//! description), one of the comments (how many, each one's id and last edit) and the count, PR Watch's own comments
//! left out. Each check compares it with Jira now; a change marks the review out of date ("ABC-123 edited") and the
//! head is no longer reviewed, so the next pass is a recheck, which reads the ticket again and takes a new print.
//! The print of the story's decisions names its story: a ticket whose story the kept read of your tickets no longer
//! names has no decisions to compare, so it marks nothing.
use std::collections::{BTreeMap, HashSet};

use prw_core::jira::Jira;
use prw_core::keep;
use prw_core::statedir::StateDir;
use prw_core::story::Story;
use prw_core::wire::Failure;
use prw_pr::engine::{Ctx, PRIVATE};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::Error;

/// The note of a PR's print of its ticket: `{keys: {key: print}}`.
const READ: &str = "ticket-read";
/// The note of what changed since (key: the PR): the card's words.
pub const CHANGED: &str = "ticket-changed";
/// The note of the head a review read, kept when only its story's decisions changed since (key: the PR).
const DECIDED_AT: &str = "ticket-decided-at";
const FIELDS: [&str; 5] = ["summary", "description", "comment", "parent", "issuetype"];
const CHUNK: usize = 100;
/// Jira's answer to a search naming a key that is gone or not yours to see.
const GONE: u16 = 400;

/// The decisions a review read: their story and their print.
pub struct Decided {
    story: String,
    print: String,
}

impl Decided {
    /// The head the review of `key` read, when only its story's decisions changed since: the next pass is a recheck
    /// from that head, and the criteria it made stay.
    pub fn at(conn: &prw_core::store::Connection, key: &str) -> Option<String> {
        keep::Keep::on(conn)
            .note_get(DECIDED_AT, key)
            .ok()
            .flatten()
    }

    /// Mark the review of `key` for a change of these decisions' story, keeping the head it read.
    fn mark(&self, ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        if let Some(head) = keep::Keep::on(ctx.conn).note_get(PRIVATE, key)? {
            keep::Keep::on(ctx.conn).note_put(DECIDED_AT, key, &head)?;
        }
        TicketPrint::mark(ctx, key, &format!("{}'s decisions changed", self.story))
    }

    /// From a review's note; none for a note of an older build, which names no story and marks no decision change.
    fn kept(note: &Value) -> Option<Self> {
        Some(Decided {
            story: note["story"].as_str()?.into(),
            print: note["decisions"].as_str()?.into(),
        })
    }

    /// The decisions of the same story are others now. A ticket whose story is another now (the kept read of your
    /// tickets lost it, or the subtask moved) has nothing to compare.
    fn changed(&self, conn: &prw_core::store::Connection, now: &Story) -> bool {
        self.story == now.key && self.print != TicketPrint::decisions_print(conn, now)
    }
}

/// What the review of `key` read, as its note holds it: the Jira prints and the decisions.
type Read = (BTreeMap<String, Value>, Option<Decided>);

/// The prints of the tickets a private review read, and what changed in them.
pub struct TicketPrint;

impl TicketPrint {
    pub(crate) fn short_hash(value: &Value) -> String {
        let sum = Sha256::digest(value.to_string().as_bytes());
        sum.iter()
            .take(6)
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    /// The opening of a comment says "Status" (Jira's rich text, or a plain text's first line).
    fn is_status(body: &Value) -> bool {
        if let Some(text) = body.as_str() {
            return text.trim().to_lowercase().starts_with("status");
        }
        let first = &body["content"][0];
        let words: String = first["content"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|one| one["text"].as_str())
            .collect();
        first["type"] == "heading" && words.trim().eq_ignore_ascii_case("status")
    }

    /// A comment PR Watch's sessions wrote: a recorded id, or the story's status comment of your account.
    fn is_own(comment: &Value, me: &str, own: &HashSet<String>) -> bool {
        let mine = !me.is_empty()
            && comment["author"]["accountId"].as_str() == Some(me)
            && Self::is_status(&comment["body"]);
        mine || comment["id"].as_str().is_some_and(|id| own.contains(id))
    }

    /// One issue's print from its fields.
    fn print_of(fields: &Value, me: &str, own: &HashSet<String>) -> Value {
        let listed = fields["comment"]["comments"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let kept: Vec<Value> = listed
            .iter()
            .filter(|one| !Self::is_own(one, me, own))
            .map(|one| json!([one["id"], one["updated"]]))
            .collect();
        let total = fields["comment"]["total"]
            .as_i64()
            .unwrap_or(listed.len() as i64);
        let count = total - (listed.len() - kept.len()) as i64;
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

    /// The ids PR Watch's sessions recorded as their own comments (`<KEY> <id>`).
    fn own_ids(ctx: &Ctx) -> HashSet<String> {
        keep::Keep::on(ctx.conn)
            .notes(prw_jira::OWN)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(key, _)| key.split(' ').next_back().map(String::from))
            .collect()
    }

    /// `{key: print}` of the issues Jira finds of `keys`, one search per CHUNK keys; a search Jira refuses for a key gone or
    /// hidden asks key by key and leaves that key out. Any other failure is the whole read's.
    fn prints(
        jira: &Jira,
        keys: &[String],
        me: &str,
        own: &HashSet<String>,
    ) -> Result<BTreeMap<String, Value>, Error> {
        let mut found = BTreeMap::new();
        for part in keys.chunks(CHUNK) {
            let body = json!({"jql": format!("key in ({})", part.join(", ")), "fields": FIELDS, "maxResults": 100});
            match jira.search(&body) {
                Ok(page) => {
                    for issue in page["issues"].as_array().into_iter().flatten() {
                        if let Some(key) = issue["key"].as_str() {
                            found.insert(key.into(), Self::print_of(&issue["fields"], me, own));
                        }
                    }
                }
                Err(fail) if fail.status() == Some(GONE) && part.len() > 1 => {
                    for key in part {
                        found.extend(Self::prints(jira, std::slice::from_ref(key), me, own)?);
                    }
                }
                Err(fail) if fail.status() == Some(GONE) => {}
                Err(fail) => return Err(Error::Jira(fail)),
            }
        }
        Ok(found)
    }

    fn jira_for(state_dir: &StateDir) -> Option<(Jira, String)> {
        let jira = Jira::open(state_dir).ok()?;
        let me = jira
            .get("/rest/api/3/myself")
            .ok()
            .and_then(|body| body["accountId"].as_str().map(String::from))
            .unwrap_or_default();
        Some((jira, me))
    }

    /// The prints of `ticket` and of its story when it is a subtask; none with no Jira login or a Jira that fails.
    fn read_tickets(ctx: &Ctx, state_dir: &StateDir, ticket: &str) -> BTreeMap<String, Value> {
        let Some((jira, me)) = Self::jira_for(state_dir) else {
            return BTreeMap::new();
        };
        let own = Self::own_ids(ctx);
        let Ok(mut found) = Self::prints(&jira, &[ticket.into()], &me, &own) else {
            return BTreeMap::new();
        };
        if let Some(story) = found
            .get(ticket)
            .and_then(|one| one["parent"].as_str().map(String::from))
        {
            if let Ok(more) = Self::prints(&jira, &[story], &me, &own) {
                found.extend(more);
            }
        }
        found
    }

    /// A short hash of the story's decisions the review reads, "" with none: a new one makes the review out of date.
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

    /// The print of `ticket` and of its story when it is a subtask, with that of the story's decisions, kept as what this
    /// review read. A review with no ticket keeps none, nor one whose Jira cannot be read and that has no decision (and the
    /// mark of an earlier change goes either way).
    pub fn take(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        key: &str,
        ticket: &str,
    ) -> Result<(), Failure> {
        keep::Keep::on(ctx.conn).note_del(CHANGED, key)?;
        keep::Keep::on(ctx.conn).note_del(DECIDED_AT, key)?;
        keep::Keep::on(ctx.conn).note_del(READ, key)?;
        if ticket.is_empty() {
            return Ok(());
        }
        let found = Self::read_tickets(ctx, state_dir, ticket);
        let story = Story::of(ctx.conn, ticket);
        let decisions = Self::decisions_print(ctx.conn, &story);
        if found.is_empty() && decisions.is_empty() {
            return Ok(());
        }
        let read = json!({"keys": found, "decisions": decisions, "story": story.key});
        keep::Keep::on(ctx.conn).note_put(READ, key, &read.to_string())
    }

    /// What changed in `now` since the prints `read` were taken, per key ("ABC-123 edited, ABC-100 new comment"), or "".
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

    /// The words of the change that marks the review of `key`, if any.
    pub fn marked(conn: &prw_core::store::Connection, key: &str) -> Option<String> {
        keep::Keep::on(conn).note_get(CHANGED, key).ok().flatten()
    }

    /// Mark the review of `key` out of date for `said`: its head is no longer reviewed.
    fn mark(ctx: &mut Ctx, key: &str, said: &str) -> Result<(), Failure> {
        keep::Keep::on(ctx.conn).note_put(CHANGED, key, said)?;
        keep::Keep::on(ctx.conn).note_del(PRIVATE, key)?;
        prw_core::log::action(&format!("{key}: private review out of date ({said})"));
        Ok(())
    }
    /// Each check: a reviewed own PR whose ticket or story decisions changed since its pass read them is marked, and its
    /// head is no longer reviewed. One Jira read for all of the tickets; a Jira that fails marks no ticket change.
    pub fn watch(ctx: &mut Ctx, state_dir: &StateDir) -> Result<(), Failure> {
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
        let Some((jira, me)) = Self::jira_for(state_dir) else {
            return Ok(());
        };
        let mut keys: Vec<String> = by_jira
            .iter()
            .flat_map(|(_, read)| read.keys().cloned())
            .collect();
        keys.sort();
        keys.dedup();
        let Ok(now) = Self::prints(&jira, &keys, &me, &Self::own_ids(ctx)) else {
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
