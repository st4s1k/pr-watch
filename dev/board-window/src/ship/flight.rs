// An item leaves the queue when it ships (it was runner/ts/shipmark.ts; the maintainer, 2026-10-26, from a review of the queue folder): its title is recorded when its ship starts
// (state/shipping-<folder>.json), so a doctor's push marks the right item, not one found by the commit subject. A mark that fails
// is said in queue.log and kept in the record, so the next ship tries it again. The ship's own side: the record of a ship that
// begins and lands, and whether its item changed or ended meanwhile.
use super::shipped::Shipped;
use super::{short, ShipWorld, World};
use serde::{Deserialize, Serialize};

/// The item(s) in flight, the commit and its subject (a rebase keeps the subject), and whether it is on main
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Flight {
    pub titles: Vec<String>,
    pub sha: String,
    #[serde(default)]
    pub subject: String,
    #[serde(default)]
    pub pushed: bool,
    /// The item's text as its first ship began: a ship shipped again judges an edit by it
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// Its commit passed the checks and waits only for the push: a ship shipped again skips them (the push replays over main and checks that)
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub checked: bool,
    /// The items that followed the first on this commit, each with its text when it joined: an edit of one is seen too
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub later: Vec<(String, String)>,
    /// A held, checked record a VIP ship began over: it waits behind, and is the record again when the VIP's item is marked
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub behind: Option<Box<Flight>>,
}

impl Flight {
    /// The folder's record, when it is for `sha`: the same commit, or one with its subject (a rebase or a fix keeps it)
    pub fn record_of(w: &mut dyn World, folder: &str, sha: &str) -> Option<Flight> {
        let record = w.flight(folder)?;
        let same =
            record.sha == sha || (!record.subject.is_empty() && record.subject == w.subject(sha));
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
        let Some(record) = Self::record_of(w, folder, sha) else {
            return;
        }; // another item's record stays as it is
        let kept = Flight {
            titles: left,
            sha: sha.to_string(),
            pushed: true,
            behind: None,
            ..record.clone()
        };
        let next = if !kept.titles.is_empty() {
            Some(kept)
        } else {
            record.behind.map(|held| *held)
        }; // a held record behind it is the record now
        w.set_flight(folder, next.as_ref());
    }

    pub fn forget(w: &mut dyn World, folder: &str, word: &str) {
        if let Some(record) = w.flight(folder).filter(|record| record.sha == word) {
            w.set_flight(folder, record.behind.as_deref());
        }
    }

    /// What an earlier ship left: items on main still queued
    pub fn settle_left(w: &mut dyn World, folder: &str) {
        if let Some(record) = w.flight(folder).filter(|record| record.pushed) {
            Self::mark_shipped(w, folder, &record.titles, &record.sha);
        }
    }

    /// The title a ship goes by: the one given, else the recorded one when it is for this commit; "" when neither
    pub fn title_for(w: &mut dyn World, folder: &str, sha: &str, given: &str) -> String {
        if !given.is_empty() {
            return given.to_string();
        }
        let record = Self::record_of(w, folder, sha).filter(|record| !record.pushed);
        record
            .and_then(|record| record.titles.into_iter().next())
            .unwrap_or_default()
    }

    /// A ship begins: its item is in flight. The record of this very commit, not pushed (a held ship shipped again), is kept with
    /// its titles, and its text is the text seen. Else a new record with `seen`. The text a ship judges an edit by
    pub fn note_ship(
        w: &mut dyn World,
        folder: &str,
        sha: &str,
        title: &str,
        seen: Option<String>,
    ) -> Option<String> {
        if let Some(record) = w
            .flight(folder)
            .filter(|record| record.sha == sha && !record.pushed)
        {
            w.set_flight(folder, Some(&record));
            return Some(record.text).filter(|text| !text.is_empty()).or(seen);
        }
        let subject = w.subject(sha);
        let behind = w.flight(folder).and_then(|old| {
            if old.pushed {
                old.behind
            } else {
                Some(Box::new(old)).filter(|old| old.checked)
            }
        }); // a held commit is not lost to this ship
        let named = if title.is_empty() {
            subject.clone()
        } else {
            title.to_string()
        };
        let text = seen.clone().unwrap_or_default();
        w.set_flight(
            folder,
            Some(&Flight {
                titles: vec![named],
                sha: sha.to_string(),
                subject,
                pushed: false,
                text,
                behind,
                ..Flight::default()
            }),
        );
        seen
    }

    /// A ship held for Bugs: the record is for `sha` (the commit the ship checked), still not pushed
    pub fn note_held(w: &mut dyn World, folder: &str, sha: &str) {
        if let Some(record) = Self::record_of(w, folder, sha) {
            w.set_flight(
                folder,
                Some(&Flight {
                    sha: sha.to_string(),
                    pushed: false,
                    checked: true,
                    ..record
                }),
            );
        }
    }

