//! What Auto-fix does after each check: sends on a PR whose fix start only a stopped rebase blocked, tells the sessions about the work of a PR in Fixing, starts the fix session
//! at once when nobody is on the PR, tells a session about a comment that came after the merge,
//! and tells it that GitHub answers again after a step failed on the network.
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;

use prw_core::check::{Place, Round};
use prw_core::checkouts::{FIX_STARTED as STARTED, FIX_STOPPED};
use prw_core::door::{self, Kept};
use prw_core::session::Kind;
use prw_core::state::State;
use prw_core::table::Registry;
use prw_core::wire::{usage, Failure};
use prw_core::{keep, log};
use prw_pr::engine::{Ctx, PR};
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_push::yourcall::YourCall;
use prw_sessions::end::End;
use prw_sessions::launch::{Launcher, Started};
use prw_sessions::options::Job;
use prw_sessions::owner::Owner;
use prw_sessions::record::Record;

use crate::autofix::Wait;
use crate::claim::Claim;
use crate::holder::Held;
use crate::message::Open;
use crate::nudge::Nudge;
use crate::tell::Tell;
use crate::{unblocked, Error};

/// The note that the skip was logged (key: the fix job); a new stay in Fixing is a new job.
const SKIPPED: &str = "fixoff";

/// How many fix sessions PR Watch starts by itself for one fix job; after that it is your call which is next.
const STARTS: u32 = 2;
/// How many starts in a row may fail before the PR is your call.
const FAILS: u32 = 3;
/// The note of how many starts in a row failed (key: the fix job); a start that works clears it.
const FAILED: &str = "fixfails";

/// What Auto-fix does after each check.
pub struct Act;

impl Act {
    pub(crate) fn run(round: &mut Round) {
        let state_dir = round.state_dir;
        let ctx = &mut Ctx::of(round);
        let done = (unblocked::Blocked { state_dir })
            .send_on(ctx)
            .and_then(|()| Self::fixing(ctx, state_dir))
            .and_then(|()| Self::merged(ctx, state_dir))
            .and_then(|()| Self::network(ctx, state_dir));
        if let Err(why) = done {
            log::action(&format!("fix: {}", why.line));
        }
    }

    /// The PRs in Fixing, with their rows.
    fn in_fixing(ctx: &mut Ctx) -> Result<Vec<(String, Kept)>, Failure> {
        let mut found = Vec::new();
        for key in PullRequest::open_keys(ctx)? {
            if let Some(pr) = PullRequest::read(ctx, &key)?.filter(PullRequest::is_fixing) {
                found.push((key, pr.into_kept()));
            }
        }
        Ok(found)
    }

