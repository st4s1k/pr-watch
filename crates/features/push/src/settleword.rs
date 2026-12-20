use prw_sessions::sender::{Sender, Sent};
use std::collections::BTreeMap;

use prw_core::log;
use prw_core::session::Kind;
use prw_pr::lane::CtxLane;
use prw_pr::picture::Picture;
use prw_sessions::record::Record;
use prw_sessions::tell::Tell;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;

use crate::error::Error;
use crate::nopush::NoPush;
use crate::parts::PushParts;

const SETTLE: &str = "resolve the threads that are fixed with `ticket-workflow resolve`, and keep open, with a reply saying why, the ones you disagree with or that wait on something";

const TOLD: &str = "settle-told";
const HELD: &str = "settle-held";

pub trait Hears {
    fn tell(&self, session: &Record, text: &str) -> Result<Sent, Error>;
    fn reopen(&self, session: &Record, text: &str) -> Result<(), Error>;
}

pub struct SessionsHear<'a> {
    pub(crate) state_dir: &'a StateDir,
    pub(crate) parts: PushParts<'a>,
}

impl Hears for SessionsHear<'_> {
    fn tell(&self, session: &Record, text: &str) -> Result<Sent, Error> {
        Sender::new(self.state_dir, self.parts.sessions)
            .send(session, text)
            .map_err(Error::from)
    }

    fn reopen(&self, session: &Record, text: &str) -> Result<(), Error> {
        session.go_on(
            self.state_dir,
            self.parts.sessions,
            self.parts.programs,
            Ok(self.parts.git),
            text,
        )?;
        Ok(())
    }
}

struct Claimed {
    thread: String,
    before: Option<String>,
}

pub struct SettleWord<'a> {
    pub hears: &'a dyn Hears,
}

