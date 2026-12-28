use std::collections::BTreeMap;

use prw_core::log::{self, OrLog};
use prw_core::session::Kind;
use prw_core::sessions::Sessions;
use prw_core::state::State;
use prw_core::table::Who;
use prw_pr::autofix::FixOwner;
use prw_pr::call::ENDED_FIXES;
use prw_pr::engine::{Ctx, PrGate, PR};
use prw_pr::items::{PrItem, SAID};
use prw_pr::lane::{CtxLane, DirectCtx};
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_push::fixsession::FixSession;
use prw_push::yourcall::YourCall;
use prw_sessions::end::End;
use prw_sessions::handover::Handover;
use prw_sessions::launch::{Launcher, Started};
use prw_sessions::options::{Job, Pass};
use prw_sessions::owner::{Looked, Owner};
use prw_sessions::record::Record;
use prw_sessions::sender::{Sender, Sent};
use prw_store::check::Round;
use prw_store::checkouts::FIX_STARTED as STARTED;
use prw_store::door::{self, Kept};
use prw_store::keep;
use prw_store::prjob::PrWork;
use prw_store::shell::{Shell, ShellError};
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
use crate::rules::act::{
    ActRule, FixTurnSnap, LocalWork, NothingToFixOutcome, NothingToFixSnap, StartOrAskDecision,
    TurnAction, TurnLogs, TurnWorker, VoidGuards, VoidItemSnap, VoidReplySnap, VoidSnap,
    BLOCKED_LOG, FAILED_LOG,
};
use crate::stalled::Stalled;
use crate::tell::{Listener, Tell};
use crate::{unblocked, Error};

const NET_FAILED: &str = "net";
const SKIPPED: &str = "fixoff";

struct TurnInput<'a> {
    state_dir: &'a StateDir,
    key: &'a str,
    kept: &'a Kept,
    held_claim: Option<String>,
    holder_waiting: Option<bool>,
    silent: bool,
    held_since: i64,
}

pub struct Act<'a> {
    pub parts: Option<Fixes<'a>>,
}

