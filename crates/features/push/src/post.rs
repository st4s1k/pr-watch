use prw_core::clock;
use prw_core::footer::Footer;
use prw_core::github::{Github, Wrote};
use prw_core::keep::{self, Reply};
use prw_core::log;
use prw_core::prkey::PrKey;
use prw_core::prwrites::PrWrites;
use prw_core::settings::Repo;
use prw_pr::engine::{Ctx, REPLY_POSTED_AT, REPLY_UNSURE};
use prw_pr::named::Comment;

use crate::reread::{self, Refusal};
use crate::Error;

pub enum Sent {
    Posted,
    Dropped(String),
    Held(String),
    Failed(String),
    Taken,
}

pub const TAKEN: &str = "posted already, or another run posts it now";

pub struct Post;

impl Post {
    pub fn comment(
        github: &dyn PrWrites,
        repo: &Repo,
        number: u64,
        body: &str,
        again: bool,
    ) -> Result<(), Error> {
        let wrote = if again {
            github.comment_once(repo, number, body)
        } else {
            github.comment_open(repo, number, body)
        };
        wrote.landed().map(drop).map_err(Error::from)
    }

    pub fn one(ctx: &mut Ctx, repo: &Repo, key: &str, reply: &Reply) -> Sent {
        Self::claimed(ctx, repo, key, reply).unwrap_or_else(|why| Sent::Failed(why.to_string()))
    }

    fn claimed(ctx: &mut Ctx, repo: &Repo, key: &str, reply: &Reply) -> Result<Sent, Error> {
        if !keep::Replies::on(ctx.conn).claim(key, &reply.thread, reply.id, ctx.now)? {
            return Ok(Sent::Taken);
        }
        let sent = Self::send(ctx, repo, key, reply);
        keep::Replies::on(ctx.conn).release(key, &reply.thread)?;
        sent
    }

    fn send(ctx: &mut Ctx, repo: &Repo, key: &str, reply: &Reply) -> Result<Sent, Error> {
        let github = Github::find()?;
        let thread = ctx
            .picture(key)?
            .threads
            .into_iter()
            .find(|open| open.id == reply.thread);
        let number = key.parse::<PrKey>().map_or(0, |pr| pr.number());
        match reread::refusal(&github, repo, number, reply, thread.as_ref())? {
            Some(Refusal::Drop(why)) => return Ok(Sent::Dropped(why)),
            Some(Refusal::Hold(why)) => return Ok(Sent::Held(why)),
            None => {}
        }
        let at = format!("{key}/{}", reply.thread);
        let wrote = match thread.as_ref().filter(|thread| !thread.kind.is_empty()) {
            Some(say) => {
                let quoting = Comment::quoting(say, &Footer::Short.add(&reply.body));
                github.comment(repo, number, &quoting)
            }
            None => github.reply(repo, number, &reply.thread, &reply.body),
        };
        match wrote {
            Wrote::Done(_) | Wrote::Already => {}
            Wrote::Unsure(why) => {
                keep::Keep::on(ctx.conn).note_put(REPLY_UNSURE, &at, "1")?;
                return Ok(Sent::Failed(why.to_string()));
            }
            Wrote::Unreached(why) | Wrote::Refused(why) => {
                return Ok(Sent::Failed(why.to_string()))
            }
        }
        keep::Keep::on(ctx.conn).note_del(REPLY_UNSURE, &at)?;
        keep::Keep::on(ctx.conn).note_put(REPLY_POSTED_AT, &at, &clock::stamp(ctx.now))?;
        keep::Replies::on(ctx.conn).posted(reply.id)?;
        Ok(Sent::Posted)
    }

    pub fn due(ctx: &mut Ctx, repo: &Repo, key: &str) -> usize {
        let Ok(replies) = keep::Replies::on(ctx.conn).due(key) else {
            return 0;
        };
        let mut posted = 0;
        for reply in replies {
            let thread = &reply.thread;
            match Self::one(ctx, repo, key, &reply) {
                Sent::Posted => {
                    posted += 1;
                    log::action(&format!("{key}: replied in {thread}"));
                }
                Sent::Dropped(why) => {
                    let _ = keep::Replies::on(ctx.conn).drop_draft(key, thread);
                    let _ =
                        keep::Keep::on(ctx.conn).note_del(REPLY_UNSURE, &format!("{key}/{thread}"));
                    log::action(&format!("{key}: reply in {thread} dropped: {why}"));
                }
                Sent::Taken => log::action(&format!("{key}: reply in {thread} skipped: {TAKEN}")),
                Sent::Held(why) => log::action(&format!("{key}: a reply waits: {why}")),
                Sent::Failed(why) => {
                    log::action(&format!("{key}: a reply waits: {why}"));
                    break;
                }
            }
        }
        posted
    }
}
