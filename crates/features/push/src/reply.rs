//! `prw reply <repo> <pr> <thread> <text>`: a reply to a teammate's comment, kept for the push of the fixes it tells
//! about; it is posted in its thread after that push, never before. `--drop` takes the draft back.
use prw_core::config::Settings;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;

use prw_core::keep;
use prw_core::wire::{refused, Failure};
use prw_pr::engine::Ctx;
use prw_pr::request::PullRequest;

/// The replies a session drafted for the push.
pub struct ReplyDraft;

impl ReplyDraft {
    pub fn write(ctx: &mut Ctx, pr: &PrKey, thread: &str, text: &str) -> Result<String, Failure> {
        let key = pr.to_string();
        PullRequest::load(ctx, &key)?;
        let picture = ctx.picture(&key)?;
        let Some(open) = picture.threads.iter().find(|open| open.id == thread) else {
            return Err(refused(format!("{key} has no open comment {thread}")));
        };
        if !open.is_read(ctx.conn, &key) {
            return Err(refused(open.unread()));
        }
        keep::Replies::on(ctx.conn).put(&key, thread, text, ctx.now)?;
        Ok(format!(
            "{key}: reply to {thread} kept, posted after the push\n"
        ))
    }

    /// `prw reply <repo> <pr> <thread> --drop`: the draft is taken back and the push posts nothing for it. A reply that is
    /// posted already stays, and a thread with no draft is told so.
    pub fn discard(ctx: &mut Ctx, pr: &PrKey, thread: &str) -> Result<String, Failure> {
        let key = pr.to_string();
        PullRequest::load(ctx, &key)?;
        if keep::Replies::on(ctx.conn).drop_draft(&key, thread)? {
            return Ok(format!("{key}: the drafted reply to {thread} is dropped\n"));
        }
        Err(refused(
            match keep::Replies::on(ctx.conn).last(&key, thread)? {
                Some((_, true)) => {
                    format!("{key}: the reply to {thread} is posted: it cannot be dropped")
                }
                _ => format!("no drafted reply on {thread}"),
            },
        ))
    }

    /// With Post every reply on, a written "not changed" reply is due at once when no push is: nothing staged and no open
    /// comment of the PR said fixed. A thread already answered on GitHub gets nothing. The check posts what is due.
    pub fn not_changed_due(ctx: &mut Ctx, state_dir: &StateDir) -> Result<(), Failure> {
        if !Settings::of(state_dir).post_every_reply() {
            return Ok(());
        }
        for key in PullRequest::open_keys(ctx)? {
            let written = keep::Replies::on(ctx.conn).written(&key)?;
            if written.is_empty() {
                continue;
            }
            let picture = ctx.picture(&key)?;
            let mut push_due = picture.staged_fixes;
            for open in picture.threads.iter().filter(|thread| !thread.answered) {
                push_due |=
                    Self::said(ctx, &key, &open.id)?.is_some_and(|word| word.starts_with("fixed"));
            }
            if push_due {
                continue;
            }
            for reply in written {
                let open = picture
                    .threads
                    .iter()
                    .any(|thread| thread.id == reply.thread && !thread.answered);
                if open
                    && Self::said(ctx, &key, &reply.thread)?
                        .is_some_and(|word| word.starts_with("not changed"))
                {
                    keep::Replies::on(ctx.conn).due_now(reply.id)?;
                }
            }
        }
        Ok(())
    }

    /// The word a session gave a comment, with its why.
    fn said(ctx: &Ctx, key: &str, thread: &str) -> Result<Option<String>, Failure> {
        keep::Keep::on(ctx.conn).note_get("said", &format!("{key}/{thread}"))
    }
}