impl Act<'_> {
    pub fn run(&self, round: &mut Round) {
        let Some(fixes) = self.parts else {
            return;
        };
        let ctx = &mut Ctx::of(round);
        Self::each(ctx, fixes);
    }

    pub(crate) fn each(ctx: &mut Ctx, fixes: Fixes) {
        let (state_dir, sessions) = (fixes.state_dir, fixes.sessions);
        let blocked = unblocked::Blocked {
            state_dir,
            git: fixes.git,
            branches: fixes.host,
        };
        let asks = MessageAsks { parts: &fixes };
        let ran = |part: &str, done: Result<(), Failure>| log::part_ran("fix", part, done);
        ran("blocked starts", blocked.send_on(ctx));
        ran("message asks", asks.run(ctx));
        ran("fixing", Self::fixing(ctx, fixes));
        ran("merged", Self::merged(ctx, state_dir, sessions));
        ran("network", Self::network(ctx, state_dir, sessions));
        ran("stalled", Stalled::run(ctx, state_dir, sessions));
        ran("held sends", Press::resend(ctx, state_dir, sessions));
        ran("ready words", DraftReady::run(ctx, fixes));
    }

    fn in_fixing(ctx: &mut Ctx, fixes: Fixes) -> Result<BTreeMap<String, Kept>, Failure> {
        let mut found = BTreeMap::new();
        let keys = PullRequest::free_keys(ctx)?;
        PullRequest::each(ctx, &keys, |ctx, key| {
            let Some(pr) = PullRequest::read(ctx, key)? else {
                return Ok(());
            };
            if pr.is_fixing() {
                found.insert(key.to_string(), pr.into_kept());
                return Ok(());
            }
            if pr.is_waiting_for_gate()
                && pr.gate(ctx)?.and_then(|gate| gate.resume_state()) == Some(Pr::Fixing)
            {
                match Handover::gate_for(
                    ctx.conn,
                    fixes.state_dir,
                    Kind::Fix,
                    ctx.now,
                    fixes.claude,
                    fixes.notifier,
                ) {
                    Ok(Some(still_held)) => {
                        let gate = PrGate {
                            resume_to: Pr::Fixing.id().to_string(),
                            limit: still_held.limit.to_string(),
                            until: still_held.until,
                        };
                        PrGate::keep(ctx.conn, key, &gate)?;
                    }
                    Ok(None) => {
                        pr.enter(ctx, Pr::Fixing, Who::App, "usage gate reopened")?;
                        if let Some(resumed) =
                            PullRequest::read(ctx, key)?.filter(PullRequest::is_fixing)
                        {
                            found.insert(key.to_string(), resumed.into_kept());
                        }
                    }
                    Err(why) => {
                        log::action(&format!("{key}: gate check failed: {why}"));
                    }
                }
            }
            Ok(())
        })?;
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
        .held_in(looked, ctx.conn, fixes.state_dir)?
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
        let fixing = Self::in_fixing(ctx, fixes)?;
        Self::reap_ended(ctx, fixes);
        Claim::clear_gone(ctx.conn, &PullRequest::open_keys(ctx)?)?;
        let looked = Looked::default();
        let keys: Vec<String> = fixing.keys().cloned().collect();
        PullRequest::each(ctx, &keys, |ctx, key| {
            Self::turn(ctx, fixes, key, &fixing[key], &looked)
        })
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
        let held = place.held_in(looked, ctx.conn, state_dir)?;
        let yours = place.holder_in(looked, ctx.conn, state_dir)?;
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
            .silent(yours.as_ref(), &open.marks(), ctx.now);
        let holder = Tell::holder(ctx.conn, key).map_err(Owner::unread)?;
        if let Some(session) = holder.filter(|session| {
            ActRule::should_tell_holder(held.is_some(), silent, session.kind == Kind::Fix)
        }) {
            Self::tell_session(ctx, fixes, key, &picture, &open, &session);
        }
        let turn_snap = Self::build_turn_snap(
            ctx,
            TurnInput {
                state_dir,
                key,
                kept,
                held_claim: held,
                holder_waiting: yours.as_ref().map(|one| one.waiting),
                silent,
                held_since: stay,
            },
        )?;
        let decision = ActRule::decide_turn(&turn_snap);
        Shell {
            reg: ctx.reg,
            now: ctx.now,
        }
        .apply_changes(ctx.conn, &decision.changes)
        .map_err(ShellError::into_failure)?;
        for action in decision.actions {
            match action {
                TurnAction::Nothing => return Ok(()),
                TurnAction::Log(line) => {
                    log::action(&line);
                    return Ok(());
                }
                TurnAction::TryHandOver => {
                    if PullRequest::handed_over(ctx, key, PrWork::Fix).is_some() {
                        return Ok(());
                    }
                }
                TurnAction::TakeHeld => Held::take(ctx, key, stay)?,
                TurnAction::StartOrAsk => {
                    Self::start_or_ask(ctx, fixes, key, kept, &picture, &open)?;
                }
            }
        }
        Ok(())
    }

    fn build_turn_snap(ctx: &Ctx, input: TurnInput<'_>) -> Result<FixTurnSnap, Failure> {
        let TurnInput {
            state_dir,
            key,
            kept,
            held_claim,
            holder_waiting,
            silent,
            held_since,
        } = input;
        let worker = Record::worker_of_pr(ctx.conn, key)?;
        let turn_worker = worker.as_ref().map(|w| {
            if w.kind == Kind::Fix {
                TurnWorker::Fix
            } else {
                TurnWorker::Other(w.id.to_string())
            }
        });
        let started = Self::started(ctx, &kept.job)?;
        Ok(FixTurnSnap {
            key: key.to_string(),
            job: kept.job.clone(),
            auto_fix: Wait::on(ctx.conn, state_dir, key)?,
            logs: TurnLogs {
                off: keep::Keep::on(ctx.conn)
                    .note_get(crate::rules::act::SKIPPED_LOG, &kept.job)?
                    .is_some(),
                blocked: keep::Keep::on(ctx.conn)
                    .note_get(BLOCKED_LOG, &kept.job)?
                    .is_some(),
            },
            worker: turn_worker,
            claimed_by: Claim::held(ctx.conn, key)?,
            held_claim,
            holder_waiting,
            silent,
            started,
            hands_over: ctx.reg.hands_over(),
            taken_at: FixOwner::taken(ctx.conn, key)?,
            held_since,
        })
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
        match told {
            Ok(true) => Press::unhold(ctx.conn, key, &open.ids()).or_log("held comment note"),
            Ok(false) => {}
            Err(why) => {
                log::action(&format!("{key}: {} was not told: {why}", session.id));
                return;
            }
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

    fn off_once(ctx: &mut Ctx, key: &str, job: &str) -> Result<(), Failure> {
        let line = format!("{key}: Auto-fix is off for this PR: the open work waits for you");
        if keep::Keep::on(ctx.conn).note_get(SKIPPED, job)?.is_none() {
            Shell {
                reg: ctx.reg,
                now: ctx.now,
            }
            .apply_changes(
                ctx.conn,
                &[prw_store::decision::Change::NoteText {
                    kind: SKIPPED,
                    key: job.to_string(),
                    value: "1".into(),
                }],
            )
            .map_err(ShellError::into_failure)?;
            log::action(&line);
        }
        Ok(())
    }

    fn started(ctx: &Ctx, job: &str) -> Result<u32, Failure> {
        Ok(keep::Keep::on(ctx.conn)
            .note_get(STARTED, job)?
            .and_then(|count| count.parse().ok())
            .unwrap_or(0))
    }

    fn start_or_ask(
        ctx: &mut Ctx,
        fixes: Fixes,
        key: &str,
        kept: &Kept,
        picture: &Picture,
        open: &Open,
    ) -> Result<(), Failure> {
        let restarted = Record::last_of_pr(ctx.conn, key, Kind::Fix)?
            .is_some_and(|session| session.state == "ended" && session.restarted);
        let started = Self::started(ctx, &kept.job)?;
        let next_count = match ActRule::decide_start_or_ask(started, restarted, ENDED_FIXES) {
            StartOrAskDecision::MoveYourCall(because) => {
                log::action(&format!("{key}: {because}"));
                YourCall {
                    key,
                    job: &kept.job,
                    word: Pr::YourCall.id(),
                    because: &because,
                    moves: true,
                }
                .send(ctx, fixes.git, fixes.host)?;
                return Ok(());
            }
            StartOrAskDecision::Start { next_count } => next_count,
        };
        match Self::start(ctx, fixes, key, picture, open) {
            Ok(said) => {
                let decision = ActRule::decide_started_ok(&kept.job, next_count);
                Shell {
                    reg: ctx.reg,
                    now: ctx.now,
                }
                .apply_changes(ctx.conn, &decision.changes)
                .map_err(ShellError::into_failure)?;
                log::action(&format!("{key}: {said}"));
            }
            Err(why) => Self::failed_start(ctx, fixes, key, &kept.job, &why)?,
        }
        Ok(())
    }

    fn failed_start(
        ctx: &mut Ctx,
        fixes: Fixes,
        key: &str,
        job: &str,
        why: &Error,
    ) -> Result<(), Failure> {
        if let Some(held) = why.gate_hold() {
            if let Some(pr) = PullRequest::read(ctx, key)? {
                pr.hold_for_gate(ctx, Pr::Fixing, held.limit, held.until)?;
            }
            log::action(&format!(
                "{key}: {}",
                PrGate::row_words(held.until, ctx.now)
            ));
            return Ok(());
        }
        let said = format!("the fix session did not start: {why}");
        log::action(&format!("{key}: {said}"));
        if why.whole_mac() {
            return FixOwner::set_mac_fault(ctx.conn, key, ctx.now, &said);
        }
        FixOwner::unsay_mac_fault(ctx.conn, key)?;
        let failed: u32 = keep::Keep::on(ctx.conn)
            .note_get(FAILED_LOG, job)?
            .and_then(|count| count.parse().ok())
            .unwrap_or(0);
        let decision = ActRule::decide_failed_start(job, failed, &why.to_string());
        if let Some(because) = decision.actions.first() {
            log::action(&format!("{key}: {because}"));
            YourCall {
                key,
                job,
                word: Pr::YourCall.id(),
                because,
                moves: true,
            }
            .send(ctx, fixes.git, fixes.host)?;
        }
        Shell {
            reg: ctx.reg,
            now: ctx.now,
        }
        .apply_changes(ctx.conn, &decision.changes)
        .map_err(ShellError::into_failure)?;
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
        let snap = Self::nothing_to_fix_snap(ctx, key, kept, picture, held)?;
        let (decision, outcome) = ActRule::decide_nothing_to_fix(&snap);
        Shell {
            reg: ctx.reg,
            now: ctx.now,
        }
        .apply_changes(ctx.conn, &decision.changes)
        .map_err(ShellError::into_failure)?;
        match outcome {
            NothingToFixOutcome::Stay => Ok(false),
            NothingToFixOutcome::ClaimBlocked(line) => {
                if !snap.blocked_logged {
                    log::action(&line);
                }
                Ok(false)
            }
            NothingToFixOutcome::DoneNothingToFix => {
                PullRequest::done(ctx, key, "nothing_to_fix", &kept.job)?;
                log::action(&format!("{key}: nothing to fix, {} ended", kept.job));
                Ok(false)
            }
            NothingToFixOutcome::MoveYourCall(because) => {
                log::action(&format!("{key}: {because}"));
                YourCall {
                    key,
                    job: &kept.job,
                    word: Pr::YourCall.id(),
                    because,
                    moves: true,
                }
                .send(ctx, fixes.git, fixes.host)?;
                Ok(false)
            }
            NothingToFixOutcome::Voided(voided) => Ok(voided),
        }
    }

    fn nothing_to_fix_snap(
        ctx: &Ctx,
        key: &str,
        kept: &Kept,
        picture: &Picture,
        held: bool,
    ) -> Result<NothingToFixSnap, Failure> {
        let working = prw_sessions::record::Record::of_pr(ctx.conn, key)?
            .is_some_and(|session| session.state != "idle");
        let rows = prw_pr::items::ItemRow::list(ctx, key)?;
        let lives = FixSession(key).lives(ctx)?;
        let unstaged = lives && rows.iter().any(|row| row.state == "fixed_locally");
        let has_call = rows
            .iter()
            .any(|row| row.kind == "finding" && row.state == "your_call")
            || picture.threads.iter().any(|thread| {
                keep::Keep::on(ctx.conn)
                    .note_get(SAID, &format!("{key}/{}", thread.id))
                    .ok()
                    .flatten()
                    .is_some_and(|word| word.starts_with("your call"))
            });
        let has_due_reply = keep::Replies::on(ctx.conn).of(key)?.iter().any(|one| {
            matches!(
                one.state,
                keep::Say::Due | keep::Say::Sending | keep::Say::Unsure
            )
        });
        let mut unanswered_non_call_threads = Vec::new();
        for thread in Open::unanswered(&picture.threads) {
            if PrItem::of(key, &thread.id)
                .said(ctx.conn)?
                .is_some_and(|word| !word.starts_with("your call"))
            {
                unanswered_non_call_threads.push(thread.id);
            }
        }
        let mut written_replies = Vec::new();
        for reply in keep::Replies::on(ctx.conn).written(key)? {
            let version = door::Kept::read(
                ctx.conn,
                keep::Say::TABLE,
                &keep::Say::reply_key(key, reply.id),
            )?
            .map_or(0, |kept_row| kept_row.version);
            written_replies.push(VoidReplySnap {
                id: reply.id,
                version,
            });
        }
        let fixed_locally_items = rows
            .into_iter()
            .filter(|row| row.state == "fixed_locally")
            .map(|row| VoidItemSnap {
                id: row.item,
                version: row.version,
            })
            .collect();
        Ok(NothingToFixSnap {
            key: key.to_string(),
            job: kept.job.clone(),
            local: LocalWork {
                working,
                unstaged,
                staged_fixes: picture.staged.fixes,
            },
            claimed_by: Claim::held(ctx.conn, key)?,
            blocked_logged: keep::Keep::on(ctx.conn)
                .note_get(BLOCKED_LOG, &kept.job)?
                .is_some(),
            needs_fix: picture.needs_fix(),
            has_call,
            void_snap: VoidSnap {
                key: key.to_string(),
                job: kept.job.clone(),
                guards: VoidGuards {
                    held,
                    fix_session_lives: lives,
                },
                has_staged: keep::Keep::on(ctx.conn).staged(key)?.is_some(),
                has_due_reply,
                unanswered_non_call_threads,
                written_replies,
                fixed_locally_items,
            },
        })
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
        Self::start_as_in(lane, fixes, key, picture, open, false)
    }

    pub fn start_as_in(
        lane: &impl CtxLane,
        fixes: Fixes,
        key: &str,
        picture: &Picture,
        open: &Open,
        by_hand: bool,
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
        let launcher = Launcher::of(
            fixes.state_dir,
            fixes.sessions,
            fixes.programs,
            fixes.claude,
            fixes.notifier,
        );
        let launcher = if by_hand {
            launcher.by_hand()
        } else {
            launcher
        };
        let started = launcher.start(&job)?;
        let (own, heard, ids) = (key.to_string(), open.heard(), open.ids());
        lane.write(move |ctx| {
            FixOwner::unsay_mac_fault(ctx.conn, &own)?;
            let said = match started {
                Started::Started(id) => {
                    Tell::of(id.as_str(), &own).heard(ctx.conn, &heard, ctx.now)?;
                    Press::unhold(ctx.conn, &own, &ids)?;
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
        let keys: Vec<String> = door::KeyState::list(ctx.conn, ctx.reg, Some(PR))?
            .into_iter()
            .filter(|kept| Pr::parse(&kept.state) == Some(Pr::Merged))
            .map(|kept| kept.key)
            .collect();
        PullRequest::each(ctx, &keys, |ctx, key| {
            Self::tell_merged(ctx, state_dir, sessions, key)
        })
    }

    fn tell_merged(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        sessions: &dyn Sessions,
        key: &str,
    ) -> Result<(), Failure> {
        let picture = ctx.picture(key)?;
        let open = Open {
            items: Vec::new(),
            threads: picture.threads.clone(),
        };
        if open.is_empty() {
            return Ok(());
        }
        let Some(session) = Tell::holder(ctx.conn, key).map_err(Owner::unread)? else {
            return Ok(());
        };
        let text = Open::merged(key, &picture);
        Sender::new(state_dir, sessions)
            .once(ctx.conn, ctx.now, &session, key, &open.heard(), &text)
            .map(drop)
            .map_err(usage)
    }

    fn network(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        sessions: &dyn Sessions,
    ) -> Result<(), Failure> {
        let notes: BTreeMap<String, String> = keep::Keep::on(ctx.conn)
            .notes(NET_FAILED)?
            .into_iter()
            .collect();
        let names: Vec<String> = notes.keys().cloned().collect();
        PullRequest::each(ctx, &names, |ctx, name| {
            Self::tell_network(ctx, state_dir, sessions, name, &notes[name])
        })
    }

    fn tell_network(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        sessions: &dyn Sessions,
        name: &str,
        error: &str,
    ) -> Result<(), Failure> {
        let (key, step) = name.rsplit_once('/').unwrap_or((name, ""));
        let seen = keep::Keep::on(ctx.conn).picture_at(PR, key)?;
        if !ActRule::network_note_due(seen, ctx.now) {
            return Ok(());
        }
        if let Listener::Hears(session) = Tell::listener(ctx.conn, key).map_err(Owner::unread)? {
            let text = format!("PR Watch: GitHub answers again. Finish the {step} of {key}, it failed with: {error}");
            let sent = Sender::new(state_dir, sessions)
                .send(&session, &text)
                .map_err(|why| usage(format!("{} was not told: {why}", session.id)))?;
            if let Sent::NotNow(_) = sent {
                return Ok(());
            }
        }
        keep::Keep::on(ctx.conn).note_del(NET_FAILED, name)
    }
}

#[cfg(test)]
#[path = "tests/act.rs"]
mod tests;
