use prw_core::config::Settings;
use prw_core::log::{self, OrLog};
use prw_core::programs::Programs;
use prw_core::session::Kind;
use prw_core::sessions::Sessions;
use prw_core::table::Who;
use prw_pr::engine::{Ctx, PrGate};
use prw_pr::lane::DirectCtx;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_sessions::handover::Handover;
use prw_sessions::owner::Looked;
use prw_store::check::Round;
use prw_store::checkouts::Refused;
use prw_store::keep;
use prw_store::prjob::PrWork;
use prw_store::shell::{Shell, ShellError};
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;

use crate::baseheads::BaseHeads;
use crate::conflict::ConflictJob;
use crate::followers::Followers;
use crate::rebase::{By, Ran, Rebase};
use crate::rebases::Rebases;
use crate::result::Last;
use crate::retarget::{BaseNow, Under};
use crate::rules::act::{
    ActRule, FreeFixingBlockers, FreeFixingSnap, MoveOffGate, MoveOffSnap, RebaseSwitches,
    RebaseTurnSnap, TurnStep,
};
use crate::told::{Held, Holder, News, Onto, Telling};
use crate::Error;

pub struct Act;

impl Act {
    pub fn run(
        round: &mut Round,
        parts: Option<Rebases<'_>>,
        sessions: &dyn Sessions,
        programs: &dyn Programs,
    ) {
        let state_dir = round.state_dir;
        let ctx = &mut Ctx::of(round);
        prw_sessions::end::End::of(state_dir, sessions, programs)
            .reap(ctx.conn)
            .or_log("reap rebase sessions");
        let Some(rebases) = parts else {
            return;
        };
        Last::resend(ctx, state_dir, rebases.sessions);
        if let Err(why) = Self::each(ctx, rebases) {
            log::action(&format!("rebase: {}", why.line));
        }
    }

    fn on(ctx: &Ctx, global: bool, key: &str, name: &str) -> Result<bool, Failure> {
        Ok(ActRule::switch_on(
            global,
            keep::Keep::on(ctx.conn).switch(key, name)?,
        ))
    }

    pub(crate) fn on_its_card(ctx: &Ctx, key: &str, name: &str) -> Result<bool, Failure> {
        Self::on(ctx, true, key, name)
    }

    fn free_from_fixing(ctx: &mut Ctx, pr: &PullRequest) -> Result<Option<PullRequest>, Failure> {
        let key = pr.key();
        let picture = ctx.shared_picture(key)?;
        let held = prw_sessions::record::Record::of_pr(ctx.conn, key)?;
        let snap = FreeFixingSnap {
            key: key.to_string(),
            state: pr.state(),
            version: pr.version(),
            mine: picture.mine,
            behind_main: picture.main_diff.behind_main,
            blockers: FreeFixingBlockers {
                conflicts: picture.main_diff.conflicts,
                staged_fixes: picture.staged.fixes,
                held: held.is_some(),
            },
        };
        let decision = ActRule::decide_free_from_fixing(&snap, ctx.table()?);
        if decision.changes.is_empty() {
            return Ok(None);
        }
        Shell {
            reg: ctx.reg,
            now: ctx.now,
        }
        .apply_changes(ctx.conn, &decision.changes)
        .map_err(ShellError::into_failure)?;
        PullRequest::read(ctx, key)
    }

