use prw_core::config::Settings;
use prw_core::state::State;
use prw_store::door;
use prw_store::keep::{self, Say};
use prw_types::clock;
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;

use crate::engine::{Ctx, PUSH_NOTE};
use crate::picture::Picture;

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
                    if Self::posts_at_next_check(ctx, state_dir, key, &one.reply.thread)? {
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
            let posts = match one.state {
                Say::Written if Self::posts_at_next_check(ctx, state_dir, key, thread)? => {
                    "at the next check"
                }
                Say::Written
                | Say::Due
                | Say::Sending
                | Say::Unsure
                | Say::Posted
                | Say::Dropped => "with the next push",
            };
            let says = Self::says(one.state, one.since, posts);
            lines.push(format!("reply in {thread}: {says}"));
        }
        if keep::Keep::on(ctx.conn).staged(key)?.is_some() {
            lines.push("push: staged, pushes when the lease is clear".into());
        }
        if keep::Keep::on(ctx.conn).note_get(PUSH_NOTE, key)?.is_some() {
            let note = Say::note_key(key);
            if let Some(kept) = door::Kept::read(ctx.conn, Say::TABLE, &note)? {
                if let Some(state) = Say::parse(&kept.state) {
                    let says = Self::says(state, kept.since, "with the next push");
                    lines.push(format!("push note: {says}"));
                }
            }
        }
        Ok(lines)
    }

    pub fn push_due(ctx: &Ctx, key: &str, picture: &Picture) -> Result<bool, Failure> {
        let mut push_due = picture.staged.fixes;
        for open in picture.threads.iter().filter(|thread| !thread.answered) {
            push_due |=
                Self::said(ctx, key, &open.id)?.is_some_and(|word| word.starts_with("fixed"));
        }
        Ok(push_due)
    }

    pub fn not_changed_open(
        ctx: &Ctx,
        key: &str,
        picture: &Picture,
        thread: &str,
    ) -> Result<bool, Failure> {
        let open = picture
            .threads
            .iter()
            .any(|open| open.id == thread && !open.answered);
        Ok(open
            && Self::said(ctx, key, thread)?.is_some_and(|word| word.starts_with("not changed")))
    }

    pub fn posts_at_next_check(
        ctx: &Ctx,
        state_dir: &StateDir,
        key: &str,
        thread: &str,
    ) -> Result<bool, Failure> {
        if !Settings::of(state_dir).post_every_reply() {
            return Ok(false);
        }
        let picture = ctx.picture(key)?;
        if Self::push_due(ctx, key, &picture)? {
            return Ok(false);
        }
        Self::not_changed_open(ctx, key, &picture, thread)
    }

    fn said(ctx: &Ctx, key: &str, thread: &str) -> Result<Option<String>, Failure> {
        keep::Keep::on(ctx.conn).note_get("said", &format!("{key}/{thread}"))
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
