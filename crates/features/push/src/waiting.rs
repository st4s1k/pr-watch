//! What a PR still has to post or push, as its owners keep it: the replies, the staged push and the push note. The reads
//! write nothing, so `prw waiting` and `prw post-replies` can run twice.
use prw_core::keep::{self, Standing};
use prw_core::wire::Failure;
use prw_core::{clock, store::Connection};
use prw_pr::engine::{PUSH_NOTE, PUSH_NOTE_DUE, REPLY_POSTED_AT, REPLY_UNSURE};

/// How many replies of a PR are in each standing, and when the last posted one went up.
#[derive(Default)]
pub struct Tally {
    pub posted: usize,
    pub posted_at: Option<String>,
    pub due: usize,
    pub written: usize,
}

impl Tally {
    pub fn of(conn: &Connection, key: &str) -> Result<Tally, Failure> {
        let mut tally = Tally::default();
        for (reply, standing) in keep::Replies::on(conn).of(key)? {
            match standing {
                Standing::Written => tally.written += 1,
                Standing::Due => tally.due += 1,
                Standing::Posted => {
                    tally.posted += 1;
                    tally.posted_at =
                        Self::posted_at(conn, key, &reply.thread)?.or(tally.posted_at);
                }
            }
        }
        Ok(tally)
    }

    /// One line for each reply, the staged push and the push note of the PR.
    pub fn lines(conn: &Connection, key: &str) -> Result<Vec<String>, Failure> {
        let mut lines = Vec::new();
        for (reply, standing) in keep::Replies::on(conn).of(key)? {
            let thread = &reply.thread;
            let unsure = keep::Keep::on(conn)
                .note_get(REPLY_UNSURE, &format!("{key}/{thread}"))?
                .is_some();
            let says = match standing {
                Standing::Posted => match Self::posted_at(conn, key, thread)? {
                    Some(time) => format!("posted {time}"),
                    None => "posted".into(),
                },
                _ if unsure => "unsure, read before it goes again".into(),
                Standing::Written => "written, posts with the next push".into(),
                Standing::Due => "due, posts at the next check".into(),
            };
            lines.push(format!("reply in {thread}: {says}"));
        }
        if keep::Keep::on(conn).staged(key)?.is_some() {
            lines.push("push: staged, pushes when the lease is clear".into());
        }
        if keep::Keep::on(conn).note_get(PUSH_NOTE, key)?.is_some() {
            lines.push(
                if keep::Keep::on(conn).note_get(PUSH_NOTE_DUE, key)?.is_some() {
                    "push note: pushed, the comment did not go, posts at the next check"
                } else {
                    "push note: kept, posts with the next push"
                }
                .into(),
            );
        }
        Ok(lines)
    }

    /// When the reply in `thread` went up: the time, or nothing when no time was kept.
    fn posted_at(conn: &Connection, key: &str, thread: &str) -> Result<Option<String>, Failure> {
        Ok(keep::Keep::on(conn)
            .note_get(REPLY_POSTED_AT, &format!("{key}/{thread}"))?
            .and_then(|stamp| Self::clock_time(&stamp)))
    }

    /// The hour and minute of a kept stamp, in the local zone.
    fn clock_time(stamp: &str) -> Option<String> {
        let minutes = clock::local_minutes(clock::parse(stamp)?);
        Some(format!("{:02}:{:02}", minutes / 60, minutes % 60))
    }
}