    fn move_off_merged(
        ctx: &mut Ctx,
        rebases: Rebases,
        pr: &PullRequest,
        by: By,
    ) -> Result<Option<Ran>, Failure> {
        let key = pr.key();
        let picture = ctx.picture(key)?;
        let held = prw_sessions::record::Record::of_pr(ctx.conn, key)?;
        let (_, pr_key) = Rebase::repo_of(rebases.state_dir, key, Some(rebases.host))?;
        let rebasing = rebases
            .git
            .rebasing(&rebases.state_dir.pr_worktree(&pr_key));
        if !ActRule::can_move_off_merged(
            &MoveOffGate {
                mine: picture.mine,
                held: held.is_some(),
                last_due: Last::due(ctx, &picture)?,
            },
            rebasing,
        ) {
            return Ok(None);
        }
        let under = match Under::find(ctx, rebases, key)? {
            BaseNow::Stands => return Ok(None),
            BaseNow::Merged(under) => under,
            BaseNow::Gone(skip) => {
                Refused::clear(ctx.conn, key);
                return rebases
                    .skipped_in(&DirectCtx::on(ctx), &picture, &skip)
                    .map(Some);
            }
        };
        let snap = MoveOffSnap {
            key: key.to_string(),
            state: pr.state(),
            version: pr.version(),
            under_number: under.number.get(),
            under_default: under.default.clone(),
            handed_over: PullRequest::handed_over(ctx, key, PrWork::Rebase).is_some(),
        };
        let decision = ActRule::decide_move_off_merged(&snap, ctx.table()?);
        if !decision.actions.first().copied().unwrap_or(false) {
            return Ok(Some(Ran::Waits("its job moves it".into())));
        }
        Shell {
            reg: ctx.reg,
            now: ctx.now,
        }
        .apply_changes(ctx.conn, &decision.changes)
        .map_err(ShellError::into_failure)?;
        rebases.run_under(ctx, key, Some(under), by).map(Some)
    }

    fn rebased(ctx: &mut Ctx, rebases: Rebases, key: &str, by: By) -> Option<Result<Ran, Failure>> {
        if !ctx.reg.hands_over() {
            return Some(rebases.run(ctx, key, by));
        }
        match Rebases::waits(ctx, key) {
            Ok(None) => {
                PullRequest::handed_over(ctx, key, PrWork::Rebase);
                None
            }
            Ok(Some(why)) => Some(Ok(Ran::Waits(why))),
            Err(why) => Some(Err(why)),
        }
    }

    fn start_conflict(ctx: &mut Ctx, rebases: Rebases, key: &str) {
        let line = match Self::handed_or_started(ctx, &ConflictJob { rebases }, key) {
            Ok(None) => return,
            Ok(Some(said)) => Ok(Some(format!("{key}: {said}"))),
            Err(why) => Err(Self::conflict_error(key, why)),
        };
        (Did { key, line }).said(ctx);
    }

    fn handed_or_started(
        ctx: &mut Ctx,
        job: &ConflictJob,
        key: &str,
    ) -> Result<Option<String>, Error> {
        if ctx.reg.hands_over() {
            let handed = Self::work_of_its_job(ctx, job, key)?
                .and_then(|work| PullRequest::handed_over(ctx, key, work));
            if handed.is_some() {
                return Ok(None);
            }
        }
        job.start(ctx, key).map(Some)
    }

    fn conflict_error(key: &str, why: Error) -> Error {
        let key = key.to_string();
        match why {
            Error::NotPushed(_) => Error::OfPr {
                key,
                why: Box::new(why),
            },
            why => Error::NoSession {
                key,
                why: Box::new(why),
            },
        }
    }

    fn has_solved_to_push(ctx: &mut Ctx, job: &ConflictJob, key: &str) -> Result<bool, Error> {
        let picture = ctx.picture(key)?;
        job.unpushed(&DirectCtx::on(ctx), &picture)
            .map(|start| start.is_some())
            .map_err(|why| ConflictJob::not_pushed(key, &why))
    }

    fn work_of_its_job(
        ctx: &mut Ctx,
        job: &ConflictJob,
        key: &str,
    ) -> Result<Option<PrWork>, Error> {
        if Self::has_solved_to_push(ctx, job, key)? {
            return Ok(Some(PrWork::ConflictPush));
        }
        let live = ConflictJob::live(ctx, key)?;
        Ok(live.is_none().then_some(PrWork::Conflict))
    }

    fn off_merged_or_solved(
        ctx: &mut Ctx,
        rebases: Rebases,
        pr: &PullRequest,
        solve_conflicts: bool,
        by: By,
    ) {
        let key = pr.key();
        let ran = Self::move_off_merged(ctx, rebases, pr, by).unwrap_or_else(|why| {
            log::action(&why.line);
            None
        });
        let still_in_conflict = matches!(ran, None | Some(Ran::Done(_, "conflict")));
        if ActRule::should_start_conflict_after_run(still_in_conflict, solve_conflicts) {
            Self::start_conflict(ctx, rebases, key);
        }
    }