impl SettleWord<'_> {
    #[cfg(test)]
    pub fn after_push(&self, conn: &Db, key: &str, head: &str, ids: &[String]) {
        let Ok(named) = key.parse::<PrKey>() else {
            return;
        };
        if let Err(why) = self.say(conn, &named, head, ids) {
            log::action(&format!("{key}: no session was told of the push: {why}"));
        }
    }

    pub fn after_push_in(&self, lane: &impl CtxLane, key: &str, head: &str, ids: &[String]) {
        let Ok(named) = key.parse::<PrKey>() else {
            return;
        };
        if let Err(why) = self.say_in(lane, &named, head, ids) {
            log::action(&format!("{key}: no session was told of the push: {why}"));
        }
    }

    fn say_in(
        &self,
        lane: &impl CtxLane,
        named: &PrKey,
        head: &str,
        ids: &[String],
    ) -> Result<(), Error> {
        enum DeliveryTarget {
            Tell(Record),
            Reopen(Record),
        }
        let key_s = named.to_string();
        let prepared = lane
            .write(move |ctx| {
                let holder = Tell::holder(ctx.conn, &key_s);
                let fallback = if holder.is_none() {
                    Record::last_of_pr(ctx.conn, &key_s, Kind::Fix)?
                } else {
                    None
                };
                let claimed = Self::claim(ctx.conn, &key_s)?;
                if holder.is_none() && claimed.is_empty() {
                    return Ok::<_, Error>(None);
                }
                let target = match (holder, fallback) {
                    (Some(session), _) => DeliveryTarget::Tell(session),
                    (None, Some(session)) => DeliveryTarget::Reopen(session),
                    (None, None) => {
                        Self::unclaim(ctx.conn, &key_s, &claimed)?;
                        return Err(Error::Refused("it has no fix session".into()));
                    }
                };
                let pending = Self::pending(ctx.conn, &key_s);
                Ok(Some((target, claimed, pending)))
            })
            .map_err(|why| Error::Stored(why.line))??;
        let Some((target, claimed, pending)) = prepared else {
            return Ok(());
        };
        let open: Vec<&str> = claimed.iter().map(|one| one.thread.as_str()).collect();
        let text = Self::text(named, head, ids, &open, &pending);
        let held = format!("{head}\n{}", ids.join(","));
        let said = match target {
            DeliveryTarget::Tell(session) => self.hears.tell(&session, &text),
            DeliveryTarget::Reopen(session) => {
                self.hears.reopen(&session, &text).map(|()| Sent::Typed)
            }
        };
        let (typed, not_now, err) = match said {
            Ok(Sent::Typed) => (true, false, None),
            Ok(Sent::NotNow(_)) => (false, true, None),
            Err(why) => (false, false, Some(why)),
        };
        let (key_s, held_s) = (named.to_string(), held);
        lane.write(move |ctx| {
            if !typed {
                Self::unclaim(ctx.conn, &key_s, &claimed)?;
            }
            let notes = keep::Keep::on(ctx.conn);
            if typed {
                notes.note_del(HELD, &key_s)?;
            } else if not_now {
                notes.note_put(HELD, &key_s, &held_s)?;
            }
            Ok::<_, Error>(())
        })
        .map_err(|why| Error::Stored(why.line))??;
        if let Some(why) = err {
            return Err(why);
        }
        Ok(())
    }

    pub fn after_replies(&self, conn: &Db, key: &str) {
        let Ok(named) = key.parse::<PrKey>() else {
            return;
        };
        if let Err(why) = self.say_late(conn, &named) {
            log::action(&format!("{key}: no session was told of the replies: {why}"));
        }
    }

    fn say(&self, conn: &Db, named: &PrKey, head: &str, ids: &[String]) -> Result<(), Error> {
        let key = named.to_string();
        let holder = Tell::holder(conn, &key);
        let claimed = Self::claim(conn, &key)?;
        if holder.is_none() && claimed.is_empty() {
            return Ok(());
        }
        let open: Vec<&str> = claimed.iter().map(|one| one.thread.as_str()).collect();
        let pending = Self::pending(conn, &key);
        let text = Self::text(named, head, ids, &open, &pending);
        let held = format!("{head}\n{}", ids.join(","));
        self.deliver_or_hold(conn, &key, holder, &claimed, &text, &held)
    }

    fn say_late(&self, conn: &Db, named: &PrKey) -> Result<(), Error> {
        let key = named.to_string();
        let claimed = Self::claim(conn, &key)?;
        if claimed.is_empty() {
            return Ok(());
        }
        let open: Vec<&str> = claimed.iter().map(|one| one.thread.as_str()).collect();
        let text = Self::late_text(named, &open);
        self.deliver_or_hold(conn, &key, Tell::holder(conn, &key), &claimed, &text, "\n")
    }

    fn deliver_or_hold(
        &self,
        conn: &Db,
        key: &str,
        holder: Option<Record>,
        claimed: &[Claimed],
        text: &str,
        held: &str,
    ) -> Result<(), Error> {
        let said = match holder {
            Some(session) => self.hears.tell(&session, text),
            None => self.reopen(conn, key, text).map(|()| Sent::Typed),
        };
        if !matches!(said, Ok(Sent::Typed)) {
            Self::unclaim(conn, key, claimed)?;
        }
        let notes = keep::Keep::on(conn);
        match said? {
            Sent::Typed => notes.note_del(HELD, key)?,
            Sent::NotNow(_) => notes.note_put(HELD, key, held)?,
        }
        Ok(())
    }

    pub fn resend(&self, conn: &Db, key: &str) {
        let Some(held) = keep::Keep::on(conn).note_get(HELD, key).ok().flatten() else {
            return;
        };
        let Ok(named) = key.parse::<PrKey>() else {
            return;
        };
        let (head, ids) = held.split_once('\n').unwrap_or((&held, ""));
        let ids: Vec<String> = ids
            .split(',')
            .filter(|id| !id.is_empty())
            .map(String::from)
            .collect();
        let said = if head.is_empty() {
            self.say_late(conn, &named)
        } else {
            self.say(conn, &named, head, &ids)
        };
        if let Err(why) = said {
            log::action(&format!("{key}: the held word to its session broke: {why}"));
        }
    }

    fn reopen(&self, conn: &Db, key: &str, text: &str) -> Result<(), Error> {
        let session = Record::last_of_pr(conn, key, Kind::Fix)?
            .ok_or_else(|| Error::Refused("it has no fix session".into()))?;
        self.hears.reopen(&session, text)
    }

    fn unresolved(conn: &Db, key: &str) -> BTreeMap<String, i64> {
        let open = Picture::kept(conn, key)
            .map(|picture| picture.threads)
            .unwrap_or_default();
        keep::Replies::on(conn)
            .of(key)
            .unwrap_or_default()
            .into_iter()
            .filter(|said| {
                said.state == keep::Say::Posted
                    && open
                        .iter()
                        .any(|one| one.id == said.reply.thread && one.kind.is_empty())
                    && NoPush::speaks_of_change(conn, key, &said.reply.thread).unwrap_or(true)
            })
            .map(|said| (said.reply.thread, said.reply.id))
            .collect()
    }

    fn pending(conn: &Db, key: &str) -> Vec<String> {
        keep::Replies::on(conn)
            .of(key)
            .unwrap_or_default()
            .into_iter()
            .filter(|said| {
                matches!(
                    said.state,
                    keep::Say::Due | keep::Say::Sending | keep::Say::Unsure
                )
            })
            .map(|said| said.reply.thread)
            .collect()
    }

    fn claim(conn: &Db, key: &str) -> Result<Vec<Claimed>, Error> {
        let notes = keep::Keep::on(conn);
        let mut claimed = Vec::new();
        for (thread, reply) in Self::unresolved(conn, key) {
            let note = format!("{key}/{thread}");
            let fresh = notes.note_claim(TOLD, &note, &reply.to_string())?;
            if let Some(before) = fresh {
                claimed.push(Claimed { thread, before });
            }
        }
        Ok(claimed)
    }

    fn unclaim(conn: &Db, key: &str, claimed: &[Claimed]) -> Result<(), Error> {
        let notes = keep::Keep::on(conn);
        for one in claimed {
            let note = format!("{key}/{}", one.thread);
            match &one.before {
                Some(reply) => notes.note_put(TOLD, &note, reply),
                None => notes.note_del(TOLD, &note),
            }?;
        }
        Ok(())
    }

    fn text(key: &PrKey, head: &str, ids: &[String], open: &[&str], pending: &[String]) -> String {
        let (repo, number) = (key.repo(), key.number());
        let fixes = if ids.is_empty() {
            String::new()
        } else {
            format!(", which fixes {}", ids.join(", "))
        };
        let posted = if open.is_empty() {
            String::new()
        } else if pending.is_empty() {
            ", and posted your replies".into()
        } else {
            format!(", and posted your replies to {}", open.join(", "))
        };
        let waiting = if pending.is_empty() {
            String::new()
        } else {
            format!(
                " Not posted yet, do not resolve their threads yet: {}.",
                pending.join(", ")
            )
        };
        let named = if open.is_empty() {
            String::new()
        } else {
            format!(
                " Threads with your reply and no resolve: {}.",
                open.join(", ")
            )
        };
        format!(
            "PR Watch pushed {}{fixes}{posted}.{waiting} Now {SETTLE}. `ticket-workflow threads {repo} {number}` lists them with their ids.{named}",
            head.get(..7).unwrap_or(head)
        )
    }

    fn late_text(key: &PrKey, open: &[&str]) -> String {
        let (repo, number) = (key.repo(), key.number());
        format!(
            "PR Watch posted your replies. Now {SETTLE}. `ticket-workflow threads {repo} {number}` lists them with their ids. Threads with your reply and no resolve: {}.",
            open.join(", ")
        )
    }
}

#[cfg(test)]
#[path = "tests/settleword.rs"]
mod tests;
