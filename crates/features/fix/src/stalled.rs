use std::collections::BTreeMap;

use prw_core::cli::providers::Providers;
use prw_core::log;
use prw_core::session::Kind;
use prw_core::sessions::Sessions;
use prw_core::table::Who;
use prw_pr::engine::Ctx;
use prw_pr::event::PrEvent;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_sessions::netstop::NetStop;
use prw_sessions::ownstop::OwnStop;
use prw_sessions::record::Record;
use prw_sessions::sender::{Sender, Sent};
use prw_store::decision::Decision;
use prw_store::keep::Keep;
use prw_store::shell::{Shell, ShellError};
use prw_types::failure::{usage, Failure};
use prw_types::statedir::StateDir;

use crate::rules::act::{
    NetNote, NetStopSnap, OwnStopParsed, OwnStopSnap, SessionState, StalledAction, StalledRule,
    StopSessionSnap,
};
use crate::tell::Tell;

struct StopBase {
    session: Option<Record>,
    pr_runs: bool,
    pr_key: String,
    pr_state: Option<Pr>,
    pr_version: i64,
    pr_why: String,
    back: &'static str,
    call: &'static str,
}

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
        let (ids, notes) = Self::notes(ctx, NetStop::NOTE)?;
        PullRequest::each(ctx, &ids, |ctx, id| stalled.one(ctx, id, &notes[id]))?;
        let (ids, notes) = Self::notes(ctx, OwnStop::NOTE)?;
        PullRequest::each(ctx, &ids, |ctx, id| stalled.one_own(ctx, id, &notes[id]))
    }

    fn notes(ctx: &Ctx, kind: &str) -> Result<(Vec<String>, BTreeMap<String, String>), Failure> {
        let notes: BTreeMap<String, String> = Keep::on(ctx.conn).notes(kind)?.into_iter().collect();
        Ok((notes.keys().cloned().collect(), notes))
    }

    fn its_pr_runs(ctx: &Ctx, session: Option<&Record>) -> bool {
        session.is_some_and(|session| ctx.reg.is_running(&session.pr))
    }

    fn pr_snapshot(ctx: &Ctx, key: &str) -> Result<(Option<Pr>, i64, String), Failure> {
        Ok(match PullRequest::read(ctx, key)? {
            Some(pr) => (Some(pr.state()), pr.version(), pr.into_kept().why),
            None => (None, 0, String::new()),
        })
    }

    fn session_record(ctx: &Ctx, id: &str) -> Result<Option<Record>, Failure> {
        id.parse()
            .ok()
            .map(|sid| Record::get(ctx.conn, &sid))
            .transpose()
            .map_err(usage)
            .map(Option::flatten)
    }

    fn events(ctx: &Ctx) -> Result<(&'static str, &'static str), Failure> {
        let table = ctx.table()?;
        let back = PrEvent::between(table, Pr::YourCall.id(), Pr::Fixing.id(), Who::App)
            .unwrap_or(PrEvent::FixAgain)
            .as_str();
        let call = PrEvent::between(table, Pr::Fixing.id(), Pr::YourCall.id(), Who::App)
            .unwrap_or(PrEvent::YourCall)
            .as_str();
        Ok((back, call))
    }

    fn read_stop_base(ctx: &Ctx, id: &str) -> Result<StopBase, Failure> {
        let session = Self::session_record(ctx, id)?;
        let pr_runs = Self::its_pr_runs(ctx, session.as_ref());
        let pr_key = session.as_ref().map(|s| s.pr.clone()).unwrap_or_default();
        let (pr_state, pr_version, pr_why) = if pr_key.is_empty() {
            (None, 0, String::new())
        } else {
            Self::pr_snapshot(ctx, &pr_key)?
        };
        let (back, call) = Self::events(ctx)?;
        Ok(StopBase {
            session,
            pr_runs,
            pr_key,
            pr_state,
            pr_version,
            pr_why,
            back,
            call,
        })
    }

    fn finish_stop(
        &mut self,
        ctx: &mut Ctx,
        id: &str,
        session: Option<&Record>,
        decision: Decision<StalledAction>,
    ) -> Result<(), Failure> {
        Shell {
            reg: ctx.reg,
            now: ctx.now,
        }
        .apply_changes(ctx.conn, &decision.changes)
        .map_err(ShellError::into_failure)?;
        self.apply_actions(ctx, id, session, decision.actions)
    }

    fn one(&mut self, ctx: &mut Ctx, id: &str, note: &str) -> Result<(), Failure> {
        let base = Self::read_stop_base(ctx, id)?;
        let snap = NetStopSnap {
            id: id.into(),
            pr_key: base.pr_key,
            pr_state: base.pr_state,
            pr_version: base.pr_version,
            pr_why: base.pr_why,
            note: NetNote::parse(note),
            pr_runs: base.pr_runs,
            session: Self::session_snap(ctx, id, base.session.as_ref())?,
            cli_name: base
                .session
                .as_ref()
                .map_or_else(String::new, |s| s.cli.name().to_string()),
        };
        let decision = StalledRule::decide_net_stop(&snap, base.back, base.call);
        self.finish_stop(ctx, id, base.session.as_ref(), decision)
    }

    fn one_own(&mut self, ctx: &mut Ctx, id: &str, note: &str) -> Result<(), Failure> {
        let base = Self::read_stop_base(ctx, id)?;
        let parsed = OwnStop::parse(note).map(|m| OwnStopParsed {
            is_back: m.state == OwnStop::BACK,
            is_waits: m.state == OwnStop::WAITS,
            tried: m.tried,
            word: m.word,
        });
        let snap = OwnStopSnap {
            id: id.into(),
            pr_key: base.pr_key,
            pr_state: base.pr_state,
            pr_version: base.pr_version,
            pr_why: base.pr_why,
            pr_runs: base.pr_runs,
            parsed,
            is_fix_session: base.session.as_ref().is_some_and(|s| s.kind == Kind::Fix),
            session: Self::session_snap(ctx, id, base.session.as_ref())?,
            now: ctx.now,
        };
        let decision = StalledRule::decide_own_stop(&snap, base.back, base.call, OwnStop::COOLDOWN);
        self.finish_stop(ctx, id, base.session.as_ref(), decision)
    }

    fn session_snap(
        ctx: &Ctx,
        id: &str,
        session: Option<&Record>,
    ) -> Result<StopSessionSnap, Failure> {
        let state = match session.map(|s| s.state.as_str()) {
            None => SessionState::Missing,
            Some("ended") => SessionState::Ended,
            Some("idle") => SessionState::Idle,
            Some("working") => SessionState::Working,
            Some(_) => SessionState::Other,
        };
        let tell_stopped = session
            .map(|session| Tell::of(id, &session.pr).stopped(ctx.conn))
            .transpose()
            .map_err(usage)?
            .unwrap_or(false);
        Ok(StopSessionSnap {
            state,
            hears: session.is_some_and(Record::hears),
            tell_stopped,
        })
    }

    fn apply_actions(
        &mut self,
        ctx: &mut Ctx,
        id: &str,
        session: Option<&Record>,
        actions: Vec<StalledAction>,
    ) -> Result<(), Failure> {
        for action in actions {
            match action {
                StalledAction::ClearNetNote => NetStop::of(ctx.conn, id).clear()?,
                StalledAction::PutNetNote(word) => NetStop::of(ctx.conn, id).put(word)?,
                StalledAction::ClearOwnNote => OwnStop::of(ctx.conn, id).clear()?,
                StalledAction::SetOwnTold => OwnStop::of(ctx.conn, id).set_told()?,
                StalledAction::SendNetGoOn { cli_name, .. } => {
                    if let Some(session) = session {
                        self.send_net_go_on(ctx, id, session, &cli_name)?;
                    }
                }
                StalledAction::SendOwnGoOn { word, .. } => {
                    if let Some(session) = session {
                        self.send_own_go_on(ctx, id, session, &word)?;
                    }
                }
                StalledAction::Log(line) => log::action(&line),
            }
        }
        Ok(())
    }

    fn send_net_go_on(
        &mut self,
        ctx: &mut Ctx,
        id: &str,
        session: &Record,
        cli_name: &str,
    ) -> Result<(), Failure> {
        if !*self.answers.get_or_insert_with(Providers::servers_answer) {
            return Ok(());
        }
        match Sender::new(self.state_dir, self.sessions).send(session, "go on") {
            Ok(Sent::NotNow(_)) => {}
            Ok(Sent::Typed) => {
                NetStop::of(ctx.conn, id).put(NetStop::TOLD)?;
                log::action(&format!(
                    "{}: {id} stopped on {cli_name}'s network error, told to go on",
                    session.pr
                ));
            }
            Err(why) => log::action(&format!(
                "{}: {id} was not told to go on: {why}",
                session.pr
            )),
        }
        Ok(())
    }

    fn back_to_fixing(ctx: &mut Ctx, pr: &str) -> Result<(), Failure> {
        if let Some(found) = PullRequest::read(ctx, pr)?.filter(PullRequest::is_your_call) {
            found.enter(ctx, Pr::Fixing, Who::App, "the session works again")?;
        }
        Ok(())
    }

    fn send_own_go_on(
        &self,
        ctx: &mut Ctx,
        id: &str,
        session: &Record,
        word: &str,
    ) -> Result<(), Failure> {
        let pr = &session.pr;
        match Sender::new(self.state_dir, self.sessions).send(session, "go on") {
            Ok(Sent::NotNow(_)) => {}
            Ok(Sent::Typed) => {
                OwnStop::of(ctx.conn, id).mark_told(ctx.now)?;
                if let Err(why) = Self::back_to_fixing(ctx, pr) {
                    log::action(&format!("{pr}: did not go back to Fixing: {why}"));
                    OwnStop::of(ctx.conn, id).mark_back()?;
                }
                log::action(&format!(
                    "{pr}: {id} stopped on prw {word} error, told to go on"
                ));
            }
            Err(why) => log::action(&format!("{pr}: {id} was not told to go on: {why}")),
        }
        Ok(())
    }
}
