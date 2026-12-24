#[cfg(test)]
use std::cell::Cell;
use std::collections::HashMap;

use prw_core::jira::Fail;
use serde_json::{json, Value};

use crate::mover::{PAST, STUCK};
use crate::path;
use crate::rules::standin::finish_order;
use crate::standing::{stuck, Owed};
use crate::step::{Column, Step};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DoneHand {
    pub left: bool,
    pub pressed: bool,
}

#[derive(Clone, Copy)]
pub struct MoveRow<'a> {
    pub key: &'a str,
    pub owes: bool,
    pub step: Option<Step>,
    pub finished: bool,
    pub story: Option<&'a str>,
    pub hand: DoneHand,
    pub status: &'a str,
    pub merged_at: Option<i64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DoneDue {
    pub last: bool,
    pub pressed: bool,
    pub standin: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Due<'a> {
    pub key: &'a str,
    pub step: Option<Step>,
    pub column: Column,
    pub owes: bool,
    pub done: DoneDue,
}

impl Due<'_> {
    pub fn keeps_owed(&self, owed: &Owed) -> bool {
        if self.step != Some(Step::Done) {
            return true;
        }
        (self.done.last && owed.point == "story" && owed.issue != self.key)
            || (self.done.pressed
                && matches!(owed.point, "merge" | "story")
                && owed.issue == self.key)
            || (self.done.standin && owed.point == "merge" && owed.issue == self.key)
    }
}

#[cfg(test)]
thread_local! {
    static ROWS_SEEN: Cell<usize> = const { Cell::new(0) };
}

pub struct DuePlan<'s, 'r, 't> {
    pub rows: &'s [MoveRow<'r>],
    pub target: Option<&'t str>,
}

impl<'r> DuePlan<'_, 'r, '_> {
    pub fn column_of(step: Step) -> Option<Column> {
        step.jira()
            .or((step == Step::NotYours).then_some(Column::Merged))
    }

    pub fn needs_left_by_hand(step: Option<Step>, owes: bool, finished: bool) -> bool {
        step == Some(Step::Done) && owes && finished
    }

    pub fn due(&self) -> Vec<Due<'r>> {
        let stories = self.by_story();
        self.rows
            .iter()
            .filter_map(|row| match row.step {
                Some(Step::Done) => {
                    let last = row.owes
                        && row.finished
                        && row
                            .story
                            .and_then(|story| stories.get(story))
                            .is_some_and(|subtasks| self.last_of(row.key, subtasks));
                    let by_hand = row.owes && row.finished && row.hand.left;
                    let pressed = row.owes && row.finished && row.hand.pressed;
                    let standin = row.owes && row.finished && self.at_target(row);
                    (last || by_hand || pressed || standin).then_some(Due {
                        key: row.key,
                        step: row.step,
                        column: Column::Merged,
                        owes: row.owes,
                        done: DoneDue {
                            last,
                            pressed,
                            standin,
                        },
                    })
                }
                Some(step) if row.owes => Some(Due {
                    key: row.key,
                    step: Some(step),
                    column: Self::column_of(step)?,
                    owes: row.owes,
                    done: DoneDue::default(),
                }),
                Some(Step::MovingJira | Step::YourCall) => Some(Due {
                    key: row.key,
                    step: row.step,
                    column: Column::Merged,
                    owes: row.owes,
                    done: DoneDue::default(),
                }),
                Some(_) => None,
                None => (row.owes && row.finished).then_some(Due {
                    key: row.key,
                    step: None,
                    column: Column::Merged,
                    owes: row.owes,
                    done: DoneDue::default(),
                }),
            })
            .collect()
    }

    fn by_story(&self) -> HashMap<&'r str, Vec<&MoveRow<'r>>> {
        #[cfg(test)]
        ROWS_SEEN.set(ROWS_SEEN.get() + self.rows.len());
        let mut stories: HashMap<&str, Vec<&MoveRow>> = HashMap::new();
        for row in self.rows {
            if let Some(story) = row.story {
                stories.entry(story).or_default().push(row);
            }
        }
        stories
    }

    fn at_target(&self, row: &MoveRow) -> bool {
        self.target
            .is_some_and(|status| path::plain(row.status) == path::plain(status))
    }

    fn last_of(&self, key: &str, subtasks: &[&MoveRow]) -> bool {
        #[cfg(test)]
        ROWS_SEEN.set(ROWS_SEEN.get() + 2 * subtasks.len());
        let this = subtasks.iter().find(|row| row.key == key);
        let key_at = this.is_some_and(|row| self.at_target(row));
        let merged_at = this.and_then(|row| row.merged_at);
        subtasks
            .iter()
            .filter(|other| other.key != key)
            .all(|other| match other.step {
                Some(Step::Local | Step::MovingJira | Step::YourCall | Step::Over) => false,
                Some(Step::Done) => {
                    if !other.finished {
                        return true;
                    }
                    match (key_at, self.at_target(other)) {
                        (true, false) => true,
                        (false, true) => false,
                        _ => {
                            finish_order(other.merged_at, other.key) < finish_order(merged_at, key)
                        }
                    }
                }
                _ => true,
            })
    }
}

