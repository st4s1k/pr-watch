use serde_json::{json, Value};

use crate::order::ENDED;
use crate::rules::auto::AutoPlan;

pub const RUNNING: [&str; 4] = ["read", "plan", "build", "test"];
pub const ACTIVE: [&str; 5] = ["read", "plan", "plan_ready", "build", "test"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChildCategory {
    Startable,
    Done,
    Other,
}

pub struct StoryChild<'a> {
    pub key: &'a str,
    pub category: ChildCategory,
    pub blocked: bool,
    pub step_id: Option<&'a str>,
    pub nobody: bool,
}

impl StoryChild<'_> {
    fn is_open(&self) -> bool {
        if self.step_id.is_some_and(|id| ENDED.contains(&id)) {
            return false;
        }
        if self.blocked {
            self.step_id.is_some_and(|id| ACTIVE.contains(&id))
        } else {
            self.step_id.is_some() || self.category == ChildCategory::Startable
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum StoryStartChoice {
    LoneTicket,
    NoOpenSubtask,
    FirstAndWaiting { first: String, waiting: Vec<String> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopSubtask {
    StopSession,
    ForgetWait,
    Skip,
}

pub struct NotStopped {
    pub key: String,
    pub why: String,
}

pub struct ShownTurn {
    pub key: String,
    pub turn: Value,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoryStartButton {
    pub label: String,
    pub title: String,
    pub primary: bool,
}

pub struct StoryShown {
    pub turns: Vec<ShownTurn>,
    pub stop: bool,
    pub start_button: Option<StoryStartButton>,
}

pub struct StoryPlan;

impl StoryPlan {
    pub fn live<'a>(turns: &[&'a str], children: &[StoryChild<'a>]) -> Vec<&'a str> {
        turns
            .iter()
            .copied()
            .filter(|key| {
                children
                    .iter()
                    .find(|child| child.key == *key)
                    .is_some_and(|child| child.category != ChildCategory::Done)
            })
            .collect()
    }

    pub fn open<'a>(live: &[&'a str], children: &[StoryChild<'a>]) -> Vec<&'a str> {
        live.iter()
            .copied()
            .filter(|key| {
                children
                    .iter()
                    .find(|child| child.key == *key)
                    .is_none_or(StoryChild::is_open)
            })
            .collect()
    }

    pub fn start_choice(
        has_children: bool,
        turns: &[&str],
        children: &[StoryChild<'_>],
    ) -> StoryStartChoice {
        if !has_children {
            return StoryStartChoice::LoneTicket;
        }
        let live = Self::live(turns, children);
        let open = Self::open(&live, children);
        if open.is_empty() {
            return StoryStartChoice::NoOpenSubtask;
        }
        StoryStartChoice::FirstAndWaiting {
            first: open[0].to_string(),
            waiting: Self::unstarted_after_first(&open, children)
                .map(String::from)
                .collect(),
        }
    }

    fn unstarted_after_first<'a>(
        open: &'a [&'a str],
        children: &'a [StoryChild<'_>],
    ) -> impl Iterator<Item = &'a str> {
        open.iter().skip(1).copied().filter(move |key| {
            children
                .iter()
                .find(|child| child.key == *key)
                .is_none_or(|child| child.step_id.is_none())
        })
    }

    pub fn stop_action(step_id: &str) -> StopSubtask {
        if RUNNING.contains(&step_id) {
            StopSubtask::StopSession
        } else if step_id == "waits" {
            StopSubtask::ForgetWait
        } else {
            StopSubtask::Skip
        }
    }

    pub fn stop_reply(key: &str, stopped: usize) -> Option<String> {
        (stopped > 0).then(|| format!("{key}: stopped, {stopped} subtask(s)"))
    }

    pub fn stop_reply_partly(key: &str, stopped: usize, left: &[NotStopped]) -> String {
        let named: Vec<String> = left
            .iter()
            .map(|one| format!("{}, {}", one.key, one.why))
            .collect();
        format!(
            "{key}: {stopped} stopped. Not stopped: {}",
            named.join("; ")
        )
    }

    pub fn build_it_refusal(key: &str, step_word: Option<&str>) -> String {
        format!(
            "{key} is {}: Build it takes a plan that is ready",
            step_word.unwrap_or("not started")
        )
    }

    fn start_button(
        first: &str,
        open: &[&str],
        story_began: bool,
        children: &[StoryChild<'_>],
    ) -> StoryStartButton {
        let has_work = story_began
            || children.iter().any(|child| {
                child.category == ChildCategory::Done || child.step_id.is_some() || !child.nobody
            });
        let queued = Self::unstarted_after_first(open, children).count();
        StoryStartButton {
            label: if has_work {
                format!("Start {first}")
            } else {
                "Start".into()
            },
            title: match queued {
                0 => format!("Starts {first}"),
                more => format!("Starts {first} and queues {more} more"),
            },
            primary: !has_work,
        }
    }

    pub fn shown(
        story_done: bool,
        story_began: bool,
        turns: &[&str],
        children: &[StoryChild<'_>],
    ) -> StoryShown {
        let live = Self::live(turns, children);
        let open = Self::open(&live, children);
        let step_of = |key: &str| {
            children
                .iter()
                .find(|child| child.key == key)
                .and_then(|child| child.step_id)
        };
        let first = open.first().copied();
        let waiting_on_first = first.is_some_and(|first| step_of(first).is_some());
        let shown_turns = open
            .iter()
            .enumerate()
            .map(|(at, key)| {
                let next = waiting_on_first && at == 1;
                let before = at.checked_sub(1).map(|before| open[before]);
                ShownTurn {
                    key: (*key).to_string(),
                    turn: Self::turn(at + 1, step_of(key), next, before),
                }
            })
            .collect();
        let stop = live
            .iter()
            .any(|key| step_of(key).is_some_and(|step| RUNNING.contains(&step)));
        let startable = first.is_some_and(|key| {
            children
                .iter()
                .find(|child| child.key == key)
                .is_some_and(|c| {
                    c.category == ChildCategory::Startable
                        && !c.blocked
                        && c.step_id.is_none()
                        && c.nobody
                })
        });
        StoryShown {
            turns: shown_turns,
            stop,
            start_button: first
                .filter(|_| !story_done && startable)
                .map(|key| Self::start_button(key, &open, story_began, children)),
        }
    }

    pub fn turn(place: usize, step: Option<&str>, next: bool, before: Option<&str>) -> Value {
        let after = before.unwrap_or("");
        match step {
            None if place == 1 => json!({"place": "1st", "text": "Starts first, with the story"}),
            Some("waits") if next => {
                json!({"place": "next", "text": format!("Starts when {after}'s PR opens")})
            }
            None | Some("waits") => {
                json!({"place": AutoPlan::ordinal(place), "text": format!("Waits for {after}")})
            }
            Some(_) => json!({"place": AutoPlan::ordinal(place), "text": ""}),
        }
    }
}

#[cfg(test)]
#[path = "tests/storystart.rs"]
mod tests;
