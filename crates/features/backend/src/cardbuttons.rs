use std::sync::Arc;

use prw_action::action::{Button, FixButton, ReviewButton, Tell};
use prw_cards::reviewqueue::{Moved, ReviewQueue};
use prw_core::config::Settings;
use prw_core::log::{self, Logs};
use prw_fix::press::Press as FixPress;
use prw_merge::checks::{CheckSession, Checks};
use prw_merge::merge::Merge;
use prw_pr::engine::Ctx;
use prw_pr::lane::{CtxLane, DirectCtx};
use prw_rebase::conflict::ConflictJob;
use prw_rebase::now::Pressed;
use prw_reviews::{Close, Found, Press as ReviewPress};
use prw_sessions::end::End;
use prw_settings::switches::Switch;
use prw_store::caller::Caller;
use prw_store::registry::Registry;
use prw_types::failure::{usage, Failure};
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::cards::CardRoutes;
use crate::parts::BackendParts;
use crate::presslane::PressLane;
use crate::prhold::{LiveStarters, PrHold};
use crate::reviewerspress::ReviewersPress;
use crate::runtime::AppRuntime;

pub struct CardButtons;

pub(crate) struct Pressing<'a> {
    pub(crate) state_dir: &'a StateDir,
    pub(crate) parts: &'a dyn BackendParts,
    pub(crate) reg: &'a Arc<Registry>,
}

enum Save {
    MergeAgain(PrKey),
    AutoFix { pr: PrKey, on: bool },
    AutoPush { pr: PrKey, on: bool },
    QuietMove(PrKey),
}

enum Call<'a> {
    Reviewers {
        pr: PrKey,
        add: Vec<&'a str>,
        remove: Vec<&'a str>,
    },
    Stop(PrKey),
    Rerun {
        pr: PrKey,
        check: &'a str,
    },
    Send {
        pr: PrKey,
        ids: Vec<&'a str>,
    },
    Ready(PrKey),
    Rebase {
        keys: Vec<&'a str>,
        ask: bool,
    },
    Conflict(PrKey),
    CheckAgain(PrKey),
    Resume(PrKey),
    Tell {
        pr: PrKey,
        how: Tell<'a>,
    },
    Push(PrKey),
}

enum Split<'a> {
    Save(Save),
    Call(Call<'a>),
    Whole(Button<'a>),
}

impl Save {
    fn button(&self) -> Button<'static> {
        match self {
            Save::MergeAgain(pr) => Button::MergeAgain(pr.clone()),
            Save::AutoFix { pr, on } => Button::Fix(FixButton::AutoFix {
                pr: pr.clone(),
                on: *on,
            }),
            Save::AutoPush { pr, on } => Button::Fix(FixButton::AutoPush {
                pr: pr.clone(),
                on: *on,
            }),
            Save::QuietMove(pr) => Button::Review(ReviewButton::QuietMove(pr.clone())),
        }
    }
}

