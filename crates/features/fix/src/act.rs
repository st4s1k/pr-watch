use prw_core::cli::provider::Provider;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::log::{self, OrLog};
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::session::Kind;
use prw_core::sessions::Sessions;
use prw_core::state::State;
use prw_core::table::Who;
use prw_core::ticketboard::TicketBoard;
use prw_pr::call::{ENDED_FIXES, WAITS_FOR_CALL};
use prw_pr::engine::{Ctx, PR};
use prw_pr::item::ItemEvent;
use prw_pr::items::{PrItem, SAID};
use prw_pr::lane::{CtxLane, DirectCtx};
use prw_pr::picture::{Picture, Thread};
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_push::fixsession::FixSession;
use prw_push::yourcall::YourCall;
use prw_sessions::end::End;
use prw_sessions::launch::{Launcher, Started};
use prw_sessions::options::{Job, Pass};
use prw_sessions::owner::{Looked, Owner};
use prw_sessions::record::Record;
use prw_sessions::sender::{Sender, Sent};
use prw_store::check::Round;
use prw_store::checkouts::{FIX_STARTED as STARTED, FIX_STOPPED};
use prw_store::door::{self, Kept};
use prw_store::keep;
use prw_store::prjob::PrWork;
use prw_types::failure::{usage, Failure};
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;

use crate::autofix::Wait;
use crate::claim::Claim;
use crate::draftready::DraftReady;
use crate::fixes::Fixes;
use crate::holder::Held;
use crate::message::Open;
use crate::messageasks::MessageAsks;
use crate::nudge::Nudge;
use crate::press::Press;
use crate::stalled::Stalled;
use crate::tell::Tell;
use crate::{unblocked, Error};

const SKIPPED: &str = "fixoff";
const BLOCKED_LOG: &str = "fixblocked";

const STARTS: u32 = 2;
const FAILS: u32 = 3;
const FAILED: &str = "fixfails";

pub struct Act<'a> {
    pub git: Option<&'a dyn Git>,
    pub reads: Option<&'a dyn GitHost>,
    pub writes: Option<&'a dyn GitHost>,
    pub branches: Option<&'a dyn GitHost>,
    pub account: Option<&'a dyn GitHost>,
    pub sessions: &'a dyn Sessions,
    pub programs: &'a dyn Programs,
    pub claude: &'a dyn Provider,
    pub notifier: &'a dyn Notifier,
    pub jira: Option<&'a dyn TicketBoard>,
}

