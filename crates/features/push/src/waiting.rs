use prw_pr::engine::{Ctx, PUSH_NOTE, PUSH_NOTE_DUE, REPLY_POSTED_AT, REPLY_UNSURE};
use prw_store::keep::{self, Standing};
use prw_store::store::Connection;
use prw_types::clock;
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;

use crate::reply::ReplyDraft;

#[derive(Default)]
pub struct Tally {
    pub posted: usize,
    pub posted_at: Option<String>,
    pub due: usize,
    pub next_check: usize,
    pub written: usize,
}

impl Tally {
    pub fn of(ctx: &Ctx, state_dir: &StateDir, key: &str) -> Result<Tally, Failure> {
        let mut tally = Tally::default();
        for (reply, standing) in keep::Replies::on(ctx.conn).of(key)? {
            match standing {
                Standing::Written => {
                    if ReplyDraft::posts_at_next_check(ctx, state_dir, key, &reply.thread)? {
                        tally.next_check += 1;
                    } else {
                        tally.written += 1;
                    }
                }
                Standing::Due => tally.due += 1,
                Standing::Posted => {
                    tally.posted += 1;
                    tally.posted_at =
                        Self::posted_at(ctx.conn, key, &reply.thread)?.or(tally.posted_at);
                }
            }
        }
        Ok(tally)
    }

    pub fn lines(ctx: &Ctx, state_dir: &StateDir, key: &str) -> Result<Vec<String>, Failure> {
        let mut lines = Vec::new();
        for (reply, standing) in keep::Replies::on(ctx.conn).of(key)? {
            let thread = &reply.thread;
            let unsure = keep::Keep::on(ctx.conn)
                .note_get(REPLY_UNSURE, &format!("{key}/{thread}"))?
                .is_some();
            let says = match standing {
                Standing::Posted => match Self::posted_at(ctx.conn, key, thread)? {
                    Some(time) => format!("posted {time}"),
                    None => "posted".into(),
                },
                _ if unsure => "unsure, read before it goes again".into(),
                Standing::Written => {
                    if ReplyDraft::posts_at_next_check(ctx, state_dir, key, thread)? {
                        "written, posts at the next check".into()
                    } else {
                        "written, posts with the next push".into()
                    }
                }
                Standing::Due => "due, posts at the next check".into(),
            };
            lines.push(format!("reply in {thread}: {says}"));
        }
        if keep::Keep::on(ctx.conn).staged(key)?.is_some() {
            lines.push("push: staged, pushes when the lease is clear".into());
        }
        if keep::Keep::on(ctx.conn).note_get(PUSH_NOTE, key)?.is_some() {
            lines.push(
                if keep::Keep::on(ctx.conn)
                    .note_get(PUSH_NOTE_DUE, key)?
                    .is_some()
                {
                    "push note: pushed, the comment did not go, posts at the next check"
                } else {
                    "push note: kept, posts with the next push"
                }
                .into(),
            );
        }
        Ok(lines)
    }

    fn posted_at(conn: &Connection, key: &str, thread: &str) -> Result<Option<String>, Failure> {
        Ok(keep::Keep::on(conn)
            .note_get(REPLY_POSTED_AT, &format!("{key}/{thread}"))?
            .and_then(|stamp| Self::clock_time(&stamp)))
    }

    fn clock_time(stamp: &str) -> Option<String> {
        let minutes = clock::local_minutes(clock::parse(stamp)?);
        Some(format!("{:02}:{:02}", minutes / 60, minutes % 60))
    }
}

#[cfg(test)]
#[path = "tests/waiting.rs"]
mod tests;