impl<'a> Split<'a> {
    fn of(button: Button<'a>) -> Split<'a> {
        match button {
            Button::MergeAgain(pr) => Split::Save(Save::MergeAgain(pr)),
            Button::Fix(FixButton::AutoFix { pr, on }) => Split::Save(Save::AutoFix { pr, on }),
            Button::Fix(FixButton::AutoPush { pr, on }) => Split::Save(Save::AutoPush { pr, on }),
            Button::Review(ReviewButton::QuietMove(pr)) => Split::Save(Save::QuietMove(pr)),
            Button::PrReviewers { pr, add, remove } => {
                Split::Call(Call::Reviewers { pr, add, remove })
            }
            Button::PrStop(pr) => Split::Call(Call::Stop(pr)),
            Button::CheckRerun { pr, check } => Split::Call(Call::Rerun { pr, check }),
            Button::Fix(FixButton::Send { pr, ids }) => Split::Call(Call::Send { pr, ids }),
            Button::Fix(FixButton::MarkReady(pr)) => Split::Call(Call::Ready(pr)),
            Button::RebaseNow { keys, ask } => Split::Call(Call::Rebase { keys, ask }),
            Button::ConflictSolve(pr) => Split::Call(Call::Conflict(pr)),
            Button::CheckAgain(pr) => Split::Call(Call::CheckAgain(pr)),
            Button::PrResume(pr) => Split::Call(Call::Resume(pr)),
            Button::Fix(FixButton::Tell { pr, how }) => Split::Call(Call::Tell { pr, how }),
            Button::Fix(FixButton::Push(pr)) => Split::Call(Call::Push(pr)),
            button @ (Button::Loop(_)
            | Button::Quit
            | Button::RevealLog(_)
            | Button::RevealLogs
            | Button::SupportBundle
            | Button::TakeWatcher
            | Button::PauseNoteSeen
            | Button::ProviderNoteSeen
            | Button::MigrationPlusDismiss
            | Button::EndRogue(_)
            | Button::SessionEnd(_)
            | Button::Review(
                ReviewButton::Now { .. }
                | ReviewButton::AutoReview { .. }
                | ReviewButton::MarkFinding { .. }
                | ReviewButton::Stop(_)
                | ReviewButton::Close(_)
                | ReviewButton::Pause(_)
                | ReviewButton::Resume { .. }
                | ReviewButton::Busy { .. }
                | ReviewButton::Order { .. }
                | ReviewButton::Move { .. }
                | ReviewButton::AtOnce { .. },
            )
            | Button::Settings(_)) => Split::Whole(button),
        }
    }
}

impl CardButtons {
    pub fn run(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        button: Button,
    ) -> Option<(bool, Value)> {
        match Split::of(button) {
            Split::Whole(Button::Review(button)) => {
                Some(Self::review(ctx, state_dir, parts, button))
            }
            Split::Whole(_) => None,
            split => {
                let reg = Arc::new(ctx.reg.clone());
                let pressing = Pressing {
                    state_dir,
                    parts,
                    reg: &reg,
                };
                Self::split_in(&DirectCtx::on(ctx), &pressing, split)
                    .unwrap_or_else(|why| Some((false, json!({"ok": false, "message": why.line}))))
            }
        }
    }

    pub(crate) fn run_in(
        lane: &impl CtxLane,
        pressing: &Pressing,
        button: Button,
    ) -> Result<Option<(bool, Value)>, Failure> {
        match Split::of(button) {
            Split::Whole(_) => Ok(None),
            split => Self::split_in(lane, pressing, split),
        }
    }

    fn split_in(
        lane: &impl CtxLane,
        pressing: &Pressing,
        split: Split,
    ) -> Result<Option<(bool, Value)>, Failure> {
        match split {
            Split::Save(save) => Self::saves(lane, pressing.state_dir, save).map(Some),
            Split::Call(call) => Ok(Some(Self::called(lane, pressing, call))),
            Split::Whole(_) => Ok(None),
        }
    }

    fn switch_line(button: &Button) -> Option<String> {
        let (id, pr, on) = button.switch()?;
        let name = Switch::find(id)?.name;
        let way = Button::on_word(on);
        Some(format!("card switch: {name} {way} for {pr}"))
    }

    pub(crate) fn flight_key(button: &Button) -> Option<String> {
        let key = match button {
            Button::RebaseNow { keys, ask: false } => {
                return keys.first().map(|key| (*key).to_string());
            }
            Button::ConflictSolve(pr)
            | Button::CheckRerun { pr, .. }
            | Button::CheckAgain(pr)
            | Button::MergeAgain(pr)
            | Button::PrStop(pr)
            | Button::PrResume(pr)
            | Button::PrReviewers { pr, .. } => pr.to_string(),
            Button::Fix(button) => match button {
                FixButton::Send { pr, .. }
                | FixButton::AutoFix { pr, .. }
                | FixButton::AutoPush { pr, .. }
                | FixButton::Tell { pr, .. }
                | FixButton::Push(pr)
                | FixButton::MarkReady(pr) => pr.to_string(),
            },
            Button::Review(button) => match button {
                ReviewButton::Now { pr, .. }
                | ReviewButton::AutoReview { pr, .. }
                | ReviewButton::QuietMove(pr)
                | ReviewButton::MarkFinding { pr, .. }
                | ReviewButton::Stop(pr)
                | ReviewButton::Close(pr)
                | ReviewButton::Pause(pr)
                | ReviewButton::Resume { pr, .. }
                | ReviewButton::Busy { pr, .. } => pr.to_string(),
                ReviewButton::Order { .. } | ReviewButton::Move { .. } => {
                    "review-order".to_string()
                }
                ReviewButton::AtOnce { .. } => "review-at-once".to_string(),
            },
            Button::Loop(_)
            | Button::Quit
            | Button::RebaseNow { ask: true, .. }
            | Button::RevealLog(_)
            | Button::RevealLogs
            | Button::SupportBundle
            | Button::TakeWatcher
            | Button::PauseNoteSeen
            | Button::ProviderNoteSeen
            | Button::MigrationPlusDismiss
            | Button::EndRogue(_)
            | Button::SessionEnd(_)
            | Button::Settings(_) => return None,
        };
        Some(key)
    }

