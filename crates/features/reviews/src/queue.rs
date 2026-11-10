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

pub fn get(conn: &Connection, key: &str) -> Result<Option<Entry>, Failure> {
    Ok(keep::note_get(conn, KIND, key)?.and_then(|text| serde_json::from_str(&text).ok()))
}

pub fn put(conn: &mut Connection, key: &str, entry: &Entry) -> Result<(), Failure> {
    keep::note_put(
        conn,
        KIND,
        key,
        &serde_json::to_string(entry).unwrap_or_default(),
    )
}

pub fn del(conn: &mut Connection, key: &str) -> Result<(), Failure> {
    keep::note_del(conn, KIND, key)
}

pub fn all(conn: &Connection) -> Result<Vec<(String, Entry)>, Failure> {
    Ok(keep::notes(conn, KIND)?
        .into_iter()
        .filter_map(|(key, text)| Some((key, serde_json::from_str(&text).ok()?)))
        .collect())
}

impl Entry {
    /// An entry as the check sees the PR now: its head, the latest word of others, and what makes it wait.
    pub fn seen(picture: &Picture, at: i64) -> Entry {
        Entry {
            at,
            lines: picture.size,
            head: picture.head.clone(),
            said: latest_said(picture),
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
        let said = latest_said(picture);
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
    let next = keep::note_get(conn, ASKS, "count")?
        .and_then(|text| text.parse::<u64>().ok())
        .unwrap_or(0)
        + 1;
    keep::note_put(conn, ASKS, "count", &next.to_string())?;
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
        (rank(entry), within, tie(key, entry.mine))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_pass_starts_after_every_full_review_but_after_none_asked_for() {
        let at = |lines, short, asked| {
            (
                format!("pr{lines}{short}{asked:?}"),
                Entry {
                    at: 100,
                    lines,
                    short,
                    asked,
                    ..Entry::default()
                },
            )
        };
        // the short pass is the smallest and the oldest, a retry waits too: it still starts after a bigger full review
        let entries = vec![
            at(1, true, None),
            at(900, false, None),
            at(500, false, Some(1)),
        ];
        let order = in_order(entries, 100, 900);
        assert_eq!(
            order,
            ["pr500falseSome(1)", "pr900falseNone", "pr1trueNone"]
        );
        // a short pass that waited past max_wait does not jump the full reviews
        let late = in_order(vec![at(1, true, None), at(900, false, None)], 100_000, 900);
        assert_eq!(late, ["pr900falseNone", "pr1trueNone"]);
    }

    fn pushed(event_at: i64) -> Entry {
        Entry {
            at: 1000,
            event_at,
            pushes: true,
            ..Entry::default()
        }
    }

    #[test]
    fn the_wait_is_the_quiet_time_after_the_last_event_and_at_most_three_times_it_after_the_first()
    {
        let quiet = 300;
        assert_eq!(pushed(1000).quiet_until(quiet), Some(1300));
        assert_eq!(
            pushed(1200).quiet_until(quiet),
            Some(1500),
            "a later push moves it"
        );
        assert_eq!(
            pushed(1800).quiet_until(quiet),
            Some(1900),
            "never past 3 × quiet from the first"
        );
        assert_eq!(pushed(1000).quiet_until(0), None, "0: no wait");
    }

    #[test]
    fn a_pass_you_asked_for_a_retry_or_a_pr_with_nothing_to_wait_for_does_not_wait() {
        let asked = Entry {
            asked: Some(1),
            ..pushed(1000)
        };
        let retry = Entry {
            retry: true,
            ..pushed(1000)
        };
        let calm = Entry {
            pushes: false,
            unanswered: false,
            ..pushed(1000)
        };
        let threads = Entry {
            pushes: false,
            unanswered: true,
            ..pushed(1000)
        };
        assert_eq!(asked.quiet_until(300), None);
        assert_eq!(retry.quiet_until(300), None);
        assert_eq!(calm.quiet_until(300), None);
        assert_eq!(threads.quiet_until(300), Some(1300));
    }
}

#[cfg(test)]
mod seen_tests {
    use super::*;

    fn picture(mine: bool, private_head: &str) -> Picture {
        Picture {
            mine,
            head: "new".into(),
            private_head: private_head.into(),
            unanswered: 1,
            ..Picture::default()
        }
    }

    #[test]
    fn a_push_to_a_reviewed_pr_of_yours_waits_for_the_pushes_to_stop_and_a_first_review_does_not() {
        assert!(Entry::seen(&picture(true, "old"), 5).pushes);
        assert!(
            !Entry::seen(&picture(true, ""), 5).pushes,
            "a first private review"
        );
        assert!(
            !Entry::seen(&picture(true, "new"), 5).pushes,
            "the same head"
        );
        let theirs = Entry::seen(&picture(false, "old"), 5);
        assert!(
            !theirs.pushes && theirs.unanswered,
            "another's PR waits for answers, not pushes"
        );
    }

    #[test]
    fn a_new_head_or_a_new_word_of_others_moves_the_wait_on_and_yours_does_not() {
        let mut entry = Entry::seen(&picture(false, ""), 10);
        entry.look(&picture(false, ""), 20);
        assert_eq!(entry.event_at, 10, "nothing changed");
        let mut spoken = picture(false, "");
        spoken.said = vec![prw_pr::picture::Said {
            by: "eve".into(),
            at: "2026-11-02T10:00:00Z".into(),
        }];
        entry.look(&spoken, 30);
        assert_eq!(entry.event_at, 30, "eve spoke");
        let mut own = Entry::seen(&picture(true, "old"), 10);
        own.look(&spoken_by_others(), 40);
        assert_eq!(own.event_at, 10, "a word on your own PR is no push");
    }

    fn spoken_by_others() -> Picture {
        let mut one = picture(true, "old");
        one.said = vec![prw_pr::picture::Said {
            by: "eve".into(),
            at: "2026-11-02T10:00:00Z".into(),
        }];
        one
    }

    #[test]
    fn passes_of_the_same_size_and_time_start_your_newest_pr_first_and_anothers_lowest_first() {
        let at = |key: &str, mine| {
            (
                key.to_string(),
                Entry {
                    at: 100,
                    lines: 24,
                    mine,
                    ..Entry::default()
                },
            )
        };
        let yours = vec![at("api#99", true), at("api#315", true), at("web#7", true)];
        assert_eq!(in_order(yours, 100, 900), ["api#315", "api#99", "web#7"]);
        let theirs = vec![
            at("api#315", false),
            at("api#99", false),
            at("web#7", false),
        ];
        assert_eq!(in_order(theirs, 100, 900), ["api#99", "api#315", "web#7"]);
    }
}
