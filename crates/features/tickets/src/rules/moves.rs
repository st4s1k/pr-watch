use prw_core::jira::Fail;
use prw_core::state::State;
use serde_json::{json, Value};

use crate::columns::Columns;
use crate::decision::Action;
use crate::event::StepEvent;
use crate::mover::{Note, Qa, EMPTY_NOTE, PAST, STUCK};
use crate::path;
use crate::read;
use crate::rules::standin::{
    self, place_of, MainRun, OwnSubtask, Place, QaAnswer, StandIn, StandInInput,
};
use crate::standing::{reached, source, stuck, Owed, Standing};
use crate::step::{Column, Step};
use crate::storywait::Wait;

pub type Row = (Option<String>, String);

const WAY_EVERY: i64 = 15 * 60;

pub(crate) fn lowered(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or(String::new(), |first| {
        first.to_lowercase().chain(chars).collect()
    })
}

#[derive(Debug, PartialEq)]
pub enum Turn {
    Passed,
    At(String),
    Holds(Value),
    Blocked { wait_stands: bool },
    Way,
}

impl Turn {
    pub fn ends(&self) -> bool {
        matches!(self, Turn::Holds(_) | Turn::Blocked { .. } | Turn::Way)
    }
}

#[derive(Debug, PartialEq)]
pub struct Turned {
    pub turn: Turn,
    pub line: Option<String>,
    pub actions: Vec<Action>,
}

impl Turned {
    fn quiet(turn: Turn) -> Self {
        Self::said(turn, None)
    }

    fn said(turn: Turn, line: Option<String>) -> Self {
        Self {
            turn,
            line,
            actions: Vec::new(),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Need {
    Columns,
    Way(String),
    Wait,
    Qa,
    Carry,
    Move(String),
}

#[derive(Default)]
pub enum Fact<T> {
    #[default]
    Unread,
    Read(Option<T>),
}

impl<T> Fact<T> {
    fn read(&self, need: Need) -> Result<Option<&T>, Need> {
        match self {
            Fact::Unread => Err(need),
            Fact::Read(found) => Ok(found.as_ref()),
        }
    }

    pub fn found(&self) -> Option<&T> {
        match self {
            Fact::Unread => None,
            Fact::Read(found) => found.as_ref(),
        }
    }
}

#[derive(Default)]
pub struct Known {
    pub columns: Fact<Columns>,
    pub way: Option<Result<bool, Fail>>,
    pub wait: Fact<Wait>,
    pub qa: Option<Result<Qa, Fail>>,
    pub carried: Option<Result<(), Fail>>,
    pub moved: Option<Result<String, Fail>>,
}

pub struct Owing<'a> {
    pub owed: &'a Owed,
    pub carries: bool,
    pub wanted: &'a [(&'static str, Row)],
    pub before: Option<&'a Value>,
    pub at: &'a Standing,
    pub again: bool,
    pub full: bool,
    pub now: i64,
    pub standin: Option<StandInInput>,
}

enum StandInStep<'a> {
    Keep,
    Override(String, &'a str),
    Done(Turned),
}

impl<'a> Owing<'a> {
    fn flag(&self, state: &str, target: &str, said: &str) -> Value {
        let Owed { issue, point, .. } = self.owed;
        json!({"issue": issue, "point": point, "target": target, "state": state, "said": said, "url": "", "note": false, "from": "", "error": false, "at": self.now})
    }

    fn noted(&self, known: &Known, target: &str) -> Result<Result<Note, String>, Need> {
        let Owed { issue, point, .. } = self.owed;
        if *point != "merge" && *point != "story" {
            return Ok(Ok(Note::Target(target.to_string())));
        }
        Ok(match known.qa.as_ref().ok_or(Need::Qa)? {
            Ok(Qa::Cannot) => Ok(Note::Target("Closed".to_string())),
            Ok(Qa::Empty(link)) if *point == "story" => Ok(Note::Empty(link.clone())),
            Ok(_) => Ok(Note::Target(target.to_string())),
            Err(fail) => Err(format!("{issue}: its status comment was not read: {fail}")),
        })
    }

