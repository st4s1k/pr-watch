use std::collections::HashMap;

use prw_store::keep::Say;
use prw_types::clock;

use crate::waiting::Tally;

pub struct WaitingReply {
    pub thread: String,
    pub state: Say,
    pub since: i64,
}

pub struct WaitingSnap {
    pub post_every_reply: bool,
    pub staged_fixes: bool,
    pub open_threads: Vec<String>,
    pub said: HashMap<String, String>,
    pub replies: Vec<WaitingReply>,
    pub has_staged: bool,
    pub push_note: Option<(Say, i64)>,
}

pub struct WaitingRule;

impl WaitingRule {
    pub fn tally(snap: &WaitingSnap) -> Tally {
        let mut tally = Tally::default();
        for one in &snap.replies {
            match one.state {
                Say::Written => {
                    if Self::posts_at_next_check(snap, &one.thread) {
                        tally.next_check += 1;
                    } else {
                        tally.written += 1;
                    }
                }
                Say::Due | Say::Sending | Say::Unsure => tally.due += 1,
                Say::Posted => {
                    tally.posted += 1;
                    tally.posted_at = Some(Self::clock_time(one.since));
                }
                Say::Dropped => {}
            }
        }
        tally
    }

    pub fn lines(snap: &WaitingSnap) -> Vec<String> {
        let mut lines = Vec::new();
        for one in &snap.replies {
            let posts = match one.state {
                Say::Written if Self::posts_at_next_check(snap, &one.thread) => "at the next check",
                Say::Written
                | Say::Due
                | Say::Sending
                | Say::Unsure
                | Say::Posted
                | Say::Dropped => "with the next push",
            };
            let says = Self::says(one.state, one.since, posts);
            lines.push(format!("reply in {}: {says}", one.thread));
        }
        if snap.has_staged {
            lines.push("push: staged, pushes when the lease is clear".into());
        }
        if let Some((state, since)) = snap.push_note {
            let says = Self::says(state, since, "with the next push");
            lines.push(format!("push note: {says}"));
        }
        lines
    }

    pub fn push_due(
        staged_fixes: bool,
        open_threads: &[String],
        said: &HashMap<String, String>,
    ) -> bool {
        staged_fixes
            || open_threads
                .iter()
                .any(|id| said.get(id).is_some_and(|word| word.starts_with("fixed")))
    }

    pub fn not_changed_open(
        open_threads: &[String],
        said: &HashMap<String, String>,
        thread: &str,
    ) -> bool {
        open_threads.iter().any(|open| open == thread)
            && said
                .get(thread)
                .is_some_and(|word| word.starts_with("not changed"))
    }

    pub fn posts_at_next_check(snap: &WaitingSnap, thread: &str) -> bool {
        if !snap.post_every_reply {
            return false;
        }
        if Self::push_due(snap.staged_fixes, &snap.open_threads, &snap.said) {
            return false;
        }
        Self::not_changed_open(&snap.open_threads, &snap.said, thread)
    }

    fn says(state: Say, since: i64, written_posts: &str) -> String {
        match state {
            Say::Written => format!("written, posts {written_posts}"),
            Say::Due => "due, posts at the next check".into(),
            Say::Unsure => "unsure, read before it goes again".into(),
            Say::Posted => format!("posted {}", Self::clock_time(since)),
            Say::Sending | Say::Dropped => state.id().into(),
        }
    }

    fn clock_time(at: i64) -> String {
        let minutes = clock::local_minutes(at);
        format!("{:02}:{:02}", minutes / 60, minutes % 60)
    }
}

#[cfg(test)]
#[path = "tests/waiting.rs"]
mod tests;
