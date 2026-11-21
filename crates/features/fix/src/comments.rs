//! A teammate's comment on your PR: the fix session's word on it (`prw settled`, `prw your-call`) with the reply it drafts, posted after
//! the push; and the card's Mark (here only, nothing changes on GitHub) and Post (a draft, once, now).
use prw_core::config::Settings;
use prw_core::keep;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use prw_core::wire::{refused, Failure};
use prw_pr::engine::Ctx;
use prw_pr::picture::Thread;
use prw_pr::request::PullRequest;
use prw_push::post::Sent;

/// The longest mark the card keeps.
const MARK: usize = 40;

/// A teammate's comments, as the fix session and the card say them.
pub struct Comments;

impl Comments {
    fn open_thread(ctx: &Ctx, key: &str, thread: &str) -> Result<Thread, Failure> {
        PullRequest::load(ctx, key)?;
        ctx.picture(key)?
            .threads
            .into_iter()
            .find(|open| open.id == thread)
            .ok_or_else(|| refused(format!("{key} has no open comment {thread}")))
    }

    /// The open comment a session's word names: its id, or the label the card gives it (`c1`).
    pub(crate) fn named_thread(ctx: &Ctx, key: &str, id: &str) -> Result<Option<Thread>, Failure> {
        let picture = ctx.picture(key)?;
        Ok(picture
            .threads
            .iter()
            .find(|open| open.named(id) || picture.label(&open.id) == id)
            .cloned())
    }

    /// The session's word on a comment: kept as `<word>: <why>` for the card, with the reply it drafts (posted after the
    /// push). Returns what became of the reply.
    pub(crate) fn say(
        ctx: &mut Ctx,
        key: &str,
        open: &Thread,
        word: &str,
        why: &str,
        reply: Option<&str>,
    ) -> Result<&'static str, Failure> {
        if reply.is_some() && !open.is_read(ctx.conn, key) {
            return Err(refused(open.unread()));
        }
        let note = if why.is_empty() {
            word.to_string()
        } else {
            format!("{word}: {why}")
        };
        keep::Keep::on(ctx.conn).note_put("said", &format!("{key}/{}", open.id), &note)?;
        open.keep_said_for(ctx.conn, key)?;
        Ok(match reply {
            Some(text) => {
                keep::Replies::on(ctx.conn).put(key, &open.id, text, ctx.now)?;
                "its reply is posted after the push"
            }
            None => "no reply drafted",
        })
    }

    /// `prw your-call <repo> <pr> <id> "<why>"`: a teammate's comment is for the maintainer to answer.
    pub fn your_call(
        ctx: &mut Ctx,
        pr: &PrKey,
        id: &str,
        why: &str,
        reply: Option<&str>,
    ) -> Result<String, Failure> {
        let key = pr.to_string();
        PullRequest::load(ctx, &key)?;
        let open = Self::named_thread(ctx, &key, id)?
            .ok_or_else(|| refused(format!("{key} has no open comment {id}")))?;
        let posted = Self::say(ctx, &key, &open, "your call", why, reply)?;
        Ok(format!("{key}: {id} your call, {posted}\n"))
    }

    /// The card's Mark: a word of yours on the comment, kept here only; empty takes it off.
    pub fn mark(ctx: &mut Ctx, pr: &PrKey, thread: &str, mark: &str) -> Result<String, Failure> {
        let key = pr.to_string();
        Self::open_thread(ctx, &key, thread)?;
        if mark.chars().count() > MARK {
            return Err(refused(format!("a mark is {MARK} letters at most")));
        }
        if mark.is_empty() {
            keep::Keep::on(ctx.conn).note_del("mark", &format!("{key}/{thread}"))?;
            Ok(format!("{key}: {thread} unmarked\n"))
        } else {
            keep::Keep::on(ctx.conn).note_put("mark", &format!("{key}/{thread}"), mark)?;
            Ok(format!("{key}: {thread} marked {mark}\n"))
        }
    }

    /// The card's Post: the draft of the comment goes up now, once.
    pub fn post(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        pr: &PrKey,
        thread: &str,
    ) -> Result<String, Failure> {
        let key = pr.to_string();
        PullRequest::load(ctx, &key)?;
        let repo = pr.repo();
        let watched = Settings::of(state_dir)
            .repo(repo)
            .ok_or_else(|| refused(format!("{repo} is not a watched repo")))?;
        let draft = keep::Replies::on(ctx.conn)
            .draft(&key, thread)?
            .ok_or_else(|| refused(format!("{key}: no draft of {thread} to post")))?;
        match prw_push::post::Post::one(ctx, &watched, &key, &draft) {
            Sent::Posted => Ok(format!("{key}: posted in {thread}\n")),
            Sent::Dropped(why) | Sent::Held(why) | Sent::Failed(why) => {
                Err(refused(format!("{key}: not posted: {why}")))
            }
        }
    }
}
