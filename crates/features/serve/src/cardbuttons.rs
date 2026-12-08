use prw_action::action::{Button, FixButton, ReviewButton};
use prw_core::config::Settings;
use prw_core::log::{self, Logs};
use prw_fix::press::Press as FixPress;
use prw_merge::checks::{CheckParts, CheckSession, Checks};
use prw_merge::merge::Merge;
use prw_pr::engine::Ctx;
use prw_reviews::{Close, Found, Press as ReviewPress};
use prw_settings::switches::Switch;
use prw_store::caller::Caller;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::app::App;
use crate::parts::ServeParts;
use crate::reviewerspress::ReviewersPress;

pub struct CardButtons;

impl CardButtons {
    pub fn run(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        parts: &dyn ServeParts,
        button: Button,
    ) -> Option<(bool, Value)> {
        let line = Self::switch_line(&button).filter(|_| FixPress::flips(ctx.conn, &button));
        let (ok, body) = Self::press(ctx, state_dir, parts, button)?;
        if let Some(line) = line.filter(|_| ok) {
            let by = Caller::of(ctx.conn).by();
            Logs::new(state_dir).line(log::SETTINGS, &format!("{line} ({by})"));
        }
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
        parts: &dyn ServeParts,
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
                parts.reads(),
                parts.writes_or(),
            ))),
            Button::CheckAgain(pr) => {
                let board = parts.board();
                let check_parts = CheckParts {
                    git: parts.git(),
                    branches: parts.branches(),
                    sessions: parts.sessions(),
                    programs: parts.programs(),
                    claude: parts.claude(),
                    notifier: parts.notifier(),
                    jira: board.signed_in().then_some(board),
                };
                Some(said(
                    CheckSession {
                        key: &pr.to_string(),
                    }
                    .again(ctx, &check_parts),
                ))
            }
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
            | Button::EndRogue(_)
            | Button::SessionEnd(_)
            | Button::Settings(_) => None,
        }
    }

    pub(crate) fn held(app: &App, button: Button) -> Option<(bool, Value)> {
        let shared = &app.shared;
        shared.with_db(|conn| {
            let mut ctx = Ctx::new(
                conn,
                &shared.registry,
                &shared.state_dir,
                &Settings::of(&shared.state_dir),
            );
            Self::run(&mut ctx, &shared.state_dir, &*shared.parts, button)
        })
    }

    fn reviewers(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        parts: &dyn ServeParts,
        pr: &PrKey,
        add: &[&str],
        remove: &[&str],
    ) -> (bool, String) {
        match (parts.reads_or(), parts.writes_or()) {
            (Ok(reads), Ok(writes)) => ReviewersPress {
                settings: &Settings::of(state_dir),
                account: parts.account(),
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
        parts: &dyn ServeParts,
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

    fn review(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        parts: &dyn ServeParts,
        button: ReviewButton,
    ) -> (bool, Value) {
        let mut press = ReviewPress::of(
            state_dir,
            parts.sessions(),
            parts.programs(),
            parts.claude(),
            parts.notifier(),
        )
        .with_account(parts.account());
        if let (Some(reads), Some(writes), Some(branches)) =
            (parts.reads(), parts.writes(), parts.branches())
        {
            press = press.with_github(reads, writes, branches, parts.git());
        }
        let said = match button {
            ReviewButton::Now(pr) => press.now(ctx, &pr),
            ReviewButton::AutoReview { pr, on } => press.auto(ctx, &pr, on),
            ReviewButton::QuietMove(pr) => press.quiet(ctx, &pr),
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
            ReviewButton::AtOnce { queue, n, ack } => press.at_once(ctx, queue, n, ack),
        };
        let mut body = json!({"ok": said.ok, "message": said.message});
        for (name, value) in said.extra.as_object().into_iter().flatten() {
            body[name] = value.clone();
        }
        (said.ok, body)
    }
}