    fn fixing(ctx: &mut Ctx, state_dir: &StateDir) -> Result<(), Failure> {
        let _ = End::of(state_dir).reap(ctx.conn);
        let fixing = Self::in_fixing(ctx)?;
        for (key, kept) in fixing {
            let picture = ctx.picture(&key)?;
            let open = Open::read(ctx, &key, &picture)?;
            // nothing open ends Fixing whatever the switch says: Auto-fix only decides who works on what is open
            if open.is_empty() {
                Self::nothing_to_fix(ctx, &key, &kept, &picture)?;
                continue;
            }
            if !Wait::on(ctx.conn, state_dir, &key)? {
                Self::off_once(ctx, &key, &kept.job)?;
                continue;
            }
            let place = Owner::of(&key, &picture.ticket, &picture.branch);
            let held = place.held(ctx.conn, state_dir);
            let yours = place.holder(ctx.conn, state_dir);
            let stay = Wait::of(ctx.conn, &kept, &key)?.since;
            Held::hold(ctx, &key, held.is_some(), stay)?;
            let unsaid = open.unsaid(ctx, &key);
            if let Some(one) = &yours {
                Held::tell(ctx, state_dir, &key, (&picture, &unsaid), one);
                Held::remind(ctx, state_dir, &key, &picture.ticket, &unsaid.marks(), one);
            }
            // your session told and silent for 10 minutes: its round is the fix session's now, unless it waits at a prompt or a
            // claim holds the ticket
            let silent = yours.is_some()
                && Held {
                    conn: ctx.conn,
                    key: &key,
                    ticket: &picture.ticket,
                }
                .silent(&unsaid.marks(), ctx.now);
            // a fix session of PR Watch hears nothing new once your session holds the ticket: it has the review round
            let beside = |session: &Record| held.is_some() && !silent && session.kind == Kind::Fix;
            if let Some(session) = Tell::holder(ctx.conn, &key).filter(|session| !beside(session)) {
                let open = unsaid;
                let folder = Some(session.folder.as_str()).filter(|folder| !folder.is_empty());
                let text = open.work(ctx, &key, &picture, folder);
                let told = Tell::once(
                    ctx.conn,
                    state_dir,
                    ctx.now,
                    &session,
                    &key,
                    &open.heard(),
                    &text,
                );
                if let Err(why) = told {
                    log::action(&format!("{key}: {} was not told: {why}", session.id));
                }
                let reminded = Nudge::run(
                    ctx.conn,
                    (state_dir, ctx.now),
                    &key,
                    (&session, &open.heard()),
                );
                if let Err(why) = reminded {
                    log::action(&format!("{key}: {} was not reminded: {why}", session.id));
                }
            }
            // Any live session on the PR, a conflict or failing-check session too: no fix session starts beside it.
            let taken = matches!(Record::worker_of_pr(ctx.conn, &key), Ok(Some(_)));
            // a claim by a session PR Watch started has no hold of its own (`Owner::held` skips it): it keeps the fix
            // session off the PR all the same
            if !taken && Claim::held(ctx.conn, &key)?.is_none() {
                let takes = silent && yours.as_ref().is_some_and(|one| !one.waiting);
                if takes {
                    Held::take(ctx, &key, stay)?;
                }
                if let Some(claim) = held.filter(|_| !takes) {
                    log::action(&format!("{key}: left alone: {claim}"));
                    continue;
                }
                Self::start_or_ask(ctx, state_dir, (&key, &kept), (&picture, &open))?;
            }
        }
        Ok(())
    }

    /// One line in actions.log for a Fixing stay that Auto-fix off leaves to you, not one at each check.
    fn off_once(ctx: &mut Ctx, key: &str, job: &str) -> Result<(), Failure> {
        if keep::Keep::on(ctx.conn).note_get(SKIPPED, job)?.is_none() {
            keep::Keep::on(ctx.conn).note_put(SKIPPED, job, "1")?;
            log::action(&format!(
                "{key}: Auto-fix is off for this PR: the open work waits for you"
            ));
        }
        Ok(())
    }

    /// Start the fix session, the first and once more when it ended with work still waiting; a third is never started by
    /// itself: the PR is your call.
    fn start_or_ask(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        (key, kept): (&str, &Kept),
        (picture, open): (&Picture, &Open),
    ) -> Result<(), Failure> {
        let started: u32 = keep::Keep::on(ctx.conn)
            .note_get(STARTED, &kept.job)?
            .and_then(|count| count.parse().ok())
            .unwrap_or(0);
        if started >= STARTS {
            let because = format!("{started} fix sessions ended with work waiting");
            log::action(&format!("{key}: {because}"));
            YourCall {
                key,
                job: &kept.job,
                word: Pr::YourCall.id(),
                because: &because,
                moves: true,
            }
            .send(ctx)?;
            return Ok(());
        }
        match Self::start(ctx, state_dir, key, picture, open) {
            Ok(said) => {
                keep::Keep::on(ctx.conn).note_put(
                    STARTED,
                    &kept.job,
                    &(started + 1).to_string(),
                )?;
                keep::Keep::on(ctx.conn).note_del(FAILED, &kept.job)?;
                log::action(&format!("{key}: {said}"));
            }
            Err(why) => Self::failed_start(ctx, key, &kept.job, &why.to_string())?,
        }
        Ok(())
    }

