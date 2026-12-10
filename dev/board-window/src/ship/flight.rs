use super::git::Git;
use super::queue::ShipQueue;
use super::release::ShipRelease;
use super::shipped::Shipped;
use super::{short, ShipWorld};
use crate::reader::shipping::ITEM_CHANGED;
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
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub held: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub later: Vec<(String, String)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub behind: Option<Box<Flight>>,
}

impl Flight {
    pub fn record_of(
        git: &dyn Git,
        release: &dyn ShipRelease,
        folder: &str,
        sha: &str,
    ) -> Option<Flight> {
        let record = release.flight(folder)?;
        let same =
            record.sha == sha || (!record.subject.is_empty() && record.subject == git.subject(sha));
        same.then_some(record)
    }

    pub fn mark_shipped(
        git: &dyn Git,
        queue: &dyn ShipQueue,
        release: &dyn ShipRelease,
        folder: &str,
        titles: &[String],
        sha: &str,
    ) {
        let mut left = vec![];
        for title in titles {
            let why = queue.queue_done(folder, title, sha);
            if !why.is_empty() {
                release.say(&format!("  could not mark {title} done: {why}"));
                left.push(title.clone());
            }
        }
        let Some(record) = Self::record_of(git, release, folder, sha) else {
            return;
        };
        let kept = Flight {
            titles: left,
            sha: sha.to_string(),
            pushed: true,
            behind: None,
            ..record.clone()
        };
        let next = if kept.titles.is_empty() {
            record.behind.map(|held| *held)
        } else {
            Some(kept)
        };
        release.set_flight(folder, next.as_ref());
    }

    pub fn forget(release: &dyn ShipRelease, folder: &str, word: &str) {
        if let Some(record) = release.flight(folder).filter(|record| record.sha == word) {
            release.set_flight(folder, record.behind.as_deref());
        }
    }

    pub fn settle_left(
        git: &dyn Git,
        queue: &dyn ShipQueue,
        release: &dyn ShipRelease,
        folder: &str,
    ) {
        if let Some(record) = release.flight(folder).filter(|record| record.pushed) {
            Self::mark_shipped(git, queue, release, folder, &record.titles, &record.sha);
        }
    }

    pub fn title_for(
        git: &dyn Git,
        release: &dyn ShipRelease,
        folder: &str,
        sha: &str,
        given: &str,
    ) -> String {
        if !given.is_empty() {
            return given.to_string();
        }
        let record = Self::record_of(git, release, folder, sha).filter(|record| !record.pushed);
        record
            .and_then(|record| record.titles.into_iter().next())
            .unwrap_or_default()
    }

