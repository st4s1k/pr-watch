use prw_action::action::ButtonWord;
use prw_answers::mineparts::{FoldPress, PressAsk, Watch};
use prw_answers::myprs::{RunState, RunStep};
use prw_pr::lockline::STEPS;
use prw_types::clock;
use serde_json::Value;

use crate::mineentry::{list, said, text, truthy};
use crate::reviewqueue::Short;

const PAUSE_TIP: &str = "Pause it: Esc in its session, which keeps its work; its worker takes the next PR, and it goes on next";
const RESUME_TIP: &str =
    "It goes on first, in its own session: at once with a free worker, else it asks how";
const STOP_TIP: &str = "End this review now: its session closes";

pub struct ReviewRun;

impl ReviewRun {
    fn review(pr: &Value) -> Option<&Value> {
        let background = &pr["background"];
        (background["phase"] == "reviewing" && Short::of(background).is_none())
            .then_some(background)
    }

    fn row(name: &str, state: RunState, words: impl Into<String>) -> RunStep {
        RunStep {
            name: name.to_string(),
            state,
            words: words.into(),
        }
    }

    pub fn steps(pr: &Value, now: i64) -> Vec<RunStep> {
        let Some(background) = Self::review(pr) else {
            return Vec::new();
        };
        let seen = said(&background["queuedAt"], now);
        let seen = if seen.is_empty() {
            seen
        } else {
            format!("seen {seen}")
        };
        let mut rows = vec![
            Self::row("Next check", RunState::Done, seen),
            Self::row("Queue", RunState::Done, Self::waited(background)),
        ];
        let progress = &background["progress"];
        let held = truthy(&background["paused"]);
        if truthy(progress) {
            let head: String = text(&pr["head"]).chars().take(7).collect();
            rows.push(Self::row("Get code", RunState::Done, head));
        } else {
            let state = if held { RunState::Held } else { RunState::Now };
            rows.push(Self::row("Get code", state, "starting the reviewer"));
        }
        rows.extend(STEPS.iter().enumerate().map(|(at, name)| {
            let step = list(&progress["steps"]).get(at).unwrap_or(&Value::Null);
            Self::review_step(name, step, text(&progress["detail"]), held)
        }));
        rows
    }

    fn waited(background: &Value) -> String {
        let at = |key: &str| clock::parse(text(&background[key]));
        match (at("queuedAt"), at("begunAt")) {
            (Some(queued), Some(begun)) => format!("waited {}", clock::span(begun - queued)),
            _ => String::new(),
        }
    }

    fn review_step(name: &str, step: &Value, detail: &str, held: bool) -> RunStep {
        match text(&step["state"]) {
            "done" => Self::row(name, RunState::Done, ""),
            "skipped" => Self::row(name, RunState::Skip, text(&step["why"])),
            "working" => {
                let said = detail.rsplit(" · ").next().filter(|said| !said.is_empty());
                let words = said.unwrap_or_else(|| text(&step["what"]));
                Self::row(
                    name,
                    if held { RunState::Held } else { RunState::Now },
                    words,
                )
            }
            _ => Self::row(name, RunState::Wait, ""),
        }
    }

    pub fn session(pr: &Value) -> Option<Watch> {
        let background = Self::review(pr)?;
        let id = text(&background["session"]);
        if id.is_empty() {
            return None;
        }
        let (repo, number) = (text(&pr["repo"]), pr["number"].as_i64().unwrap_or(0));
        Some(Watch {
            id: id.to_string(),
            name: format!("{repo} #{number}: its review session"),
        })
    }

    pub fn presses(pr: &Value, mine: bool) -> Vec<FoldPress> {
        let Some(background) = Self::review(pr) else {
            return Vec::new();
        };
        let still = truthy(&background["asking"]) || truthy(&background["ending"]);
        let go = if truthy(&background["paused"]) {
            Some((ButtonWord::ReviewResume, "Resume", RESUME_TIP.to_string()))
        } else if !still {
            let lock = if mine {
                ""
            } else {
                ". Its lock stays on GitHub"
            };
            Some((
                ButtonWord::ReviewPause,
                "Pause",
                format!("{PAUSE_TIP}{lock}"),
            ))
        } else {
            None
        };
        let (repo, number) = (text(&pr["repo"]), pr["number"].as_i64().unwrap_or(0));
        let sub = if mine {
            ButtonWord::REVIEW_STOP_MINE
        } else {
            ButtonWord::REVIEW_STOP_THEIRS
        };
        let ends = if mine {
            ""
        } else {
            ", its claim and its lock come off"
        };
        let stop = FoldPress {
            word: ButtonWord::ReviewStop.as_str().to_string(),
            words: "Stop".to_string(),
            tip: format!("{STOP_TIP}{ends}"),
            ask: Some(PressAsk {
                title: format!("Stop the review of {repo} #{number}?"),
                sub: sub.to_string(),
            }),
        };
        let go = go.map(|(word, words, tip)| FoldPress {
            word: word.as_str().to_string(),
            words: words.to_string(),
            tip,
            ask: None,
        });
        go.into_iter().chain([stop]).collect()
    }
}

#[cfg(test)]
#[path = "tests/reviewrun.rs"]
mod tests;
