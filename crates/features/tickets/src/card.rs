//! A ticket's card on the tab: what PR Watch's work on it holds, none for a ticket it is not on. Its open question
//! (with the drafts it names), the dialog open in its window, the repo, the Fully automatic switch, and Stop while its
//! step has a Stop row, and Open terminal (the session's id and name) while a session runs.

use prw_core::inline::inline;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::Who;
use serde_json::{json, Value};

use crate::answer::Answer;
use crate::autofix::AutoFix;
use crate::dialog::Dialog;
use crate::drafts::Drafts;
use crate::event::StepEvent;
use crate::family::Family;
use crate::plan::Plan;
use crate::prs::Pr;
use crate::question::Question;
use crate::round::Round;
use crate::say::OwnerLine;
use crate::stage::Stage;
use crate::step::{self, Step};
use crate::ticket::Ticket;
use crate::work::Work;

/// The card of a ticket on the tab: `state_dir` holds the drafts, `prs` are the ticket's PRs, `family` is the ticket
/// with its story's subtasks.
pub struct Card<'a> {
    pub state_dir: &'a StateDir,
    pub family: &'a Family<'a>,
    pub prs: &'a [Pr],
}

/// True when the step table has a Stop row you may send from `step`: only there a press of Stop moves the ticket.
fn stoppable(step: &str) -> bool {
    step::table()
        .row(Some(step), StepEvent::Stop.as_str(), Who::You)
        .is_some()
}

/// The count of merged PRs: at least one from Finishing to Done, because only a merge leads there (Over is also
/// reached by a closed PR, so its count is the PRs' own).
fn merged_of(prs: &[Pr], step: Option<Step>) -> usize {
    let merged = prs.iter().filter(|pr| pr.merged).count();
    let after_merge = matches!(step, Some(Step::Finishing | Step::MovingJira | Step::Done));
    merged.max(usize::from(after_merge))
}

impl Card<'_> {
    /// The link from a row to its card on My PRs while the ticket's step is on: the card of its story.
    pub fn on_prs(conn: &Connection, key: &str, story: Option<&str>) -> Option<String> {
        Ticket::of(conn, key)
            .on_prs_card()
            .then(|| format!("#my-prs/ticket/{}", story.unwrap_or(key)))
    }

    /// The criteria of `key`'s plan, each with its inline `pieces` for plain text and backticked code.
    pub fn plan_criteria(state_dir: &StateDir, key: &str) -> Vec<Value> {
        Self::criteria_of(&Plan::of(state_dir, key))
    }

    fn criteria_of(plan: &Plan) -> Vec<Value> {
        plan.criteria
            .iter()
            .map(|one| {
                json!({
                    "text": one.text,
                    "pieces": inline(&one.text),
                    "status": if one.status == "planned" { "" } else { &one.status }
                })
            })
            .collect()
    }

    /// The open question of `key` as the card lists it (with the drafts it names, a round's under each of its questions
    /// too), none when it asks nothing.
    fn question_of(&self, conn: &Connection, key: &str) -> Option<Value> {
        let text = Question::asked(conn, key)?;
        let drafts = Drafts {
            state_dir: self.state_dir,
            key,
        };
        let (named, found) = drafts.named(&text);
        let mut one = json!({"key": key, "text": named, "pieces": inline(&named), "answer": null,
            "version": Ticket::of(conn, key).version().to_string()});
        if !found.is_empty() {
            one["drafts"] = json!(found);
        }
        if let Some(reply) = Question::replied(conn, key) {
            one["reply"] = json!(reply);
        }
        if let Some(Value::Object(round)) = Round::shown(conn, key) {
            for (name, value) in round {
                one[name] = value;
            }
            if let Some(questions) = one["round"].as_array_mut() {
                drafts.under(questions);
                for question in questions.iter_mut() {
                    let words = question["text"].as_str().unwrap_or("");
                    question["pieces"] = json!(inline(words));
                }
            }
        }
        if let Some(unsent) = Answer::unsent(conn, key, &text) {
            one["unsent"] = json!(unsent);
        }
        Some(one)
    }

    /// The row's line while the card holds an open question: its owner line, "You: answer its question …" when `key`
    /// itself asks; a story whose subtask asks has its own words, for its owner line speaks of the story's own session.
    pub fn asking(card: &Value, key: &str) -> Option<Value> {
        let asked = card["questions"]
            .as_array()
            .filter(|asked| !asked.is_empty())?;
        Some(if asked.iter().any(|one| one["key"] == key) {
            json!({"kind": "asks", "tone": card["tone"], "label": card["owner"], "text": card["say"]})
        } else {
            json!({"kind": "asks", "tone": "you", "label": "You:", "text": "answer a subtask's question."})
        })
    }

    /// The card of `key`, or null: `state_dir` holds the drafts, `prs` are the ticket's PRs. A story's card lists the
    /// questions its session asked under its `family`'s keys too, each under its key.
    pub fn of(&self, conn: &Connection) -> Value {
        let Self {
            state_dir,
            family,
            prs,
        } = *self;
        let key = family.key();
        let Some(work) = Work::of(conn, key) else {
            return Value::Null;
        };
        let questions: Vec<Value> = family
            .keys()
            .iter()
            .filter_map(|one| self.question_of(conn, one))
            .collect();
        let plan = Plan::of(state_dir, key);
        let said = OwnerLine {
            state_dir,
            key,
            plan: &plan,
            prs,
        }
        .of(conn);
        let criteria = Self::criteria_of(&plan);
        let planning = matches!(
            Stage { conn, key }
                .of(state_dir, None, false)
                .and_then(|one| one["state"].as_str().map(String::from))
                .as_deref(),
            None | Some("read" | "plan")
        );
        let empty = match (criteria.is_empty(), planning) {
            (false, _) => "",
            (true, true) => "No plan yet.",
            (true, false) => "Its plan lists no criterion yet.",
        };
        let why = plan.why.unwrap_or_default();
        let repo = json!({"name": plan.repo.unwrap_or(work.repo), "why": why, "whyPieces": inline(&why),
            "needs": plan.needs.map(|needs| format!("Also needs: {needs}")).unwrap_or_default()});
        let untested = plan
            .untested
            .map(|why| format!("Tests not run here: {why}"))
            .unwrap_or_default();
        let ticket = Ticket::of(conn, key);
        let merged = merged_of(prs, ticket.step());
        let term =
            ticket.sessions(conn).into_iter().next().map(
                |one| json!({"id": one.id, "name": format!("{key}: PR Watch's session on it")}),
            );
        // a story's Stop stops its running subtasks too
        let stop = family
            .keys()
            .iter()
            .any(|one| stoppable(Ticket::of(conn, one).id()));
        json!({"say": said["say"], "owner": said["owner"], "tone": said["tone"],
            "questions": questions, "dialog": Dialog::of(conn, key), "stop": stop, "term": term,
            "merged": merged, "prs": {"full": AutoFix { state_dir }.chosen(conn, key)}, "repo": repo, "untested": untested,
            "criteria": criteria, "empty": empty})
    }
}

#[cfg(test)]
#[path = "tests/card.rs"]
mod tests;
