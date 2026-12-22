use prw_core::state::Event;
use prw_core::table::{TableDef, Who};
use prw_pr::engine::PR;
use prw_pr::event::PrEvent;
use prw_pr::item::ItemEvent;
use prw_pr::items::{DETAIL, ITEM};
use prw_pr::jobs::Job;
use prw_pr::moves::WHAT;
use prw_pr::pr::Pr;
use prw_store::decision::{Change, Decision, Move};
use prw_types::clock;
use prw_types::failure::{refused, Failure};
use serde_json::json;

use crate::hand::RIDES;

pub struct HandChangeSnap {
    pub key: String,
    pub shown: String,
    pub pr_open: bool,
    pub pr_state: Pr,
    pub pr_version: i64,
    pub pr_state_word: String,
    pub moved_to: Option<Pr>,
    pub existing_changes: usize,
    pub open_findings: Vec<String>,
    pub what: String,
    pub why: Option<String>,
    pub finding: Option<String>,
    pub by: String,
    pub now: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HandAction {
    ReplaceOlder { id: String },
    Lend,
    NotifySession { id: String, text: String },
}

pub struct HandRule;

impl HandRule {
    pub fn decide_change(
        snap: &HandChangeSnap,
        table: &TableDef,
    ) -> Result<(Decision<HandAction>, String), Failure> {
        if !snap.pr_open {
            return Err(refused(format!(
                "{} is {}: nothing to change",
                snap.key, snap.pr_state_word
            )));
        }
        if let Some(finding) = &snap.finding {
            if !snap.open_findings.contains(finding) {
                return Err(refused(format!(
                    "{}: no open finding {finding}; its open findings: {}",
                    snap.shown,
                    if snap.open_findings.is_empty() {
                        "none".into()
                    } else {
                        snap.open_findings.join(", ")
                    }
                )));
            }
        }
        let id = format!("h{}", snap.existing_changes + 1);
        let note_key = format!("{}/{id}", snap.key);
        let normalized_why = snap
            .why
            .as_deref()
            .map(|text| text.split_whitespace().collect::<Vec<_>>().join(" "));
        let detail = Self::detail_json(snap, normalized_why.as_deref());
        let changes = Self::hand_changes(snap, &id, &note_key, detail, table);
        let notify = Self::notify_text(snap, &id, normalized_why.as_deref());
        let actions = vec![
            HandAction::ReplaceOlder { id: id.clone() },
            HandAction::Lend,
            HandAction::NotifySession {
                id: id.clone(),
                text: notify,
            },
        ];
        let dot_finding = snap
            .finding
            .as_deref()
            .map_or(String::new(), |finding| format!(" · with {finding}"));
        let out = format!(
            "{}: {id} handed to the fix session{dot_finding}\n",
            snap.key
        );
        Ok((Decision { changes, actions }, out))
    }

    fn detail_json(snap: &HandChangeSnap, normalized_why: Option<&str>) -> String {
        json!({
            "what": snap.what,
            "why": normalized_why,
            "by": snap.by,
            "at": clock::stamp(snap.now),
            "finding": snap.finding,
        })
        .to_string()
    }

    fn hand_changes(
        snap: &HandChangeSnap,
        id: &str,
        note_key: &str,
        detail: String,
        table: &TableDef,
    ) -> Vec<Change> {
        let mut changes = vec![
            Change::PutItem {
                pr: snap.key.clone(),
                item: id.to_string(),
                kind: "change",
            },
            Change::Move(Move {
                tbl: ITEM,
                key: note_key.into(),
                event: ItemEvent::Found.word(),
                by: Who::App,
                why: snap.what.clone(),
                job_kind: None,
                read: 0,
            }),
            Change::NoteText {
                kind: WHAT,
                key: note_key.into(),
                value: snap.what.clone(),
            },
            Change::NoteText {
                kind: DETAIL,
                key: note_key.into(),
                value: detail,
            },
        ];
        if let Some(finding) = &snap.finding {
            changes.push(Change::NoteText {
                kind: RIDES,
                key: note_key.into(),
                value: finding.clone(),
            });
        }
        if let Some(to) = snap.moved_to {
            if let Some(event) = PrEvent::between(table, snap.pr_state.id(), to.id(), Who::App) {
                changes.push(Change::Move(Move {
                    tbl: PR,
                    key: snap.key.clone(),
                    event: event.as_str(),
                    by: Who::App,
                    why: "a change was handed".into(),
                    job_kind: Job::kind_in(to),
                    read: snap.pr_version,
                }));
            }
        }
        changes
    }

    fn notify_text(snap: &HandChangeSnap, id: &str, normalized_why: Option<&str>) -> String {
        let with_finding = snap
            .finding
            .as_deref()
            .map_or(String::new(), |finding| format!(" with {finding}"));
        let with_why = normalized_why
            .filter(|why| !why.is_empty())
            .map_or(String::new(), |why| format!(" ({why})"));
        format!(
            "PR Watch: {}: a change is handed to you, {id}{with_finding}{with_why}: {}. Make it, then run `ticket-workflow settled <repo> <pr> {id} fixed` (staged), or `no-code` when nothing is staged.",
            snap.key, snap.what
        )
    }
}

#[cfg(test)]
#[path = "tests/hand.rs"]
mod tests;
