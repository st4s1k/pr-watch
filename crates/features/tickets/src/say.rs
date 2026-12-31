use prw_core::parkedexit::ParkedExit;
use prw_core::state::State;
use prw_pr::blockers::Blockers;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::claims::Claims;
use crate::dialog::Dialog;
use crate::ended::Ended;
use crate::endedsession::EndedSession;
use crate::lefthand::LeftByHand;
use crate::localwork::LocalWork;
use crate::moves::Moves;
use crate::plan::Plan;
use crate::prs::{Pr, TicketPrs};
use crate::question::Question;
use crate::read;
use crate::rules::moves::lowered;
use crate::step::{self, Step};
use crate::steps::Steps;
use crate::teammate::TeammateWait;
use crate::ticket::Ticket;
use crate::unblocking::Unblocking;
use crate::wordswait::WordsWait;

const YOU: &str = "You:";
const NOT_YOU: &str = "Nothing for you now:";
const YOURS: &str = "Yours ·";

pub struct OwnerLine<'a> {
    pub state_dir: &'a StateDir,
    pub key: &'a str,
    pub plan: &'a Plan,
    pub prs: &'a TicketPrs,
}

impl OwnerLine<'_> {
    fn criteria(number: usize) -> String {
        match number {
            1 => "1 criterion".into(),
            many => format!("{many} criteria"),
        }
    }

    pub(crate) fn when(step: Option<&str>) -> &'static str {
        match step {
            None | Some("read" | "plan" | "waits") => "before it plans the build",
            Some("plan_ready") => "before the build",
            Some("pr") => "while its PR is open",
            Some(end) if Question::ends_at(end) => "after its end",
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

    fn finishing(conn: &Db, key: &str, prs: &[Pr]) -> String {
        let session = Ticket::of(conn, key)
            .sessions_shown(conn)
            .into_iter()
            .next()
            .map_or("no session".to_string(), |one| one.job);
        match prs.iter().find(|pr| pr.merged) {
            Some(pr) => format!("#{} merged · after-merge waits · {session}", pr.number),
            None => format!("its PR merged · after-merge waits · {session}"),
        }
    }

    fn moving(conn: &Db, key: &str, step: Step) -> (String, bool) {
        let word = lowered(step.def().word);
        let Some(flag) = Moves::line(conn, key, Some(step)) else {
            return (format!("{word}."), step == Step::YourCall);
        };
        let said = lowered(flag["text"].as_str().unwrap_or(""));
        (
            format!("{word} · {said}"),
            step == Step::YourCall || flag["ask"].is_object() || flag["stuck"] == true,
        )
    }

    fn parked(conn: &Db, key: &str) -> Option<String> {
        let ticket = Ticket::of(conn, key);
        if !ticket.is_parked() {
            return None;
        }
        let head = match ticket.why() {
            Some(why) => format!("parked: {why}."),
            None => "parked.".to_string(),
        };
        match ParkedExit::of(&step::table(), ticket.id()) {
            ParkedExit::Stop => Some(format!("{head} Resume tries again, or Stop clears it.")),
            ParkedExit::ByHand => Some(format!(
                "{head} Do the part by hand, then close {key} in Jira."
            )),
            ParkedExit::Yours | ParkedExit::NextMove => None,
        }
    }

    fn own_task_of(conn: &Db, key: &str, step: Option<&str>) -> Option<String> {
        matches!(step, Some("not_yours" | "moving_jira" | "done"))
            .then(|| Claims::own_task(conn, key))
            .flatten()
    }

    fn unblocked_line(conn: &Db, key: &str, row: &Value) -> Option<Value> {
        if row["mine"] != true || read::done(row) || !read::held_in_jira(row) {
            return None;
        }
        let seen = Unblocking::seen(conn);
        let why = seen.unblocked(key)?;
        Some(json!({
            "say": format!("unblocked: {why}. Unblock it, or Start."),
            "owner": YOURS,
            "tone": "you",
        }))
    }

    fn own_line(
        &self,
        conn: &Db,
        row: Option<&Value>,
        step: Option<&str>,
        own: bool,
    ) -> Option<Value> {
        let Self { state_dir, key, .. } = *self;
        if let Some(line) = row.and_then(|row| Self::unblocked_line(conn, key, row)) {
            return Some(line);
        }
        let held = own || (step == Some("not_yours") && Question::asked(conn, key).is_none());
        if let Some(row) = row.filter(|row| held && !read::done(row)) {
            if let Some(blocker) = Blockers::of_row(row, None) {
                return Some(
                    json!({"say": blocker["text"], "owner": NOT_YOU, "tone": "", "href": blocker["url"]}),
                );
            }
            if read::held_in_jira(row) {
                let say = if read::is_jira_blocked_status(row) {
                    "Jira: Blocked"
                } else {
                    "Jira: Flagged"
                };
                return Some(json!({"say": say, "owner": NOT_YOU, "tone": ""}));
            }
        }
        if let Some(line) = own
            .then(|| Steps::left_line(state_dir, conn, key))
            .flatten()
        {
            return Some(json!({"say": line, "owner": YOURS, "tone": "you"}));
        }
        (own && Steps::pressed(conn, key))
            .then(|| json!({"say": "its steps are done.", "owner": NOT_YOU, "tone": ""}))
    }

    pub(crate) fn of(
        &self,
        conn: &Db,
        row: Option<&Value>,
        teammate: Option<&TeammateWait>,
    ) -> Value {
        let (state_dir, key, prs) = (self.state_dir, self.key, self.prs);
        let step = Ticket::of(conn, key).step_word();
        let step = step.as_deref();
        let closed = row.is_some_and(read::done);
        let task = LeftByHand::task(conn, key, step).filter(|_| !closed);
        let own_task = Self::own_task_of(conn, key, step).filter(|_| !closed);
        let own = task.is_some() || own_task.is_some();
        if let Some(line) = self.own_line(conn, row, step, own) {
            return line;
        }
        let asks = Question::asked(conn, key).is_some();
        let ended = Ended { state_dir };
        let (say, yours) = if let Some(task) = task {
            (lowered(&task), true)
        } else if let Some(why) = own_task {
            (format!("your own task · {why}."), true)
        } else if let Some(wait) = teammate {
            return json!({
                "say": wait.text(),
                "owner": NOT_YOU,
                "tone": "",
                "href": wait.url,
            });
        } else if let Some(part) = LocalWork::failed_at(state_dir, key, step) {
            (
                format!("local work failed: {part}. Fix it, then close {key} in Jira."),
                true,
            )
        } else if let Some(skill) = (step == Some("local"))
            .then(|| LocalWork::waiting_skill(conn, key))
            .flatten()
        {
            (
                format!(
                    "local work waits: skill {skill} is missing from the session-skills folder."
                ),
                false,
            )
        } else if let Some(owed) = WordsWait::on_card(conn, key) {
            owed
        } else if (closed || step == Some("done")) && !asks {
            return json!({"say": "the delivery is done.", "owner": NOT_YOU, "tone": ""});
        } else if step == Some("stopped") {
            (
                "you stopped it. Resume goes on from its plan.".to_string(),
                true,
            )
        } else if step == Some("your_call") {
            Self::moving(conn, key, Step::YourCall)
        } else if step == Some("moving_jira") {
            Self::moving(conn, key, Step::MovingJira)
        } else if let Some(line) = Self::parked(conn, key) {
            (line, true)
        } else if step == Some("waiting_for_gate") {
            let text = match Ticket::of(conn, key).gate(conn) {
                Ok(Some(gate)) => {
                    prw_sessions::Held::row_words(gate.until, prw_types::clock::now())
                }
                Ok(None) => "Waiting for gate".to_string(),
                Err(why) => {
                    prw_core::log::action(&format!("tickets: {key}: gate note unread: {why}"));
                    "Waiting for gate".to_string()
                }
            };
            return json!({"say": text, "owner": NOT_YOU, "tone": ""});
        } else if let Some(ended) = ended.of(conn, prs, key) {
            let line = match ended {
                EndedSession::GoesOn(_) => "its session ended. Resume goes on from its plan.",
                EndedSession::Unread => "its session ended. Resume starts a new one.",
            };
            (line.to_string(), true)
        } else if step == Some("not_yours") && !asks {
            (
                "it is not yours now: PR Watch leaves it alone.".to_string(),
                true,
            )
        } else if Dialog::of(conn, key).is_some() {
            ("pick an answer in its window.".to_string(), true)
        } else if asks {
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
            self.step_line(conn, step)
        };
        json!({"say": say, "owner": if yours { YOU } else { NOT_YOU }, "tone": if yours { "you" } else { "run" }})
    }

    fn step_line(&self, conn: &Db, step: Option<&str>) -> (String, bool) {
        let Self { key, plan, prs, .. } = *self;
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
            Some("pr") => (Self::opened(prs.of(key)), false),
            Some("finishing") => (Self::finishing(conn, key, prs.of(key)), false),
            Some("local") => (
                "its local work session does the part by hand on this Mac.".to_string(),
                false,
            ),
            Some(_) => ("the delivery is over.".to_string(), false),
        }
    }
}

#[cfg(test)]
#[path = "tests/say.rs"]
mod tests;
