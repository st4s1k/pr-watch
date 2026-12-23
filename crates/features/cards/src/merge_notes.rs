use prw_pr::blockers::Blockers;
use prw_pr::call::Call;
use prw_pr::engine::{BRANCH_DELETED, HAND_TICKED, MERGED_GONE};
use prw_pr::mergeafter::MergeAfter;
use prw_pr::picture::Picture;
use prw_pr::pictureshelf::PictureShelf;
use prw_pr::refusal::Refusal;
use prw_pr::rerun::Rerun;
use prw_pr::waits::{Held, Mark};
use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use serde_json::{json, Value};

use crate::holdconditions::{HoldConditionState, HoldConditionStatus, HoldConditions};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WaitMarkState {
    pub who: String,
    pub what: String,
    pub link: String,
    pub by: String,
    pub at: String,
    pub yours: bool,
    pub conditions: Vec<HoldConditionState>,
    pub met: usize,
    pub of: usize,
    pub ticket: String,
    pub pr: Option<String>,
}

impl WaitMarkState {
    pub fn json(&self) -> Value {
        json!({
            "who": self.who,
            "what": self.what,
            "link": self.link,
            "by": self.by,
            "at": self.at,
            "yours": self.yours,
            "conditions": self.conditions.iter().map(HoldConditionState::json).collect::<Vec<_>>(),
            "met": self.met,
            "of": self.of,
            "ticket": self.ticket,
            "pr": self.pr,
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WaitAfterState {
    pub pr: String,
}

impl WaitAfterState {
    pub fn json(&self) -> Value {
        json!({"pr": self.pr})
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WaitState {
    pub mark: Option<WaitMarkState>,
    pub after: Option<WaitAfterState>,
}

impl WaitState {
    pub fn json(&self) -> Value {
        json!({
            "mark": self.mark.as_ref().map(WaitMarkState::json),
            "after": self.after.as_ref().map(WaitAfterState::json),
        })
    }
}

pub struct BranchState {
    pub gone: bool,
    pub deleted: bool,
}

pub struct MergeNotes {
    pub auto: bool,
    pub held: Option<Held>,
    pub refused: String,
    pub refused_yours: bool,
    pub branch: BranchState,
    pub branch_refused: String,
    pub call: Option<Call>,
    pub reruns: Vec<(String, Rerun)>,
    pub hand_ticked: Vec<String>,
    pub merge_after: Vec<Value>,
    pub conditions: Vec<HoldConditionState>,
}

impl MergeNotes {
    pub(crate) fn of(
        conn: &Db,
        key: &str,
        pic: &Picture,
        shelf: &PictureShelf,
    ) -> Result<Self, Failure> {
        let refusal = Refusal::of(conn, key)?;
        let held = Held::of(conn, pic)?;
        Ok(Self {
            auto: keep::Keep::on(conn)
                .switch(key, "auto_merge")?
                .unwrap_or(true),
            conditions: held
                .as_ref()
                .map(|held| HoldConditions::of(conn, held, shelf))
                .unwrap_or_default(),
            held,
            refused: refusal.as_ref().map(|r| r.why.clone()).unwrap_or_default(),
            refused_yours: refusal.is_some_and(|r| r.yours(pic.head_str())),
            branch: BranchState {
                gone: keep::Keep::on(conn).note_get(MERGED_GONE, key)?.is_some(),
                deleted: keep::Keep::on(conn)
                    .note_get(BRANCH_DELETED, key)?
                    .is_some(),
            },
            branch_refused: keep::Keep::on(conn)
                .note_get("branch-refused", key)?
                .unwrap_or_default(),
            call: Call::of(conn, key)?,
            reruns: Rerun::of(conn, key)?,
            hand_ticked: Self::ticked(conn, key)?,
            merge_after: MergeAfter::of(conn, key),
        })
    }

    pub fn ticked(conn: &Db, key: &str) -> Result<Vec<String>, Failure> {
        Ok(keep::Keep::on(conn)
            .note_get(HAND_TICKED, key)?
            .and_then(|kept| serde_json::from_str(&kept).ok())
            .unwrap_or_default())
    }

    fn mark_typed(&self, held: &Held, mark: &Mark, ticket: &str) -> WaitMarkState {
        let on_pr = held.place.parse::<PrKey>().is_ok();
        let met = self
            .conditions
            .iter()
            .filter(|condition| condition.status == HoldConditionStatus::Met)
            .count();
        WaitMarkState {
            who: mark.who.clone(),
            what: mark.what.clone(),
            link: mark.link.clone(),
            by: mark.by.clone(),
            at: mark.at.clone(),
            yours: held.yours,
            conditions: self.conditions.clone(),
            met,
            of: self.conditions.len(),
            ticket: if on_pr {
                ticket.to_string()
            } else {
                held.place.clone()
            },
            pr: on_pr.then(|| held.place.clone()),
        }
    }

    pub fn merge_after_typed(&self, pic: &Picture) -> Option<prw_answers::mineparts::BlockedLine> {
        let value = self.merge_after_line(pic);
        let map = value.as_object()?;
        let field = |name: &str| {
            map.get(name)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        };
        Some(prw_answers::mineparts::BlockedLine {
            lead: field("lead"),
            key: field("key"),
            url: field("url"),
            rest: field("rest"),
            text: field("text"),
            hover: field("hover"),
        })
    }

    pub fn merge_after_line(&self, pic: &Picture) -> Value {
        if pic.merged || pic.closed {
            return Value::Null;
        }
        let list: Vec<Value> = self
            .merge_after
            .iter()
            .map(|one| {
                let mut said = one.clone();
                said["word"] = json!("Merge after");
                said
            })
            .collect();
        Blockers {
            list: &list,
            prefix: "",
            status_with_more: true,
        }
        .line()
        .unwrap_or(Value::Null)
    }

    pub fn wait_typed(&self, ticket: Option<&prw_types::TicketKey>) -> WaitState {
        let ticket = ticket.map_or("", prw_types::TicketKey::as_str);
        match &self.held {
            Some(held) => WaitState {
                mark: held
                    .mark
                    .as_ref()
                    .map(|kept| self.mark_typed(held, kept, ticket)),
                after: held.after.as_ref().map(|pr| WaitAfterState {
                    pr: PrKey::shown_of(pr),
                }),
            },
            None => WaitState::default(),
        }
    }
}

#[cfg(test)]
#[path = "tests/merge_notes.rs"]
mod tests;
