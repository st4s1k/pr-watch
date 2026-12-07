use prw_core::cli::providers::Providers;
use prw_core::log;
use prw_core::sessions::Sessions;
use prw_core::table::Who;
use prw_pr::engine::Ctx;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_sessions::netstop::NetStop;
use prw_sessions::record::Record;
use prw_sessions::sender::Sender;
use prw_store::keep::Keep;
use prw_types::failure::{usage, Failure};
use prw_types::statedir::StateDir;

use crate::tell::Tell;

const WHY: &str = "waits for the network";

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
        Ok(())
    }

    fn one(&mut self, ctx: &mut Ctx, id: &str, note: &str) -> Result<(), Failure> {
        let session = id
            .parse()
            .ok()
            .map(|sid| Record::get(ctx.conn, &sid))
            .transpose()
            .map_err(usage)?
            .flatten();
        if note == NetStop::BACK {
            if let Some(session) = &session {
                Self::works_again(ctx, &session.pr)?;
            }
            return NetStop::of(ctx.conn, id).clear();
        }
        let Some(session) = session.filter(|session| session.state != "ended") else {
            return NetStop::of(ctx.conn, id).clear();
        };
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
            Ok(()) => {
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

    fn works_again(ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        let amber = |pr: &PullRequest| pr.is_your_call() && pr.kept().why == WHY;
        if let Some(pr) = PullRequest::read(ctx, key)?.filter(amber) {
            pr.enter(ctx, Pr::Fixing, Who::App, "the session works again")?;
        }
        Ok(())
    }
}