    pub(crate) fn held(
        runtime: &AppRuntime,
        request: &Value,
    ) -> Result<Option<(bool, Value)>, Failure> {
        let parsed = Button::parse(request);
        let key = parsed.as_ref().and_then(Self::flight_key);
        let entered = key
            .as_deref()
            .map(|key| runtime.inflight.try_enter(key).ok_or(key));
        let _guard = match entered {
            Some(Ok(guard)) => Some(guard),
            Some(Err(key)) => {
                Logs::new(&runtime.state_dir).line(
                    log::ACTIONS,
                    &format!("{key}: press refused, already running"),
                );
                return Ok(Some((
                    false,
                    json!({"ok": false, "message": format!("{key}: already running")}),
                )));
            }
            None => None,
        };
        let lane = PressLane::on(runtime);
        let pressing = Pressing {
            state_dir: &runtime.state_dir,
            parts: &*runtime.parts,
            reg: &runtime.registry,
        };
        match parsed.map(Split::of) {
            Some(Split::Whole(_)) | None => Self::whole(&lane, request),
            Some(split) => Self::split_in(&lane, &pressing, split),
        }
    }

    fn whole(lane: &PressLane, request: &Value) -> Result<Option<(bool, Value)>, Failure> {
        let runtime = lane.runtime;
        let state_dir = runtime.state_dir.clone();
        let registry = Arc::clone(&runtime.registry);
        let parts = Arc::clone(&runtime.parts);
        let body = request.clone();
        runtime
            .write_blocking(move |conn| {
                Button::parse(&body).and_then(|button| {
                    let mut ctx = Ctx::new(conn, &registry, &state_dir, &Settings::of(&state_dir));
                    Self::run(&mut ctx, &state_dir, &*parts, button)
                })
            })
            .map_err(usage)
    }

    fn saves(
        lane: &impl CtxLane,
        state_dir: &StateDir,
        save: Save,
    ) -> Result<(bool, Value), Failure> {
        let state_dir = state_dir.clone();
        lane.write(move |ctx| {
            let button = save.button();
            let line = Self::switch_line(&button).filter(|_| FixPress::flips(ctx.conn, &button));
            Self::saved(ctx, &state_dir, line, save)
        })
    }

    fn saved(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        line: Option<String>,
        save: Save,
    ) -> (bool, Value) {
        let said = |(ok, message): (bool, String)| (ok, json!({"ok": ok, "message": message}));
        let (ok, body) = match save {
            Save::MergeAgain(pr) => said(Merge::again(ctx, &pr.to_string())),
            Save::AutoFix { pr, on } => said(FixPress::switch(ctx, state_dir, &pr, on)),
            Save::AutoPush { pr, on } => said(FixPress::push_switch(ctx, state_dir, &pr, on)),
            Save::QuietMove(pr) => Self::review_body(&ReviewPress::quiet(ctx, state_dir, &pr)),
        };
        if let Some(line) = line.filter(|_| ok) {
            let by = Caller::of(ctx.conn).by();
            Logs::new(state_dir).line(log::SETTINGS, &format!("{line} ({by})"));
        }
        (ok, body)
    }

