//! What the passes' owner kept for a card's private review: where it stands, what changed since it read, the offer
//! for your approval, its lock, and the criteria it wrote.
use prw_core::clock;
use prw_core::keep;
use prw_core::store::Connection;
use prw_core::wire::Failure;
use prw_pr::engine::{PASS_ENDED, PASS_ENDED_AT};
use prw_pr::items::CRITERIA;
use serde_json::Value;

/// The note the passes' owner writes for a card (key: the PR).
const REVIEW: &str = "reviewcard";
/// What changed in the ticket or reference repos since the private review read them (written by the passes' owner).
const TICKET_CHANGED: &str = "ticket-changed";
const REFS_CHANGED: &str = "refs-changed";
const TEXT_CHANGED: &str = "text-changed";
/// The note a review pass leaves when it found nothing outstanding (the head to approve; reviews' claim.rs).
const OFFERED: &str = "review-offered";
/// When the offer was made, and the lock a pass has up on the PR.
const OFFERED_AT: &str = "review-offered-at";
const LOCK: &str = "review-lock";
/// The head a pass put its lock over your approval at (Approve again; reviews' claim.rs).
const DROPPED: &str = "review-dropped";

#[derive(Default)]
pub struct ReviewNotes {
    /// What its review says (Queued, Reviewing, Paused, not started), written by the passes' owner.
    pub note: Value,
    /// The ticket changed in Jira since the private review read it ("ABC-123 edited"), else empty.
    pub changed_since: String,
    /// The head a review pass offered for your approval (Approve), until it is posted or the head changes.
    pub offered: Option<String>,
    /// When that offer was made (the card's Ready since); empty without one.
    pub offered_at: String,
    /// A review pass has its lock up on the PR.
    pub lock_live: bool,
    /// The head a pass's lock took your approval at; Approve again offers it back until GitHub counts one of yours.
    pub dropped: Option<String>,
    /// When the last review pass of the PR ended (a stamp); empty before one did.
    pub reviewed_at: String,
    /// The head the last review pass of the PR ended on; empty before one did.
    pub pass_head: String,
    /// The ticket's criteria the private review wrote, criterion by criterion; null when it wrote none (see reviews'
    /// `criteria`).
    pub criteria: Value,
}

impl ReviewNotes {
    /// The notes of the PR `key`, whose ticket is `ticket` (criteria written for another ticket are not its own).
    pub(crate) fn of(conn: &Connection, key: &str, ticket: &str) -> Result<Self, Failure> {
        Ok(Self {
            note: keep::Keep::on(conn)
                .note_get(REVIEW, key)?
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or_default(),
            changed_since: [TICKET_CHANGED, REFS_CHANGED, TEXT_CHANGED]
                .into_iter()
                .filter_map(|kind| keep::Keep::on(conn).note_get(kind, key).ok().flatten())
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(", "),
            offered: keep::Keep::on(conn).note_get(OFFERED, key)?,
            offered_at: keep::Keep::on(conn)
                .note_get(OFFERED_AT, key)?
                .unwrap_or_default(),
            lock_live: keep::Keep::on(conn).note_get(LOCK, key)?.is_some(),
            dropped: keep::Keep::on(conn).note_get(DROPPED, key)?,
            reviewed_at: keep::Keep::on(conn)
                .note_get(PASS_ENDED_AT, key)?
                .unwrap_or_default(),
            pass_head: keep::Keep::on(conn)
                .note_get(PASS_ENDED, key)?
                .unwrap_or_default(),
            criteria: keep::Keep::on(conn)
                .note_get(CRITERIA, key)?
                .and_then(|text| serde_json::from_str(&text).ok())
                .filter(|table: &Value| table["ticket"] == ticket)
                .unwrap_or_default(),
        })
    }

    /// The last pass of this Mac ended at or after `read_at` (seconds), the time the card's GitHub data was read: that
    /// data may still hold the pass's lock, so the pass's end wins over it. The one rule for it; no caller copies it.
    pub fn ended_after(&self, read_at: i64) -> bool {
        clock::parse(&self.reviewed_at).is_some_and(|ended| ended >= read_at)
    }

    /// A pass runs on the PR.
    pub fn running(&self) -> bool {
        self.note["background"]["phase"] == "reviewing"
    }

    /// The PR waits in line for a pass.
    pub fn queued(&self) -> bool {
        !self.note["queued"].is_null()
    }

    /// The private review runs or waits in line (the old app's "reviewing"), as the lock, the pass or the queue say.
    pub fn waits(&self) -> bool {
        self.lock_live || self.running() || self.queued()
    }

    /// A pass offered `head` for your approval.
    pub fn offered_on(&self, head: &str) -> bool {
        self.offered
            .as_deref()
            .is_some_and(|offered| offered == head)
    }

    /// When the offer of `head` was made, while there is one.
    pub fn ready_at(&self, head: &str) -> Option<&String> {
        self.offered
            .as_deref()
            .filter(|offered| *offered == head && !self.offered_at.is_empty())
            .map(|_| &self.offered_at)
    }

    /// The ticket's criteria, as the review wrote them: the page draws the rows, the heading and the ticket they are in.
    pub fn criteria_into(&self, shown: &mut Value) {
        for name in ["acs", "acs_from", "acs_key", "acs_numbered", "noCriteria"] {
            if !self.criteria[name].is_null() {
                shown[name] = self.criteria[name].clone();
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/review_notes.rs"]
mod tests;
