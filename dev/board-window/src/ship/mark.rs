// An item leaves the queue when it ships (it was runner/ts/shipmark.ts; the maintainer, 2026-10-26, from a review of the queue folder): its title is recorded when its ship starts
// (state/shipping-<folder>.json), so a doctor's push marks the right item, not one found by the commit subject. A mark that fails
// is said in queue.log and kept in the record, so the next ship tries it again. The ship's own side: the record of a ship that
// begins and lands, and whether its item changed or ended meanwhile.
use super::ship::Shipped;
use super::{short, ShipWorld, World};
use serde::{Deserialize, Serialize};

/// The item(s) in flight, the commit and its subject (a rebase keeps the subject), and whether it is on main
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

/// What an earlier ship left: items on main still queued
pub fn settle_left(w: &mut dyn World, folder: &str) {
    if let Some(record) = w.flight(folder).filter(|record| record.pushed) {
        mark_shipped(w, folder, &record.titles, &record.sha);
    }
}

/// The title a ship goes by: the one given, else the recorded one when it is for this commit; "" when neither
pub fn title_for(w: &mut dyn World, folder: &str, sha: &str, given: &str) -> String {
    if !given.is_empty() {
        return given.to_string();
    }
    let record = record_of(w, folder, sha).filter(|record| !record.pushed);
    record.and_then(|record| record.titles.into_iter().next()).unwrap_or_default()
}

/// A ship begins: its item is in flight
pub fn note_ship(w: &mut dyn World, folder: &str, sha: &str, title: &str) {
    let subject = w.subject(sha);
    let named = if title.is_empty() { subject.clone() } else { title.to_string() };
    w.set_flight(folder, Some(&Flight { titles: vec![named], sha: sha.to_string(), subject, pushed: false }));
}

/// `sha` landed on main (before the release, which takes minutes): its item is on main
pub fn note_pushed(w: &mut dyn World, folder: &str, sha: &str) {
    if let Some(record) = record_of(w, folder, sha) {
        w.set_flight(folder, Some(&Flight { sha: sha.to_string(), pushed: true, ..record }));
    }
}

/// The item's text as the ship began (none: no title, or no such item)
pub fn item_seen(w: &mut dyn ShipWorld, title: &str) -> Option<String> {
    if title.is_empty() { None } else { w.item_text(title) }
}

/// The item was parked, dropped or edited since `seen`: said, and the ship pushes nothing (the maintainer, 2026-10-26, on a
/// paused ship: "Finish it before it ships")
pub fn item_changed(w: &mut dyn ShipWorld, sha: &str, title: &str, seen: Option<&str>) -> bool {
    if seen.is_none() || w.item_text(title).as_deref() == seen {
        return false;
    }
    w.say(&format!("  {} not pushed: its item changed since the build began", short(sha)));
    true
}

/// Its item ended while the ship waited for a fix session (a Pause held one wait 4.5 h on 2026-11-02, after a second ship had
/// put the commit on main): shipped when the item is in done/ with this commit, held when it was queued at the start and is
/// parked or gone now; none: it is still there
pub fn item_ended(w: &mut dyn ShipWorld, sha: &str, title: &str, seen: Option<&str>) -> Option<Shipped> {
    if title.is_empty() {
        return None;
    }
    if w.item_done(title, sha) {
        return Some(Shipped::Shipped);
    }
    (seen.is_some() && w.item_text(title).is_none()).then_some(Shipped::Held)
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
