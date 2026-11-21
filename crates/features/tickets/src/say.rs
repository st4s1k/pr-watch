//! A ticket card's owner line, the words the page prints under a subtask and on a story's group card: where PR Watch's
//! work on the ticket is and whose move it is. `owner` is "You:" while it waits for you, else "Nothing for you now:";
//! `say` goes lowercase-first after it; `tone` is "you", "run", or "" once the delivery is done.

use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use serde_json::{json, Value};

use crate::claims::Claims;
use crate::dialog::Dialog;
use crate::ended::Ended;
use crate::moves::{lowered, Moves};
use crate::plan::Plan;
use crate::prs::Pr;
use crate::question::Question;
use crate::step::Step;
use crate::ticket::Ticket;

const YOU: &str = "You:";
const NOT_YOU: &str = "Nothing for you now:";

/// The owner line of the ticket `key`: its `plan` and its `prs`, the folders of `state_dir`.
pub struct OwnerLine<'a> {
    pub state_dir: &'a StateDir,
    pub key: &'a str,
    pub plan: &'a Plan,
    pub prs: &'a [Pr],
}

impl OwnerLine<'_> {
    /// How many acceptance criteria: "1 criterion", "4 criteria".
    fn criteria(number: usize) -> String {
        match number {
            1 => "1 criterion".into(),
            many => format!("{many} criteria"),
        }
    }

    /// When a question is asked: before the plan, before the build, or while it builds.
    fn when(step: Option<&str>) -> &'static str {
        match step {
            None | Some("read" | "plan" | "waits") => "before it plans the build",
            Some("plan_ready") => "before the build",
            Some(_) => "while it builds",
        }
    }

    fn building(plan: &Plan) -> String {
        let done = plan
            .criteria
            .iter()
            .filter(|one| one.status == "done")
            .count();
        if plan.criteria.is_empty() {
            "it builds the change.".into()
        } else {
            format!(
                "it builds the change, {done} of {}.",
                Self::criteria(plan.criteria.len())
            )
        }
    }

    fn opened(prs: &[Pr]) -> String {
        prs.iter()
            .find(|pr| pr.open())
            .map_or("it opens the PR.".into(), |pr| {
                format!("PR #{} is open.", pr.number)
            })
    }

    fn finishing(conn: &Connection, key: &str, prs: &[Pr]) -> String {
        let session = Ticket::of(conn, key)
            .sessions(conn)
            .into_iter()
            .next()
            .map_or("no session".to_string(), |one| one.job);
        match prs.iter().find(|pr| pr.merged) {
            Some(pr) => format!("#{} merged · after-merge waits · {session}", pr.number),
            None => format!("its PR merged · after-merge waits · {session}"),
        }
    }

    /// The words of a ticket at Moving in Jira, and whether they wait for you: its flag's, or none yet.
    fn moving(conn: &Connection, key: &str) -> (String, bool) {
        let Some(flag) = Moves::line(conn, key, Some(Step::MovingJira)) else {
            return ("moving in Jira.".to_string(), false);
        };
        let said = lowered(flag["text"].as_str().unwrap_or(""));
        (
            format!("moving in Jira · {said}"),
            flag["ask"].is_object() || flag["stuck"] == true,
        )
    }

    /// The reason of the own task `key` was handed back as, while it is at Not yours, Moving in Jira or done.
    fn own_task_of(conn: &Connection, key: &str, step: Option<&str>) -> Option<String> {
        matches!(step, Some("not_yours" | "moving_jira" | "done"))
            .then(|| Claims::own_task(conn, key))
            .flatten()
    }

    /// The card's {"say", "owner", "tone"} for `key`: the delivery's end first, then what waits for you (Claude Code's
    /// dialog, a question), then the step it is on.
    pub fn of(&self, conn: &Connection) -> Value {
        let Self {
            state_dir,
            key,
            plan,
            prs,
        } = *self;
        let step = Ticket::of(conn, key).step_word();
        let step = step.as_deref();
        let ended = Ended { state_dir };
        let (say, yours) = if let Some(why) = Self::own_task_of(conn, key, step) {
            (format!("your own task · {why}."), true)
        } else if step == Some("done") {
            return json!({"say": "the delivery is done.", "owner": NOT_YOU, "tone": ""});
        } else if step == Some("stopped") {
            (
                "you stopped it. Resume goes on from its plan.".to_string(),
                true,
            )
        } else if step == Some("moving_jira") {
            Self::moving(conn, key)
        } else if ended.of(conn, key).is_some() {
            (
                "its session ended. Resume goes on from its plan.".to_string(),
                true,
            )
        } else if step == Some("not_yours") {
            (
                "it is not yours now: PR Watch leaves it alone.".to_string(),
                true,
            )
        } else if Dialog::of(conn, key).is_some() {
            ("pick an answer in its window.".to_string(), true)
        } else if Question::asked(conn, key).is_some() {
            let many = Question::all(conn, key).len();
            let words = if many > 1 {
                format!("answer its {many} questions.")
            } else {
                format!("answer its question {}.", Self::when(step))
            };
            (words, true)
        } else if let Some(session) = Ticket::of(conn, key).starting(conn) {
            (format!("its {} session is starting.", session.kind), false)
        } else {
            match step {
                None | Some("read") => (
                    "it reads the ticket and writes the plan.".to_string(),
                    false,
                ),
                Some("plan") => ("it writes the plan.".to_string(), false),
                Some("waits") => ("it waits for a subtask to finish.".to_string(), false),
                Some("plan_ready") => (
                    format!(
                        "its plan is ready, {}. Build it starts the build.",
                        Self::criteria(plan.criteria.len())
                    ),
                    true,
                ),
                Some("build") => (Self::building(plan), false),
                Some("test") => ("it runs the repo's tests.".to_string(), false),
                Some("pr") => (Self::opened(prs), false),
                Some("finishing") => (Self::finishing(conn, key, prs), false),
                Some(_) => ("the delivery is over.".to_string(), false),
            }
        };
        json!({"say": say, "owner": if yours { YOU } else { NOT_YOU }, "tone": if yours { "you" } else { "run" }})
    }
}
