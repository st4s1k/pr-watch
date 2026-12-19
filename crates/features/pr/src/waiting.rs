use std::collections::HashMap;

use prw_core::config::Settings;
use prw_core::state::State;
use prw_store::door;
use prw_store::keep::{self, Say};
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;

use crate::engine::{Ctx, PUSH_NOTE};
use crate::picture::Picture;
use crate::rules::waiting::{WaitingReply, WaitingRule, WaitingSnap};

#[derive(Default)]
pub struct Tally {
    pub posted: usize,
    pub posted_at: Option<String>,
    pub due: usize,
    pub next_check: usize,
    pub written: usize,
}

impl Tally {
    fn snap(
        ctx: &Ctx,
        state_dir: &StateDir,
        key: &str,
        with_push_note: bool,
    ) -> Result<WaitingSnap, Failure> {
        let post_every_reply = Settings::of(state_dir).post_every_reply();
        let picture = if post_every_reply {
            Some(ctx.picture(key)?)
        } else {
            None
        };
        let mut open_threads = Vec::new();
        let mut said = HashMap::new();
        if let Some(pic) = &picture {
            for thread in pic.threads.iter().filter(|thread| !thread.answered) {
                open_threads.push(thread.id.clone());
                if let Some(word) = Self::said(ctx, key, &thread.id)? {
                    said.insert(thread.id.clone(), word);
                }
            }
        }
        let replies = keep::Replies::on(ctx.conn)
            .of(key)?
            .into_iter()
            .map(|one| WaitingReply {
                thread: one.reply.thread,
                state: one.state,
                since: one.since,
            })
            .collect();
        let has_staged = with_push_note && keep::Keep::on(ctx.conn).staged(key)?.is_some();
        let push_note =
            if with_push_note && keep::Keep::on(ctx.conn).note_get(PUSH_NOTE, key)?.is_some() {
                let note = Say::note_key(key);
                door::Kept::read(ctx.conn, Say::TABLE, &note)?
                    .and_then(|kept| Say::parse(&kept.state).map(|state| (state, kept.since)))
            } else {
                None
            };
        Ok(WaitingSnap {
            post_every_reply,
            staged_fixes: picture.is_some_and(|pic| pic.staged.fixes),
            open_threads,
            said,
            replies,
            has_staged,
            push_note,
        })
    }

    pub fn of(ctx: &Ctx, state_dir: &StateDir, key: &str) -> Result<Tally, Failure> {
        let snap = Self::snap(ctx, state_dir, key, false)?;
        Ok(WaitingRule::tally(&snap))
    }

    pub fn lines(ctx: &Ctx, state_dir: &StateDir, key: &str) -> Result<Vec<String>, Failure> {
        let snap = Self::snap(ctx, state_dir, key, true)?;
        Ok(WaitingRule::lines(&snap))
    }

    pub fn push_due(ctx: &Ctx, key: &str, picture: &Picture) -> Result<bool, Failure> {
        let (open_threads, said) = Self::open_said(ctx, key, picture)?;
        Ok(WaitingRule::push_due(
            picture.staged.fixes,
            &open_threads,
            &said,
        ))
    }

    pub fn not_changed_open(
        ctx: &Ctx,
        key: &str,
        picture: &Picture,
        thread: &str,
    ) -> Result<bool, Failure> {
        let (open_threads, said) = Self::open_said(ctx, key, picture)?;
        Ok(WaitingRule::not_changed_open(&open_threads, &said, thread))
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

    fn open_said(
        ctx: &Ctx,
        key: &str,
        picture: &Picture,
    ) -> Result<(Vec<String>, HashMap<String, String>), Failure> {
        let mut open_threads = Vec::new();
        let mut said = HashMap::new();
        for thread in picture.threads.iter().filter(|thread| !thread.answered) {
            open_threads.push(thread.id.clone());
            if let Some(word) = Self::said(ctx, key, &thread.id)? {
                said.insert(thread.id.clone(), word);
            }
        }
        Ok((open_threads, said))
    }

    fn said(ctx: &Ctx, key: &str, thread: &str) -> Result<Option<String>, Failure> {
        keep::Keep::on(ctx.conn).note_get("said", &format!("{key}/{thread}"))
    }
}

#[cfg(test)]
#[path = "tests/waiting.rs"]
mod tests;