    fn called(lane: &impl CtxLane, pressing: &Pressing, call: Call) -> (bool, Value) {
        let Pressing {
            state_dir, parts, ..
        } = *pressing;
        let board = parts.board();
        let jira = board.signed_in().then_some(board);
        let (ok, message) = match call {
            Call::Rebase { keys, ask } => {
                return Pressed::press_in(lane, parts.rebases(state_dir, jira), &keys, ask)
            }
            Call::Reviewers { pr, add, remove } => {
                Self::reviewers_split(lane, pressing, &pr, &add, &remove)
            }
            Call::Stop(pr) => {
                let end = End::of(state_dir, parts.sessions(), parts.programs());
                PrHold::stop_in(lane, &pr, &end)
            }
            Call::Rerun { pr, check } => Self::rerun_split(lane, parts, &pr, check),
            Call::Send { pr, ids } => Self::send_split(lane, pressing, &pr, &ids),
            Call::Ready(pr) => Self::ready_split(lane, pressing, &pr),
            Call::Conflict(pr) => ConflictJob::press_in(lane, parts.rebases(state_dir, jira), &pr),
            Call::CheckAgain(pr) => CheckSession {
                key: &pr.to_string(),
            }
            .again_in(lane, &parts.checks()),
            Call::Resume(pr) => {
                let starters = LiveStarters {
                    lane,
                    state_dir,
                    parts,
                    reg: pressing.reg,
                };
                PrHold::resume_in(&starters, &pr)
            }
            Call::Tell { pr, how } => {
                FixPress::tell_row_in(lane, state_dir, parts.fixes(state_dir, jira), &pr, how)
            }
            Call::Push(pr) => FixPress::push_in(lane, state_dir, parts.fixes(state_dir, jira), &pr),
        };
        (ok, json!({"ok": ok, "message": message}))
    }

    fn broke(why: impl std::fmt::Display) -> (bool, String) {
        (false, why.to_string())
    }

    fn reviewers_split(
        lane: &impl CtxLane,
        pressing: &Pressing,
        pr: &PrKey,
        add: &[&str],
        remove: &[&str],
    ) -> (bool, String) {
        let parts = pressing.parts;
        let (reads, writes) = match (parts.host_or(), parts.host_or()) {
            (Ok(reads), Ok(writes)) => (reads, writes),
            (Err(why), _) | (_, Err(why)) => return Self::broke(why),
        };
        let settings = Settings::of(pressing.state_dir);
        let press = ReviewersPress {
            settings: &settings,
            account: parts.host(),
            reads,
            writes,
        };
        let planned = match lane.read(|ctx| press.plan(ctx, pr, add, remove)) {
            Ok(Ok(planned)) => planned,
            Ok(Err(said)) => return said,
            Err(why) => return Self::broke(why),
        };
        let applied = press.apply(pr, &planned);
        let kept = lane.write(move |ctx| ReviewersPress::keep(ctx, &planned, applied));
        kept.unwrap_or_else(Self::broke)
    }

    fn rerun_split(
        lane: &impl CtxLane,
        parts: &dyn BackendParts,
        pr: &PrKey,
        check: &str,
    ) -> (bool, String) {
        let checks = match Checks::hosted(pr, check, parts.host(), parts.host_or()) {
            Ok(checks) => checks,
            Err(said) => return said,
        };
        let plan = match lane.read(|ctx| Checks::rerun_plan(ctx, pr, check)) {
            Ok(Ok(plan)) => plan,
            Ok(Err(said)) => return said,
            Err(why) => return Self::broke(why),
        };
        let outcome = checks.rerun_call(&plan);
        let kept = lane.write(move |ctx| Checks::rerun_keep(ctx, &plan, outcome));
        kept.unwrap_or_else(Self::broke)
    }