    fn standin_step(
        &self,
        known: &Known,
        columns: Option<&Columns>,
        merge_status: &str,
        mine: Option<&Value>,
    ) -> Result<StandInStep<'a>, Need> {
        let Owed { issue, point, .. } = self.owed;
        let Some(input) = (*point == "merge" && !self.carries)
            .then_some(self.standin.as_ref())
            .flatten()
        else {
            return Ok(StandInStep::Keep);
        };
        let story_row = self.wanted.iter().find(|(name, _)| *name == "story");
        let story_status = story_row.and_then(|(_, (s, _))| s.as_deref());
        let story_how = story_row.map_or("auto", |(_, (_, h))| h.as_str());
        let qa = match known.qa.as_ref() {
            None => None,
            Some(Ok(Qa::Can)) => Some(QaAnswer::Can),
            Some(Ok(Qa::Cannot)) => Some(QaAnswer::Cannot),
            Some(Ok(Qa::Empty(_))) => Some(QaAnswer::Empty),
            Some(Err(fail)) => {
                return Ok(StandInStep::Done(Turned::said(
                    Turn::Blocked { wait_stands: false },
                    Some(format!("{issue}: its status comment was not read: {fail}")),
                )));
            }
        };
        let run = match &known.wait {
            Fact::Unread => None,
            Fact::Read(None) => Some(MainRun::Green),
            Fact::Read(Some(_)) => Some(MainRun::Waiting),
        };
        let (own, this_place, story_reached) = match story_status {
            Some(target) => (
                input
                    .own
                    .iter()
                    .map(|sub| OwnSubtask {
                        key: sub.key.clone(),
                        finished: sub.finished,
                        merged_at: sub.merged_at,
                        place: place_of(columns, &sub.at, target),
                    })
                    .collect(),
                place_of(columns, self.at, target),
                input.story_moved || reached(columns, &input.story_at, target),
            ),
            None => (Vec::new(), Place::Before, false),
        };
        let ctx = standin::Context {
            finish_in_jira: input.finish_in_jira,
            story_yours: input.story_yours,
            story_status,
            merge_status: Some(merge_status),
            teammates: input.teammates,
            own: &own,
            this: issue.as_str(),
            this_place,
            story_reached,
        };
        match ctx.decide(qa, run) {
            StandIn::NeedQa => Err(Need::Qa),
            StandIn::NeedRun => Err(Need::Wait),
            StandIn::WaitRun => match known.wait.read(Need::Wait)? {
                Some(wait) => {
                    let target = story_status.unwrap_or(merge_status);
                    Ok(StandInStep::Done(self.waits(
                        wait,
                        self.flag("waits", target, ""),
                        mine,
                    )))
                }
                None => Ok(StandInStep::Keep),
            },
            StandIn::Stay => Ok(StandInStep::Done(Turned::quiet(Turn::Passed))),
            StandIn::StoryRow => Ok(match story_status {
                Some(target) => StandInStep::Override(target.to_string(), story_how),
                None => StandInStep::Keep,
            }),
            StandIn::AsToday => Ok(StandInStep::Keep),
        }
    }

    fn ask_or_move(
        &self,
        known: &Known,
        status: &str,
        how: &str,
        empty: Option<String>,
        mine: Option<&Value>,
    ) -> Result<Turned, Need> {
        let Owed {
            issue, words: why, ..
        } = self.owed;
        let same = mine.is_some_and(|flag| flag["state"] == "asked" && flag["target"] == status);
        if let Some(link) = empty {
            let mut asked = self.flag("asked", status, EMPTY_NOTE);
            (asked["note"], asked["url"]) = (json!(true), json!(link));
            let new = !(same && mine.is_some_and(|flag| flag["note"] == true));
            return Ok(Turned::said(
                Turn::Holds(asked),
                new.then(|| format!("{issue}: asks for its QA note")),
            ));
        }
        if same && !self.full && mine.is_some_and(|flag| flag["note"] != true) {
            return Ok(Turned::quiet(Turn::Holds(
                mine.cloned().unwrap_or_default(),
            )));
        }
        if how == "ask" && !self.full {
            let said = if self.carries {
                format!("Close {issue}? Its by-hand checks go to its story's For QA.")
            } else {
                format!("{}. Move it to {status}?", lowered(why))
            };
            let mut asked = self.flag("asked", status, &said);
            asked["carry"] = json!(self.carries);
            return Ok(Turned::said(
                Turn::Holds(asked),
                Some(format!("{issue}: asks to move to {status}")),
            ));
        }
        let moved = known
            .moved
            .as_ref()
            .ok_or_else(|| Need::Move(status.to_string()))?;
        Ok(self.made(moved, status))
    }

    fn declined(&self) -> bool {
        let Owed { issue, point, .. } = self.owed;
        let id = format!("{issue}:{point}");
        self.before.is_some_and(|flag| {
            flag["declined"]
                .as_array()
                .is_some_and(|list| list.iter().any(|one| *one == id.as_str()))
        })
    }

    fn done_in_jira(&self, status: &str) -> Option<Turned> {
        (self.at.category == read::DONE && !self.carries).then(|| {
            Turned::quiet(if path::plain(&self.at.status) == path::plain(status) {
                Turn::At(status.to_string())
            } else {
                Turn::Passed
            })
        })
    }

    fn held(&self, stuck: &Value, known: &Known) -> Result<Turned, Need> {
        let due = stuck["wayAt"]
            .as_i64()
            .is_none_or(|at| self.now - at >= WAY_EVERY);
        if !self.again || !due {
            return Ok(Turned::quiet(Turn::Holds(stuck.clone())));
        }
        let (issue, target) = (&self.owed.issue, stuck["target"].as_str().unwrap_or(""));
        let way = known
            .way
            .as_ref()
            .ok_or_else(|| Need::Way(target.to_string()))?;
        Ok(match way {
            Ok(true) => {
                let line = format!("{issue}: Jira offers a way to {target} again");
                Turned::said(Turn::Way, Some(line))
            }
            Ok(false) => {
                let mut asked = stuck.clone();
                asked["wayAt"] = json!(self.now);
                Turned::quiet(Turn::Holds(asked))
            }
            Err(_) => Turned::quiet(Turn::Holds(stuck.clone())),
        })
    }

    pub fn decide(&self, known: &Known) -> Result<Turned, Need> {
        let Owed { issue, point, .. } = self.owed;
        let row: &str = if self.carries { "merge" } else { point };
        let Some((_, (Some(status), how))) = self.wanted.iter().find(|(name, _)| *name == row)
        else {
            return Ok(Turned::quiet(Turn::Passed));
        };
        let how = if self.carries { "ask" } else { how };
        let mine = self
            .before
            .filter(|flag| flag["issue"] == issue.as_str() && flag["point"] == *point);
        if self.declined() {
            return Ok(Turned::quiet(Turn::Passed));
        }
        let at = self.at;
        let columns = known.columns.read(Need::Columns)?;
        let passed = |target: &str| reached(columns, at, target);
        if let Some(stuck) = mine.filter(|flag| {
            flag["state"] == "stuck"
                && flag["from"] == at.status.as_str()
                && !flag["target"].as_str().is_some_and(passed)
        }) {
            return self.held(stuck, known);
        }
        if let Some(turned) = self.done_in_jira(status) {
            return Ok(turned);
        }
        let (status, how, standin_checked) =
            match self.standin_step(known, columns, status, mine)? {
                StandInStep::Done(turned) => return Ok(turned),
                StandInStep::Override(target, target_how) => (target, target_how, true),
                StandInStep::Keep => (status.clone(), how, false),
            };
        let waiting = if *point == "story" {
            known.wait.read(Need::Wait)?
        } else {
            None
        };
        if let Some(wait) = waiting {
            let target = if passed(&status) {
                self.noted(known, &status)?.map(|note| note.target(&status))
            } else {
                Ok(status.clone())
            };
            match target {
                Ok(target) if passed(&target) => {}
                Ok(_) => return Ok(self.waits(wait, self.flag("waits", &status, ""), mine)),
                Err(line) => {
                    return Ok(Turned::said(
                        Turn::Blocked { wait_stands: true },
                        Some(line),
                    ))
                }
            }
        }
        let mut empty = None;
        let status = if standin_checked {
            status
        } else {
            match self.noted(known, &status)? {
                Ok(Note::Target(target)) => target,
                Ok(Note::Empty(link)) => {
                    empty = Some(link);
                    status
                }
                Err(line) => {
                    return Ok(Turned::said(
                        Turn::Blocked { wait_stands: false },
                        Some(line),
                    ))
                }
            }
        };
        if path::plain(&at.status) == path::plain(&status) {
            if self.carries {
                if let Err(fail) = known.carried.as_ref().ok_or(Need::Carry)? {
                    let line = format!("{issue}: its by-hand checks were not carried: {fail}");
                    return Ok(Turned::said(
                        Turn::Blocked { wait_stands: false },
                        Some(line),
                    ));
                }
            }
            return Ok(Turned::quiet(Turn::At(status)));
        }
        if passed(&status) {
            return Ok(Turned::quiet(Turn::Passed));
        }
        self.ask_or_move(known, &status, how, empty, mine)
    }

    fn waits(&self, wait: &Wait, mut flag: Value, before: Option<&Value>) -> Turned {
        let key = &self.owed.issue;
        let (said, url) = wait.said(flag["at"].as_i64().unwrap_or(0));
        let mut actions = Vec::new();
        if let Wait::Unread(fail) = wait {
            actions.push(Action::Report {
                source: source(key),
                what: format!("{key}: main's run of its last merge was not read"),
                detail: fail.clone(),
                hint: Some(AGAIN.into()),
            });
        }
        let new = before.is_none_or(|one| one["said"] != said.as_str());
        let line = new.then(|| format!("{key}: {}", lowered(&said)));
        flag["said"] = json!(said);
        flag["url"] = json!(url);
        flag["error"] = json!(!actions.is_empty());
        Turned {
            turn: Turn::Holds(flag),
            line,
            actions,
        }
    }

    fn made(&self, moved: &Result<String, Fail>, status: &str) -> Turned {
        let key = &self.owed.issue;
        match moved {
            Ok(said) if said.starts_with(STUCK) => Turned::said(
                Turn::Holds(stuck(self.flag("stuck", status, ""), said, &self.at.status)),
                Some(format!("{key}: {}", said.lines().next().unwrap_or(""))),
            ),
            Ok(said) if said.starts_with(PAST) => Turned::quiet(Turn::Passed),
            Ok(said) => Turned::said(
                Turn::At(status.to_string()),
                Some(format!("{key}: {}", said.lines().next().unwrap_or(""))),
            ),
            Err(fail) => {
                let what = format!("{key}: its move to {status} in Jira failed");
                let said = format!(
                    "Move to {status} failed: {}; tried again at the next check",
                    fail.to_string().chars().take(200).collect::<String>()
                );
                let mut failed = self.flag("failed", status, &said);
                failed["error"] = json!(true);
                Turned {
                    turn: Turn::Holds(failed),
                    line: Some(what.clone()),
                    actions: vec![Action::Report {
                        source: source(key),
                        what,
                        detail: fail.to_string(),
                        hint: Some(AGAIN.into()),
                    }],
                }
            }
        }
    }
}

