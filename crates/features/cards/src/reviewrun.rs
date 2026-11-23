//! A running review as a card draws it, worked out from one status entry of any card (My PRs now, others' PRs in a
//! later part): the nine steps of its bar and step list, the presses beside them (Pause or Resume, and Stop with its
//! question) and the session that runs it. The first three steps are the queue's own: Next check, Queue and Get code;
//! the six after them are the review's own, as `background.progress` keeps them. A short pass (a failing check's, a
//! conflict's) is no review, so it has none of these.
use prw_core::action::ButtonWord;
use prw_core::clock;
use prw_pr::lockline::STEPS;
use serde_json::{json, Value};

use crate::mineentry::{list, said, text, truthy};

const PAUSE_TIP: &str = "Pause it: Esc in its session, which keeps its work; its worker takes the next PR, and it goes on next";
const RESUME_TIP: &str =
    "It goes on first, in its own session: at once with a free worker, else it asks how";
const STOP_TIP: &str = "End this review now: its session closes";

pub struct ReviewRun;

impl ReviewRun {
    /// The background of a review that runs; none for any other card, and none for a short pass.
    fn review(pr: &Value) -> Option<&Value> {
        let background = &pr["background"];
        let short = truthy(&background["checks"]) || truthy(&background["conflict"]);
        (background["phase"] == "reviewing" && !short).then_some(background)
    }

    fn row(name: &str, state: &str, words: impl Into<String>) -> Value {
        json!({"name": name, "state": state, "words": words.into()})
    }

    /// The nine rows `{name, state, words}`, state one of `done`, `now`, `held` (the running step of a paused review),
    /// `wait` and `skip`; none when no review runs.
    pub fn steps(pr: &Value, now: i64) -> Value {
        let Some(background) = Self::review(pr) else {
            return json!([]);
        };
        let seen = said(&background["queuedAt"], now);
        let seen = if seen.is_empty() {
            seen
        } else {
            format!("seen {seen}")
        };
        let mut rows = vec![
            Self::row("Next check", "done", seen),
            Self::row("Queue", "done", Self::waited(background)),
        ];
        let progress = &background["progress"];
        let held = truthy(&background["paused"]) || truthy(&background["pausing"]);
        if truthy(progress) {
            let head: String = text(&pr["head"]).chars().take(7).collect();
            rows.push(Self::row("Get code", "done", head));
        } else {
            let state = if held { "held" } else { "now" };
            rows.push(Self::row("Get code", state, "starting the reviewer"));
        }
        rows.extend(STEPS.iter().enumerate().map(|(at, name)| {
            let step = list(&progress["steps"]).get(at).unwrap_or(&Value::Null);
            Self::review_step(name, step, text(&progress["detail"]), held)
        }));
        json!(rows)
    }

    /// "waited 30 s": how long the review stood in line; "" when either time is unknown.
    fn waited(background: &Value) -> String {
        let at = |key: &str| clock::parse(text(&background[key]));
        match (at("queuedAt"), at("begunAt")) {
            (Some(queued), Some(begun)) => format!("waited {}", clock::span(begun - queued)),
            _ => String::new(),
        }
    }

    /// One of the review's six steps. The running one says its lock's last words, else what the step does.
    fn review_step(name: &str, step: &Value, detail: &str, held: bool) -> Value {
        match text(&step["state"]) {
            "done" => Self::row(name, "done", ""),
            "skipped" => Self::row(name, "skip", text(&step["why"])),
            "working" => {
                let said = detail.rsplit(" · ").next().filter(|said| !said.is_empty());
                let words = said.unwrap_or_else(|| text(&step["what"]));
                Self::row(name, if held { "held" } else { "now" }, words)
            }
            _ => Self::row(name, "wait", ""),
        }
    }

    /// The session that runs the review, `{id, name}`, for the window's Open terminal; null while it has none yet and for
    /// any card with no review running.
    pub fn session(pr: &Value) -> Value {
        let Some(background) = Self::review(pr) else {
            return Value::Null;
        };
        let id = text(&background["session"]);
        if id.is_empty() {
            return Value::Null;
        }
        let (repo, number) = (text(&pr["repo"]), pr["number"].as_i64().unwrap_or(0));
        json!({"id": id, "name": format!("{repo} #{number}: its review session")})
    }

    /// The presses of a running review, `{do, words, tip, ask?}`: Pause (Resume once paused) and Stop. A review that is
    /// pausing, ending or may ask you a question offers Stop only: Esc would answer it. `mine`: a private review of your
    /// own PR, which has nothing on GitHub to take off.
    pub fn presses(pr: &Value, mine: bool) -> Value {
        let Some(background) = Self::review(pr) else {
            return json!([]);
        };
        let still = ["pausing", "asking", "ending"]
            .iter()
            .any(|key| truthy(&background[*key]));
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
        let stop = json!({
            "do": ButtonWord::ReviewStop.as_str(), "words": "Stop", "tip": format!("{STOP_TIP}{ends}"),
            "ask": {"title": format!("Stop the review of {repo} #{number}?"), "sub": sub},
        });
        let go =
            go.map(|(word, words, tip)| json!({"do": word.as_str(), "words": words, "tip": tip}));
        json!(go.into_iter().chain([stop]).collect::<Vec<_>>())
    }
}

#[cfg(test)]
#[path = "tests/reviewrun.rs"]
mod tests;
