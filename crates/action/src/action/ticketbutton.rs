use serde_json::{json, Value};

use super::button::{text, yes};
use super::{Button, Parsed, Steer};

prw_types::worded! {
    TicketWord {
        Start = "start",
        Build = "build",
        Mine = "mine",
        Unblock = "unblock",
        Auto = "auto",
        JiraMove = "jiramove",
        Answer = "answer",
        Mark = "mark",
        Choose = "choose",
        Unclaim = "unclaim",
        Decision = "decision",
        Stop = "stop",
        Resume = "resume",
        CommentSeen = "comment-seen",
        Steps = "steps",
        Question = "question",
        QuestionDismiss = "question-dismiss",
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum TicketButton<'a> {
    Start {
        key: &'a str,
        full: Option<bool>,
    },
    Build(&'a str),
    Mine(&'a str),
    Unblock(&'a str),
    Auto {
        key: &'a str,
        on: bool,
    },
    JiraMove {
        key: &'a str,
        point: &'a str,
        yes: bool,
    },
    Answer {
        key: &'a str,
        text: &'a str,
    },
    Mark {
        key: &'a str,
        marks: Vec<Value>,
    },
    Choose {
        key: &'a str,
        asked: Value,
    },
    Unclaim(&'a str),
    Decision {
        key: &'a str,
        text: &'a str,
        link: &'a str,
    },
    Stop(&'a str),
    Resume(&'a str),
    CommentSeen(&'a str),
    Steps {
        key: &'a str,
        does: &'a str,
        step: &'a str,
    },
    Question {
        key: &'a str,
        id: &'a str,
        text: &'a str,
        link: &'a str,
    },
    QuestionDismiss {
        key: &'a str,
        id: &'a str,
    },
}

impl<'a> TicketButton<'a> {
    pub fn parse(word: TicketWord, request: &'a Value) -> TicketButton<'a> {
        let key = text(request, "key");
        match word {
            TicketWord::Start => TicketButton::Start {
                key,
                full: request["full"].as_bool(),
            },
            TicketWord::Build => TicketButton::Build(key),
            TicketWord::Mine => TicketButton::Mine(key),
            TicketWord::Unblock => TicketButton::Unblock(key),
            TicketWord::Auto => TicketButton::Auto {
                key,
                on: yes(request, "on"),
            },
            TicketWord::JiraMove => TicketButton::JiraMove {
                key,
                point: text(request, "point"),
                yes: yes(request, "yes"),
            },
            TicketWord::Answer => TicketButton::Answer {
                key,
                text: text(request, "text"),
            },
            TicketWord::Mark => TicketButton::Mark {
                key,
                marks: request["marks"].as_array().cloned().unwrap_or_default(),
            },
            TicketWord::Choose => TicketButton::Choose {
                key,
                asked: json!({"id": request["id"], "question": request["question"], "choice": request["choice"]}),
            },
            TicketWord::Unclaim => TicketButton::Unclaim(key),
            TicketWord::Decision => TicketButton::Decision {
                key,
                text: text(request, "text"),
                link: text(request, "link"),
            },
            TicketWord::Stop => TicketButton::Stop(key),
            TicketWord::Resume => TicketButton::Resume(key),
            TicketWord::CommentSeen => TicketButton::CommentSeen(key),
            TicketWord::Steps => TicketButton::Steps {
                key,
                does: text(request, "does"),
                step: text(request, "step"),
            },
            TicketWord::Question => TicketButton::Question {
                key,
                id: text(request, "id"),
                text: text(request, "text"),
                link: text(request, "link"),
            },
            TicketWord::QuestionDismiss => TicketButton::QuestionDismiss {
                key,
                id: text(request, "id"),
            },
        }
    }

    pub fn said(word: TicketWord, rest: &'a [&'a str]) -> Parsed<TicketButton<'a>> {
        let wrong = || Steer::how_ticket(word);
        let on_off = |said: &str| Button::on_off(said).ok_or_else(wrong);
        let number = |said: &str| said.parse::<u64>().map_err(|_| wrong());
        let marked = |key, mark: Value| TicketButton::Mark {
            key,
            marks: vec![mark],
        };
        match (word, rest) {
            (TicketWord::Start, [key]) => Ok(TicketButton::Start { key, full: None }),
            (TicketWord::Start, [key, full]) => Ok(TicketButton::Start {
                key,
                full: Some(on_off(full)?),
            }),
            (TicketWord::Build, [key]) => Ok(TicketButton::Build(key)),
            (TicketWord::Mine, [key]) => Ok(TicketButton::Mine(key)),
            (TicketWord::Unblock, [key]) => Ok(TicketButton::Unblock(key)),
            (TicketWord::Auto, [key, on]) => Ok(TicketButton::Auto {
                key,
                on: on_off(on)?,
            }),
            (TicketWord::JiraMove, [key, point, yes]) => Ok(TicketButton::JiraMove {
                key,
                point,
                yes: match *yes {
                    "yes" => true,
                    "no" => false,
                    _ => return Err(wrong()),
                },
            }),
            (TicketWord::Answer, [key, text]) => Ok(TicketButton::Answer { key, text }),
            (TicketWord::Mark, [key, n, "accept"]) => {
                Ok(marked(key, json!({"n": number(n)?, "accept": true})))
            }
            (TicketWord::Mark, [key, n, "clear"]) => {
                Ok(marked(key, json!({"n": number(n)?, "clear": true})))
            }
            (TicketWord::Mark, [key, n, "answer", text]) => {
                Ok(marked(key, json!({"n": number(n)?, "text": text})))
            }
            (TicketWord::Question, [key, id, text]) => Ok(TicketButton::Question {
                key,
                id,
                text,
                link: "",
            }),
            (TicketWord::Question, [key, id, text, link]) => Ok(TicketButton::Question {
                key,
                id,
                text,
                link,
            }),
            (TicketWord::QuestionDismiss, [key, id]) => {
                Ok(TicketButton::QuestionDismiss { key, id })
            }
            (TicketWord::Choose, [key, id, question, choice]) => Ok(TicketButton::Choose {
                key,
                asked: json!({"id": id, "question": number(question)?, "choice": number(choice)?}),
            }),
            _ => Err(wrong()),
        }
    }

    pub const fn word(&self) -> TicketWord {
        match self {
            TicketButton::Start { .. } => TicketWord::Start,
            TicketButton::Build(_) => TicketWord::Build,
            TicketButton::Mine(_) => TicketWord::Mine,
            TicketButton::Unblock(_) => TicketWord::Unblock,
            TicketButton::Auto { .. } => TicketWord::Auto,
            TicketButton::JiraMove { .. } => TicketWord::JiraMove,
            TicketButton::Answer { .. } => TicketWord::Answer,
            TicketButton::Mark { .. } => TicketWord::Mark,
            TicketButton::Choose { .. } => TicketWord::Choose,
            TicketButton::Unclaim(_) => TicketWord::Unclaim,
            TicketButton::Decision { .. } => TicketWord::Decision,
            TicketButton::Stop(_) => TicketWord::Stop,
            TicketButton::Resume(_) => TicketWord::Resume,
            TicketButton::CommentSeen(_) => TicketWord::CommentSeen,
            TicketButton::Steps { .. } => TicketWord::Steps,
            TicketButton::Question { .. } => TicketWord::Question,
            TicketButton::QuestionDismiss { .. } => TicketWord::QuestionDismiss,
        }
    }

    pub fn key(&self) -> &'a str {
        match self {
            TicketButton::Build(key)
            | TicketButton::Mine(key)
            | TicketButton::Unblock(key)
            | TicketButton::Unclaim(key)
            | TicketButton::Stop(key)
            | TicketButton::Resume(key)
            | TicketButton::CommentSeen(key)
            | TicketButton::Start { key, .. }
            | TicketButton::Auto { key, .. }
            | TicketButton::JiraMove { key, .. }
            | TicketButton::Answer { key, .. }
            | TicketButton::Mark { key, .. }
            | TicketButton::Choose { key, .. }
            | TicketButton::Decision { key, .. }
            | TicketButton::Steps { key, .. }
            | TicketButton::Question { key, .. }
            | TicketButton::QuestionDismiss { key, .. } => key,
        }
    }
}

#[cfg(test)]
#[path = "tests/ticketbutton.rs"]
mod tests;
