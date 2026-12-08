use prw_core::account::Account;
use prw_core::config::Settings;
use prw_core::githost::Wrote;
use prw_core::log;
use prw_core::prreads::PrReads;
use prw_core::prwrites::PrWrites;
use prw_pr::engine::{Ctx, REPLY_POSTED_AT, REPLY_UNSURE};
use prw_pr::named::Comment;
use prw_store::keep::{self, Reply};
use prw_types::clock;
use prw_types::footer::Footer;
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;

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

#[derive(Clone, Copy)]
pub struct Post<'a> {
    pub(crate) writes: &'a dyn PrWrites,
    pub(crate) reads: &'a dyn PrReads,
    pub(crate) account: Option<&'a dyn Account>,
}

impl<'a> Post<'a> {
    pub fn of(writes: &'a dyn PrWrites, reads: &'a dyn PrReads) -> Post<'a> {
        Post {
            writes,
            reads,
            account: None,
        }
    }

    #[must_use]
    pub fn with_account(mut self, account: Option<&'a dyn Account>) -> Self {
        self.account = account;
        self
    }

    fn resolved(&self, repo: &Repo) -> Repo {
        Settings::resolve_login(repo.clone(), self.account)
    }

    pub fn comment(
        &self,
        repo: &Repo,
        number: prw_types::PrNumber,
        body: &str,
        again: bool,
    ) -> Result<(), Error> {
        let repo = self.resolved(repo);
        let wrote = if again {
            self.writes.comment_once(&repo, number, body)
        } else {
            self.writes.comment_open(&repo, number, body)
        };
        wrote.landed().map(drop).map_err(Error::from)
    }

    pub fn one(&self, ctx: &mut Ctx, repo: &Repo, key: &str, reply: &Reply) -> Sent {
        self.claimed(ctx, repo, key, reply)
            .unwrap_or_else(|why| Sent::Failed(why.to_string()))
    }

    fn claimed(&self, ctx: &mut Ctx, repo: &Repo, key: &str, reply: &Reply) -> Result<Sent, Error> {
        if !keep::Replies::on(ctx.conn).claim(key, &reply.thread, reply.id, ctx.now)? {
            return Ok(Sent::Taken);
        }
        let sent = self.send(ctx, repo, key, reply);
        keep::Replies::on(ctx.conn).release(key, &reply.thread)?;
        sent
    }

    fn send(&self, ctx: &mut Ctx, repo: &Repo, key: &str, reply: &Reply) -> Result<Sent, Error> {
        let mut repo = self.resolved(repo);
        if repo.me.is_none() {
            if let Some(login) = keep::Keep::on(ctx.conn)
                .note_get("github_login", repo.host_or_default())
                .ok()
                .flatten()
                .and_then(|s| s.trim().parse().ok())
            {
                repo.me = Some(login);
            }
        }
        let thread = ctx
            .picture(key)?
            .threads
            .into_iter()
            .find(|open| open.id == reply.thread);
        let number = key
            .parse::<PrKey>()
            .map_or(prw_types::PrNumber::default(), |pr| pr.number());
        match reread::refusal(self.reads, &repo, number, reply, thread.as_ref())? {
            Some(Refusal::Drop(why)) => return Ok(Sent::Dropped(why)),
            Some(Refusal::Hold(why)) => return Ok(Sent::Held(why)),
            None => {}
        }
        let at = format!("{key}/{}", reply.thread);
        let wrote = match thread.as_ref().filter(|thread| !thread.kind.is_empty()) {
            Some(say) => {
                let quoting = Comment::quoting(say, &Footer::Short.add(&reply.body));
                self.writes.comment(&repo, number, &quoting)
            }
            None => self.writes.reply(&repo, number, &reply.thread, &reply.body),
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

    pub fn due(&self, ctx: &mut Ctx, repo: &Repo, key: &str) -> usize {
        let Ok(replies) = keep::Replies::on(ctx.conn).due(key) else {
            return 0;
        };
        let mut posted = 0;
        for reply in replies {
            let thread = &reply.thread;
            match self.one(ctx, repo, key, &reply) {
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
