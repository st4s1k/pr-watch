//! A round of questions PR Watch's session asks on a ticket (`prw ask` with several questions or a recommended answer):
//! each question has its recommended answer and why. On the card you Accept it, write your own, or Accept all; each
//! press keeps the marks on the ticket (one per question: null, or {text, accepted}) so a reload shows them, and the
//! session hears nothing until the last question has an answer. Then the whole round goes as one message. The last
//! answer is never kept before the session got the message: a refused send leaves that question open.

use prw_core::keep;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::Registry;
use serde_json::{json, Value};

use crate::others::LONGEST;
use crate::ticket::Ticket;
use crate::words;

const ROUND: &str = "ticket-round";
/// The most characters of a question: one question, not a report.
const LONGEST_QUESTION: usize = 500;

/// One question of a round, as `prw ask` says it.
#[derive(Default)]
pub struct One {
    pub question: String,
    pub recommended: String,
    pub why: String,
}

fn line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// (the round as one line, its questions) for the questions `prw ask` was given.
pub fn lines(asked: &[One]) -> Result<(String, Vec<Value>), String> {
    let mut kept = Vec::new();
    for one in asked {
        let question = line(&one.question);
        if question.is_empty() || question.chars().count() > LONGEST_QUESTION {
            return Err(format!(
                "a question is one line of 1 to {LONGEST_QUESTION} characters"
            ));
        }
        kept.push(json!({"question": question, "recommended": line(&one.recommended), "why": line(&one.why)}));
    }
    let text = match kept.as_slice() {
        [] => return Err("a round has at least one question".into()),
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

/// Keep the round the session asks as `text`, no answer yet. No questions (a plain question) keeps no round.
pub fn keep_round(
    conn: &mut Connection,
    key: &str,
    (text, questions): (&str, &[Value]),
) -> Result<(), String> {
    let marks = vec![Value::Null; questions.len()];
    let kept = json!({"question": text, "questions": questions, "marks": marks});
    keep::note_put(conn, ROUND, key, &kept.to_string()).map_err(|failure| failure.line)
}

/// The questions of the round the ticket asks now and the marks so far, one per question; none when it asks a plain
/// question or nothing.
fn open(conn: &Connection, key: &str) -> Option<(Vec<Value>, Vec<Value>)> {
    let kept: Value =
        serde_json::from_str(&keep::note_get(conn, ROUND, key).ok().flatten()?).ok()?;
    let questions = kept["questions"].as_array().filter(|all| !all.is_empty())?;
    if words::asked(conn, key)? != kept["question"].as_str()? {
        return None;
    }
    let marks = match kept["marks"].as_array() {
        Some(marks) if marks.len() == questions.len() => marks.clone(),
        _ => vec![Value::Null; questions.len()],
    };
    Some((questions.clone(), marks))
}

/// What the card adds to a round's question: {round: [{n, text, recommended, why, said}], left, acceptAll}.
pub fn shown(conn: &Connection, key: &str) -> Option<Value> {
    let (questions, marks) = open(conn, key)?;
    let listed: Vec<Value> = questions
        .iter()
        .zip(&marks)
        .enumerate()
        .map(|(n, (one, mark))| {
            let said = if mark.is_null() {
                String::new()
            } else {
                let label = if mark["accepted"] == true { "Accepted" } else { "Your answer" };
                format!("{label}: {}", mark["text"].as_str().unwrap_or(""))
            };
            json!({"n": n, "text": one["question"], "recommended": one["recommended"], "why": one["why"], "said": said})
        })
        .collect();
    let open_ones: Vec<&Value> = listed.iter().filter(|one| one["said"] == "").collect();
    Some(json!({"round": listed, "left": open_ones.len(),
        "acceptAll": open_ones.iter().any(|one| one["recommended"] != "")}))
}

/// The marks after `asked` on a copy of `kept`. asked: {n, accept: true} (its recommended answer; one you wrote is left
/// as it is: Accept all never overwrites one), {n, text} (your own words) or {n, clear: true}.
fn marked(questions: &[Value], kept: &[Value], asked: &[Value]) -> Result<Vec<Value>, String> {
    let mut marks = kept.to_vec();
    for one in asked {
        let n = one["n"]
            .as_u64()
            .map(|n| n as usize)
            .filter(|n| *n < questions.len())
            .ok_or("There is no such question")?;
        if one["clear"] == true {
            marks[n] = Value::Null;
        } else if one["accept"] == true {
            let recommended = questions[n]["recommended"].as_str().unwrap_or("");
            if recommended.is_empty() {
                return Err("It has no recommended answer to accept".into());
            }
            if marks[n].is_null() || marks[n]["accepted"] == true {
                marks[n] = json!({"text": recommended, "accepted": true});
            }
        } else {
            let text = one["text"].as_str().unwrap_or("").trim();
            if text.is_empty() || text.chars().count() > LONGEST {
                return Err(format!("An answer is 1 to {LONGEST} characters"));
            }
            marks[n] = json!({"text": text, "accepted": false});
        }
    }
    Ok(marks)
}

/// The round as one text: each question, in order, with its answer and whether you accepted its recommendation.
fn composed(questions: &[Value], marks: &[Value]) -> String {
    questions
        .iter()
        .zip(marks)
        .enumerate()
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

/// The press of `asked` on `key`'s card: kept, and the round told when that was the last open question. Ok("") when
/// kept; the line that refused it otherwise.
pub fn press(
    state_dir: &StateDir,
    reg: &Registry,
    conn: &mut Connection,
    (key, asked): (&str, &[Value]),
    now: i64,
) -> Result<String, String> {
    let (questions, kept) = open(conn, key).ok_or("It asks you nothing now")?;
    let marks = marked(&questions, &kept, asked)?;
    if marks.iter().any(Value::is_null) {
        let text = words::asked(conn, key).unwrap_or_default();
        let saved = json!({"question": text, "questions": questions, "marks": marks});
        keep::note_put(conn, ROUND, key, &saved.to_string()).map_err(|failure| failure.line)?;
        return Ok(String::new());
    }
    let told = format!(
        "Your user answered your round of questions on My tickets.\n{}\nGo on with {key} by the prw:prw-pr-implement skill.",
        composed(&questions, &marks)
    );
    Ticket::of(conn, key).tell(state_dir, conn, &told)?;
    words::answered(reg, conn, key, now)?;
    Ok(String::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(texts: &[&str]) -> Vec<One> {
        texts
            .iter()
            .map(|text| One {
                question: text.to_string(),
                ..One::default()
            })
            .collect()
    }

    #[test]
    fn one_question_is_its_own_line_and_several_are_numbered() {
        assert_eq!(lines(&asked(&["Which?"])).unwrap().0, "Which?");
        assert_eq!(lines(&asked(&["A?", "B?"])).unwrap().0, "1. A? 2. B?");
        assert!(lines(&asked(&[])).is_err());
        assert!(lines(&asked(&["  "])).is_err());
    }
}
