use crate::Error;
use crate::Heard;
use prw_core::cli::Cli;
use prw_sessions::lane::Lane;
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::clock;
use serde_json::{json, Value};
use std::sync::Arc;

use crate::mirror::Mirror;
use crate::others::Others;
use crate::question::Question;
use crate::rules::round::{KeptRound, RoundError, RoundPlan, LONGEST_QUESTION};
use crate::ticket::Ticket;
use crate::ticketrun::TicketRun;

pub use crate::rules::round::One;

const ROUND: &str = "ticket-round";

fn map_err(err: &RoundError) -> Error {
    match err {
        RoundError::EmptyRound => Error::Refused("a round has at least one question".into()),
        RoundError::QuestionLength => Error::Refused(format!(
            "a question is one line of 1 to {LONGEST_QUESTION} characters"
        )),
        RoundError::NoSuchQuestion => Error::Refused("There is no such question".into()),
        RoundError::NoRecommended => {
            Error::Refused("It has no recommended answer to accept".into())
        }
        RoundError::AnswerLength => Error::AnswerLength,
    }
}

pub fn lines(asked: &[One]) -> Result<(String, Vec<Value>), Error> {
    RoundPlan::lines(asked).map_err(|err| map_err(&err))
}

pub struct Round;

impl Round {
    pub fn keep(conn: &mut Db, key: &str, text: &str, questions: &[Value]) -> Result<(), Error> {
        let kept =
            RoundPlan::kept_round(text, questions, &vec![Value::Null; questions.len()]).to_string();
        keep::Keep::on(conn)
            .note_put(ROUND, key, &kept)
            .map_err(Error::from)
    }

    fn to_send(conn: &Db, key: &str) -> Option<(Vec<Value>, Vec<Value>, String)> {
        let (questions, marks) = Self::open(conn, key)?;
        if marks.iter().all(Value::is_null) {
            return None;
        }
        let text = Question::asked(conn, key).unwrap_or_default();
        Some((questions, marks, text))
    }

    pub(crate) fn send_marked(
        lane: &impl Lane,
        run: &TicketRun<'_>,
        key: &str,
    ) -> Result<bool, Error> {
        let Some((questions, marks, text)) = lane.read(|conn| Self::to_send(conn, key))? else {
            return Ok(true);
        };
        let word = RoundPlan::reply_word(key, &RoundPlan::composed(&questions, &marks));
        if let Heard::Waits(..) = lane.read(|conn| run.tell(conn, key, &word))?? {
            return Ok(false);
        }
        let mut kept = RoundPlan::kept_round(&text, &questions, &marks);
        kept["sent"] = json!(true);
        let (key, kept) = (key.to_string(), kept.to_string());
        lane.write(move |conn| {
            keep::Keep::on(conn)
                .note_put(ROUND, &key, &kept)
                .map(|()| true)
                .map_err(Error::from)
        })?
    }

    fn kept(conn: &Db, key: &str) -> Option<KeptRound> {
        let raw = keep::Keep::on(conn).note_get(ROUND, key).ok().flatten()?;
        RoundPlan::parse_kept(&raw)
    }

    fn open(conn: &Db, key: &str) -> Option<(Vec<Value>, Vec<Value>)> {
        let KeptRound {
            question,
            questions,
            marks,
            ..
        } = Self::kept(conn, key)?;
        (Question::asked(conn, key)? == question).then_some((questions, marks))
    }

    pub fn shown(conn: &Db, key: &str) -> Option<Value> {
        let (questions, marks) = Self::open(conn, key)?;
        Some(RoundPlan::shown(&questions, &marks))
    }

    pub fn mirror(conn: &mut Db, key: &str, now: i64) {
        let Some(KeptRound {
            questions,
            marks,
            sent,
            ..
        }) = Self::kept(conn, key)
        else {
            return;
        };
        let open = Self::open(conn, key).is_some();
        let stamp = clock::stamp(now);
        let card = RoundPlan::mirror_card(&questions, marks, open, sent, &stamp);
        Mirror { key, now }.round(conn, &card);
    }

    pub fn press(
        reg: &Registry,
        conn: &mut Db,
        run: &TicketRun<'_>,
        key: &str,
        asked: &[Value],
        now: i64,
    ) -> Result<String, Error> {
        let (questions, kept) = Self::open(conn, key)
            .ok_or_else(|| Error::Refused("It asks you nothing now".into()))?;
        let marks = RoundPlan::marked(&questions, &kept, asked, Others::LONGEST)
            .map_err(|err| map_err(&err))?;
        let text = Question::asked(conn, key).unwrap_or_default();
        if !RoundPlan::all_marked(&marks) {
            keep::Keep::on(conn).note_put(
                ROUND,
                key,
                &RoundPlan::kept_round(&text, &questions, &marks).to_string(),
            )?;
            Self::mirror(conn, key, now);
            return Ok(String::new());
        }
        let cli = Ticket::of(conn, key).tell_cli(conn);
        let told = answer_word(key, &RoundPlan::composed(&questions, &marks), cli);
        keep::Keep::on(conn).note_put(
            ROUND,
            key,
            &RoundPlan::kept_round(&text, &questions, &marks).to_string(),
        )?;
        run.tell(conn, key, &told).and_then(Heard::typed)?;
        Question::answered(reg, conn, key, now)?;
        Ok(String::new())
    }

    pub fn press_in(
        reg: &Arc<Registry>,
        lane: &impl Lane,
        run: &TicketRun<'_>,
        key: &str,
        asked: &[Value],
        now: i64,
    ) -> Result<String, Error> {
        let (questions, kept, text, cli) = lane.read(|conn| {
            let (questions, kept) = Self::open(conn, key)
                .ok_or_else(|| Error::Refused("It asks you nothing now".into()))?;
            Ok::<_, Error>((
                questions,
                kept,
                Question::asked(conn, key).unwrap_or_default(),
                Ticket::of(conn, key).tell_cli(conn),
            ))
        })??;
        let marks = RoundPlan::marked(&questions, &kept, asked, Others::LONGEST)
            .map_err(|err| map_err(&err))?;
        let all_marked = RoundPlan::all_marked(&marks);
        let told = answer_word(key, &RoundPlan::composed(&questions, &marks), cli);
        let (note, own, asked_text) = (
            RoundPlan::kept_round(&text, &questions, &marks).to_string(),
            key.to_string(),
            text.clone(),
        );
        lane.write(move |conn| {
            if Question::asked(conn, &own).unwrap_or_default() != asked_text {
                return Err(Error::Stale);
            }
            keep::Keep::on(conn).note_put(ROUND, &own, &note)?;
            if !all_marked {
                Self::mirror(conn, &own, now);
            }
            Ok(())
        })??;
        if !all_marked {
            return Ok(String::new());
        }
        lane.read(|conn| run.tell(conn, key, &told))?
            .and_then(Heard::typed)?;
        let (reg, own) = (Arc::clone(reg), key.to_string());
        lane.write(move |conn| Question::answered_asked(&reg, conn, &own, &text, now))??;
        Ok(String::new())
    }
}

pub(crate) fn answer_word(key: &str, answers: &str, cli: Cli) -> String {
    RoundPlan::answer_word(key, answers, &cli.skill_name("prw-pr-implement"))
}

#[cfg(test)]
#[path = "tests/round.rs"]
mod tests;
