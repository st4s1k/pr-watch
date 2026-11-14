//! A ticket's card on the tab: what PR Watch's session on it holds, none for a ticket it is not on. Its open question
//! (with the drafts it names), the dialog open in its window, the repo, the Fully automatic switch, and Stop while a
//! session runs.

use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use serde_json::{json, Value};

use crate::autofix::AutoFix;
use crate::drafts::Drafts;
use crate::family::Family;
use crate::prs::Pr;
use crate::ticket::Ticket;
use crate::work::Work;
use crate::{dialog, plan, round, say, stage, unsent, words};

/// The link from a row to its card on My PRs while PR Watch's session runs on the ticket: the card of its story.
pub fn on_prs(conn: &Connection, key: &str, story: Option<&str>) -> Option<String> {
    (!Ticket::of(conn, key).sessions(conn).is_empty())
        .then(|| format!("#my-prs/ticket/{}", story.unwrap_or(key)))
}

/// The open question of `key` as the card lists it (with the drafts it names, a round's under each of its questions
/// too), none when it asks nothing.
fn question_of(state_dir: &StateDir, conn: &Connection, key: &str) -> Option<Value> {
    let text = words::asked(conn, key)?;
    let drafts = Drafts { state_dir, key };
    let (named, found) = drafts.named(&text);
    let mut one = json!({"key": key, "text": named, "answer": null});
    if !found.is_empty() {
        one["drafts"] = json!(found);
    }
    if let Some(reply) = crate::question::Question::replied(conn, key) {
        one["reply"] = json!(reply);
    }
    if let Some(Value::Object(round)) = round::shown(conn, key) {
        for (name, value) in round {
            one[name] = value;
        }
        if let Some(questions) = one["round"].as_array_mut() {
            drafts.under(questions);
        }
    }
    if let Some(unsent) = unsent::of(conn, key, &text) {
        one["unsent"] = json!(unsent);
    }
    Some(one)
}

/// The card of `key`, or null: `state_dir` holds the drafts, `prs` are the ticket's PRs. A story's card lists the
/// questions its session asked under its `family`'s keys too, each under its key.
pub fn of(state_dir: &StateDir, conn: &Connection, family: &Family, prs: &[Pr]) -> Value {
    let key = family.key();
    let Some(work) = Work::of(conn, key) else {
        return Value::Null;
    };
    let questions: Vec<Value> = family
        .keys()
        .iter()
        .filter_map(|one| question_of(state_dir, conn, one))
        .collect();
    let plan = plan::of(state_dir, key);
    let said = say::of(state_dir, conn, key, &plan, prs);
    let criteria: Vec<Value> = plan
        .criteria
        .iter()
        .map(|one| json!({"text": one.text, "status": if one.status == "planned" { "" } else { &one.status }}))
        .collect();
    let planning = matches!(
        stage::of(state_dir, conn, key, None, false)
            .and_then(|one| one["state"].as_str().map(String::from))
            .as_deref(),
        None | Some("read" | "plan")
    );
    let empty = match (criteria.is_empty(), planning) {
        (false, _) => "",
        (true, true) => "No plan yet.",
        (true, false) => "Its plan lists no criterion yet.",
    };
    let repo = json!({"name": plan.repo.unwrap_or(work.repo), "why": plan.why.unwrap_or_default(),
        "needs": plan.needs.map(|needs| format!("Also needs: {needs}")).unwrap_or_default()});
    let untested = plan
        .untested
        .map(|why| format!("Tests not run here: {why}"))
        .unwrap_or_default();
    json!({"say": said["say"], "owner": said["owner"], "tone": said["tone"],
        "questions": questions, "dialog": dialog::of(conn, key), "stop": !Ticket::of(conn, key).sessions(conn).is_empty(),
        "prs": {"full": AutoFix { state_dir }.chosen(conn, key)}, "repo": repo, "untested": untested,
        "criteria": criteria, "empty": empty})
}
