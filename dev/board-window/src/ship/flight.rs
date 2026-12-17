use super::git::Git;
use super::queue::ShipQueue;
use super::release::ShipRelease;
use super::shipped::Shipped;
use super::{short, ShipWorld};
use crate::reader::shipping::ITEM_CHANGED;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ItemChange {
    Same,
    IdsOnly,
    Lines(String),
    Gone,
}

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

    pub fn note_seen(
        git: &dyn Git,
        release: &dyn ShipRelease,
        folder: &str,
        sha: &str,
        text: Option<&str>,
        later: Option<Vec<(String, String)>>,
    ) {
        let Some(record) = release.flight(folder).filter(|record| !record.pushed) else {
            return;
        };
        let subject = git.subject(sha);
        release.set_flight(
            folder,
            Some(&Flight {
                sha: sha.to_string(),
                subject: if subject.is_empty() {
                    record.subject
                } else {
                    subject
                },
                text: text.map_or(record.text, str::to_string),
                later: later.unwrap_or(record.later),
                ..record
            }),
        );
    }

    pub fn later_changed(
        w: &dyn ShipWorld,
        release: &dyn ShipRelease,
        folder: &str,
        sha: &str,
    ) -> ItemChange {
        Self::later_changed_with(w, release, folder, sha).0
    }

    pub fn later_changed_with(
        w: &dyn ShipWorld,
        release: &dyn ShipRelease,
        folder: &str,
        sha: &str,
    ) -> (ItemChange, Vec<(String, String)>) {
        let later = release
            .flight(folder)
            .filter(|record| !record.pushed)
            .map(|record| record.later)
            .unwrap_or_default();
        let mut diffs = vec![];
        let mut updated = vec![];
        let mut ids_only = false;
        for (title, text) in &later {
            if text.is_empty() {
                updated.push((title.clone(), text.clone()));
                continue;
            }
            let (change, current) =
                Self::item_changed_with(w, release, sha, title, Some(text), None);
            updated.push((title.clone(), current.unwrap_or_else(|| text.clone())));
            match change {
                ItemChange::Gone => return (ItemChange::Gone, vec![]),
                ItemChange::Lines(diff) => diffs.push(diff),
                ItemChange::IdsOnly => ids_only = true,
                ItemChange::Same => {}
            }
        }
        let change = if !diffs.is_empty() {
            ItemChange::Lines(diffs.join("\n"))
        } else if ids_only {
            ItemChange::IdsOnly
        } else {
            ItemChange::Same
        };
        (change, updated)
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
    ) -> ItemChange {
        Self::item_changed_with(w, release, sha, title, seen, None).0
    }

    pub fn item_changed_with(
        w: &dyn ShipWorld,
        release: &dyn ShipRelease,
        sha: &str,
        title: &str,
        seen: Option<&str>,
        joined: Option<&str>,
    ) -> (ItemChange, Option<String>) {
        if seen.is_none() {
            return (ItemChange::Same, None);
        }
        let current = w.item_text(title);
        let change = Self::text_change(release, sha, seen, current.as_deref(), joined);
        (change, current)
    }

    pub fn text_change(
        release: &dyn ShipRelease,
        sha: &str,
        seen: Option<&str>,
        current: Option<&str>,
        joined: Option<&str>,
    ) -> ItemChange {
        let Some(old) = seen else {
            return ItemChange::Same;
        };
        let Some(new) = current else {
            release.say(&format!("  {} not pushed: {ITEM_CHANGED}", short(sha)));
            return ItemChange::Gone;
        };
        if old == new {
            return ItemChange::Same;
        }
        if Self::only_ids_or_space(old, new) {
            release.say(&format!(
                "  {} item changed only commit ids or whitespace: pushing",
                short(sha)
            ));
            return ItemChange::IdsOnly;
        }
        let diff = Self::changed_lines(old, new, joined);
        if diff.is_empty() {
            return ItemChange::Same;
        }
        release.say(&format!(
            "  {} item words changed: joining changed lines",
            short(sha)
        ));
        ItemChange::Lines(format!("Item words changed:\n{diff}"))
    }

    fn only_ids_or_space(old: &str, new: &str) -> bool {
        let a: Vec<&str> = old.split_whitespace().collect();
        let b: Vec<&str> = new.split_whitespace().collect();
        a.len() == b.len()
            && a.iter()
                .zip(b.iter())
                .all(|(x, y)| x == y || Self::same_bar_ids(x, y))
    }

    fn same_bar_ids(a: &str, b: &str) -> bool {
        let sa = Self::word_parts(a);
        let sb = Self::word_parts(b);
        sa.len() == sb.len()
            && sa
                .iter()
                .zip(sb.iter())
                .all(|(x, y)| x == y || (Self::is_commit_id(x) && Self::is_commit_id(y)))
    }

    fn word_parts(s: &str) -> Vec<&str> {
        let mut out = vec![];
        let mut start = 0;
        let bytes = s.as_bytes();
        while start < bytes.len() {
            let word = bytes[start].is_ascii_alphanumeric();
            let mut end = start + 1;
            while end < bytes.len() && bytes[end].is_ascii_alphanumeric() == word {
                end += 1;
            }
            out.push(&s[start..end]);
            start = end;
        }
        out
    }

    fn is_commit_id(word: &str) -> bool {
        (7..=40).contains(&word.len())
            && word.bytes().all(|b| b.is_ascii_hexdigit())
            && word.bytes().any(|b| b.is_ascii_digit())
            && word.bytes().any(|b| b.is_ascii_alphabetic())
    }

    fn changed_lines(old: &str, new: &str, joined: Option<&str>) -> String {
        let old_lines: Vec<&str> = old.lines().collect();
        let new_lines: Vec<&str> = new
            .lines()
            .filter(|line| !Self::already_joined(line, joined))
            .collect();
        let (m, n) = (old_lines.len(), new_lines.len());
        let mut lcs = vec![vec![0usize; n + 1]; m + 1];
        for i in (0..m).rev() {
            for j in (0..n).rev() {
                lcs[i][j] = if old_lines[i] == new_lines[j] {
                    lcs[i + 1][j + 1] + 1
                } else {
                    lcs[i + 1][j].max(lcs[i][j + 1])
                };
            }
        }
        let mut out = vec![];
        let (mut i, mut j) = (0, 0);
        while i < m && j < n {
            if old_lines[i] == new_lines[j] {
                i += 1;
                j += 1;
            } else if lcs[i + 1][j] >= lcs[i][j + 1] {
                out.push(format!("- {}", old_lines[i]));
                i += 1;
            } else {
                out.push(format!("+ {}", new_lines[j]));
                j += 1;
            }
        }
        while i < m {
            out.push(format!("- {}", old_lines[i]));
            i += 1;
        }
        while j < n {
            out.push(format!("+ {}", new_lines[j]));
            j += 1;
        }
        out.join("\n")
    }

    fn already_joined(line: &str, joined: Option<&str>) -> bool {
        let Some(joined) = joined else {
            return false;
        };
        let Some((_, part)) = line
            .strip_prefix("New part (")
            .and_then(|rest| rest.split_once("): "))
        else {
            return false;
        };
        joined.lines().any(|j| j.trim_end() == part.trim_end())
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
