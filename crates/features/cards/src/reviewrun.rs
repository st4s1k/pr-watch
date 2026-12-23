use prw_action::action::ButtonWord;
use prw_answers::cardrun::RunStepInfo;
use prw_answers::mineparts::{FoldPress, PressAsk, Watch};
use prw_answers::myprs::{RunState, RunStep};
use prw_answers::reviewnote::BackgroundNote;
use prw_pr::lockline::STEPS;
use prw_types::{clock, PrNumber};
use serde_json::Value;

use crate::mineentry::{list, said, text, truthy};
use crate::reviewqueue::Short;
use crate::teammate::TeammateCard;

const PAUSE_TIP: &str = "Pause it: Esc in its session, which keeps its work; its worker takes the next PR, and it goes on next";
const RESUME_TIP: &str =
    "It goes on first, in its own session: at once with a free worker, else it asks how";
const STOP_TIP: &str = "End this review now: its session closes";

pub struct ReviewRun;

impl ReviewRun {
    fn review_typed(background: Option<&BackgroundNote>) -> Option<&BackgroundNote> {
        let background = background?;
        (background.reviewing() && Short::of_background(background).is_none()).then_some(background)
    }

    pub fn steps_typed(pr: &TeammateCard, now: i64) -> Vec<RunStep> {
        let Some(background) = Self::review_typed(pr.note.background.as_ref()) else {
            return Vec::new();
        };
        let seen = background
            .queued_at
            .as_deref()
            .and_then(clock::parse)
            .map_or_else(String::new, |at| format!("seen {}", clock::when(at, now)));
        let mut rows = vec![
            Self::row("Next check", RunState::Done, seen),
            Self::row("Queue", RunState::Done, Self::waited_typed(background)),
        ];
        let progress = pr.run.progress.as_ref();
        let held = background
            .paused
            .as_deref()
            .is_some_and(|at| !at.is_empty());
        if progress.is_some() {
            let head: String = pr.head.chars().take(7).collect();
            rows.push(Self::row("Get code", RunState::Done, head));
        } else {
            let state = if held { RunState::Held } else { RunState::Now };
            rows.push(Self::row("Get code", state, "starting the reviewer"));
        }
        let detail = progress.map_or("", |p| p.detail.as_str());
        let steps = progress.map_or(&[][..], |p| p.steps.as_slice());
        rows.extend(
            STEPS
                .iter()
                .enumerate()
                .map(|(at, name)| Self::review_step_typed(name, steps.get(at), detail, held)),
        );
        rows
    }

    fn waited_typed(background: &BackgroundNote) -> String {
        let queued = background.queued_at.as_deref().and_then(clock::parse);
        let begun = background.begun_at.as_deref().and_then(clock::parse);
        match (queued, begun) {
            (Some(queued), Some(begun)) => format!("waited {}", clock::span(begun - queued)),
            _ => String::new(),
        }
    }

    fn review_step_typed(
        name: &str,
        step: Option<&RunStepInfo>,
        detail: &str,
        held: bool,
    ) -> RunStep {
        let Some(step) = step else {
            return Self::row(name, RunState::Wait, "");
        };
        if step.state == "done" {
            Self::row(name, RunState::Done, "")
        } else if step.state == "skipped" {
            Self::row(name, RunState::Skip, step.why.as_deref().unwrap_or(""))
        } else if step.state == "working" {
            let said = detail.rsplit(" · ").next().filter(|said| !said.is_empty());
            let words = said.unwrap_or(&step.what);
            Self::row(
                name,
                if held { RunState::Held } else { RunState::Now },
                words,
            )
        } else {
            Self::row(name, RunState::Wait, "")
        }
    }

    pub fn session_typed(pr: &TeammateCard) -> Option<Watch> {
        let background = Self::review_typed(pr.note.background.as_ref())?;
        let id = background.session.as_deref().filter(|id| !id.is_empty())?;
        Some(Watch {
            id: id.to_string(),
            name: format!("{} #{}: its review session", pr.repo, pr.number),
        })
    }

    pub fn presses_for(
        repo: &str,
        number: PrNumber,
        background: Option<&BackgroundNote>,
        mine: bool,
    ) -> Vec<FoldPress> {
        let Some(background) = Self::review_typed(background) else {
            return Vec::new();
        };
        Self::build_presses(
            repo,
            number,
            background.activity.asking || background.activity.ending,
            background
                .paused
                .as_deref()
                .is_some_and(|at| !at.is_empty()),
            mine,
        )
    }

    fn build_presses(
        repo: &str,
        number: PrNumber,
        still: bool,
        paused: bool,
        mine: bool,
    ) -> Vec<FoldPress> {
        let go = if paused {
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
        Self::build_presses(
            text(&pr["repo"]),
            PrNumber::new(pr["number"].as_u64().unwrap_or(0)),
            truthy(&background["asking"]) || truthy(&background["ending"]),
            truthy(&background["paused"]),
            mine,
        )
    }
}

#[cfg(test)]
#[path = "tests/reviewrun.rs"]
mod tests;
