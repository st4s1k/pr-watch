//! `prw reply <repo> <pr> <thread> <text>`: a reply to a teammate's comment, kept for the push of the fixes it tells
//! about; it is posted in its thread after that push, never before.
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
