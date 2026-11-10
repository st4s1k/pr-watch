//! A teammate's comment on your PR: the fix session's word on it (`prw comment`) with the reply it drafts, posted after
//! the push; and the card's Mark (here only, nothing changes on GitHub) and Post (a draft, once, now).
use prw_core::keep;
use prw_core::prkey::PrKey;
use prw_core::settings;
use prw_core::wire::{refused, Failure};
use prw_pr::engine::Ctx;
use prw_pr::picture::Thread;
use prw_pr::request::PullRequest;
use prw_pr::seen;
use prw_push::post::Sent;

use crate::place;

/// The words a session gives a comment.
const WORDS: [&str; 3] = ["fixed", "your call", "not changed"];
/// The longest mark the card keeps.
const MARK: usize = 40;

fn open_thread(ctx: &Ctx, key: &str, thread: &str) -> Result<Thread, Failure> {
    PullRequest::load(ctx, key)?;
    ctx.picture(key)?
        .threads
        .into_iter()
        .find(|open| open.id == thread)
        .ok_or_else(|| refused(format!("{key} has no open comment {thread}")))
}

/// `prw comment <thread> fixed|"your call"|"not changed" <why> [--reply <text>] [--folder <path>]`.
pub fn comment(
    ctx: &mut Ctx,
    (repo, number): (&str, u64),
    thread: &str,
    word: &str,
    why: &str,
    (reply, folder): (Option<&str>, Option<&str>),
) -> Result<String, Failure> {
    let key = PrKey::new(repo, number).to_string();
    let open = open_thread(ctx, &key, thread)?;
    if !WORDS.contains(&word) {
        return Err(refused(format!(
            "{word} is not a word for a comment: {}",
            WORDS.join(", ")
        )));
    }
    if word == "fixed" {
        place(folder)?;
    }
    if reply.is_some() && !seen::read(ctx.conn, &key, &open) {
        return Err(refused(seen::unread(&open)));
    }
    keep::note_put(
        ctx.conn,
        "said",
        &format!("{key}/{thread}"),
        &format!("{word}: {why}"),
    )?;
    seen::said_for(ctx.conn, &key, &open)?;
    let posted = match reply {
        Some(text) => {
            keep::put_reply(ctx.conn, &key, thread, text, ctx.now)?;
            "its reply is posted after the push"
        }
        None => "no reply drafted",
    };
    Ok(format!("{key}: {thread} {word}, {posted}\n"))
}

/// The card's Mark: a word of yours on the comment, kept here only; empty takes it off.
pub fn mark(
    ctx: &mut Ctx,
    (repo, number): (&str, u64),
    thread: &str,
    mark: &str,
) -> Result<String, Failure> {
    let key = PrKey::new(repo, number).to_string();
    open_thread(ctx, &key, thread)?;
    if mark.chars().count() > MARK {
        return Err(refused(format!("a mark is {MARK} letters at most")));
    }
    if mark.is_empty() {
        keep::note_del(ctx.conn, "mark", &format!("{key}/{thread}"))?;
        Ok(format!("{key}: {thread} unmarked\n"))
    } else {
        keep::note_put(ctx.conn, "mark", &format!("{key}/{thread}"), mark)?;
        Ok(format!("{key}: {thread} marked {mark}\n"))
    }
}

/// The card's Post: the draft of the comment goes up now, once.
pub fn post(
    ctx: &mut Ctx,
    state_dir: &std::path::Path,
    (repo, number): (&str, u64),
    thread: &str,
) -> Result<String, Failure> {
    let key = PrKey::new(repo, number).to_string();
    PullRequest::load(ctx, &key)?;
    let watched = settings::repo(state_dir, repo)
        .ok_or_else(|| refused(format!("{repo} is not a watched repo")))?;
    let draft = keep::draft_reply(ctx.conn, &key, thread)?
        .ok_or_else(|| refused(format!("{key}: no draft of {thread} to post")))?;
    match prw_push::post::one(ctx, &watched, &key, &draft) {
        Sent::Posted => Ok(format!("{key}: posted in {thread}\n")),
        Sent::Dropped(why) | Sent::Held(why) | Sent::Failed(why) => {
            Err(refused(format!("{key}: not posted: {why}")))
        }
    }
}
