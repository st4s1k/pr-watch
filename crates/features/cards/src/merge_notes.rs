use prw_pr::call::Call;
use prw_pr::engine::HAND_TICKED;
use prw_pr::mergeafter::MergeAfter;
use prw_pr::picture::Picture;
use prw_pr::refusal::Refusal;
use prw_pr::rerun::Rerun;
use prw_pr::waits::{Held, Mark};
use prw_store::keep;
use prw_store::store::Connection;
use prw_tickets::Blockers;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use serde_json::{json, Value};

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
}

impl MergeNotes {
    pub(crate) fn of(conn: &Connection, key: &str, pic: &Picture) -> Result<Self, Failure> {
        let refusal = Refusal::of(conn, key)?;
        Ok(Self {
            auto: keep::Keep::on(conn)
                .switch(key, "auto_merge")?
                .unwrap_or(true),
            held: Held::of(conn, pic)?,
            refused: refusal.as_ref().map(|r| r.why.clone()).unwrap_or_default(),
            refused_yours: refusal.is_some_and(|r| r.yours(pic.head_str())),
            branch: BranchState {
                gone: keep::Keep::on(conn).note_get("merged-gone", key)?.is_some(),
                deleted: keep::Keep::on(conn)
                    .note_get("branch-deleted", key)?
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

    pub fn ticked(conn: &Connection, key: &str) -> Result<Vec<String>, Failure> {
        Ok(keep::Keep::on(conn)
            .note_get(HAND_TICKED, key)?
            .and_then(|kept| serde_json::from_str(&kept).ok())
            .unwrap_or_default())
    }

    fn mark(held: &Held, mark: &Mark, ticket: &str) -> Value {
        let on_pr = held.place.parse::<PrKey>().is_ok();
        json!({
            "who": mark.who, "what": mark.what, "link": mark.link, "by": mark.by, "at": mark.at,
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
                "mark": held.mark.as_ref().map(|kept| Self::mark(held, kept, ticket)),
                "after": held.after.as_ref().map(|pr| json!({"pr": PrKey::shown_of(pr)})),
            }),
            None => json!({"mark": null, "after": null}),
        }
    }
}
