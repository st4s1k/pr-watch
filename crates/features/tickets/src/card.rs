use prw_answers::myprs::{Piece, PlanCriterion};
use prw_core::cli::providers::Providers;
use prw_core::parkedexit::ParkedExit;
use prw_sessions::record::Record;
use prw_store::store::Db;
use prw_store::story::Story;
use prw_types::inline::inline;
use prw_types::statedir::StateDir;
use prw_types::TicketKey;
use serde_json::{json, Value};

use crate::autofix::AutoFix;
use crate::dialog::Dialog;
use crate::drafts::Drafts;
use crate::family::Family;
use crate::plan::Plan;
use crate::prs::{Pr, TicketPrs};
use crate::question::Question;
use crate::read::Read;
use crate::round::Round;
use crate::say::OwnerLine;
use crate::stage::Stage;
use crate::step::{self, Step};
use crate::teammate::TeammateWait;
use crate::ticket::Ticket;
use crate::work::Work;

pub struct Card<'a> {
    pub state_dir: &'a StateDir,
    pub family: &'a Family<'a>,
    pub prs: &'a TicketPrs,
}

fn stoppable(step: &str) -> bool {
    ParkedExit::stops(&step::table(), step)
}

fn merged_of(prs: &[Pr], step: Option<Step>) -> usize {
    let merged = prs.iter().filter(|pr| pr.merged).count();
    let after_merge = matches!(
        step,
        Some(Step::Finishing | Step::Local | Step::MovingJira | Step::YourCall | Step::Done)
    );
    merged.max(usize::from(after_merge))
}

impl Card<'_> {
    pub fn plan_criteria(state_dir: &StateDir, key: &str) -> Vec<PlanCriterion> {
        Self::criteria_of(&Plan::of(state_dir, key))
    }

    fn criteria_of(plan: &Plan) -> Vec<PlanCriterion> {
        plan.criteria
            .iter()
            .map(|one| PlanCriterion {
                text: one.text.clone(),
                pieces: Piece::parse(&one.text),
                status: if one.status == "planned" {
                    String::new()
                } else {
                    one.status.clone()
                },
            })
            .collect()
    }

    fn question_of(&self, conn: &Db, key: &str) -> Option<Value> {
        let text = Question::asked(conn, key)?;
        let drafts = Drafts {
            state_dir: self.state_dir,
            key,
        };
        let (named, found) = drafts.named(&text);
        let chat_key = key.parse::<TicketKey>().map_or_else(
            |_| key.to_string(),
            |ticket| Story::of(conn, &ticket).key.to_string(),
        );
        let mut one = json!({"key": key, "chat_key": chat_key, "text": named, "pieces": inline(&named), "answer": null,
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
        Some(one)
    }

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

    pub(crate) fn of(&self, conn: &Db, teammate: Option<&TeammateWait>) -> Value {
        self.of_row(conn, Read::row(conn, self.family.key()).as_ref(), teammate)
    }

    pub(crate) fn of_row(
        &self,
        conn: &Db,
        row: Option<&Value>,
        teammate: Option<&TeammateWait>,
    ) -> Value {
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
        .of_row(conn, row, teammate);
        let criteria = Self::criteria_of(&plan);
        let planning = matches!(
            Stage { conn, key, prs }
                .of_row(state_dir, row, None, false, teammate)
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
        let merged = merged_of(prs.of(key), ticket.step());
        let live = ticket.sessions_shown(conn);
        let term = live
            .first()
            .map(|one| json!({"id": one.id, "name": format!("{key}: PR Watch's session on it")}));
        let last = ticket.any_last_session(conn).unwrap_or_default();
        let sessions = Self::session_chain(conn, key, live.first(), last);
        let both_providers = Providers::new(state_dir).both_signed_in();
        let stop = family
            .keys()
            .iter()
            .any(|one| stoppable(Ticket::of(conn, one).id()));
        let full = AutoFix { state_dir }.chosen(conn, key).unwrap_or(false);
        let mut card = json!({"say": said["say"], "owner": said["owner"], "tone": said["tone"],
            "questions": questions, "dialog": Dialog::of(conn, key), "stop": stop, "term": term,
            "sessions": sessions, "bothProviders": both_providers,
            "merged": merged, "prs": {"full": full}, "repo": repo, "untested": untested,
            "criteria": criteria, "empty": empty});
        if let Some(href) = said["href"].as_str().filter(|href| !href.is_empty()) {
            card["href"] = json!(href);
        }
        card
    }

    fn session_chain(
        conn: &Db,
        key: &str,
        live: Option<&Record>,
        last: Option<Record>,
    ) -> Vec<Value> {
        let Some(leaf) = live.cloned().or(last) else {
            return Vec::new();
        };
        let mut chain = Vec::new();
        let mut seen = Vec::new();
        let mut current = Some(leaf);
        while let Some(record) = current {
            if seen.iter().any(|id| id == &record.id) {
                break;
            }
            seen.push(record.id.clone());
            let prev = record.continued_from.clone();
            chain.push(json!({
                "id": record.id,
                "name": format!("{key}: PR Watch's session on it"),
                "cli": record.cli.word(),
                "cliName": record.cli.name(),
                "cliWhy": record.cli_why,
                "continuedFrom": record.continued_from.as_ref().map_or("", prw_types::SessionId::as_str),
                "state": record.state,
            }));
            current = prev
                .as_ref()
                .and_then(|id| Record::get(conn, id).ok().flatten());
        }
        chain.reverse();
        chain
    }
}

#[cfg(test)]
#[path = "tests/card.rs"]
mod tests;
