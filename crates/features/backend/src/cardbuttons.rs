use prw_action::action::{Button, FixButton, ReviewButton};
use prw_cards::reviewqueue::{Moved, ReviewQueue};
use prw_core::config::Settings;
use prw_core::log::{self, Logs};
use prw_fix::press::Press as FixPress;
use prw_merge::checks::{CheckSession, Checks};
use prw_merge::merge::Merge;
use prw_pr::engine::Ctx;
use prw_reviews::{Close, Found, Press as ReviewPress};
use prw_settings::switches::Switch;
use prw_store::caller::Caller;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::cards::CardRoutes;
use crate::error::Write;
use crate::parts::BackendParts;
use crate::presslane::PressLane;
use crate::reviewerspress::ReviewersPress;
use crate::runtime::AppRuntime;

pub struct CardButtons;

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
}

enum Split<'a> {
    Save(Save),
    Call(Call<'a>),
    Whole,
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
            Button::Loop(_)
            | Button::Quit
            | Button::RevealLog(_)
            | Button::RevealLogs
            | Button::SupportBundle
            | Button::RebaseNow { .. }
            | Button::ConflictSolve(_)
            | Button::CheckAgain(_)
            | Button::TakeWatcher
            | Button::PauseNoteSeen
            | Button::ProviderNoteSeen
            | Button::MigrationPlusDismiss
            | Button::EndRogue(_)
            | Button::SessionEnd(_)
            | Button::PrResume(_)
            | Button::Fix(FixButton::Tell { .. } | FixButton::Push(_))
            | Button::Review(
                ReviewButton::Now(_)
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
            | Button::Settings(_) => Split::Whole,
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
        let line = Self::switch_line(&button).filter(|_| FixPress::flips(ctx.conn, &button));
        let (ok, body) = Self::press(ctx, state_dir, parts, button)?;
        Self::switched(state_dir, ctx, line, ok);
        Some((ok, body))
    }

    fn switch_line(button: &Button) -> Option<String> {
        let (id, pr, on) = button.switch()?;
        let name = Switch::find(id)?.name;
        let way = Button::on_word(on);
        Some(format!("card switch: {name} {way} for {pr}"))
    }

    fn press(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        button: Button,
    ) -> Option<(bool, Value)> {
        let said = |(ok, message): (bool, String)| (ok, json!({"ok": ok, "message": message}));
        match button {
            Button::RebaseNow { keys, ask } => {
                let board = parts.board();
                let rebases = parts.rebases(state_dir, board.signed_in().then_some(board));
                Some(prw_rebase::now::Pressed::press(ctx, rebases, &keys, ask))
            }
            Button::ConflictSolve(pr) => {
                let board = parts.board();
                let rebases = parts.rebases(state_dir, board.signed_in().then_some(board));
                Some(said(prw_rebase::conflict::ConflictJob::press(
                    ctx, rebases, &pr,
                )))
            }
            Button::CheckRerun { pr, check } => Some(said(Checks::press(
                ctx,
                &pr,
                check,
                parts.host(),
                parts.host_or(),
            ))),
            Button::CheckAgain(pr) => Some(said(
                CheckSession {
                    key: &pr.to_string(),
                }
                .again(ctx, &parts.checks()),
            )),
            Button::MergeAgain(pr) => Some(said(Merge::again(ctx, &pr.to_string()))),
            Button::PrStop(pr) => Some(said(crate::prhold::PrHold::stop(
                ctx, state_dir, parts, &pr,
            ))),
            Button::PrResume(pr) => Some(said(crate::prhold::PrHold::resume(
                ctx, state_dir, parts, &pr,
            ))),
            Button::PrReviewers { pr, add, remove } => Some(said(Self::reviewers(
                ctx, state_dir, parts, &pr, &add, &remove,
            ))),
            Button::Fix(button) => Some(said(Self::fix(ctx, state_dir, parts, button))),
            Button::Review(button) => Some(Self::review(ctx, state_dir, parts, button)),
            Button::Loop(_)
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
            | Button::Settings(_) => None,
        }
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
                ReviewButton::Now(pr)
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
    ) -> Result<Option<(bool, Value)>, Write> {
        let parsed = Button::parse(request);
        let key = parsed.as_ref().and_then(Self::flight_key);
        let _guard = match key.as_deref() {
            Some(key) => match runtime.inflight.try_enter(key) {
                Some(guard) => Some(guard),
                None => {
                    return Ok(Some((
                        false,
                        json!({"ok": false, "message": format!("{key}: already running")}),
                    )));
                }
            },
            None => None,
        };
        let lane = PressLane::on(runtime);
        match parsed.map(Split::of) {
            Some(Split::Save(_)) => Self::saves(&lane, request),
            Some(Split::Call(call)) => Ok(Some(Self::called(&lane, call))),
            Some(Split::Whole) | None => Self::whole(&lane, request),
        }
    }

    fn whole(lane: &PressLane, request: &Value) -> Result<Option<(bool, Value)>, Write> {
        let runtime = lane.runtime;
        let state_dir = runtime.state_dir.clone();
        let registry = std::sync::Arc::clone(&runtime.registry);
        let parts = std::sync::Arc::clone(&runtime.parts);
        let body = request.clone();
        runtime.write_blocking(move |conn| {
            Button::parse(&body).and_then(|button| {
                let mut ctx = Ctx::new(conn, &registry, &state_dir, &Settings::of(&state_dir));
                Self::run(&mut ctx, &state_dir, &*parts, button)
            })
        })
    }

    fn saves(lane: &PressLane, request: &Value) -> Result<Option<(bool, Value)>, Write> {
        let state_dir = lane.runtime.state_dir.clone();
        let body = request.clone();
        lane.write(move |ctx| {
            let button = Button::parse(&body)?;
            let line = Self::switch_line(&button).filter(|_| FixPress::flips(ctx.conn, &button));
            match Split::of(button) {
                Split::Save(save) => Some(Self::saved(ctx, &state_dir, line, save)),
                Split::Call(_) | Split::Whole => None,
            }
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
        Self::switched(state_dir, ctx, line, ok);
        (ok, body)
    }

    fn switched(state_dir: &StateDir, ctx: &Ctx, line: Option<String>, ok: bool) {
        if let Some(line) = line.filter(|_| ok) {
            let by = Caller::of(ctx.conn).by();
            Logs::new(state_dir).line(log::SETTINGS, &format!("{line} ({by})"));
        }
    }

    fn called(lane: &PressLane, call: Call) -> (bool, Value) {
        let (ok, message) = match call {
            Call::Reviewers { pr, add, remove } => Self::reviewers_split(lane, &pr, &add, &remove),
            Call::Stop(pr) => crate::prhold::PrHold::stop_in(lane, &pr),
            Call::Rerun { pr, check } => Self::rerun_split(lane, &pr, check),
            Call::Send { pr, ids } => Self::send_split(lane, &pr, &ids),
            Call::Ready(pr) => Self::ready_split(lane, &pr),
        };
        (ok, json!({"ok": ok, "message": message}))
    }

    fn broke(why: impl std::fmt::Display) -> (bool, String) {
        (false, why.to_string())
    }

    fn reviewers_split(
        lane: &PressLane,
        pr: &PrKey,
        add: &[&str],
        remove: &[&str],
    ) -> (bool, String) {
        let parts = &*lane.runtime.parts;
        let (reads, writes) = match (parts.host_or(), parts.host_or()) {
            (Ok(reads), Ok(writes)) => (reads, writes),
            (Err(why), _) | (_, Err(why)) => return Self::broke(why),
        };
        let settings = Settings::of(&lane.runtime.state_dir);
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

    fn rerun_split(lane: &PressLane, pr: &PrKey, check: &str) -> (bool, String) {
        let parts = &*lane.runtime.parts;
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

    fn ready_split(lane: &PressLane, pr: &PrKey) -> (bool, String) {
        let runtime = lane.runtime;
        let dir = &runtime.state_dir;
        let plan = match lane.read(|ctx| FixPress::ready_plan(ctx, dir, pr)) {
            Ok(Ok(plan)) => plan,
            Ok(Err(said)) => return said,
            Err(why) => return Self::broke(why),
        };
        let parts = &*runtime.parts;
        let board = parts.board();
        let fixes = match parts.fixes(dir, board.signed_in().then_some(board)) {
            Ok(fixes) => fixes,
            Err(why) => return Self::broke(format!("{}: {why}", pr.shown())),
        };
        let wrote = FixPress::ready_call(&fixes, &plan);
        let kept = lane.write(move |ctx| FixPress::ready_keep(ctx, &plan, wrote));
        kept.unwrap_or_else(Self::broke)
    }

    fn send_split(lane: &PressLane, pr: &PrKey, ids: &[&str]) -> (bool, String) {
        let runtime = lane.runtime;
        let dir = &runtime.state_dir;
        let plan = match lane.read(|ctx| FixPress::send_plan(ctx, dir, pr, ids)) {
            Ok(Ok(plan)) => plan,
            Ok(Err(said)) => return said,
            Err(why) => return Self::broke(why),
        };
        let dispatched = FixPress::send_call(dir, runtime.parts.sessions(), &plan);
        let kept = lane.write(move |ctx| FixPress::send_keep(ctx, &plan, dispatched));
        kept.unwrap_or_else(Self::broke)
    }

    fn reviewers(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        pr: &PrKey,
        add: &[&str],
        remove: &[&str],
    ) -> (bool, String) {
        match (parts.host_or(), parts.host_or()) {
            (Ok(reads), Ok(writes)) => ReviewersPress {
                settings: &Settings::of(state_dir),
                account: parts.host(),
                reads,
                writes,
            }
            .run(ctx, pr, add, remove),
            (Err(why), _) | (_, Err(why)) => (false, why.to_string()),
        }
    }

    fn fix(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        button: FixButton,
    ) -> (bool, String) {
        let board = parts.board();
        let fixes = parts.fixes(state_dir, board.signed_in().then_some(board));
        match button {
            FixButton::Send { pr, ids } => {
                FixPress::send(ctx, state_dir, parts.sessions(), &pr, &ids)
            }
            FixButton::AutoFix { pr, on } => FixPress::switch(ctx, state_dir, &pr, on),
            FixButton::AutoPush { pr, on } => FixPress::push_switch(ctx, state_dir, &pr, on),
            FixButton::Tell { pr, how } => FixPress::tell_row(ctx, state_dir, fixes, &pr, how),
            FixButton::Push(pr) => FixPress::push(ctx, state_dir, fixes, &pr),
            FixButton::MarkReady(pr) => FixPress::mark_ready(ctx, state_dir, fixes, &pr),
        }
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
            ReviewButton::Now(pr) => press.now(ctx, &pr),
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
