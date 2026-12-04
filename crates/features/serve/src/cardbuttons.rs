use prw_core::action::{Button, FixButton, ReviewButton};
use prw_core::caller::Caller;
use prw_core::claudecli::ClaudeCli;
use prw_core::config::Settings;
use prw_core::log::{self, Logs};
use prw_core::notify::HostNotifier;
use prw_core::programs::HostPrograms;
use prw_core::session::sessionhost::SessionHost;
use prw_core::statedir::StateDir;
use prw_fix::press::Press as FixPress;
use prw_merge::checks::{CheckSession, Checks};
use prw_merge::merge::Merge;
use prw_pr::engine::Ctx;
use prw_reviews::{Close, Found, Press as ReviewPress};
use prw_settings::switches::Switch;
use serde_json::{json, Value};

use crate::app::App;

pub struct CardButtons;

impl CardButtons {
    pub fn run(ctx: &mut Ctx, state_dir: &StateDir, button: Button) -> Option<(bool, Value)> {
        let line = Self::switch_line(&button).filter(|_| FixPress::flips(ctx.conn, &button));
        let (ok, body) = Self::press(ctx, state_dir, button)?;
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

    fn press(ctx: &mut Ctx, state_dir: &StateDir, button: Button) -> Option<(bool, Value)> {
        let said = |(ok, message): (bool, String)| (ok, json!({"ok": ok, "message": message}));
        match button {
            Button::RebaseNow { keys, ask } => {
                Some(prw_rebase::now::Pressed::press(ctx, state_dir, &keys, ask))
            }
            Button::ConflictSolve(pr) => Some(said(prw_rebase::conflict::ConflictJob::press(
                ctx, state_dir, &pr,
            ))),
            Button::CheckRerun { pr, check } => Some(said(Checks::press(ctx, &pr, check))),
            Button::CheckAgain(pr) => Some(said(
                CheckSession {
                    key: &pr.to_string(),
                }
                .again(ctx),
            )),
            Button::MergeAgain(pr) => Some(said(Merge::again(ctx, &pr.to_string()))),
            Button::Fix(button) => Some(said(Self::fix(ctx, state_dir, button))),
            Button::Review(button) => Some(Self::review(ctx, state_dir, button)),
            Button::Loop(_)
            | Button::Quit
            | Button::RevealLog(_)
            | Button::RevealLogs
            | Button::SupportBundle
            | Button::TakeWatcher
            | Button::PauseNoteSeen
            | Button::EndRogue(_)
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
            Self::run(&mut ctx, &shared.state_dir, button)
        })
    }

    fn fix(ctx: &mut Ctx, state_dir: &StateDir, button: FixButton) -> (bool, String) {
        match button {
            FixButton::Send { pr, ids } => FixPress::send(ctx, state_dir, &pr, &ids),
            FixButton::AutoFix { pr, on } => FixPress::switch(ctx, state_dir, &pr, on),
            FixButton::AutoPush { pr, on } => FixPress::push_switch(ctx, state_dir, &pr, on),
            FixButton::Tell { pr, how } => FixPress::tell_row(ctx, state_dir, &pr, how),
            FixButton::Push(pr) => FixPress::push(ctx, state_dir, &pr),
            FixButton::MarkReady(pr) => FixPress::mark_ready(ctx, state_dir, &pr),
        }
    }

    fn review(ctx: &mut Ctx, state_dir: &StateDir, button: ReviewButton) -> (bool, Value) {
        let host = SessionHost::new(state_dir);
        let press = ReviewPress::of(state_dir, &host, &HostPrograms, &ClaudeCli, &HostNotifier);
        let said = match button {
            ReviewButton::Now(pr) => press.now(ctx, &pr),
            ReviewButton::QuietMove(pr) => press.quiet(ctx, &pr, false),
            ReviewButton::QuietBack(pr) => press.quiet(ctx, &pr, true),
            ReviewButton::MarkFinding { pr, id, mark, why } => {
                let close = Close::of(state_dir, &host, &HostPrograms);
                Found::mark(ctx, state_dir, &close, &pr, id, mark, why)
            }
            ReviewButton::Stop(pr) => press.stop(ctx, &pr),
            ReviewButton::Close(pr) => press.close(ctx, &pr),
            ReviewButton::Pause(pr) => press.pause(ctx, &pr),
            ReviewButton::Resume(pr) => press.resume(ctx, &pr),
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
