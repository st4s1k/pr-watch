//! `prw reply <repo> <pr> <thread> <text>`: a reply to a teammate's comment, kept for the push of the fixes it tells
//! about; it is posted in its thread after that push, never before. `--drop` takes the draft back.
use prw_core::keep;
use prw_core::wire::{refused, Failure};
use prw_pr::engine::Ctx;

pub fn write(
    ctx: &mut Ctx,
    repo: &str,
    number: u64,
    thread: &str,
    text: &str,
) -> Result<String, Failure> {
    let key = crate::key_of(repo, number);
    ctx.row(&key)?;
    let picture = ctx.picture(&key)?;
    if !picture.threads.iter().any(|open| open.id == thread) {
        return Err(refused(format!("{key} has no open comment {thread}")));
    }
    keep::put_reply(ctx.conn, &key, thread, text, ctx.now)?;
    Ok(format!(
        "{key}: reply to {thread} kept, posted after the push\n"
    ))
}

/// `prw reply <repo> <pr> <thread> --drop`: the draft is taken back and the push posts nothing for it. A reply that is
/// posted already stays, and a thread with no draft is told so.
pub fn discard(ctx: &mut Ctx, repo: &str, number: u64, thread: &str) -> Result<String, Failure> {
    let key = crate::key_of(repo, number);
    ctx.row(&key)?;
    if keep::drop_draft(ctx.conn, &key, thread)? {
        return Ok(format!("{key}: the drafted reply to {thread} is dropped\n"));
    }
    Err(refused(match keep::last_reply(ctx.conn, &key, thread)? {
        Some((_, true)) => format!("{key}: the reply to {thread} is posted: it cannot be dropped"),
        _ => format!("no drafted reply on {thread}"),
    }))
}
