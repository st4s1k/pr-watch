use crate::decision::{Change, Move};
use crate::ended::Ended;
use crate::prs::TicketPrs;
use crate::ticket::Ticket;
use crate::ticketrun::TicketRun;
use crate::Error;
use prw_core::events;
use prw_core::log;
use prw_core::state::{link, table_of, Event, Link, State};
use prw_core::states;
use prw_core::table::{Limit, Mover, StateDef, TableDef, Who};
use prw_pr::engine::TicketQuestions;
use prw_sessions::lane::Lane;
use prw_store::chat::Chat;
use prw_store::door::{self, Machine};
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::shell::Shell;
use prw_store::store::Db;
use prw_types::clock;
use serde_json::{json, Value};
use std::sync::Arc;

states!(Question { Asked, Answered });

events!(
    QuestionEvent {
        Ask = "ask",
        Answer = "answer",
    }
);

fn def(state: Question) -> StateDef {
    match state {
        Question::Asked => StateDef::waits(
            "asked",
            "Asked",
            Mover::You {
                press: "answer",
                limit: Limit::Remind,
            },
        ),
        Question::Answered => StateDef::over("answered", "Answered"),
    }
}

const SESSION: &[Who] = &[Who::ANY_SESSION];
const YOU_SESSION_OR_APP: &[Who] = &[Who::You, Who::ANY_SESSION, Who::App];

impl State for Question {
    type Event = QuestionEvent;
    const TABLE: &'static str = "question";
    const ALL: &'static [Question] = Question::ALL;

    fn def(self) -> StateDef {
        def(self)
    }

    fn links(self) -> &'static [Link<Question>] {
        match self {
            Question::Asked => {
                const {
                    &[link(
                        QuestionEvent::Answer,
                        Question::Answered,
                        YOU_SESSION_OR_APP,
                    )]
                }
            }
            Question::Answered => const { &[link(QuestionEvent::Ask, Question::Asked, SESSION)] },
        }
    }

    fn first() -> &'static [Link<Question>] {
        const { &[link(QuestionEvent::Ask, Question::Asked, SESSION)] }
    }
}

impl Question {
    pub(crate) const ASKED: &'static str = "ticket-ask";
    pub(crate) const REPLY: &'static str = "ticket-reply";

    pub fn of(conn: &Db, key: &str) -> Machine<Question> {
        Machine::of(key, door::Kept::read(conn, Self::TABLE, key).ok().flatten())
    }
}

impl Question {
    pub fn answered_last(conn: &Db, key: &str) -> bool {
        let Ok(Some(asked)) = door::MoveRow::last(conn, Self::TABLE, key) else {
            return false;
        };
        if asked.event != QuestionEvent::Answer.word() || asked.by != "you" {
            return false;
        }
        let stepped = door::MoveRow::last(conn, crate::flow::TABLE, key)
            .ok()
            .flatten();
        stepped.is_none_or(|step| step.id < asked.id)
    }

    pub fn replied(conn: &Db, key: &str) -> Option<String> {
        Self::asked(conn, key)?;
        keep::Keep::on(conn)
            .note_get(Self::REPLY, key)
            .ok()
            .flatten()
    }

    fn stale(conn: &Db, key: &str) -> bool {
        let last = |table| door::MoveRow::last(conn, table, key).ok().flatten();
        let (Some(step), Some(asked)) = (last(crate::flow::TABLE), last(Self::TABLE)) else {
            return false;
        };
        step.id > asked.id && (step.by.starts_with("session") || Self::ends_at(&step.to))
    }

    pub(crate) fn ticket_ended(conn: &Db, key: &str) -> bool {
        Ticket::of(conn, key)
            .kept_state()
            .is_some_and(Self::ends_at)
    }

    pub(crate) fn ends_at(step: &str) -> bool {
        matches!(step, "done" | "over" | "not_yours")
    }

    pub(crate) fn asked_version(conn: &Db, key: &str) -> Option<i64> {
        let question = Self::of(conn, key);
        (question.state() == Some(Question::Asked)).then(|| question.version())
    }

    pub(crate) fn closed_by_end(key: &str, asked_version: i64) -> [Change; 2] {
        [
            Change::Move(Move {
                tbl: Self::TABLE,
                key: key.to_string(),
                event: QuestionEvent::Answer.word(),
                by: Who::App,
                why: "its ticket ended".into(),
                job_kind: None,
                read: asked_version,
            }),
            Change::Clear {
                kind: Self::REPLY,
                key: key.to_string(),
            },
        ]
    }

    pub(crate) fn close_left_open(reg: &Registry, conn: &mut Db, now: i64) -> Result<(), Error> {
        for (key, kept) in door::Kept::table(conn, Self::TABLE)? {
            let question = Machine::<Question>::of(&key, Some(kept));
            let left_open = question.state() == Some(Question::Asked)
                && Self::ticket_ended(conn, &key)
                && Self::stale(conn, &key);
            if !left_open {
                continue;
            }
            let closing = Self::closed_by_end(&key, question.version());
            match (Shell { reg, now }).commit(conn, &closing) {
                Ok(_) => crate::round::Round::mirror(conn, &key, now),
                Err(why) => log::action(&format!(
                    "tickets: {key}: question not closed: {}",
                    why.into_failure()
                )),
            }
        }
        Ok(())
    }

    pub fn asked(conn: &Db, key: &str) -> Option<String> {
        let open = Self::of(conn, key).state() == Some(Question::Asked) && !Self::stale(conn, key);
        open.then(|| {
            keep::Keep::on(conn)
                .note_get(Self::ASKED, key)
                .ok()
                .flatten()
        })
        .flatten()
    }