    /// The record of a checked commit that waits for its push, shipped again: none when it is pushed, or when its commit or its
    /// item is gone (said, and the record dropped)
    pub fn resumable(w: &mut dyn World, folder: &str) -> Option<Flight> {
        let record = w
            .flight(folder)
            .filter(|record| !record.pushed && record.checked)?; // a ship that stopped is not shipped again
        let why = if w.subject(&record.sha).is_empty() {
            "its commit is gone"
        } else if !record
            .titles
            .first()
            .is_some_and(|title| w.queued_as(folder, title))
        {
            "its item left the queue"
        } else {
            return Some(record);
        };
        w.say(&format!(
            "  {} dropped from the shipping record: {why}",
            short(&record.sha)
        ));
        w.set_flight(folder, None);
        None
    }

    /// A ship is in flight and a held record waits behind it
    pub fn held_behind(w: &mut dyn World, folder: &str) -> bool {
        w.flight(folder)
            .is_some_and(|record| !record.pushed && record.behind.is_some())
    }

    /// A commit kept on top of the held record's commit: the record is for it, with both items. The new commit is not checked yet
    pub fn follow(w: &mut dyn ShipWorld, folder: &str, sha: &str, title: &str) {
        let Some(record) = w
            .flight(folder)
            .filter(|record| !record.pushed && w.is_ancestor(&record.sha, sha))
        else {
            return;
        };
        let (subject, text) = (w.subject(sha), w.item_text(title).unwrap_or_default());
        let (mut titles, mut later) = (record.titles.clone(), record.later.clone());
        titles.push(title.to_string());
        later.push((title.to_string(), text));
        w.set_flight(
            folder,
            Some(&Flight {
                titles,
                later,
                sha: sha.to_string(),
                subject,
                checked: false,
                ..record
            }),
        );
    }

    /// The record of `sha`, not pushed, says its checks passed: a ship shipped again skips them
    pub fn is_checked(w: &mut dyn World, folder: &str, sha: &str) -> bool {
        w.flight(folder)
            .is_some_and(|record| record.sha == sha && !record.pushed && record.checked)
    }

    /// A later item on the record changed since it joined: said, and the ship pushes nothing
    pub fn later_changed(w: &mut dyn ShipWorld, folder: &str, sha: &str) -> bool {
        let later = w
            .flight(folder)
            .filter(|record| !record.pushed)
            .map(|record| record.later)
            .unwrap_or_default();
        later
            .iter()
            .any(|(title, text)| !text.is_empty() && Self::item_changed(w, sha, title, Some(text)))
    }

    /// `sha` landed on main (before the release, which takes minutes): its item is on main
    pub fn note_pushed(w: &mut dyn World, folder: &str, sha: &str) {
        if let Some(record) = Self::record_of(w, folder, sha) {
            w.set_flight(
                folder,
                Some(&Flight {
                    sha: sha.to_string(),
                    pushed: true,
                    ..record
                }),
            );
        }
    }

    /// The item's text as the ship began (none: no title, or no such item)
    pub fn item_seen(w: &mut dyn ShipWorld, title: &str) -> Option<String> {
        if title.is_empty() {
            None
        } else {
            w.item_text(title)
        }
    }

    /// The item was parked, dropped or edited since `seen`: said, and the ship pushes nothing (the maintainer, 2026-10-26, on a
    /// paused ship: "Finish it before it ships")
    pub fn item_changed(w: &mut dyn ShipWorld, sha: &str, title: &str, seen: Option<&str>) -> bool {
        if seen.is_none() || w.item_text(title).as_deref() == seen {
            return false;
        }
        w.say(&format!(
            "  {} not pushed: its item changed since the build began",
            short(sha)
        ));
        true
    }

    /// Its item ended while the ship waited for a fix session (a Pause held one wait 4.5 h on 2026-11-02, after a second ship had
    /// put the commit on main): shipped when the item is in done/ with this commit, held when it was queued at the start and is
    /// parked or gone now; none: it is still there
    pub fn item_ended(
        w: &mut dyn ShipWorld,
        sha: &str,
        title: &str,
        seen: Option<&str>,
    ) -> Option<Shipped> {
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
        let all: Vec<&str> = std::iter::once(own)
            .chain(folders.iter().copied())
            .collect();
        let subject = w.subject(sha);
        let recorded = all
            .iter()
            .find_map(|f| Self::record_of(w, f, sha).map(|record| (*f, record.titles)));
        let (folder, titles) = recorded.unwrap_or_else(|| {
            (
                all.iter()
                    .copied()
                    .find(|f| w.queued_as(f, &subject))
                    .unwrap_or(own),
                vec![subject],
            )
        });
        Self::mark_shipped(w, folder, &titles, sha);
    }
}
