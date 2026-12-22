use prw_sessions::sender::{Sender, Sent};
use std::collections::BTreeMap;

use prw_core::log::{self, OrLog};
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

enum Word {
    Push { head: String, ids: Vec<String> },
    Late,
}

impl Word {
    fn of_note(note: &str) -> Self {
        let (head, ids) = note.split_once('\n').unwrap_or((note, ""));
        if head.is_empty() {
            return Self::Late;
        }
        Self::Push {
            head: head.into(),
            ids: ids
                .split(',')
                .filter(|id| !id.is_empty())
                .map(String::from)
                .collect(),
        }
    }

    fn note(&self) -> String {
        match self {
            Self::Push { head, ids } => format!("{head}\n{}", ids.join(",")),
            Self::Late => "\n".into(),
        }
    }

    fn after(self, held: Self) -> Self {
        match (held, self) {
            (Self::Late, new) => new,
            (held, Self::Late) => held,
            (Self::Push { ids: mut all, .. }, Self::Push { head, ids }) => {
                for id in ids {
                    if !all.contains(&id) {
                        all.push(id);
                    }
                }
                Self::Push { head, ids: all }
            }
        }
    }
}

enum DeliveryTarget {
    Tell(Record),
    Reopen(Record),
}

#[derive(PartialEq, Eq)]
enum Went {
    Done,
    Nobody,
}

struct Claimed {
    thread: String,
    before: Option<String>,
}

pub struct SettleWord<'a> {
    pub hears: &'a dyn Hears,
}

impl SettleWord<'_> {
    pub fn after_push_in(&self, lane: &impl CtxLane, key: &str, head: &str, ids: &[String]) {
        let Ok(named) = key.parse::<PrKey>() else {
            return;
        };
        let push = Word::Push {
            head: head.into(),
            ids: ids.to_vec(),
        };
        if let Err(why) = self.say_after_held(lane, &named, push) {
            log::action(&format!("{key}: no session was told of the push: {why}"));
        }
    }

    pub fn after_replies_in(&self, lane: &impl CtxLane, key: &str) {
        let Ok(named) = key.parse::<PrKey>() else {
            return;
        };
        if let Err(why) = self.say_after_held(lane, &named, Word::Late) {
            log::action(&format!("{key}: no session was told of the replies: {why}"));
        }
    }

    pub fn resend_in(&self, lane: &impl CtxLane, key: &str) {
        let Some(word) = Self::held_in(lane, key) else {
            return;
        };
        let Ok(named) = key.parse::<PrKey>() else {
            return;
        };
        let nobody = match self.say_in(lane, &named, &word) {
            Ok(went) => went == Went::Nobody,
            Err(why) => {
                log::action(&format!("{key}: the held word to its session broke: {why}"));
                matches!(why, Error::Refused(_))
            }
        };
        if nobody {
            let key_s = key.to_string();
            lane.write(move |ctx| keep::Keep::on(ctx.conn).note_del(HELD, &key_s))
                .and_then(|done| done)
                .or_log("held word note");
        }
    }

    fn held_in(lane: &impl CtxLane, key: &str) -> Option<Word> {
        lane.read(|ctx| keep::Keep::on(ctx.conn).note_get(HELD, key).ok().flatten())
            .ok()
            .flatten()
            .map(|note| Word::of_note(&note))
    }

    fn say_after_held(&self, lane: &impl CtxLane, named: &PrKey, new: Word) -> Result<Went, Error> {
        let word = match Self::held_in(lane, &named.to_string()) {
            Some(held) => new.after(held),
            None => new,
        };
        self.say_in(lane, named, &word)
    }

    fn say_in(&self, lane: &impl CtxLane, named: &PrKey, word: &Word) -> Result<Went, Error> {
        let (push, held) = (matches!(word, Word::Push { .. }), word.note());
        let (key_s, held_s) = (named.to_string(), held.clone());
        let prepared = lane
            .write(move |ctx| {
                let listener = Self::listener(ctx.conn, &key_s);
                let claimed = Self::claim(ctx.conn, &key_s)?;
                let listener = match listener {
                    Ok(listener) => listener,
                    Err(why) => {
                        Self::unclaim(ctx.conn, &key_s, &claimed)?;
                        if push || !claimed.is_empty() {
                            Self::hold_unread(ctx.conn, &key_s, &held_s, &why)?;
                        }
                        return Ok::<_, Error>(Err(Went::Done));
                    }
                };
                if claimed.is_empty()
                    && !(push && matches!(listener, Some(DeliveryTarget::Tell(_))))
                {
                    return Ok(Err(if listener.is_none() {
                        Went::Nobody
                    } else {
                        Went::Done
                    }));
                }
                let Some(target) = listener else {
                    Self::unclaim(ctx.conn, &key_s, &claimed)?;
                    return Err(Error::Refused("it has no fix session".into()));
                };
                let pending = if push {
                    Self::pending(ctx.conn, &key_s)
                } else {
                    Vec::new()
                };
                Ok(Ok((target, claimed, pending)))
            })
            .map_err(|why| Error::Stored(why.line))??;
        let (target, claimed, pending) = match prepared {
            Ok(prepared) => prepared,
            Err(went) => return Ok(went),
        };
        let open: Vec<&str> = claimed.iter().map(|one| one.thread.as_str()).collect();
        let text = match word {
            Word::Push { head, ids } => Self::text(named, head, ids, &open, &pending),
            Word::Late => Self::late_text(named, &open),
        };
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
        let key_s = named.to_string();
        lane.write(move |ctx| {
            if !typed {
                Self::unclaim(ctx.conn, &key_s, &claimed)?;
            }
            let notes = keep::Keep::on(ctx.conn);
            if typed {
                notes.note_del(HELD, &key_s)?;
            } else if not_now {
                notes.note_put(HELD, &key_s, &held)?;
            }
            Ok::<_, Error>(())
        })
        .map_err(|why| Error::Stored(why.line))??;
        if let Some(why) = err {
            return Err(why);
        }
        Ok(Went::Done)
    }

    fn hold_unread(conn: &Db, key: &str, held: &str, why: &Error) -> Result<(), Error> {
        log::action(&format!(
            "{key}: its word stays for the next check because its session was not read: {why}"
        ));
        Ok(keep::Keep::on(conn).note_put(HELD, key, held)?)
    }

    fn listener(conn: &Db, key: &str) -> Result<Option<DeliveryTarget>, Error> {
        if let Some(holder) = Tell::holder_read(conn, key)? {
            return Ok(Some(DeliveryTarget::Tell(holder)));
        }
        Ok(Record::last_of_pr(conn, key, Kind::Fix)?.map(DeliveryTarget::Reopen))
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