    pub fn answered(reg: &Registry, conn: &mut Db, key: &str, now: i64) -> Result<(), Error> {
        Self::close(reg, conn, key, Who::You, now)?;
        door::Kept::unpark(conn, crate::flow::TABLE, key, "question answered")?;
        Ok(())
    }

    pub fn answered_asked(
        reg: &Registry,
        conn: &mut Db,
        key: &str,
        asked: &str,
        now: i64,
    ) -> Result<(), Error> {
        if Self::asked(conn, key).as_deref() != Some(asked) {
            return Err(Error::Stale);
        }
        Self::answered(reg, conn, key, now)
    }

    pub(crate) fn close(
        reg: &Registry,
        conn: &mut Db,
        key: &str,
        who: Who,
        now: i64,
    ) -> Result<(), Error> {
        Self::advance(reg, conn, key, QuestionEvent::Answer, who, now)?;
        keep::Keep::on(conn).note_del(Self::REPLY, key)?;
        crate::round::Round::mirror(conn, key, now);
        Ok(())
    }

    fn latest_asked(conn: &Db, chat: &str) -> Option<String> {
        Chat::messages(conn, chat, 0)
            .iter()
            .filter(|message| message["kind"] == "ask")
            .filter_map(|message| message["fields"]["key"].as_str().map(String::from))
            .filter(|key| Self::asked(conn, key).is_some())
            .max_by_key(|key| {
                door::MoveRow::last(conn, Self::TABLE, key)
                    .ok()
                    .flatten()
                    .map(|asked| asked.id)
            })
    }

    pub fn replied_in(
        reg: &Arc<Registry>,
        lane: &impl Lane,
        run: &TicketRun<'_>,
        chat: &str,
        now: i64,
    ) -> Result<(), Error> {
        let Some(key) = lane.read(|conn| Self::latest_asked(conn, chat))? else {
            return Ok(());
        };
        if !crate::round::Round::send_marked(lane, run, &key)? {
            return Ok(());
        }
        let own = key.clone();
        let reg = Arc::clone(reg);
        lane.write(move |conn| Self::answered(&reg, conn, &own, now))??;
        let ended = Ended {
            state_dir: run.state_dir,
        };
        let should_resume =
            lane.read(|conn| ended.of(conn, &TicketPrs::read(conn), &key).is_some())?;
        if should_resume {
            if let Err(why) = ended.resume_in(lane, run, &key) {
                log::action(&format!("tickets: {key}: resume after reply failed: {why}"));
            }
        }
        Ok(())
    }

    pub fn advance(
        reg: &Registry,
        conn: &mut Db,
        key: &str,
        event: QuestionEvent,
        who: Who,
        now: i64,
    ) -> Result<(), Error> {
        Self::of(conn, key)
            .advance(event, who)
            .why("its session asks")
            .send(conn, reg, now)
            .map(|_| ())
            .map_err(Error::from)
    }

    pub fn all(conn: &Db, key: &str) -> Vec<Value> {
        TicketQuestions::all(conn, key).unwrap_or_else(|why| {
            log::action(&format!("tickets: {why}"));
            Vec::new()
        })
    }

    pub fn open_for_others(conn: &Db, key: &str) -> bool {
        TicketQuestions::all(conn, key).map_or(true, |all| {
            all.iter().any(|one| {
                one["note"] != true && one["answer"].is_null() && one["decided"].is_null()
            })
        })
    }

    pub(crate) fn change_one(
        conn: &Db,
        key: &str,
        id: &str,
        work: impl FnOnce(&mut Value),
    ) -> Result<(), Error> {
        TicketQuestions::change(conn, key, |all| {
            let one = all
                .iter_mut()
                .find(|one| one["id"] == id)
                .ok_or_else(|| Self::missing(key, id))?;
            work(one);
            Ok(())
        })
    }

    pub(crate) fn missing(key: &str, id: &str) -> Error {
        Error::NoQuestion {
            key: key.to_string(),
            id: id.to_string(),
        }
    }

    pub(crate) fn blocks_text(blocks: &str) -> &str {
        let text = blocks.trim();
        if matches!(text.to_lowercase().as_str(), "" | "none" | "nothing") {
            ""
        } else {
            text
        }
    }

    pub(crate) fn blocks_of(one: &Value) -> &str {
        Self::blocks_text(one["blocks"].as_str().unwrap_or(""))
    }

    pub(crate) fn add(
        conn: &mut Db,
        key: &str,
        new: &NewQuestion,
        now: i64,
    ) -> Result<String, Error> {
        let NewQuestion {
            role,
            blocks,
            parts,
            pr,
            decision,
            note,
        } = *new;
        let mut one = json!({"for": role, "blocks": Self::blocks_text(blocks), "parts": parts, "pr": pr,
            "asked": clock::stamp(now), "decided": null});
        if let Some(decision) = decision {
            one["decision"] = json!(decision);
        }
        if note {
            one["note"] = json!(true);
            one["blocks"] = json!("");
        }
        TicketQuestions::change(conn, key, |all| Ok(TicketQuestions::add(all, one)))
    }
}

pub(crate) struct NewQuestion<'a> {
    pub role: &'a str,
    pub blocks: &'a str,
    pub parts: &'a Value,
    pub pr: Option<&'a str>,
    pub decision: Option<&'a str>,
    pub note: bool,
}

pub fn table() -> TableDef {
    table_of::<Question>()
}

#[cfg(test)]
#[path = "tests/question.rs"]
mod tests;