const AGAIN: &str = "It is tried again at the next check.";

#[derive(Debug, PartialEq)]
pub struct Left {
    pub hand_at: Option<String>,
    pub closed: bool,
}

#[derive(Debug, PartialEq)]
pub struct Settled {
    pub flag: Option<Value>,
    pub recovered: bool,
    pub left: Option<Left>,
    pub next: Option<(StepEvent, String)>,
}

pub struct Settle<'a> {
    pub step: Option<Step>,
    pub column: Column,
    pub kept: Option<&'a Value>,
    pub turns: &'a [(&'a str, Turn)],
    pub carries: bool,
}

pub fn before(kept: Option<&Value>, column: Column) -> Option<&Value> {
    kept.filter(|flag| flag["column"] == column.word())
}

impl Settle<'_> {
    pub fn decide(&self) -> Settled {
        let (mut holds, mut blocked, mut keeps, mut way) = (None, false, None, false);
        let mut hand_at = None;
        for (point, turn) in self.turns {
            match turn {
                Turn::Passed => {}
                Turn::At(status) => {
                    if *point == "hand" {
                        hand_at = Some(status.clone());
                    }
                }
                Turn::Holds(flag) => {
                    holds = Some(flag.clone());
                    break;
                }
                Turn::Blocked { wait_stands } => {
                    blocked = true;
                    keeps = Some(*wait_stands);
                    break;
                }
                Turn::Way => {
                    way = true;
                    break;
                }
            }
        }
        let before = before(self.kept, self.column);
        let closed = hand_at.is_some() && self.carries;
        let asking = holds.as_ref().is_some_and(|flag| flag["carry"] == true);
        let declined = before.map_or(json!([]), |flag| flag["declined"].clone());
        let flag = match keeps {
            Some(wait_stands) => before
                .filter(|flag| wait_stands || flag["state"] != "waits")
                .cloned(),
            None => holds.filter(|_| !way),
        };
        let recovered = self.kept.is_some_and(|flag| flag["error"] == true)
            && !flag.as_ref().is_some_and(|flag| flag["error"] == true);
        let column = self.column.word();
        let step_id = self.step.map_or("", |step| step.def().id);
        let flag = match flag {
            Some(mut flag) => {
                flag["column"] = json!(column);
                flag["step"] = json!(step_id);
                flag["declined"] = declined;
                Some(flag)
            }
            None if declined.as_array().is_some_and(|list| !list.is_empty()) => Some(
                json!({"column": column, "step": step_id, "state": "declined", "declined": declined}),
            ),
            None => None,
        };
        let stuck = flag.as_ref().filter(|flag| flag["state"] == "stuck");
        let settled = !blocked && flag.as_ref().is_none_or(|flag| flag["state"] == "declined");
        let next = match (self.step, stuck) {
            (Some(Step::MovingJira), Some(flag)) => {
                let said = flag["said"].as_str().unwrap_or("");
                let why = said.lines().next().unwrap_or("").to_string();
                Some((StepEvent::NoWay, why))
            }
            (Some(Step::YourCall), _) if way => {
                Some((StepEvent::Way, "Jira offers a way again".to_string()))
            }
            (Some(Step::MovingJira | Step::YourCall), _) if settled => {
                Some((StepEvent::InJira, "Jira is at its status".to_string()))
            }
            _ => None,
        };
        let left = (self.step == Some(Step::Done)
            || asking
            || matches!(next, Some((StepEvent::InJira, _))))
        .then_some(Left { hand_at, closed });
        Settled {
            flag,
            recovered,
            left,
            next,
        }
    }
}

#[cfg(test)]
#[path = "tests/moves.rs"]
mod tests;
