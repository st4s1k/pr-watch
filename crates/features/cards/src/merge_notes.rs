//! What the merge kept for a card: its Auto-merge switch, why it is held, GitHub's refusal, and the merged PR's
//! branch.
use prw_core::keep;
use prw_core::prkey::PrKey;
use prw_core::store::Connection;
use prw_core::wire::Failure;
use prw_pr::call::Call;
use prw_pr::picture::Picture;
use prw_pr::refusal::Refusal;
use prw_pr::rerun::Rerun;
use prw_pr::waits::{Held, Mark};
use serde_json::{json, Value};

pub struct MergeNotes {
    /// The card's own Auto-merge switch (on until its owner flips it).
    pub auto: bool,
    /// Why its merge is held by a wait mark or another PR it merges after.
    pub held: Option<Held>,
    /// GitHub's answer to the merge it refused, for the card.
    pub refused: String,
    /// GitHub refused the merge twice at this head: the card is yours, with Try the merge again.
    pub refused_yours: bool,
    /// A merged PR: taken off the page, and its branch deleted.
    pub gone: bool,
    pub branch_deleted: bool,
    /// What GitHub answered when it refused to delete the merged PR's branch; empty without a refusal.
    pub branch_refused: String,
    /// The call a check or conflict session made, when one did.
    pub call: Option<Call>,
    /// What was done about each failing check: its rerun, by check name.
    pub reruns: Vec<(String, Rerun)>,
}

impl MergeNotes {
    /// The notes of the PR `key`, whose picture is `pic`.
    pub(crate) fn of(conn: &Connection, key: &str, pic: &Picture) -> Result<Self, Failure> {
        let refusal = Refusal::of(conn, key)?;
        Ok(Self {
            auto: keep::Keep::on(conn)
                .switch(key, "auto_merge")?
                .unwrap_or(true),
            held: Held::of(conn, pic)?,
            refused: refusal.as_ref().map(|r| r.why.clone()).unwrap_or_default(),
            refused_yours: refusal.is_some_and(|r| r.yours(&pic.head)),
            gone: keep::Keep::on(conn).note_get("merged-gone", key)?.is_some(),
            branch_deleted: keep::Keep::on(conn)
                .note_get("branch-deleted", key)?
                .is_some(),
            branch_refused: keep::Keep::on(conn)
                .note_get("branch-refused", key)?
                .unwrap_or_default(),
            call: Call::of(conn, key)?,
            reruns: Rerun::of(conn, key)?,
        })
    }

    /// A mark as the card reads it: `pr` is the PR it was set on (it holds that PR and the ones on it), null for a
    /// mark on the whole story; `ticket` is the story's key, or the card's `ticket` under a mark on a PR.
    fn mark(held: &Held, mark: &Mark, ticket: &str) -> Value {
        let on_pr = held.place.parse::<PrKey>().is_ok();
        json!({
            "who": mark.who, "what": mark.what, "link": mark.link, "by": mark.by, "at": mark.at,
            "ticket": if on_pr { ticket } else { held.place.as_str() },
            "pr": on_pr.then_some(&held.place),
        })
    }

    /// `{mark, after}`: who the story waits for, or the PR it merges after; `ticket` is the card's.
    pub fn wait(&self, ticket: &str) -> Value {
        match &self.held {
            Some(held) => json!({
                "mark": held.mark.as_ref().map(|kept| Self::mark(held, kept, ticket)),
                "after": held.after.as_ref().map(|pr| json!({"pr": PrKey::shown_of(pr)})),
            }),
            None => json!({"mark": null, "after": null}),
        }
    }
}