impl Act<'_> {
    pub fn run(&self, round: &mut Round) {
        let state_dir = round.state_dir;
        let ctx = &mut Ctx::of(round);
        let (Some(git), Some(reads), Some(writes), Some(branches)) =
            (self.git, self.reads, self.writes, self.branches)
        else {
            return;
        };
        let fixes = Fixes {
            state_dir,
            git,
            reads,
            writes,
            branches,
            account: self.account,
            sessions: self.sessions,
            programs: self.programs,
            claude: self.claude,
            notifier: self.notifier,
            jira: self.jira,
        };
        if let Err(why) = Self::each(ctx, fixes) {
            log::action(&format!("fix: {}", why.line));
        }
    }

    pub(crate) fn each(ctx: &mut Ctx, fixes: Fixes) -> Result<(), Failure> {
        let blocked = unblocked::Blocked {
            state_dir: fixes.state_dir,
            git: fixes.git,
            branches: fixes.branches,
        };
        let asks = MessageAsks {
            state_dir: fixes.state_dir,
            git: fixes.git,
            branches: fixes.branches,
            sessions: fixes.sessions,
        };
        blocked
            .send_on(ctx)
            .and_then(|()| asks.run(ctx))
            .and_then(|()| Self::fixing(ctx, fixes))
            .and_then(|()| Self::merged(ctx, fixes.state_dir, fixes.sessions))
            .and_then(|()| Self::network(ctx, fixes.state_dir, fixes.sessions))
            .and_then(|()| Stalled::run(ctx, fixes.state_dir, fixes.sessions))
            .and_then(|()| Press::resend(ctx, fixes.state_dir, fixes.sessions))
            .and_then(|()| DraftReady::run(ctx, fixes))
    }

    fn in_fixing(ctx: &mut Ctx) -> Result<Vec<(String, Kept)>, Failure> {
        let mut found = Vec::new();
        for key in PullRequest::free_keys(ctx)? {
            if let Some(pr) = PullRequest::read(ctx, &key)?.filter(PullRequest::is_fixing) {
                found.push((key, pr.into_kept()));
            }
        }
        Ok(found)
    }

    fn open_for_fix(
        ctx: &mut Ctx,
        fixes: Fixes,
        looked: &Looked,
        key: &str,
        kept: &Kept,
        picture: &Picture,
    ) -> Result<Option<Open>, Failure> {
        let open = Open::read(ctx, key, picture)?.unsaid(ctx, key);
        let none = |open: &Open, ctx: &Ctx| -> Result<bool, Failure> {
            Ok(open.is_empty()
                || open.only_already_there(ctx, key) && !FixSession(key).lives(ctx)?)
        };
        if !none(&open, ctx)? {
            return Ok(Some(open));
        }
        let stay = Wait::of(ctx.conn, kept, key)?.since;
        let held = Owner::of(
            key,
            picture.ticket.as_ref(),
            &picture.branch,
            Some(fixes.git),
        )
        .held_in(looked, ctx.conn, fixes.state_dir)
        .is_some();
        Held::hold(ctx, key, held, stay)?;
        if !Self::nothing_to_fix(ctx, fixes, key, kept, picture, held)? {
            return Ok(None);
        }
        let reopened = Open::read(ctx, key, picture)?.unsaid(ctx, key);
        Ok((!none(&reopened, ctx)?).then_some(reopened))
    }

    fn reap_ended(ctx: &mut Ctx, fixes: Fixes) {
        End::of(fixes.state_dir, fixes.sessions, fixes.programs)
            .reap(ctx.conn)
            .or_log("reap ended sessions");
    }

    fn fixing(ctx: &mut Ctx, fixes: Fixes) -> Result<(), Failure> {
        let fixing = Self::in_fixing(ctx)?;
        Self::reap_ended(ctx, fixes);
        Claim::clear_gone(ctx.conn, &PullRequest::open_keys(ctx)?)?;
        let looked = Looked::default();
        for (key, kept) in fixing {
            Self::turn(ctx, fixes, &key, &kept, &looked)?;
        }
        Ok(())
    }

    pub fn one(ctx: &mut Ctx, fixes: Fixes, key: &str) -> Result<(), Failure> {
        match PullRequest::read(ctx, key)?.filter(PullRequest::is_fixing) {
            Some(pr) => Self::turn(ctx, fixes, key, &pr.into_kept(), &Looked::default()),
            None => Ok(()),
        }
    }

    fn turn(
        ctx: &mut Ctx,
        fixes: Fixes,
        key: &str,
        kept: &Kept,
        looked: &Looked,
    ) -> Result<(), Failure> {
        let state_dir = fixes.state_dir;
        let picture = ctx.picture(key)?;
        let Some(open) = Self::open_for_fix(ctx, fixes, looked, key, kept, &picture)? else {
            return Ok(());
        };
        if !Wait::on(ctx.conn, state_dir, key)? {
            return Self::off_once(ctx, key, &kept.job);
        }
        let place = Owner::of(
            key,
            picture.ticket.as_ref(),
            &picture.branch,
            Some(fixes.git),
        );
        let held = place.held_in(looked, ctx.conn, state_dir);
        let yours = place.holder_in(looked, ctx.conn, state_dir);
        let stay = Wait::of(ctx.conn, kept, key)?.since;
        Held::hold(ctx, key, held.is_some(), stay)?;
        if let Some(one) = &yours {
            Held::tell(ctx, state_dir, key, &picture, &open, one, fixes.claude);
            Held::remind(
                ctx,
                state_dir,
                key,
                picture.ticket.as_ref(),
                &open.marks(),
                one,
                fixes.claude,
            );
        }
        let silent = yours.is_some()
            && Held {
                conn: ctx.conn,
                key,
                ticket: picture.ticket.as_ref(),
            }
            .silent(&open.marks(), ctx.now);
        let beside = |session: &Record| held.is_some() && !silent && session.kind == Kind::Fix;
        if let Some(session) = Tell::holder(ctx.conn, key).filter(|session| !beside(session)) {
            Self::tell_session(ctx, fixes, key, &picture, &open, &session);
        }
        match Record::worker_of_pr(ctx.conn, key).map_err(usage)? {
            Some(worker) if worker.kind != Kind::Fix => {
                let line = format!("{key}: {} holds it: no fix session started", worker.id);
                Self::log_once(ctx, BLOCKED_LOG, &kept.job, &line)
            }
            Some(_) => Ok(()),
            None => {
                if let Some(who) = Claim::held(ctx.conn, key)? {
                    let line = format!("{key}: claimed by {who}: the open work waits for {who}");
                    return Self::log_once(ctx, BLOCKED_LOG, &kept.job, &line);
                }
                let takes = silent && yours.as_ref().is_some_and(|one| !one.waiting);
                if let Some(claim) = held.filter(|_| !takes) {
                    log::action(&format!("{key}: left alone: {claim}"));
                    return Ok(());
                }
                if Self::started(ctx, &kept.job)? < STARTS
                    && PullRequest::handed_over(ctx, key, PrWork::Fix).is_some()
                {
                    return Ok(());
                }
                if takes {
                    Held::take(ctx, key, stay)?;
                }
                Self::start_or_ask(ctx, fixes, key, kept, &picture, &open)
            }
        }
    }

    fn tell_session(
        ctx: &mut Ctx,
        fixes: Fixes,
        key: &str,
        picture: &Picture,
        open: &Open,
        session: &Record,
    ) {
        let folder = Some(session.folder.as_str()).filter(|folder| !folder.is_empty());
        let text = open.work(ctx, key, picture, folder);
        let told = Sender::new(fixes.state_dir, fixes.sessions).once(
            ctx.conn,
            ctx.now,
            session,
            key,
            &open.heard(),
            &text,
        );
        if let Err(why) = told {
            log::action(&format!("{key}: {} was not told: {why}", session.id));
        }
        let reminded = Nudge::run(
            ctx.conn,
            fixes.state_dir,
            fixes.sessions,
            ctx.now,
            key,
            session,
            &open.heard(),
        );
        if let Err(why) = reminded {
            log::action(&format!("{key}: {} was not reminded: {why}", session.id));
        }
    }

    fn started(ctx: &Ctx, job: &str) -> Result<u32, Failure> {
        Ok(keep::Keep::on(ctx.conn)
            .note_get(STARTED, job)?
            .and_then(|count| count.parse().ok())
            .unwrap_or(0))
    }

    fn log_once(ctx: &mut Ctx, kind: &str, job: &str, line: &str) -> Result<(), Failure> {
        if keep::Keep::on(ctx.conn).note_get(kind, job)?.is_none() {
            keep::Keep::on(ctx.conn).note_put(kind, job, "1")?;
            log::action(line);
        }
        Ok(())
    }

    fn off_once(ctx: &mut Ctx, key: &str, job: &str) -> Result<(), Failure> {
        Self::log_once(
            ctx,
            SKIPPED,
            job,
            &format!("{key}: Auto-fix is off for this PR: the open work waits for you"),
        )
    }

    fn start_or_ask(
        ctx: &mut Ctx,
        fixes: Fixes,
        key: &str,
        kept: &Kept,
        picture: &Picture,
        open: &Open,
    ) -> Result<(), Failure> {
        let started = Self::started(ctx, &kept.job)?;
        if started >= STARTS {
            let because = format!("{started} {ENDED_FIXES}");
            log::action(&format!("{key}: {because}"));
            YourCall {
                key,
                job: &kept.job,
                word: Pr::YourCall.id(),
                because: &because,
                moves: true,
            }
            .send(ctx, fixes.git, fixes.branches)?;
            return Ok(());
        }
        match Self::start(ctx, fixes, key, picture, open) {
            Ok(said) => {
                keep::Keep::on(ctx.conn).note_put(
                    STARTED,
                    &kept.job,
                    &(started + 1).to_string(),
                )?;
                keep::Keep::on(ctx.conn).note_del(FAILED, &kept.job)?;
                log::action(&format!("{key}: {said}"));
            }
            Err(why) => Self::failed_start(ctx, fixes, key, &kept.job, &why.to_string())?,
        }
        Ok(())
    }

    fn failed_start(
        ctx: &mut Ctx,
        fixes: Fixes,
        key: &str,
        job: &str,
        why: &str,
    ) -> Result<(), Failure> {
        let failed: u32 = keep::Keep::on(ctx.conn)
            .note_get(FAILED, job)?
            .and_then(|count| count.parse().ok())
            .unwrap_or(0)
            + 1;
        log::action(&format!("{key}: the fix session did not start: {why}"));
        if failed < FAILS {
            return keep::Keep::on(ctx.conn).note_put(FAILED, job, &failed.to_string());
        }
        keep::Keep::on(ctx.conn).note_del(FAILED, job)?;
        let because = format!("{FIX_STOPPED} {FAILS} times: {why}");
        log::action(&format!("{key}: {because}"));
        YourCall {
            key,
            job,
            word: Pr::YourCall.id(),
            because: &because,
            moves: true,
        }
        .send(ctx, fixes.git, fixes.branches)?;
        Ok(())
    }

    fn nothing_to_fix(
        ctx: &mut Ctx,
        fixes: Fixes,
        key: &str,
        kept: &Kept,
        picture: &Picture,
        held: bool,
    ) -> Result<bool, Failure> {
        let working = prw_sessions::record::Record::of_pr(ctx.conn, key)
            .map_err(usage)?
            .is_some_and(|session| session.state != "idle");
        let unstaged = FixSession(key).lives(ctx)?
            && prw_pr::items::ItemRow::list(ctx, key)?
                .iter()
                .any(|row| row.state == "fixed_locally");
        if working || unstaged || picture.staged.fixes {
            return Ok(false);
        }
        if let Some(who) = Claim::held(ctx.conn, key)? {
            let line = format!("{key}: claimed by {who}: the open work waits for {who}");
            Self::log_once(ctx, BLOCKED_LOG, &kept.job, &line)?;
            return Ok(false);
        }
        if !picture.needs_fix() {
            PullRequest::done(ctx, key, "nothing_to_fix", &kept.job)?;
            log::action(&format!("{key}: nothing to fix, {} ended", kept.job));
            return Ok(false);
        }
        let has_call = prw_pr::items::ItemRow::list(ctx, key)?
            .iter()
            .any(|row| row.kind == "finding" && row.state == "your_call")
            || picture.threads.iter().any(|thread| {
                keep::Keep::on(ctx.conn)
                    .note_get(SAID, &format!("{key}/{}", thread.id))
                    .ok()
                    .flatten()
                    .is_some_and(|word| word.starts_with("your call"))
            });
        if has_call {
            let because = WAITS_FOR_CALL;
            log::action(&format!("{key}: {because}"));
            YourCall {
                key,
                job: &kept.job,
                word: Pr::YourCall.id(),
                because,
                moves: true,
            }
            .send(ctx, fixes.git, fixes.branches)?;
            return Ok(false);
        }
        Self::void_unpushed(ctx, key, kept, picture, held)
    }

    fn void_unpushed(
        ctx: &mut Ctx,
        key: &str,
        kept: &Kept,
        picture: &Picture,
        held: bool,
    ) -> Result<bool, Failure> {
        let has_due_reply = keep::Replies::on(ctx.conn).of(key)?.iter().any(|one| {
            matches!(
                one.state,
                keep::Say::Due | keep::Say::Sending | keep::Say::Unsure
            )
        });
        if held
            || FixSession(key).lives(ctx)?
            || keep::Keep::on(ctx.conn).staged(key)?.is_some()
            || has_due_reply
        {
            return Ok(false);
        }
        let mut voided = false;
        for thread in Open::unanswered(&picture.threads) {
            let item = PrItem::of(key, &thread.id);
            let said = item.said(ctx.conn)?;
            if said.is_some_and(|word| !word.starts_with("your call")) {
                item.clear_said(ctx.conn)?;
                Thread::clear_said_for(ctx.conn, key, &thread.id)?;
                voided = true;
            }
        }
        if !keep::Replies::on(ctx.conn).written(key)?.is_empty() {
            let dropped = keep::SayMove {
                event: keep::SayEvent::Drop,
                who: Who::App,
                why: "the fix never reached a push",
            };
            keep::Replies::on(ctx.conn).move_written(ctx.reg, key, &dropped, ctx.now)?;
            voided = true;
        }
        for row in prw_pr::items::ItemRow::list(ctx, key)?
            .into_iter()
            .filter(|row| row.state == "fixed_locally")
        {
            PrItem::of(key, &row.item).advance(ctx, ItemEvent::Unstage, Who::App, &kept.job)?;
            voided = true;
        }
        Ok(voided)
    }

    pub fn start(
        ctx: &mut Ctx,
        fixes: Fixes,
        key: &str,
        picture: &Picture,
        open: &Open,
    ) -> Result<String, Error> {
        Self::start_in(&DirectCtx::on(ctx), fixes, key, picture, open)
    }

    pub fn start_in(
        lane: &impl CtxLane,
        fixes: Fixes,
        key: &str,
        picture: &Picture,
        open: &Open,
    ) -> Result<String, Error> {
        let pr_key = key.parse::<PrKey>()?;
        let (repo, number) = (pr_key.repo(), pr_key.number());
        let (folder, text) = lane.read(|ctx| {
            let folder = fixes.checkout().run(ctx, &pr_key)?;
            let text = open.first_prompt(
                ctx,
                key,
                picture,
                Some(&folder.display().to_string()),
                Some(fixes.git),
            );
            Ok::<_, Failure>((folder, text))
        })??;
        let number = number.to_string();
        let job = Job {
            kind: Kind::Fix,
            repo,
            pr: &number,
            ticket: picture
                .ticket
                .as_ref()
                .map_or("", prw_types::TicketKey::as_str),
            folder: Some(folder),
            input: &text,
            short: false,
            pass: Pass::Full,
            model: None,
        };
        let started = Launcher::of(
            fixes.state_dir,
            fixes.sessions,
            fixes.programs,
            fixes.claude,
            fixes.notifier,
        )
        .start(&job)?;
        let (own, heard) = (key.to_string(), open.heard());
        lane.write(move |ctx| {
            let said = match started {
                Started::Started(id) => {
                    Tell::of(id.as_str(), &own).heard(ctx.conn, &heard, ctx.now)?;
                    format!("the fix session {id} started")
                }
                Started::Has(id) => format!("{id} holds it already"),
            };
            FixSession(&own).takes(
                ctx,
                &[
                    Pr::ChecksRunning,
                    Pr::WaitsForApproval,
                    Pr::ReadyToMerge,
                    Pr::YourCall,
                ],
            )?;
            Ok(said)
        })?
    }

    fn merged(ctx: &mut Ctx, state_dir: &StateDir, sessions: &dyn Sessions) -> Result<(), Failure> {
        for kept in door::KeyState::list(ctx.conn, ctx.reg, Some(PR))? {
            if Pr::parse(&kept.state) != Some(Pr::Merged) {
                continue;
            }
            let picture = ctx.picture(&kept.key)?;
            let open = Open {
                items: Vec::new(),
                threads: picture.threads.clone(),
            };
            let Some(session) = Tell::holder(ctx.conn, &kept.key).filter(|_| !open.is_empty())
            else {
                continue;
            };
            let text = Open::merged(&kept.key, &picture);
            Sender::new(state_dir, sessions)
                .once(ctx.conn, ctx.now, &session, &kept.key, &open.heard(), &text)
                .map_err(usage)?;
        }
        Ok(())
    }

    fn network(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        sessions: &dyn Sessions,
    ) -> Result<(), Failure> {
        for (name, error) in keep::Keep::on(ctx.conn).notes("net")? {
            let (key, step) = name.rsplit_once('/').unwrap_or((&name, ""));
            let seen = keep::Keep::on(ctx.conn).picture_at(PR, key)?;
            if seen != Some(ctx.now) {
                continue;
            }
            if let Some(session) = Tell::holder(ctx.conn, key) {
                let text = format!("PR Watch: GitHub answers again. Finish the {step} of {key}, it failed with: {error}");
                match Sender::new(state_dir, sessions).send(&session, &text) {
                    Ok(Sent::Typed) => {}
                    Ok(Sent::NotNow(_)) => continue,
                    Err(why) => {
                        log::action(&format!("{key}: {} was not told: {why}", session.id));
                        continue;
                    }
                }
            }
            keep::Keep::on(ctx.conn).note_del("net", &name)?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/act.rs"]
mod tests;
