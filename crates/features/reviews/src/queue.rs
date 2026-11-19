//! The queue of passes that wait for a worker: one entry per PR, and the order they start in. The ones asked for (Review
//! now, Go first) go first in the order they were asked, then the ones you placed, then the ones that waited `max_wait`
//! or longer (oldest first), then the smallest. The retries come after those, and the short passes last of all.
use prw_core::keep;
use prw_core::prkey::PrKey;
use prw_core::store::Connection;
use prw_core::wire::Failure;
use prw_pr::picture::Picture;
use serde::{Deserialize, Serialize};

const KIND: &str = "queue";
const ASKS: &str = "asks";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    /// When it was queued, and how many lines the PR has.
    pub at: i64,
    pub lines: u32,
    /// The number of the press that asked for it (Review now, Go first); the next press has the next number.
    pub asked: Option<u64>,
    /// Its rank in the order you put the queue in.
    pub placed: Option<u32>,
    /// The try after a first stop at the time limit: it starts last.
    pub retry: bool,
    /// A short pass (the conflict pass, the failing-check pass): it waits after the full reviews.
    pub short: bool,
    /// The head and the latest word of others as the check last read them, and when either last changed: the quiet
    /// wait counts from there.
    pub head: String,
    pub said: String,
    pub event_at: i64,
    /// Your own PR after a push to a head already reviewed: its private review waits for the pushes to stop.
    pub pushes: bool,
    /// Your own PR (the old app lists those newest first, and starts them in that order when the rest ties).
    pub mine: bool,
    /// Another's PR where some of your threads wait for an answer: its pass waits while the author works through them.
    pub unanswered: bool,
}

impl Entry {
    pub fn get(conn: &Connection, key: &str) -> Result<Option<Entry>, Failure> {
        Ok(keep::Keep::on(conn)
            .note_get(KIND, key)?
            .and_then(|text| serde_json::from_str(&text).ok()))
    }

    pub fn put(&self, conn: &mut Connection, key: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(KIND, key, &serde_json::to_string(self).unwrap_or_default())
    }

    pub fn del(conn: &mut Connection, key: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del(KIND, key)
    }

    pub fn all(conn: &Connection) -> Result<Vec<(String, Entry)>, Failure> {
        Ok(keep::Keep::on(conn)
            .notes(KIND)?
            .into_iter()
            .filter_map(|(key, text)| Some((key, serde_json::from_str(&text).ok()?)))
            .collect())
    }
    /// An entry as the check sees the PR now: its head, the latest word of others, and what makes it wait.
    pub fn seen(picture: &Picture, at: i64) -> Entry {
        Entry {
            at,
            lines: picture.size,
            head: picture.head.clone(),
            said: Self::latest_said(picture),
            event_at: at,
            mine: picture.mine,
            pushes: picture.mine
                && !picture.private_head.is_empty()
                && picture.private_head != picture.head,
            unanswered: picture.unanswered > 0,
            ..Entry::default()
        }
    }

    /// The check looks again: a new head, or a new word of others on another's PR, moves the quiet wait on.
    pub fn look(&mut self, picture: &Picture, now: i64) {
        let said = Self::latest_said(picture);
        if self.head != picture.head || (!picture.mine && self.said != said) {
            self.event_at = now;
        }
        self.head = picture.head.clone();
        self.said = said;
        self.unanswered = picture.unanswered > 0;
    }

    /// It waited `max_wait` or longer: it goes ahead of the smaller ones (0: smallest first only).
    pub fn late(&self, now: i64, max_wait: i64) -> bool {
        max_wait > 0 && now - self.at >= max_wait
    }

    /// When the wait for the author, or for the pushes to stop, ends: `quiet` after the last event, at most 3 × `quiet`
    /// after the first. None: this pass does not wait (a pass you asked for or the try after a time limit, no push, no
    /// thread waiting for an answer, or `quiet` 0).
    pub fn quiet_until(&self, quiet: i64) -> Option<i64> {
        let waits = self.asked.is_none() && !self.retry && (self.pushes || self.unanswered);
        (waits && quiet > 0).then(|| (self.event_at + quiet).min(self.at + 3 * quiet))
    }

    /// The newest word of someone else on the PR (a stamp; "" when none).
    fn latest_said(picture: &Picture) -> String {
        picture
            .said
            .iter()
            .map(|said| said.at.as_str())
            .max()
            .unwrap_or("")
            .to_string()
    }

    /// The number of the next press that asks for a pass.
    pub fn next_ask(conn: &mut Connection) -> Result<u64, Failure> {
        let next = keep::Keep::on(conn)
            .note_get(ASKS, "count")?
            .and_then(|text| text.parse::<u64>().ok())
            .unwrap_or(0)
            + 1;
        keep::Keep::on(conn).note_put(ASKS, "count", &next.to_string())?;
        Ok(next)
    }

    /// The keys of `entries` in the order they start in.
    pub fn in_order(mut entries: Vec<(String, Entry)>, now: i64, max_wait: i64) -> Vec<String> {
        let late = |entry: &Entry| entry.late(now, max_wait);
        let rank = |entry: &Entry| {
            if entry.asked.is_some() {
                0
            } else if entry.placed.is_some() {
                1
            } else if entry.short {
                5
            } else if entry.retry {
                4
            } else if late(entry) {
                2
            } else {
                3
            }
        };
        entries.sort_by_key(|(key, entry)| {
            let within = match rank(entry) {
                0 => (entry.asked.unwrap_or(0), 0),
                1 => (u64::from(entry.placed.unwrap_or(0)), 0),
                2 => (u64::try_from(entry.at).unwrap_or(0), u64::from(entry.lines)),
                _ => (u64::from(entry.lines), u64::try_from(entry.at).unwrap_or(0)),
            };
            (rank(entry), within, Self::tie(key, entry.mine))
        });
        entries.into_iter().map(|(key, _)| key).collect()
    }

    /// The last tie-break, as the old app lists them: another's PRs by number, your own newest (the highest number) first.
    fn tie(key: &str, mine: bool) -> (String, i64) {
        let Ok(pr) = key.parse::<PrKey>() else {
            return (key.to_string(), 0);
        };
        let number = i64::try_from(pr.number()).unwrap_or(0);
        (pr.repo().to_string(), if mine { -number } else { number })
    }
}

#[cfg(test)]
#[path = "tests/queue.rs"]
mod tests;