    fn ready_split(lane: &impl CtxLane, pressing: &Pressing, pr: &PrKey) -> (bool, String) {
        let Pressing {
            state_dir: dir,
            parts,
            ..
        } = *pressing;
        let plan = match lane.read(|ctx| FixPress::ready_plan(ctx, dir, pr)) {
            Ok(Ok(plan)) => plan,
            Ok(Err(said)) => return said,
            Err(why) => return Self::broke(why),
        };
        let board = parts.board();
        let fixes = match parts.fixes(dir, board.signed_in().then_some(board)) {
            Ok(fixes) => fixes,
            Err(why) => return Self::broke(format!("{}: {why}", pr.shown())),
        };
        let wrote = FixPress::ready_call(&fixes, &plan);
        let kept = lane.write(move |ctx| FixPress::ready_keep(ctx, &plan, wrote));
        kept.unwrap_or_else(Self::broke)
    }

    fn send_split(
        lane: &impl CtxLane,
        pressing: &Pressing,
        pr: &PrKey,
        ids: &[&str],
    ) -> (bool, String) {
        let dir = pressing.state_dir;
        let plan = match lane.read(|ctx| FixPress::send_plan(ctx, dir, pr, ids)) {
            Ok(Ok(plan)) => plan,
            Ok(Err(said)) => return said,
            Err(why) => return Self::broke(why),
        };
        let dispatched = FixPress::send_call(dir, pressing.parts.sessions(), &plan);
        let kept = lane.write(move |ctx| FixPress::send_keep(ctx, &plan, dispatched));
        kept.unwrap_or_else(Self::broke)
    }

    fn moved(
        ctx: &Ctx,
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        key: &str,
        dir: &str,
    ) -> Option<Moved> {
        let state = CardRoutes::read_state_parts(
            state_dir,
            &*ctx.conn,
            ctx.reg,
            parts,
            None,
            None,
            &|_| {},
        )
        .ok()?;
        ReviewQueue::moved(&state, ctx.now, cfg!(feature = "plus"), key, dir)
    }

    fn review(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        button: ReviewButton,
    ) -> (bool, Value) {
        let mut press = ReviewPress::of(
            state_dir,
            parts.sessions(),
            parts.programs(),
            parts.claude(),
            parts.notifier(),
        )
        .with_account(parts.host());
        if let (Some(reads), Some(writes), Some(branches)) =
            (parts.host(), parts.host(), parts.host())
        {
            press = press.with_github(reads, writes, branches, parts.git());
        }
        let said = match button {
            ReviewButton::Now { pr, auto } => press.now_with(ctx, &pr, auto),
            ReviewButton::AutoReview { pr, on } => press.auto(ctx, &pr, on),
            ReviewButton::QuietMove(pr) => ReviewPress::quiet(ctx, state_dir, &pr),
            ReviewButton::MarkFinding { pr, id, mark, why } => {
                let close = Close::of(state_dir, parts.sessions(), parts.programs());
                Found::mark(ctx, state_dir, &close, &pr, id, mark, why)
            }
            ReviewButton::Stop(pr) => press.stop(ctx, &pr),
            ReviewButton::Close(pr) => press.close(ctx, &pr),
            ReviewButton::Pause(pr) => press.pause(ctx, &pr),
            ReviewButton::Resume { pr, force } => press.resume(ctx, &pr, force),
            ReviewButton::Busy { pr, how, always } => press.busy(ctx, &pr, how, always),
            ReviewButton::Order { keys, reset, moved } => press.order(ctx, &keys, reset, moved),
            ReviewButton::Move { key, dir } => {
                let Some(moved) = Self::moved(ctx, state_dir, parts, key, dir) else {
                    let message = "That card cannot move that way now.";
                    return (false, json!({"ok": false, "message": message}));
                };
                let keys: Vec<&str> = moved.order.iter().map(String::as_str).collect();
                press.order(ctx, &keys, false, moved.first.as_deref())
            }
            ReviewButton::AtOnce { queue, n, ack } => press.at_once(ctx, queue, n, ack),
        };
        Self::review_body(&said)
    }

    fn review_body(said: &prw_reviews::Said) -> (bool, Value) {
        let mut body = json!({"ok": said.ok, "message": said.message});
        for (name, value) in said.extra.as_object().into_iter().flatten() {
            body[name] = value.clone();
        }
        (said.ok, body)
    }
}
