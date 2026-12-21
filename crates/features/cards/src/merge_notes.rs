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

use crate::holdconditions::HoldConditions;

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
    pub conditions: Vec<Value>,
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

    fn mark(&self, held: &Held, mark: &Mark, ticket: &str) -> Value {
        let on_pr = held.place.parse::<PrKey>().is_ok();
        let met = self
            .conditions
            .iter()
            .filter(|condition| condition["status"] == "met")
            .count();
        json!({
            "who": mark.who, "what": mark.what, "link": mark.link, "by": mark.by, "at": mark.at,
            "yours": held.yours, "conditions": self.conditions, "met": met, "of": self.conditions.len(),
            "ticket": if on_pr { ticket } else { held.place.as_str() },
            "pr": on_pr.then_some(&held.place),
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

    pub fn wait(&self, ticket: Option<&prw_types::TicketKey>) -> Value {
        let ticket = ticket.map_or("", prw_types::TicketKey::as_str);
        match &self.held {
            Some(held) => json!({
                "mark": held.mark.as_ref().map(|kept| self.mark(held, kept, ticket)),
                "after": held.after.as_ref().map(|pr| json!({"pr": PrKey::shown_of(pr)})),
            }),
            None => json!({"mark": null, "after": null}),
        }
    }
}

#[cfg(test)]
#[path = "tests/merge_notes.rs"]
mod tests;