pub struct CarryCheck<'a> {
    pub finished: bool,
    pub story: Option<&'a str>,
    pub subtask_is_row: bool,
    pub has_left_by_hand: bool,
}

impl CarryCheck<'_> {
    pub fn carries(&self) -> bool {
        self.finished && self.story.is_some() && !self.subtask_is_row && self.has_left_by_hand
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum LeftAction {
    Clear,
    Keep(String),
}

pub struct LeftCheck<'a> {
    pub closed: bool,
    pub done_in_jira: bool,
    pub hand_at: Option<&'a str>,
    pub jira_status: &'a str,
}

impl LeftCheck<'_> {
    pub fn decide(&self) -> LeftAction {
        if self.closed || self.done_in_jira {
            LeftAction::Clear
        } else {
            LeftAction::Keep(self.hand_at.unwrap_or(self.jira_status).to_string())
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum DeclineAction {
    NotNow,
    MarkDeclined(Value),
}

pub struct DeclineCheck<'a> {
    pub step: Option<Step>,
    pub owes_one: bool,
    pub point: &'a str,
    pub flag: &'a Value,
}

impl DeclineCheck<'_> {
    pub fn asked_flag(flag: &Value, point: &str) -> bool {
        (flag["state"] == "asked" || flag["state"] == "stuck") && flag["point"] == point
    }

    pub fn decide(&self) -> DeclineAction {
        if matches!(self.step, Some(Step::MovingJira | Step::YourCall)) && self.owes_one {
            return DeclineAction::NotNow;
        }
        let issue = self.flag["issue"].as_str().unwrap_or("");
        let mut declined = self.flag["declined"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        declined.push(json!(format!("{issue}:{}", self.point)));
        DeclineAction::MarkDeclined(
            json!({"column": self.flag["column"], "step": self.flag["step"], "state": "declined", "declined": declined}),
        )
    }
}

#[derive(Debug, PartialEq)]
pub enum AnswerOutcome {
    Stuck(Value),
    Moved {
        clear_left: bool,
        kept: Option<Value>,
        reply: String,
    },
    Failed(String),
}

pub struct AnswerCheck<'a> {
    pub flag: &'a Value,
    pub from_status: &'a str,
    pub target: &'a str,
    pub carry: bool,
}

impl AnswerCheck<'_> {
    pub fn decide(&self, moved: &Result<String, Fail>) -> AnswerOutcome {
        match moved {
            Ok(said) if said.starts_with(STUCK) => {
                AnswerOutcome::Stuck(stuck(self.flag.clone(), said, self.from_status))
            }
            Ok(said) => {
                let declined = &self.flag["declined"];
                let kept = declined
                    .as_array()
                    .is_some_and(|list| !list.is_empty())
                    .then(|| json!({"column": self.flag["column"], "step": self.flag["step"], "state": "declined", "declined": declined}));
                let reply = if said.starts_with(PAST) {
                    said.clone()
                } else {
                    String::new()
                };
                AnswerOutcome::Moved {
                    clear_left: self.carry,
                    kept,
                    reply,
                }
            }
            Err(fail) => AnswerOutcome::Failed(format!(
                "Move to {} failed: {}",
                self.target,
                fail.to_string().chars().take(200).collect::<String>()
            )),
        }
    }
}

pub struct MoveLine;

impl MoveLine {
    pub fn of(flag: &Value, step: Option<Step>) -> Option<Value> {
        let column = match step {
            Some(Step::Done) | None => Column::Merged,
            Some(step) => DuePlan::column_of(step)?,
        };
        if flag["state"] == "declined" || flag["column"] != column.word() {
            return None;
        }
        let words = flag["said"].as_str().unwrap_or("");
        let (text, hover) = words.split_once('\n').unwrap_or((words, ""));
        let asked =
            flag["state"] == "asked" || (flag["state"] == "stuck" && step == Some(Step::YourCall));
        Some(json!({"text": text, "hover": hover,
            "ask": if asked { json!({"point": flag["point"], "note": flag["note"] == true, "carry": flag["carry"] == true}) } else { Value::Null },
            "failed": text.starts_with("Move to"), "waits": flag["state"] == "waits",
            "href": flag["url"].as_str().filter(|url| !url.is_empty()), "stuck": text.starts_with(STUCK)}))
    }
}

#[cfg(test)]
#[path = "tests/movesdue.rs"]
mod tests;
