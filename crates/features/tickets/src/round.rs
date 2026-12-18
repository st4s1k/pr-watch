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
use crate::ticket::Ticket;
use crate::ticketrun::TicketRun;

const ROUND: &str = "ticket-round";
const LONGEST_QUESTION: usize = 500;

#[derive(Default)]
pub struct One {
    pub question: String,
    pub recommended: String,
    pub why: String,
}

fn line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn lines(asked: &[One]) -> Result<(String, Vec<Value>), Error> {
    let mut kept = Vec::new();
    for one in asked {
        let question = line(&one.question);
        if question.is_empty() || question.chars().count() > LONGEST_QUESTION {
            return Err(Error::Refused(format!(
                "a question is one line of 1 to {LONGEST_QUESTION} characters"
            )));
        }
        kept.push(json!({"question": question, "recommended": line(&one.recommended), "why": line(&one.why)}));
    }
    let text = match kept.as_slice() {
        [] => return Err(Error::Refused("a round has at least one question".into())),
        [only] => only["question"].as_str().unwrap_or("").to_string(),
        _ => kept
            .iter()
            .enumerate()
            .map(|(n, one)| format!("{}. {}", n + 1, one["question"].as_str().unwrap_or("")))
            .collect::<Vec<_>>()
            .join(" "),
    };
    Ok((text, kept))
}

struct Kept {
    question: String,
    questions: Vec<Value>,
    marks: Vec<Value>,
    sent: bool,
}

fn kept_round(question: &str, questions: &[Value], marks: &[Value]) -> Value {
    json!({"question": question, "questions": questions, "marks": marks})
}

fn marked(questions: &[Value], kept: &[Value], asked: &[Value]) -> Result<Vec<Value>, Error> {
    let mut marks = kept.to_vec();
    for one in asked {
        let n = one["n"]
            .as_u64()
            .map(|n| usize::try_from(n).unwrap_or(usize::MAX))
            .filter(|n| *n < questions.len())
            .ok_or_else(|| Error::Refused("There is no such question".into()))?;
        if one["clear"] == true {
            marks[n] = Value::Null;
        } else if one["accept"] == true {
            let recommended = questions[n]["recommended"].as_str().unwrap_or("");
            if recommended.is_empty() {
                return Err(Error::Refused(
                    "It has no recommended answer to accept".into(),
                ));
            }
            if marks[n].is_null() || marks[n]["accepted"] == true {
                marks[n] = json!({"text": recommended, "accepted": true});
            }
        } else {
            let text = one["text"].as_str().unwrap_or("").trim();
            if text.is_empty() || text.chars().count() > Others::LONGEST {
                return Err(Error::AnswerLength);
            }
            marks[n] = json!({"text": text, "accepted": false});
        }
    }
    Ok(marks)
}

