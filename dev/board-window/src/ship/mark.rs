// An item leaves the queue when it ships (twin of `markShipped` and `recordOf` in runner/ts/shipmark.ts; `mark_pushed_in` was its
// `markPushedIn`; the maintainer, 2026-10-26, from a review of the queue folder): its title is recorded when its ship starts
// (state/shipping-<folder>.json), so a doctor's push marks the right item, not one found by the commit subject. A mark that fails
// is said in queue.log and kept in the record, so the next ship tries it again. The ship's own side of the record (noteShip,
// notePushed, settleLeft) stays node's until the ship moves.
use super::World;
use serde::{Deserialize, Serialize};

/// The item(s) in flight, the commit and its subject (a rebase keeps the subject), and whether it is on main. The fields are in
/// node's order: both write the file
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Flight {
    pub titles: Vec<String>,
    pub sha: String,
    #[serde(default)]
    pub subject: String,
    #[serde(default)]
    pub pushed: bool,
}

/// The folder's record, when it is for `sha`: the same commit, or one with its subject (a rebase or a fix keeps it)
pub fn record_of(w: &mut dyn World, folder: &str, sha: &str) -> Option<Flight> {
    let record = w.flight(folder)?;
    let same = record.sha == sha || (!record.subject.is_empty() && record.subject == w.subject(sha));
    same.then_some(record)
}

/// Each title marked done in that queue folder; a failed one is said and kept in the record, so the next ship tries it again
pub fn mark_shipped(w: &mut dyn World, folder: &str, titles: &[String], sha: &str) {
    let mut left = vec![];
    for title in titles {
        let why = w.queue_done(folder, title, sha);
        if !why.is_empty() {
            w.say(&format!("  could not mark {title} done: {why}"));
            left.push(title.clone());
        }
    }
    let Some(record) = record_of(w, folder, sha) else { return }; // another item's record stays as it is
    let kept = Flight { titles: left, sha: sha.to_string(), pushed: true, ..record };
    w.set_flight(folder, if kept.titles.is_empty() { None } else { Some(&kept) });
}

/// A doctor's push landed `sha`, for any lane: the queue folder whose record is for it, else the one that holds the commit's
/// subject, else the runner's `own`, marks the item in flight for it (else the commit's subject) done
pub fn mark_pushed_in(w: &mut dyn World, own: &str, folders: &[&str], sha: &str) {
    let all: Vec<&str> = std::iter::once(own).chain(folders.iter().copied()).collect();
    let subject = w.subject(sha);
    let recorded = all.iter().find_map(|f| record_of(w, f, sha).map(|record| (*f, record.titles)));
    let (folder, titles) = recorded.unwrap_or_else(|| (all.iter().copied().find(|f| w.queued_as(f, &subject)).unwrap_or(own), vec![subject]));
    mark_shipped(w, folder, &titles, sha);
}
