use prw_core::config::Settings;
use prw_core::githost::GitHost;
use prw_core::githost::Wrote;
use prw_core::log;
use prw_core::table::Who;
use prw_pr::engine::Ctx;
use prw_pr::lane::{CtxLane, DirectCtx};
use prw_pr::named::Comment;
use prw_pr::picture::Thread;
use prw_pr::readers::Readers;
use prw_store::keep::{self, Reply, Say, SayEvent, SayMove};
use prw_types::footer::Footer;
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;

use crate::reply::LocalPath;
use crate::reread::{self, Refusal};
use crate::Error;

pub enum Sent {
    Posted,
    Dropped(String),
    Held(String),
    Failed(String),
    Taken,
}

pub struct Claimed {
    repo: Repo,
    number: prw_types::PrNumber,
    thread: Option<Thread>,
    pub before: Option<Say>,
}

pub struct Delivery {
    event: SayEvent,
    why: String,
    sent: Sent,
}

pub const TAKEN: &str = "posted already, or another run posts it now";

#[derive(Clone, Copy)]
pub struct Post<'a> {
    pub(crate) host: &'a dyn GitHost,
    pub(crate) resolve_login: bool,
}

impl<'a> Post<'a> {
    pub fn of(host: &'a dyn GitHost) -> Post<'a> {
        Post {
            host,
            resolve_login: false,
        }
    }

    #[must_use]
    pub fn with_resolve_login(mut self, resolve_login: bool) -> Self {
        self.resolve_login = resolve_login;
        self
    }

    pub(crate) fn account(&self) -> Option<&'a dyn GitHost> {
        self.resolve_login.then_some(self.host)
    }

    pub fn resolved(&self, repo: &Repo) -> Repo {
        Settings::resolve_login(repo.clone(), self.account())
    }

    pub(crate) fn noted(ctx: &Ctx, mut repo: Repo) -> Repo {
        if repo.me.is_none() {
            repo.me = keep::Keep::on(ctx.conn)
                .note_get("github_login", repo.host_or_default())
                .ok()
                .flatten()
                .and_then(|login| login.trim().parse().ok());
        }
        repo
    }

    pub fn one(&self, ctx: &mut Ctx, repo: &Repo, key: &str, reply: &Reply) -> Sent {
        self.one_in(&DirectCtx::on(ctx), repo, key, reply)
    }

    pub fn one_in(&self, lane: &impl CtxLane, repo: &Repo, key: &str, reply: &Reply) -> Sent {
        self.claimed_in(lane, repo, key, reply)
            .unwrap_or_else(|why| Sent::Failed(why.to_string()))
    }

    fn claimed_in(
        &self,
        lane: &impl CtxLane,
        repo: &Repo,
        key: &str,
        reply: &Reply,
    ) -> Result<Sent, Error> {
        let resolved = self.resolved(repo);
        let (key_s, reply_c) = (key.to_string(), reply.clone());
        let claimed =
            match lane.write(move |ctx| Self::claim(ctx, resolved, &key_s, &reply_c))?? {
                Ok(claimed) => claimed,
                Err(sent) => return Ok(sent),
            };
        let before = claimed.before;
        let delivered = self.deliver(&claimed, reply);
        let (key_s, reply_c) = (key.to_string(), reply.clone());
        lane.write(move |ctx| Self::settle(ctx, &key_s, &reply_c, before, delivered))?
    }

    pub fn claim(
        ctx: &mut Ctx,
        repo: Repo,
        key: &str,
        reply: &Reply,
    ) -> Result<Result<Claimed, Sent>, Error> {
        let replies = keep::Replies::on(ctx.conn);
        let before = replies.state(reply.id)?;
        if !replies.claim(ctx.reg, reply.id, ctx.now)? {
            return Ok(Err(Sent::Taken));
        }
        if let Err(why) = LocalPath::refuse(Some(&reply.body)) {
            Self::answered(ctx, reply, SayEvent::Unreached, &why.line)?;
            return Ok(Err(Sent::Failed(why.line)));
        }
        match Self::prepared(ctx, repo, key, reply, before) {
            Ok(claimed) => Ok(Ok(claimed)),
            Err(why) => {
                Self::failed(ctx, reply, before, &why)?;
                Err(why)
            }
        }
    }

    fn prepared(
        ctx: &Ctx,
        repo: Repo,
        key: &str,
        reply: &Reply,
        before: Option<Say>,
    ) -> Result<Claimed, Error> {
        let thread = ctx
            .picture(key)?
            .threads
            .into_iter()
            .find(|open| open.id == reply.thread);
        let number = key
            .parse::<PrKey>()
            .map_or(prw_types::PrNumber::default(), |pr| pr.number());
        Ok(Claimed {
            repo: Self::noted(ctx, repo),
            number,
            thread,
            before,
        })
    }