    pub(crate) fn each(ctx: &mut Ctx, rebases: Rebases) -> Result<(), Failure> {
        let mut keys = PullRequest::free_keys(ctx)?;
        keys.sort();
        let looks = Looks::of(ctx, rebases.state_dir);
        PullRequest::each(ctx, &keys, |ctx, key| {
            Self::turn(ctx, rebases, key, &looks, By::Check)
        })?;
        let followers = Followers::new(rebases);
        followers.move_waiting(ctx)?;
        if !looks.working {
            return Ok(());
        }
        let mut pushed = Followers::pushed(ctx)?;
        pushed.retain(|key| keys.contains(key));
        PullRequest::each(ctx, &pushed, |ctx, key| {
            if Self::on(ctx, looks.settings.auto_rebase(), key, REBASE_SWITCH)?
                && Followers::any(ctx, key)?
            {
                followers.move_in(&DirectCtx::on(ctx), key, By::Check);
            }
            Ok(())
        })
    }

    pub fn one(ctx: &mut Ctx, rebases: Rebases, key: &str) -> Result<(), Failure> {
        let looks = Looks::of(ctx, rebases.state_dir);
        Self::turn(ctx, rebases, key, &looks, By::Job)
    }

    fn reopen_gate(
        ctx: &mut Ctx,
        rebases: Rebases,
        key: &str,
        pr: PullRequest,
    ) -> Result<Option<PullRequest>, Failure> {
        if !pr.is_waiting_for_gate()
            || pr.gate(ctx)?.and_then(|gate| gate.resume_state()) != Some(Pr::ConflictsWithMain)
        {
            return Ok(Some(pr));
        }
        match Handover::gate_for(
            ctx.conn,
            rebases.state_dir,
            Kind::Conflict,
            ctx.now,
            rebases.claude,
            rebases.notifier,
        ) {
            Ok(Some(still_held)) => {
                let gate = PrGate {
                    resume_to: Pr::ConflictsWithMain.id().to_string(),
                    limit: still_held.limit.to_string(),
                    until: still_held.until,
                };
                PrGate::keep(ctx.conn, key, &gate)?;
                Ok(None)
            }
            Ok(None) => {
                let picture = ctx.picture(key)?;
                if !picture.main_diff.conflicts || picture.merged || picture.closed {
                    if let Some(next) = pr.moved_by(&picture) {
                        pr.enter(ctx, next, Who::App, "usage gate reopened")?;
                    }
                    return Ok(None);
                }
                pr.enter(ctx, Pr::ConflictsWithMain, Who::App, "usage gate reopened")?;
                PullRequest::read(ctx, key)
            }
            Err(why) => {
                log::action(&format!("{key}: gate check failed: {why}"));
                Ok(None)
            }
        }
    }

    fn turn(
        ctx: &mut Ctx,
        rebases: Rebases,
        key: &str,
        looks: &Looks,
        by: By,
    ) -> Result<(), Failure> {
        let Some(pr) = PullRequest::read(ctx, key)? else {
            return Ok(());
        };
        let Some(mut pr) = Self::reopen_gate(ctx, rebases, key, pr)? else {
            return Ok(());
        };
        if let Some(moved) = Self::free_from_fixing(ctx, &pr)? {
            pr = moved;
        }
        let (behind, conflict) = (pr.is_rebasing(), pr.is_solving_conflict());
        let held_by_owner = (behind || conflict) && Self::held_by_owner(ctx, rebases, &pr, looks)?;
        let Looks {
            settings, working, ..
        } = looks;
        let auto_rebase = if behind || conflict {
            Self::on(ctx, settings.auto_rebase(), key, REBASE_SWITCH)?
        } else {
            false
        };
        let solve_conflicts = if conflict || behind {
            Self::on(ctx, settings.solve_conflicts(), key, SOLVE_SWITCH)?
        } else {
            false
        };
        let step = ActRule::decide_turn(&RebaseTurnSnap {
            behind,
            conflict,
            held_by_owner,
            switches: RebaseSwitches {
                working: *working,
                auto_rebase,
                solve_conflicts,
            },
        });
        match step {
            TurnStep::Nothing | TurnStep::SkipHeld => {}
            TurnStep::TryMoveOffThenRebaseOrConflict => {
                match Self::has_solved_to_push(ctx, &ConflictJob { rebases }, key) {
                    Ok(true) => Self::start_conflict(ctx, rebases, key),
                    Ok(false) => {
                        Self::off_merged_or_solved(ctx, rebases, &pr, solve_conflicts, by);
                    }
                    Err(why) => {
                        let line = Err(Self::conflict_error(key, why));
                        (Did { key, line }).said(ctx);
                    }
                }
            }
            TurnStep::RunRebase => {
                if let Some(ran) = Self::rebased(ctx, rebases, key, by) {
                    let hit = matches!(ran, Ok(Ran::Done(_, "conflict")));
                    let line = ran.map(|_| None).map_err(Error::from);
                    (Did { key, line }).said(ctx);
                    if ActRule::should_start_conflict_after_run(hit, solve_conflicts) {
                        Self::start_conflict(ctx, rebases, key);
                    }
                }
            }
            TurnStep::StartConflict => Self::start_conflict(ctx, rebases, key),
            TurnStep::ClearRefused => Refused::clear(ctx.conn, key),
        }
        Ok(())
    }