    /// A start that failed is counted; the third in a row puts the PR in Your call with the reason.
    fn failed_start(ctx: &mut Ctx, key: &str, job: &str, why: &str) -> Result<(), Failure> {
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
        .send(ctx)?;
        Ok(())
    }

    /// A PR in Fixing with no item open, nothing staged and no fix session working on it has nothing to fix: its job ends
    /// and the PR goes where the picture says. A session that works, or a claim, keeps it where it is.
    fn nothing_to_fix(
        ctx: &mut Ctx,
        key: &str,
        kept: &Kept,
        picture: &Picture,
    ) -> Result<(), Failure> {
        let working = prw_sessions::record::Record::of_pr(ctx.conn, key)
            .map_err(usage)?
            .is_some_and(|session| session.state != "idle");
        if working
            || picture.staged_fixes
            || picture.needs_fix()
            || Claim::held(ctx.conn, key)?.is_some()
        {
            return Ok(());
        }
        PullRequest::done(ctx, key, "nothing_to_fix", &kept.job)?;
        log::action(&format!("{key}: nothing to fix, {} ended", kept.job));
        Ok(())
    }

    /// Start the fix session on `key` in the PR's worktree, with the work as its first words. Its id, or why not.
    pub fn start(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        key: &str,
        picture: &Picture,
        open: &Open,
    ) -> Result<String, Error> {
        let pr_key = key.parse::<PrKey>()?;
        let (repo, number) = (pr_key.repo(), pr_key.number());
        let folder = prw_push::checkout::Checkout::run(ctx, state_dir, &pr_key)?;
        let text = open.first_prompt(ctx, key, picture, Some(&folder.display().to_string()));
        let number = number.to_string();
        let job = Job {
            kind: Kind::Fix,
            repo,
            pr: &number,
            ticket: &picture.ticket,
            folder: Some(folder),
            input: &text,
            short: false,
        };
        match Launcher::of(state_dir).start(&job)? {
            Started::Started(id) => {
                Tell::of(&id, key).heard(ctx.conn, &open.heard(), ctx.now)?;
                Ok(format!("the fix session {id} started"))
            }
            Started::Has(id) => Ok(format!("{id} holds it already")),
        }
    }

    /// A comment that came after the PR merged goes to your session, once, marked as merged.
    fn merged(ctx: &mut Ctx, state_dir: &StateDir) -> Result<(), Failure> {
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
            Tell::once(
                ctx.conn,
                state_dir,
                ctx.now,
                &session,
                &kept.key,
                &open.heard(),
                &text,
            )
            .map_err(usage)?;
        }
        Ok(())
    }

    /// A step that failed on the network is told to its session once GitHub gave this check its picture.
    fn network(ctx: &mut Ctx, state_dir: &StateDir) -> Result<(), Failure> {
        for (name, error) in keep::Keep::on(ctx.conn).notes("net")? {
            let (key, step) = name.rsplit_once('/').unwrap_or((&name, ""));
            if keep::Keep::on(ctx.conn).picture_at(PR, key)? != Some(ctx.now) {
                continue;
            }
            if let Some(session) = Tell::holder(ctx.conn, key) {
                let text = format!("PR Watch: GitHub answers again. Finish the {step} of {key}, it failed with: {error}");
                let _ = Tell::send(state_dir, &session, &text);
            }
            keep::Keep::on(ctx.conn).note_del("net", &name)?;
        }
        Ok(())
    }
}

/// Auto-fix acts at each check, in its turn among the switches.
pub fn register(registry: &mut Registry) {
    registry.add_step(Place::Cards, Held::mark);
    registry.add_step(Place::Fix, Act::run);
}
