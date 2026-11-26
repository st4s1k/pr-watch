use super::shipped::Shipped;
use super::{short, ShipWorld, World};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Flight {
    pub titles: Vec<String>,
    pub sha: String,
    #[serde(default)]
    pub subject: String,
    #[serde(default)]
    pub pushed: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub checked: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub later: Vec<(String, String)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub behind: Option<Box<Flight>>,
}

impl Flight {
    pub fn record_of(w: &mut dyn World, folder: &str, sha: &str) -> Option<Flight> {
        let record = w.flight(folder)?;
        let same =
            record.sha == sha || (!record.subject.is_empty() && record.subject == w.subject(sha));
        same.then_some(record)
    }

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
        };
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
        };
        w.set_flight(folder, next.as_ref());
    }

    pub fn forget(w: &mut dyn World, folder: &str, word: &str) {
        if let Some(record) = w.flight(folder).filter(|record| record.sha == word) {
            w.set_flight(folder, record.behind.as_deref());
        }
    }

    pub fn settle_left(w: &mut dyn World, folder: &str) {
        if let Some(record) = w.flight(folder).filter(|record| record.pushed) {
            Self::mark_shipped(w, folder, &record.titles, &record.sha);
        }
    }

    pub fn title_for(w: &mut dyn World, folder: &str, sha: &str, given: &str) -> String {
        if !given.is_empty() {
            return given.to_string();
        }
        let record = Self::record_of(w, folder, sha).filter(|record| !record.pushed);
        record
            .and_then(|record| record.titles.into_iter().next())
            .unwrap_or_default()
    }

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
        });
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

    pub fn resumable(w: &mut dyn World, folder: &str) -> Option<Flight> {
        let record = w
            .flight(folder)
            .filter(|record| !record.pushed && record.checked)?;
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

    pub fn held_behind(w: &mut dyn World, folder: &str) -> bool {
        w.flight(folder)
            .is_some_and(|record| !record.pushed && record.behind.is_some())
    }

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

    pub fn is_checked(w: &mut dyn World, folder: &str, sha: &str) -> bool {
        w.flight(folder)
            .is_some_and(|record| record.sha == sha && !record.pushed && record.checked)
    }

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

    pub fn item_seen(w: &mut dyn ShipWorld, title: &str) -> Option<String> {
        if title.is_empty() {
            None
        } else {
            w.item_text(title)
        }
    }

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