    fn held_by_owner(
        ctx: &mut Ctx,
        rebases: Rebases,
        pr: &PullRequest,
        looks: &Looks,
    ) -> Result<bool, Failure> {
        let key = pr.key();
        let holder = Holder {
            rebases,
            looked: &looks.looked,
        };
        let Some(held) = holder.of(ctx, key)? else {
            return Ok(false);
        };
        let told = Self::news(ctx, rebases, pr, &held)
            .and_then(|news| held.leave_alone(&DirectCtx::on(ctx), &news));
        match told {
            Ok(Telling::Now | Telling::Before) => {}
            Ok(Telling::NotTold) => held.log(),
            Err(why) => {
                held.log();
                log::action(&format!("{key}: its session was not told: {}", why.line));
            }
        }
        Ok(true)
    }

    fn news(
        ctx: &mut Ctx,
        rebases: Rebases,
        pr: &PullRequest,
        held: &Held<'_>,
    ) -> Result<News, Failure> {
        let picture = &held.picture;
        let conflict = pr.is_solving_conflict();
        let heads = Rebase::base_of(ctx, picture)?
            .map(|(_, below)| BaseHeads::of(ctx, &below))
            .transpose()?;
        let onto = if let Some(heads) = &heads {
            heads.left_under(rebases, picture)?.map(|old| Onto {
                base: picture.base.clone(),
                stood_on: Some(old),
            })
        } else {
            let id = if conflict {
                held.conflict_id()
            } else {
                format!("behind-{}", pr.kept().since)
            };
            if held.will_tell(ctx, &id, !conflict) {
                Under::merged_onto(ctx, rebases, pr.key(), conflict)?
            } else {
                None
            }
        };
        if conflict {
            return Ok(News::Conflict { onto });
        }
        let since = heads.map_or_else(|| pr.kept().since.to_string(), |heads| heads.new);
        Ok(News::Behind { since, onto })
    }
}

struct Looks {
    settings: Settings,
    working: bool,
    looked: Looked,
}

impl Looks {
    fn of(ctx: &Ctx, state_dir: &StateDir) -> Looks {
        let settings = Settings::of(state_dir);
        Looks {
            working: settings.working_at(ctx.now),
            settings,
            looked: Looked::default(),
        }
    }
}

struct Did<'a> {
    key: &'a str,
    line: Result<Option<String>, Error>,
}

impl Did<'_> {
    fn said(self, ctx: &mut Ctx) {
        match self.line {
            Ok(line) => {
                Refused::clear(ctx.conn, self.key);
                if let Some(line) = line {
                    log::action(&line);
                }
            }
            Err(why) => {
                if let Some(held) = why.gate_hold() {
                    if let Ok(Some(pr)) = PullRequest::read(ctx, self.key) {
                        pr.hold_for_gate(ctx, Pr::ConflictsWithMain, held.limit, held.until)
                            .or_log("hold pr for gate");
                    }
                    log::action(&format!(
                        "{}: {}",
                        self.key,
                        PrGate::row_words(held.until, ctx.now)
                    ));
                    return;
                }
                let why = why.to_string();
                Refused::count(ctx.conn, self.key, &why, ctx.now);
                log::action(&why);
            }
        }
    }
}

pub(crate) const REBASE_SWITCH: &str = "auto_rebase";
const SOLVE_SWITCH: &str = "solve_conflicts";

#[cfg(test)]
#[path = "tests/act.rs"]
mod tests;