fn composed(questions: &[Value], marks: &[Value]) -> String {
    questions
        .iter()
        .zip(marks)
        .enumerate()
        .filter(|(_, (_, mark))| !mark.is_null())
        .map(|(n, (one, mark))| {
            let text = mark["text"].as_str().unwrap_or("");
            let said = if mark["accepted"] == true {
                format!("Accepted your recommended answer: {text}")
            } else {
                format!("Their answer: {text}")
            };
            format!(
                "{}. {}\n   {said}",
                n + 1,
                one["question"].as_str().unwrap_or("")
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub struct Round;

impl Round {
    pub fn keep(conn: &mut Db, key: &str, text: &str, questions: &[Value]) -> Result<(), Error> {
        let kept = kept_round(text, questions, &vec![Value::Null; questions.len()]).to_string();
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
        let word = reply_word(key, &composed(&questions, &marks));
        if let Heard::Waits(..) = lane.read(|conn| run.tell(conn, key, &word))?? {
            return Ok(false);
        }
        let mut kept = kept_round(&text, &questions, &marks);
        kept["sent"] = json!(true);
        let (key, kept) = (key.to_string(), kept.to_string());
        lane.write(move |conn| {
            keep::Keep::on(conn)
                .note_put(ROUND, &key, &kept)
                .map(|()| true)
                .map_err(Error::from)
        })?
    }

    fn kept(conn: &Db, key: &str) -> Option<Kept> {
        let kept: Value =
            serde_json::from_str(&keep::Keep::on(conn).note_get(ROUND, key).ok().flatten()?)
                .ok()?;
        let questions = kept["questions"].as_array().filter(|all| !all.is_empty())?;
        let marks = match kept["marks"].as_array() {
            Some(marks) if marks.len() == questions.len() => marks.clone(),
            _ => vec![Value::Null; questions.len()],
        };
        Some(Kept {
            question: kept["question"].as_str()?.to_string(),
            questions: questions.clone(),
            marks,
            sent: kept["sent"] == true,
        })
    }

    fn open(conn: &Db, key: &str) -> Option<(Vec<Value>, Vec<Value>)> {
        let Kept {
            question,
            questions,
            marks,
            ..
        } = Self::kept(conn, key)?;
        (Question::asked(conn, key)? == question).then_some((questions, marks))
    }

    fn listed(questions: &[Value], marks: &[Value]) -> Vec<Value> {
        questions
            .iter()
            .zip(marks)
            .enumerate()
            .map(|(n, (one, mark))| {
                let said = if mark.is_null() {
                    String::new()
                } else {
                    let label = if mark["accepted"] == true { "Accepted" } else { "Your answer" };
                    format!("{label}: {}", mark["text"].as_str().unwrap_or(""))
                };
                json!({"n": n, "text": one["question"], "recommended": one["recommended"], "why": one["why"],
                    "said": said, "accepted": mark["accepted"] == true})
            })
            .collect()
    }

    pub fn shown(conn: &Db, key: &str) -> Option<Value> {
        let (questions, marks) = Self::open(conn, key)?;
        let listed = Self::listed(&questions, &marks);
        let open_ones: Vec<&Value> = listed.iter().filter(|one| one["said"] == "").collect();
        Some(json!({"round": listed, "left": open_ones.len(),
            "acceptAll": open_ones.iter().any(|one| one["recommended"] != "")}))
    }

    pub fn mirror(conn: &mut Db, key: &str, now: i64) {
        let Some(Kept {
            questions,
            mut marks,
            sent,
            ..
        }) = Self::kept(conn, key)
        else {
            return;
        };
        let open = Self::open(conn, key).is_some();
        if !open && !sent && marks.iter().any(Value::is_null) {
            marks.fill(Value::Null);
        }
        let at = if open {
            String::new()
        } else {
            clock::stamp(now)
        };
        let card = json!({"items": Self::listed(&questions, &marks), "open": open, "at": at});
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
        let marks = marked(&questions, &kept, asked)?;
        let text = Question::asked(conn, key).unwrap_or_default();
        if marks.iter().any(Value::is_null) {
            keep::Keep::on(conn).note_put(
                ROUND,
                key,
                &kept_round(&text, &questions, &marks).to_string(),
            )?;
            Self::mirror(conn, key, now);
            return Ok(String::new());
        }
        let cli = Ticket::of(conn, key).tell_cli(conn);
        let told = answer_word(key, &composed(&questions, &marks), cli);
        keep::Keep::on(conn).note_put(
            ROUND,
            key,
            &kept_round(&text, &questions, &marks).to_string(),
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
        let marks = marked(&questions, &kept, asked)?;
        let all_marked = !marks.iter().any(Value::is_null);
        let told = answer_word(key, &composed(&questions, &marks), cli);
        let (note, own, asked_text) = (
            kept_round(&text, &questions, &marks).to_string(),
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
    format!(
        "Your user answered your round of questions on My tickets.\n{answers}\nGo on with {key} by the {} skill.",
        cli.skill_name("prw-pr-implement")
    )
}

fn reply_word(key: &str, answers: &str) -> String {
    format!(
        "Your user answered part of your round on {key} in PR Watch's chat, then replied there.\n{answers}\nTheir reply in the chat covers the rest."
    )
}

#[cfg(test)]
#[path = "tests/round.rs"]
mod tests;
