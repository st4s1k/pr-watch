use serde_json::{json, Value};

pub const LONGEST_QUESTION: usize = 500;

#[derive(Default)]
pub struct One {
    pub question: String,
    pub recommended: String,
    pub why: String,
}

pub struct KeptRound {
    pub question: String,
    pub questions: Vec<Value>,
    pub marks: Vec<Value>,
    pub sent: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum RoundError {
    EmptyRound,
    QuestionLength,
    NoSuchQuestion,
    NoRecommended,
    AnswerLength,
}

pub struct RoundPlan;

impl RoundPlan {
    fn line(text: &str) -> String {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    pub fn lines(asked: &[One]) -> Result<(String, Vec<Value>), RoundError> {
        let mut kept = Vec::new();
        for one in asked {
            let question = Self::line(&one.question);
            if question.is_empty() || question.chars().count() > LONGEST_QUESTION {
                return Err(RoundError::QuestionLength);
            }
            kept.push(json!({
                "question": question,
                "recommended": Self::line(&one.recommended),
                "why": Self::line(&one.why),
            }));
        }
        let text = match kept.as_slice() {
            [] => return Err(RoundError::EmptyRound),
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

    pub fn kept_round(question: &str, questions: &[Value], marks: &[Value]) -> Value {
        json!({"question": question, "questions": questions, "marks": marks})
    }

    pub fn parse_kept(raw: &str) -> Option<KeptRound> {
        let kept: Value = serde_json::from_str(raw).ok()?;
        let questions = kept["questions"].as_array().filter(|all| !all.is_empty())?;
        let marks = match kept["marks"].as_array() {
            Some(marks) if marks.len() == questions.len() => marks.clone(),
            _ => vec![Value::Null; questions.len()],
        };
        Some(KeptRound {
            question: kept["question"].as_str()?.to_string(),
            questions: questions.clone(),
            marks,
            sent: kept["sent"] == true,
        })
    }

    pub fn marked(
        questions: &[Value],
        kept: &[Value],
        asked: &[Value],
        max_answer: usize,
    ) -> Result<Vec<Value>, RoundError> {
        let mut marks = kept.to_vec();
        for one in asked {
            let n = one["n"]
                .as_u64()
                .map(|n| usize::try_from(n).unwrap_or(usize::MAX))
                .filter(|n| *n < questions.len())
                .ok_or(RoundError::NoSuchQuestion)?;
            if one["clear"] == true {
                marks[n] = Value::Null;
            } else if one["accept"] == true {
                let recommended = questions[n]["recommended"].as_str().unwrap_or("");
                if recommended.is_empty() {
                    return Err(RoundError::NoRecommended);
                }
                if marks[n].is_null() || marks[n]["accepted"] == true {
                    marks[n] = json!({"text": recommended, "accepted": true});
                }
            } else {
                let text = one["text"].as_str().unwrap_or("").trim();
                if text.is_empty() || text.chars().count() > max_answer {
                    return Err(RoundError::AnswerLength);
                }
                marks[n] = json!({"text": text, "accepted": false});
            }
        }
        Ok(marks)
    }

    pub fn all_marked(marks: &[Value]) -> bool {
        !marks.iter().any(Value::is_null)
    }

    pub fn composed(questions: &[Value], marks: &[Value]) -> String {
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

    pub fn listed(questions: &[Value], marks: &[Value]) -> Vec<Value> {
        questions
            .iter()
            .zip(marks)
            .enumerate()
            .map(|(n, (one, mark))| {
                let said = if mark.is_null() {
                    String::new()
                } else {
                    let label = if mark["accepted"] == true {
                        "Accepted"
                    } else {
                        "Your answer"
                    };
                    format!("{label}: {}", mark["text"].as_str().unwrap_or(""))
                };
                json!({
                    "n": n,
                    "text": one["question"],
                    "recommended": one["recommended"],
                    "why": one["why"],
                    "said": said,
                    "accepted": mark["accepted"] == true,
                })
            })
            .collect()
    }

    pub fn shown(questions: &[Value], marks: &[Value]) -> Value {
        let listed = Self::listed(questions, marks);
        let open_ones: Vec<&Value> = listed.iter().filter(|one| one["said"] == "").collect();
        json!({
            "round": listed,
            "left": open_ones.len(),
            "acceptAll": open_ones.iter().any(|one| one["recommended"] != ""),
        })
    }

    pub fn mirror_card(
        questions: &[Value],
        mut marks: Vec<Value>,
        open: bool,
        sent: bool,
        at: &str,
    ) -> Value {
        if !open && !sent && marks.iter().any(Value::is_null) {
            marks.fill(Value::Null);
        }
        let at = if open { "" } else { at };
        json!({"items": Self::listed(questions, &marks), "open": open, "at": at})
    }

    pub fn answer_word(key: &str, answers: &str, skill: &str) -> String {
        format!(
            "Your user answered your round of questions on My tickets.\n{answers}\nGo on with {key} by the {skill} skill."
        )
    }

    pub fn reply_word(key: &str, answers: &str) -> String {
        format!(
            "Your user answered part of your round on {key} in PR Watch's chat, then replied there.\n{answers}\nTheir reply in the chat covers the rest."
        )
    }
}

#[cfg(test)]
#[path = "tests/round.rs"]
mod tests;
