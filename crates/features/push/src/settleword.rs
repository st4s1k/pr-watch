use prw_sessions::sender::{Sender, Sent};
use std::collections::BTreeMap;

use prw_core::log::{self, OrLog};
use prw_core::session::Kind;
use prw_pr::lane::CtxLane;
use prw_pr::pictureshelf::PictureShelf;
use prw_sessions::record::Record;
use prw_sessions::tell::{Listener, Tell};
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
const STOPPED: &str = "you stopped telling its session about this PR";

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
    Moot,
}

struct Answered {
    unresolved: BTreeMap<String, i64>,
    pending: Vec<String>,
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
        let moot = match self.say_in(lane, &named, &word) {
            Ok(went) => went == Went::Moot,
            Err(why) => {
                log::action(&format!("{key}: the held word to its session broke: {why}"));
                matches!(why, Error::Refused(_))
            }
        };
        if moot {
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
                let answered = match Self::answered(ctx.conn, &key_s) {
                    Ok(answered) => answered,
                    Err(why) => {
                        Self::hold_unread(ctx.conn, &key_s, &held_s, "replies", &why)?;
                        return Ok::<_, Error>(Err(Went::Done));
                    }
                };
                let target = match Self::target(ctx.conn, &key_s) {
                    Ok(target) => target,
                    Err(why) => {
                        if push || !answered.unresolved.is_empty() {
                            Self::hold_unread(ctx.conn, &key_s, &held_s, "session", &why)?;
                        }
                        return Ok(Err(Went::Done));
                    }
                };
                let claimed = Self::claim(ctx.conn, &key_s, answered.unresolved)?;
                if claimed.is_empty() && !(push && matches!(target, Ok(DeliveryTarget::Tell(_)))) {
                    return Ok(Err(if target.is_err() || !push {
                        Went::Moot
                    } else {
                        Went::Done
                    }));
                }
                match target {
                    Ok(target) => Ok(Ok((target, claimed, answered.pending))),
                    Err(why) => {
                        Self::unclaim(ctx.conn, &key_s, &claimed)?;
                        Err(Error::Refused(why.into()))
                    }
                }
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

    fn hold_unread(conn: &Db, key: &str, held: &str, what: &str, why: &Error) -> Result<(), Error> {
        log::action(&format!(
            "{key}: its word stays for the next check because its {what} could not be read: {why}"
        ));
        Ok(keep::Keep::on(conn).note_put(HELD, key, held)?)
    }

    fn target(conn: &Db, key: &str) -> Result<Result<DeliveryTarget, &'static str>, Error> {
        match Tell::listener(conn, key)? {
            Listener::Hears(holder) => return Ok(Ok(DeliveryTarget::Tell(holder))),
            Listener::Stopped(_) => return Ok(Err(STOPPED)),
            Listener::Nobody => {}
        }
        let Some(last) = Record::last_of_pr(conn, key, Kind::Fix)? else {
            return Ok(Err("it has no fix session"));
        };
        Ok(if Tell::of(last.id.as_str(), key).stopped(conn)? {
            Err(STOPPED)
        } else {
            Ok(DeliveryTarget::Reopen(last))
        })
    }

    fn answered(conn: &Db, key: &str) -> Result<Answered, Error> {
        let picture = PictureShelf::new().get(conn, key)?;
        let is_open = |thread: &str| {
            picture.as_ref().is_some_and(|picture| {
                let mut threads = picture.threads.iter();
                threads.any(|one| one.id == thread && one.kind.is_empty())
            })
        };
        let mut answered = Answered {
            unresolved: BTreeMap::new(),
            pending: Vec::new(),
        };
        for said in keep::Replies::on(conn).of(key)? {
            let thread = said.reply.thread;
            match said.state {
                keep::Say::Posted => {
                    if is_open(&thread) && NoPush::speaks_of_change(conn, key, &thread)? {
                        answered.unresolved.insert(thread, said.reply.id);
                    }
                }
                keep::Say::Due | keep::Say::Sending | keep::Say::Unsure => {
                    answered.pending.push(thread);
                }
                keep::Say::Written | keep::Say::Dropped => {}
            }
        }
        Ok(answered)
    }

    fn claim(
        conn: &Db,
        key: &str,
        unresolved: BTreeMap<String, i64>,
    ) -> Result<Vec<Claimed>, Error> {
        let notes = keep::Keep::on(conn);
        let mut claimed = Vec::new();
        for (thread, reply) in unresolved {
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
