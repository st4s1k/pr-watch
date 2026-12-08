use prw_pr::engine::{Ctx, PUSH_NOTE, PUSH_NOTE_DUE};
use prw_store::keep::{self, Say};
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
        for one in keep::Replies::on(ctx.conn).of(key)? {
            match one.state {
                Say::Written => {
                    if ReplyDraft::posts_at_next_check(ctx, state_dir, key, &one.reply.thread)? {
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
        Ok(tally)
    }

    pub fn lines(ctx: &Ctx, state_dir: &StateDir, key: &str) -> Result<Vec<String>, Failure> {
        let mut lines = Vec::new();
        for one in keep::Replies::on(ctx.conn).of(key)? {
            let thread = &one.reply.thread;
            let says = match one.state {
                Say::Posted => format!("posted {}", Self::clock_time(one.since)),
                Say::Unsure => "unsure, read before it goes again".into(),
                Say::Written => {
                    if ReplyDraft::posts_at_next_check(ctx, state_dir, key, thread)? {
                        "written, posts at the next check".into()
                    } else {
                        "written, posts with the next push".into()
                    }
                }
                Say::Due => "due, posts at the next check".into(),
                Say::Sending | Say::Dropped => one.state.id().into(),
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

    fn clock_time(at: i64) -> String {
        let minutes = clock::local_minutes(at);
        format!("{:02}:{:02}", minutes / 60, minutes % 60)
    }
}

#[cfg(test)]
#[path = "tests/waiting.rs"]
mod tests;
