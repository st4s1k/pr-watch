use prw_core::config::Settings;
use prw_core::table::Who;
use prw_pr::engine::Ctx;
use prw_pr::picture::Thread;
use prw_pr::request::PullRequest;
use prw_push::post::{Post, Sent, TAKEN};
use prw_push::reply::LocalPath;
use prw_push::reword::Reword;
use prw_store::keep::{self, SayEvent, SayMove};
use prw_types::failure::{refused, Failure};
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;

use crate::promise::Promise;

const MARK: usize = 40;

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

    pub(crate) fn named_thread(ctx: &Ctx, key: &str, id: &str) -> Result<Option<Thread>, Failure> {
        let picture = ctx.picture(key)?;
        Ok(picture
            .threads
            .iter()
            .find(|open| open.named(id) || picture.label(&open.id) == id)
            .cloned())
    }

    pub(crate) fn say(
        ctx: &mut Ctx,
        state_dir: &StateDir,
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
                keep::Replies::on(ctx.conn).put(ctx.reg, key, &open.id, text, ctx.now)?;
                if prw_push::reply::ReplyDraft::posts_at_next_check(ctx, state_dir, key, &open.id)?
                {
                    "its reply posts at the next check"
                } else {
                    "its reply is posted after the push"
                }
            }
            None => "no reply drafted",
        })
    }

    pub fn your_call(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        pr: &PrKey,
        id: &str,
        why: &str,
        reply: Option<&str>,
    ) -> Result<String, Failure> {
        let key = pr.to_string();
        PullRequest::load(ctx, &key)?;
        let open = Self::named_thread(ctx, &key, id)?
            .ok_or_else(|| refused(format!("{key} has no open comment {id}")))?;
        let reworded = Reword(&key).kept(ctx)?.is_some();
        LocalPath::refuse(reply)?;
        Promise::kept_to(reply, || Ok(reworded))?;
        let posted = Self::say(ctx, state_dir, &key, &open, "your call", why, reply)?;
        Ok(format!("{key}: {id} your call, {posted}\n"))
    }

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

    pub fn post(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        post: Post,
        pr: &PrKey,
        thread: &str,
    ) -> Result<String, Failure> {
        let key = pr.to_string();
        PullRequest::load(ctx, &key)?;
        let repo = pr.repo();
        let watched = pr
            .repo_name()
            .and_then(|name| Settings::of(state_dir).repo(&name))
            .ok_or_else(|| refused(format!("{repo} is not a watched repo")))?;
        let draft = keep::Replies::on(ctx.conn)
            .draft(&key, thread)?
            .ok_or_else(|| refused(format!("{key}: no draft of {thread} to post")))?;
        let pressed = SayMove {
            event: SayEvent::Due,
            who: Who::App,
            why: "you pressed Post",
        };
        keep::Replies::on(ctx.conn).move_to(ctx.reg, draft.id, &pressed, ctx.now)?;
        match post.one(ctx, &watched, &key, &draft) {
            Sent::Posted => Ok(format!("{key}: posted in {thread}\n")),
            Sent::Dropped(why) | Sent::Held(why) | Sent::Failed(why) => {
                Err(refused(format!("{key}: not posted: {why}")))
            }
            Sent::Taken => Err(refused(format!("{key}: not posted: {TAKEN}"))),
        }
    }
}

#[cfg(test)]
#[path = "tests/comments.rs"]
mod tests;