    pub fn deliver(&self, claimed: &Claimed, reply: &Reply) -> Result<Delivery, Error> {
        let (repo, number, thread) = (&claimed.repo, claimed.number, claimed.thread.as_ref());
        let (event, why, sent) = match reread::refusal(self.host, repo, number, reply, thread)? {
            Some(Refusal::Drop(why)) => (SayEvent::Refused, why.clone(), Sent::Dropped(why)),
            Some(Refusal::Hold(why)) => (SayEvent::Held, why.clone(), Sent::Held(why)),
            Some(Refusal::There) => {
                let why = "it is on GitHub already".into();
                (SayEvent::Already, why, Sent::Posted)
            }
            None => Self::heard(self.write(repo, number, reply, thread)),
        };
        Ok(Delivery { event, why, sent })
    }

    pub fn settle(
        ctx: &mut Ctx,
        key: &str,
        reply: &Reply,
        before: Option<Say>,
        delivered: Result<Delivery, Error>,
    ) -> Result<Sent, Error> {
        let sent = delivered.and_then(|delivery| Self::delivered(ctx, key, reply, delivery));
        if let Err(why) = &sent {
            Self::failed(ctx, reply, before, why)?;
        }
        sent
    }

    fn delivered(
        ctx: &mut Ctx,
        key: &str,
        reply: &Reply,
        delivery: Delivery,
    ) -> Result<Sent, Error> {
        Self::answered(ctx, reply, delivery.event, &delivery.why)?;
        if matches!(delivery.sent, Sent::Posted) {
            Self::hold(ctx, key, reply)?;
        }
        Ok(delivery.sent)
    }

    fn failed(ctx: &Ctx, reply: &Reply, before: Option<Say>, why: &Error) -> Result<(), Error> {
        let event = if before == Some(Say::Unsure) {
            SayEvent::Unsure
        } else {
            SayEvent::Unreached
        };
        Self::answered(ctx, reply, event, &why.to_string())
    }

    fn answered(ctx: &Ctx, reply: &Reply, event: SayEvent, why: &str) -> Result<(), Error> {
        let say = SayMove {
            event,
            who: Who::App,
            why,
        };
        keep::Replies::on(ctx.conn).move_to(ctx.reg, reply.id, &say, ctx.now)?;
        Ok(())
    }

    fn hold(ctx: &Ctx, key: &str, reply: &Reply) -> Result<(), Error> {
        let note = format!("{key}/{}", reply.thread);
        let kept = keep::Keep::on(ctx.conn);
        let unchanged = kept
            .note_get("said", &note)?
            .is_some_and(|word| word.starts_with(Thread::UNCHANGED));
        if unchanged && Settings::of(ctx.state_dir).post_every_reply() {
            Readers::keep(ctx.conn, key, &reply.thread, reply.id)?;
        } else {
            Readers::release(ctx.conn, key, &reply.thread)?;
        }
        Ok(())
    }

    fn write(
        &self,
        repo: &Repo,
        number: prw_types::PrNumber,
        reply: &Reply,
        thread: Option<&Thread>,
    ) -> Wrote {
        let marked = |body: &str| format!("{}\n{body}", Say::marker(reply.id));
        match thread.filter(|thread| !thread.kind.is_empty()) {
            Some(say) => {
                let quoting = Comment::quoting(say, &Footer::Short.add(&reply.body));
                self.host.comment(repo, number, &marked(&quoting))
            }
            None => self
                .host
                .reply(repo, number, &reply.thread, &marked(&reply.body)),
        }
    }

    pub(crate) fn heard(wrote: Wrote) -> (SayEvent, String, Sent) {
        match wrote {
            Wrote::Done(_) => (SayEvent::Done, "posted".into(), Sent::Posted),
            Wrote::Already => {
                let why = "it is on GitHub already".into();
                (SayEvent::Already, why, Sent::Posted)
            }
            Wrote::Unsure(why) => {
                let why = why.to_string();
                (SayEvent::Unsure, why.clone(), Sent::Failed(why))
            }
            Wrote::Unreached(why) => {
                let why = why.to_string();
                (SayEvent::Unreached, why.clone(), Sent::Failed(why))
            }
            Wrote::Refused(why) => {
                let why = why.to_string();
                (SayEvent::Refused, why.clone(), Sent::Dropped(why))
            }
        }
    }

    pub fn due(&self, ctx: &mut Ctx, repo: &Repo, key: &str) -> usize {
        self.due_in(&DirectCtx::on(ctx), repo, key)
    }

    pub fn due_in(&self, lane: &impl CtxLane, repo: &Repo, key: &str) -> usize {
        let Ok(Ok(replies)) = lane.read(|ctx| keep::Replies::on(ctx.conn).due(key)) else {
            return 0;
        };
        let mut posted = 0;
        for reply in replies {
            let thread = &reply.thread;
            match self.one_in(lane, repo, key, &reply) {
                Sent::Posted => {
                    posted += 1;
                    log::action(&format!("{key}: replied in {thread}"));
                }
                Sent::Dropped(why) => {
                    log::action(&format!("{key}: reply in {thread} dropped: {why}"));
                }
                Sent::Taken => log::action(&format!("{key}: reply in {thread} skipped: {TAKEN}")),
                Sent::Held(why) => log::action(&format!("{key}: a reply waits: {why}")),
                Sent::Failed(why) => {
                    log::action(&format!("{key}: a reply waits: {why}"));
                    if !LocalPath::of(&reply.body) {
                        break;
                    }
                }
            }
        }
        posted
    }
}