    pub fn note_ship(
        git: &dyn Git,
        release: &dyn ShipRelease,
        folder: &str,
        sha: &str,
        title: &str,
        seen: Option<String>,
    ) -> Option<String> {
        if let Some(record) = release
            .flight(folder)
            .filter(|record| record.sha == sha && !record.pushed)
        {
            release.set_flight(folder, Some(&record));
            return Some(record.text).filter(|text| !text.is_empty()).or(seen);
        }
        let subject = git.subject(sha);
        let behind = release.flight(folder).and_then(|old| {
            if old.pushed {
                old.behind
            } else {
                Some(Box::new(old)).filter(|old| old.checked || old.held)
            }
        });
        let named = if title.is_empty() {
            subject.clone()
        } else {
            title.to_string()
        };
        let text = seen.clone().unwrap_or_default();
        release.set_flight(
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

    pub fn note_held(git: &dyn Git, release: &dyn ShipRelease, folder: &str, sha: &str) {
        if let Some(record) = Self::record_of(git, release, folder, sha) {
            release.set_flight(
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

    pub fn note_held_unchecked(git: &dyn Git, release: &dyn ShipRelease, folder: &str, sha: &str) {
        if let Some(record) = Self::record_of(git, release, folder, sha) {
            release.set_flight(
                folder,
                Some(&Flight {
                    sha: sha.to_string(),
                    pushed: false,
                    checked: false,
                    held: true,
                    ..record
                }),
            );
        }
    }

    pub fn resumable(
        git: &dyn Git,
        queue: &dyn ShipQueue,
        release: &dyn ShipRelease,
        folder: &str,
    ) -> Option<Flight> {
        let record = release
            .flight(folder)
            .filter(|record| !record.pushed && (record.checked || record.held))?;
        let why = if git.subject(&record.sha).is_empty() {
            "its commit is gone"
        } else if !record
            .titles
            .first()
            .is_some_and(|title| queue.queued_as(folder, title))
        {
            "its item left the queue"
        } else {
            return Some(record);
        };
        release.say(&format!(
            "  {} dropped from the shipping record: {why}",
            short(&record.sha)
        ));
        release.set_flight(folder, None);
        None
    }

    pub fn held_behind(release: &dyn ShipRelease, folder: &str) -> bool {
        release
            .flight(folder)
            .is_some_and(|record| !record.pushed && record.behind.is_some())
    }

    pub fn follow(
        w: &dyn ShipWorld,
        git: &dyn Git,
        release: &dyn ShipRelease,
        folder: &str,
        sha: &str,
        title: &str,
    ) {
        let Some(record) = release
            .flight(folder)
            .filter(|record| !record.pushed && git.is_ancestor(&record.sha, sha))
        else {
            return;
        };
        let (subject, text) = (git.subject(sha), w.item_text(title).unwrap_or_default());
        let (mut titles, mut later) = (record.titles.clone(), record.later.clone());
        titles.push(title.to_string());
        later.push((title.to_string(), text));
        release.set_flight(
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

    pub fn is_checked(release: &dyn ShipRelease, folder: &str, sha: &str) -> bool {
        release
            .flight(folder)
            .is_some_and(|record| record.sha == sha && !record.pushed && record.checked)
    }

    pub fn later_changed(
        w: &dyn ShipWorld,
        release: &dyn ShipRelease,
        folder: &str,
        sha: &str,
    ) -> bool {
        let later = release
            .flight(folder)
            .filter(|record| !record.pushed)
            .map(|record| record.later)
            .unwrap_or_default();
        later.iter().any(|(title, text)| {
            !text.is_empty() && Self::item_changed(w, release, sha, title, Some(text))
        })
    }

    pub fn note_pushed(git: &dyn Git, release: &dyn ShipRelease, folder: &str, sha: &str) {
        Self::note_pushed_for(git, release, folder, sha, sha);
    }

    pub fn note_pushed_for(
        git: &dyn Git,
        release: &dyn ShipRelease,
        folder: &str,
        record_sha: &str,
        pushed_sha: &str,
    ) {
        let Some(record) = Self::record_of(git, release, folder, record_sha)
            .or_else(|| Self::record_of(git, release, folder, pushed_sha))
        else {
            return;
        };
        if record.pushed && record.sha == pushed_sha {
            return;
        }
        release.set_flight(
            folder,
            Some(&Flight {
                sha: pushed_sha.to_string(),
                pushed: true,
                ..record
            }),
        );
    }

    pub fn item_seen(w: &dyn ShipWorld, title: &str) -> Option<String> {
        if title.is_empty() {
            None
        } else {
            w.item_text(title)
        }
    }

    pub fn item_changed(
        w: &dyn ShipWorld,
        release: &dyn ShipRelease,
        sha: &str,
        title: &str,
        seen: Option<&str>,
    ) -> bool {
        if seen.is_none() || w.item_text(title).as_deref() == seen {
            return false;
        }
        release.say(&format!("  {} not pushed: {ITEM_CHANGED}", short(sha)));
        true
    }

    pub fn item_ended(
        w: &dyn ShipWorld,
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

    pub fn mark_pushed_in(
        git: &dyn Git,
        queue: &dyn ShipQueue,
        release: &dyn ShipRelease,
        own: &str,
        folders: &[&str],
        sha: &str,
    ) {
        let all: Vec<&str> = std::iter::once(own)
            .chain(folders.iter().copied())
            .collect();
        let subject = git.subject(sha);
        let recorded = all
            .iter()
            .find_map(|f| Self::record_of(git, release, f, sha).map(|record| (*f, record.titles)));
        let (folder, titles) = recorded.unwrap_or_else(|| {
            (
                all.iter()
                    .copied()
                    .find(|f| queue.queued_as(f, &subject))
                    .unwrap_or(own),
                vec![subject],
            )
        });
        Self::mark_shipped(git, queue, release, folder, &titles, sha);
    }
}
