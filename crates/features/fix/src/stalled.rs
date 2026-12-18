use prw_core::cli::providers::Providers;
use prw_core::log;
use prw_core::session::Kind;
use prw_core::sessions::Sessions;
use prw_core::table::Who;
use prw_pr::engine::Ctx;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_sessions::netstop::NetStop;
use prw_sessions::ownstop::OwnStop;
use prw_sessions::record::Record;
use prw_sessions::sender::{Sender, Sent};
use prw_store::keep::Keep;
use prw_types::failure::{usage, Failure};
use prw_types::statedir::StateDir;
use prw_types::uncounted;

use crate::tell::Tell;

const WHY: &str = "waits for the network";
const OWN_WHY: &str = "waits for PR Watch's fix";

pub(crate) struct Stalled<'a> {
    state_dir: &'a StateDir,
    sessions: &'a dyn Sessions,
    answers: Option<bool>,
}

impl<'a> Stalled<'a> {
    pub(crate) fn run(
        ctx: &mut Ctx,
        state_dir: &'a StateDir,
        sessions: &'a dyn Sessions,
    ) -> Result<(), Failure> {
        let mut stalled = Self {
            state_dir,
            sessions,
            answers: None,
        };
        for (id, note) in Keep::on(ctx.conn).notes(NetStop::NOTE)? {
            stalled.one(ctx, &id, &note)?;
        }
        for (id, note) in Keep::on(ctx.conn).notes(OwnStop::NOTE)? {
            stalled.one_own(ctx, &id, &note)?;
        }
        Ok(())
    }

    fn its_pr_runs(ctx: &Ctx, session: Option<&Record>) -> bool {
        session.is_some_and(|session| ctx.reg.is_running(&session.pr))
    }

    fn one(&mut self, ctx: &mut Ctx, id: &str, note: &str) -> Result<(), Failure> {
        let session = id
            .parse()
            .ok()
            .map(|sid| Record::get(ctx.conn, &sid))
            .transpose()
            .map_err(usage)?
            .flatten();
        if Self::its_pr_runs(ctx, session.as_ref()) {
            return Ok(());
        }
        if note == NetStop::BACK {
            if let Some(session) = &session {
                Self::works_again(ctx, &session.pr)?;
            }
            return NetStop::of(ctx.conn, id).clear();
        }
        let Some(session) = session else {
            return NetStop::of(ctx.conn, id).clear();
        };
        if session.state == "ended" {
            return Self::release_ended(ctx, &session, |ctx| NetStop::of(ctx.conn, id).clear());
        }
        match note {
            NetStop::DUE => {
                Self::works_again(ctx, &session.pr)?;
                if session.state != "idle" {
                    return Ok(());
                }
                self.go_on(ctx, &session)
            }
            NetStop::WAITS if session.state == "idle" => Self::turn_amber(ctx, &session),
            NetStop::WAITS if session.state == "working" => {
                Self::works_again(ctx, &session.pr)?;
                NetStop::of(ctx.conn, id).put(NetStop::TOLD)
            }
            _ => Ok(()),
        }
    }

    fn go_on(&mut self, ctx: &mut Ctx, session: &Record) -> Result<(), Failure> {
        let (pr, id) = (&session.pr, session.id.as_str());
        if !session.hears() || Tell::of(id, pr).stopped(ctx.conn) {
            return Ok(());
        }
        if !*self.answers.get_or_insert_with(Providers::servers_answer) {
            return Ok(());
        }
        match Sender::new(self.state_dir, self.sessions).send(session, "go on") {
            Ok(Sent::NotNow(_)) => {}
            Ok(Sent::Typed) => {
                NetStop::of(ctx.conn, id).put(NetStop::TOLD)?;
                log::action(&format!(
                    "{pr}: {id} stopped on {}'s network error, told to go on",
                    session.cli.name()
                ));
            }
            Err(why) => log::action(&format!("{pr}: {id} was not told to go on: {why}")),
        }
        Ok(())
    }

    fn turn_amber(ctx: &mut Ctx, session: &Record) -> Result<(), Failure> {
        let key = &session.pr;
        if let Some(pr) = PullRequest::read(ctx, key)?.filter(|pr| pr.state() == Pr::Fixing) {
            pr.enter(ctx, Pr::YourCall, Who::App, WHY)?;
            log::action(&format!("{key}: {WHY}"));
        }
        Ok(())
    }

    fn one_own(&self, ctx: &mut Ctx, id: &str, note: &str) -> Result<(), Failure> {
        let session = id
            .parse()
            .ok()
            .map(|sid| Record::get(ctx.conn, &sid))
            .transpose()
            .map_err(usage)?
            .flatten();
        if Self::its_pr_runs(ctx, session.as_ref()) {
            return Ok(());
        }
        let Some(mark) = OwnStop::parse(note) else {
            return OwnStop::of(ctx.conn, id).clear();
        };
        if mark.state == OwnStop::BACK {
            if let Some(session) = &session {
                Self::works_again(ctx, &session.pr)?;
            }
            return OwnStop::of(ctx.conn, id).clear();
        }
        let Some(session) = session.filter(|session| session.kind == Kind::Fix) else {
            return OwnStop::of(ctx.conn, id).clear();
        };
        if session.state == "ended" {
            return Self::release_ended(ctx, &session, |ctx| OwnStop::of(ctx.conn, id).clear());
        }
        if mark.state != OwnStop::WAITS {
            return Ok(());
        }
        if session.state == "working" {
            Self::works_again(ctx, &session.pr)?;
            return OwnStop::of(ctx.conn, id).set_told();
        }
        if session.state != "idle" {
            return Ok(());
        }
        let Some(pr) = PullRequest::read(ctx, &session.pr)? else {
            return Ok(());
        };
        if pr.state() == Pr::Fixing {
            pr.enter(ctx, Pr::YourCall, Who::App, OWN_WHY)?;
            log::action(&format!("{}: {OWN_WHY}", session.pr));
            return Ok(());
        }
        if !pr.is_your_call() || pr.kept().why != OWN_WHY {
            return Ok(());
        }
        if mark
            .tried
            .is_some_and(|tried| uncounted::awake(tried, ctx.now) < OwnStop::COOLDOWN)
        {
            return Ok(());
        }
        if !session.hears() || Tell::of(id, &session.pr).stopped(ctx.conn) {
            return Ok(());
        }
        match Sender::new(self.state_dir, self.sessions).send(&session, "go on") {
            Ok(Sent::NotNow(_)) => {}
            Ok(Sent::Typed) => {
                Self::works_again(ctx, &session.pr)?;
                OwnStop::of(ctx.conn, id).mark_told(ctx.now)?;
                log::action(&format!(
                    "{}: {id} stopped on prw {} error, told to go on",
                    session.pr, mark.word
                ));
            }
            Err(why) => log::action(&format!(
                "{}: {id} was not told to go on: {why}",
                session.pr
            )),
        }
        Ok(())
    }

    fn release_ended(
        ctx: &mut Ctx,
        session: &Record,
        clear: impl FnOnce(&mut Ctx) -> Result<(), Failure>,
    ) -> Result<(), Failure> {
        Self::works_again(ctx, &session.pr)?;
        clear(ctx)
    }

    fn works_again(ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        let amber =
            |pr: &PullRequest| pr.is_your_call() && matches!(pr.kept().why.as_str(), WHY | OWN_WHY);
        if let Some(pr) = PullRequest::read(ctx, key)?.filter(amber) {
            pr.enter(ctx, Pr::Fixing, Who::App, "the session works again")?;
        }
        Ok(())
    }
}
