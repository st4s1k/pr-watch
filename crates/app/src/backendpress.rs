use prw_types::AskFor;
use std::sync::Arc;

use prw_action::action::{
    Button, ButtonWord, FixButton, LoopButton, ReviewButton, SettingsButton, Tell, TicketButton,
    Told as FixTold,
};
use prw_answers::actions::{MinePress, SwitchKind, SwitchPress};
use prw_answers::instructions::{InstructionOutcome, InstructionRefusal, InstructionReply};
use prw_answers::refusal::Refusal;
use prw_answers::sessions::ExportTarget;
use prw_backend::action::Buttons;
use prw_backend::exportpress::ExportPress;
use prw_backend::fixpress::FixPress;
use prw_backend::mergepress::MergePress;
use prw_backend::tickets::TicketRoutes;
use prw_backend::usagepress::UsagePress;
use prw_backend::AppRuntime;
use prw_sessions::page::Page;
use prw_types::failure::refused;
use prw_types::prkey::{PrKey, PrNumber};
use prw_types::statedir::StateDir;
use prw_window::panel::PanelPress;
use prw_window::prw::CardAction;

pub(crate) struct BackendPress;

impl BackendPress {
    fn pr_key(repo: &str, number: PrNumber) -> PrKey {
        repo.parse()
            .map_or_else(|_| PrKey::empty(number), |name| PrKey::new(name, number))
    }

    pub(crate) fn action_button(action: &CardAction) -> Option<Button<'_>> {
        match action {
            CardAction::AutoFix {
                repo, number, on, ..
            } => Some(Button::Fix(FixButton::AutoFix {
                pr: Self::pr_key(repo, *number),
                on: *on,
            })),
            CardAction::AutoPush {
                repo, number, on, ..
            } => Some(Button::Fix(FixButton::AutoPush {
                pr: Self::pr_key(repo, *number),
                on: *on,
            })),
            CardAction::Start { repo, number, .. } => Some(Button::Fix(FixButton::Tell {
                pr: Self::pr_key(repo, *number),
                how: Tell::Session(Ok(FixTold::Start)),
            })),
            CardAction::Busy {
                repo,
                number,
                how,
                always,
                ..
            } => Some(Button::Review(ReviewButton::Busy {
                pr: Self::pr_key(repo, *number),
                how,
                always: *always,
            })),
            CardAction::PrAutoReview {
                repo, number, on, ..
            } => Some(Button::Review(ReviewButton::AutoReview {
                pr: Self::pr_key(repo, *number),
                on: *on,
            })),
            CardAction::Press { .. }
            | CardAction::Approve { .. }
            | CardAction::Session { .. }
            | CardAction::HeldMine { .. }
            | CardAction::ReviewNow { .. }
            | CardAction::ReviewResume { .. }
            | CardAction::Ticket { .. }
            | CardAction::Mine { .. }
            | CardAction::RepoAutoReview { .. }
            | CardAction::AutoReview { .. }
            | CardAction::Queue { .. }
            | CardAction::ChatClear
            | CardAction::DraftDiscard { .. } => None,
        }
    }

    pub(crate) fn switch_for(action: &CardAction) -> Option<SwitchPress> {
        match action {
            CardAction::RepoAutoReview { repo, on } => Some(SwitchPress {
                kind: SwitchKind::AutoReview,
                on: *on,
                repo: Some(repo.clone()),
                from_panel: false,
            }),
            CardAction::AutoReview { on } => Some(SwitchPress {
                kind: SwitchKind::AutoReview,
                on: *on,
                repo: None,
                from_panel: false,
            }),
            CardAction::AutoFix { .. }
            | CardAction::AutoPush { .. }
            | CardAction::Press { .. }
            | CardAction::Start { .. }
            | CardAction::Approve { .. }
            | CardAction::Session { .. }
            | CardAction::Busy { .. }
            | CardAction::HeldMine { .. }
            | CardAction::ReviewNow { .. }
            | CardAction::ReviewResume { .. }
            | CardAction::PrAutoReview { .. }
            | CardAction::Ticket { .. }
            | CardAction::Mine { .. }
            | CardAction::Queue { .. }
            | CardAction::ChatClear
            | CardAction::DraftDiscard { .. } => None,
        }
    }

    pub(crate) fn press_action(
        rt: &Arc<AppRuntime>,
        action: CardAction,
    ) -> Result<String, Refusal> {
        if let Some(button) = Self::action_button(&action) {
            return Self::sync_button(rt, button);
        }
        if let Some(switch) = Self::switch_for(&action) {
            return Buttons::press_switch(rt, &switch);
        }
        match action {
            CardAction::Press {
                repo,
                number,
                word,
                auto,
                ask,
                ..
            } => {
                let button = Self::word_button(Self::pr_key(&repo, number), &word, auto, ask)?;
                Self::sync_button(rt, button)
            }
            CardAction::Approve {
                repo, number, head, ..
            } => MergePress::approve_typed(rt, &Self::pr_key(&repo, number), &head),
            CardAction::HeldMine { key } => {
                let pr = key
                    .parse::<PrKey>()
                    .ok()
                    .filter(|pr| !pr.repo().is_empty())
                    .ok_or_else(|| Refusal::bad_input("no PR named"))?;
                UsagePress::open_mine_typed(rt, &pr)
            }
            CardAction::ReviewNow { .. }
            | CardAction::ReviewResume { .. }
            | CardAction::Queue { .. } => Err(Refusal::bad_input(
                "dialog actions go through review_now, review_resume, or queue_press",
            )),
            CardAction::Mine {
                repo,
                number,
                press,
                ..
            } => Self::press_mine(rt, &Self::pr_key(&repo, number), press),
            CardAction::Session {
                id,
                repo,
                pr,
                key,
                word,
            } => Self::press_session(
                rt,
                &id,
                Self::pr_key(repo.as_deref().unwrap_or(""), pr.unwrap_or_default()),
                &key,
                &word,
            ),
            CardAction::Ticket {
                key,
                version,
                press,
            } => TicketRoutes::press_ui_typed(rt, &key, version, &press),
            CardAction::AutoFix { .. }
            | CardAction::AutoPush { .. }
            | CardAction::Start { .. }
            | CardAction::Busy { .. }
            | CardAction::PrAutoReview { .. }
            | CardAction::RepoAutoReview { .. }
            | CardAction::AutoReview { .. }
            | CardAction::ChatClear
            | CardAction::DraftDiscard { .. } => unreachable!(),
        }
    }

    fn sync_button(rt: &Arc<AppRuntime>, button: Button<'_>) -> Result<String, Refusal> {
        Buttons::press_button(rt, button, false).map(|pressed| pressed.message)
    }

    pub(crate) fn word_button(
        pr: PrKey,
        word: &str,
        auto: bool,
        ask: AskFor,
    ) -> Result<Button<'static>, Refusal> {
        let Some(kind) = ButtonWord::parse(word) else {
            return Err(Refusal::not_found(
                "This address is not built into this app yet.",
            ));
        };
        Ok(match kind {
            ButtonWord::ConflictSolve => Button::ConflictSolve(pr),
            ButtonWord::CheckAgain => Button::CheckAgain(pr),
            ButtonWord::MergeAgain => Button::MergeAgain(pr),
            ButtonWord::PrPush => Button::Fix(FixButton::Push(pr)),
            ButtonWord::PrReady => Button::Fix(FixButton::MarkReady(pr)),
            ButtonWord::PrStop => Button::PrStop(pr),
            ButtonWord::PrResume => Button::PrResume(pr),
            ButtonWord::ReviewNow | ButtonWord::ReviewMine => {
                Button::Review(ReviewButton::Now { pr, auto, ask })
            }
            ButtonWord::QuietMove => Button::Review(ReviewButton::QuietMove(pr)),
            ButtonWord::ReviewStop => Button::Review(ReviewButton::Stop(pr)),
            ButtonWord::ReviewClose => Button::Review(ReviewButton::Close(pr)),
            ButtonWord::ReviewPause => Button::Review(ReviewButton::Pause(pr)),
            ButtonWord::ReviewResume => Button::Review(ReviewButton::Resume { pr, force: false }),
            ButtonWord::Run
            | ButtonWord::Status
            | ButtonWord::Shutdown
            | ButtonWord::PowerOn
            | ButtonWord::Reopen
            | ButtonWord::Quit
            | ButtonWord::RevealLog
            | ButtonWord::RevealLogs
            | ButtonWord::SupportBundle
            | ButtonWord::RebaseNow
            | ButtonWord::CheckRerun
            | ButtonWord::TakeWatcher
            | ButtonWord::PauseNoteSeen
            | ButtonWord::ProviderNoteSeen
            | ButtonWord::MigrationPlusDismiss
            | ButtonWord::EndRogue
            | ButtonWord::SessionEnd
            | ButtonWord::ThreadSend
            | ButtonWord::ThreadAutofix
            | ButtonWord::ThreadAutopush
            | ButtonWord::ThreadTell
            | ButtonWord::PrReviewers
            | ButtonWord::PrAutoReview
            | ButtonWord::MarkFinding
            | ButtonWord::ReviewBusy
            | ButtonWord::QueueOrder
            | ButtonWord::AtOnce
            | ButtonWord::Interval
            | ButtonWord::Hours
            | ButtonWord::WhatsNew => {
                return Err(Refusal::not_found(
                    "This address is not built into this app yet.",
                ));
            }
        })
    }

    fn tell_of<'a>(pr: &PrKey, how: &'a str, session: &'a str, name: &'a str) -> Tell<'a> {
        match how {
            "keep" => Tell::Keep,
            "throw" => Tell::Throw,
            "start" => Tell::Session(Ok(FixTold::Start)),
            "stop" => Tell::Session(Ok(FixTold::Stop { session, name })),
            "again" => Tell::Session(Ok(FixTold::Again { session, name })),
            other => Tell::Session(Err(refused(format!(
                "{}: {other} is not a way to tell",
                pr.shown()
            )))),
        }
    }

    pub(crate) fn mine_button(pr: PrKey, press: &MinePress) -> Option<Button<'_>> {
        match press {
            MinePress::Mark { id, mark } => Some(Button::Review(ReviewButton::MarkFinding {
                pr,
                id,
                mark,
                why: "",
            })),
            MinePress::ChangeDone { id } => Some(Button::Review(ReviewButton::MarkFinding {
                pr,
                id,
                mark: "done",
                why: "",
            })),
            MinePress::Send { id } => Some(Button::Fix(FixButton::Send {
                pr,
                ids: id.as_deref().into_iter().collect(),
            })),
            MinePress::Tell { how, session, name } => Some(Button::Fix(FixButton::Tell {
                how: Self::tell_of(&pr, how, session, name),
                pr,
            })),
            MinePress::Rebase { keys } => Some(Button::RebaseNow {
                keys: keys.iter().map(String::as_str).collect(),
                ask: false,
            }),
            MinePress::Rerun { check } => Some(Button::CheckRerun { pr, check }),
            MinePress::Reviewers { add, remove } => Some(Button::PrReviewers {
                pr,
                add: add.iter().map(String::as_str).collect(),
                remove: remove.iter().map(String::as_str).collect(),
            }),
            MinePress::TeamMark { .. }
            | MinePress::TeamPost { .. }
            | MinePress::WaitSet { .. }
            | MinePress::WaitClear { .. }
            | MinePress::AfterClear
            | MinePress::ConditionMet { .. } => None,
        }
    }

    fn press_mine(rt: &Arc<AppRuntime>, pr: &PrKey, press: MinePress) -> Result<String, Refusal> {
        if let Some(button) = Self::mine_button(pr.clone(), &press) {
            return Self::sync_button(rt, button);
        }
        match press {
            MinePress::TeamMark { id, mark } => FixPress::mark_typed(rt, pr, &id, &mark),
            MinePress::TeamPost { id } => FixPress::post_typed(rt, pr, &id),
            MinePress::WaitSet {
                ticket: _,
                who,
                what,
                link,
                story,
            } => MergePress::wait_set_typed(
                rt,
                &prw_answers::actions::WaitSet {
                    pr: pr.clone(),
                    who,
                    what,
                    link,
                    story,
                },
            ),
            MinePress::WaitClear { ticket } => MergePress::wait_clear_typed(rt, pr, &ticket),
            MinePress::AfterClear => MergePress::wait_after_clear_typed(rt, pr),
            MinePress::ConditionMet { n } => MergePress::wait_met_typed(rt, pr, n),
            MinePress::Mark { .. }
            | MinePress::ChangeDone { .. }
            | MinePress::Send { .. }
            | MinePress::Tell { .. }
            | MinePress::Rebase { .. }
            | MinePress::Rerun { .. }
            | MinePress::Reviewers { .. } => unreachable!(),
        }
    }

    pub(crate) fn panel_button(press: &PanelPress) -> Option<Button<'_>> {
        match press {
            PanelPress::Interval { after, seconds } => {
                Some(Button::Settings(SettingsButton::Interval {
                    after: *after,
                    seconds: Some(*seconds),
                }))
            }
            PanelPress::Hours { from, to, on } => Some(Button::Settings(SettingsButton::Hours {
                from,
                to,
                on: *on,
            })),
            PanelPress::ProviderNoteSeen => Some(Button::ProviderNoteSeen),
            PanelPress::DismissPlusMigration => Some(Button::MigrationPlusDismiss),
            PanelPress::PowerOn
            | PanelPress::Shutdown { .. }
            | PanelPress::PauseNoteSeen
            | PanelPress::TakeWatcher
            | PanelPress::Switch { .. } => None,
        }
    }

    pub(crate) fn press_panel_sync(
        rt: &Arc<AppRuntime>,
        press: PanelPress,
    ) -> Result<String, Refusal> {
        match press {
            PanelPress::PowerOn => {
                Buttons::press_button_async_blocking(rt, Button::Loop(LoopButton::PowerOn), true)
                    .map(|p| p.message)
            }
            PanelPress::Shutdown { .. } => {
                Buttons::press_button_async_blocking(rt, Button::Loop(LoopButton::Shutdown), true)
                    .map(|p| p.message)
            }
            PanelPress::PauseNoteSeen => {
                Buttons::press_button_async_blocking(rt, Button::PauseNoteSeen, true)
                    .map(|p| p.message)
            }
            PanelPress::TakeWatcher => {
                Buttons::press_button_async_blocking(rt, Button::TakeWatcher, true)
                    .map(|p| p.message)
            }
            PanelPress::Switch { id, on } => {
                let kind = SwitchKind::parse_id(&id).ok_or_else(|| {
                    Refusal::not_found("This address is not built into this app yet.")
                })?;
                Buttons::press_switch(
                    rt,
                    &SwitchPress {
                        kind,
                        on,
                        repo: None,
                        from_panel: true,
                    },
                )
            }
            ref sync @ (PanelPress::Interval { .. }
            | PanelPress::Hours { .. }
            | PanelPress::ProviderNoteSeen
            | PanelPress::DismissPlusMigration) => {
                let Some(button) = Self::panel_button(sync) else {
                    return Err(Refusal::bad_input("not a panel press"));
                };
                Buttons::press_button(rt, button, true).map(|p| p.message)
            }
        }
    }

    fn press_session(
        rt: &Arc<AppRuntime>,
        id: &str,
        pr: PrKey,
        key: &str,
        word: &str,
    ) -> Result<String, Refusal> {
        #[cfg(feature = "dev")]
        if let Some(dev) = crate::devchat::DevChatApi::for_tools(&rt.state_dir) {
            if let Some(res) = dev.press_session(id, word) {
                if res.is_ok() {
                    rt.nudge();
                }
                return res;
            }
        }
        if word == Page::EXPORT {
            return ExportPress::export_typed(
                &rt.state_dir,
                &ExportTarget {
                    session: id.to_string(),
                    ..ExportTarget::default()
                },
            )
            .map(|done| done.message);
        }
        if word == "ticket-stop" {
            let ticket = key.split('@').next().unwrap_or(key);
            return TicketRoutes::press_typed(rt, TicketButton::Stop(ticket), None)
                .map(|outcome| outcome.message)
                .map_err(|err| err.refusal);
        }
        let button = if word == ButtonWord::EndRogue.as_str() {
            Button::EndRogue(id)
        } else if word == ButtonWord::SessionEnd.as_str() {
            Button::SessionEnd(id)
        } else {
            return Self::sync_button(rt, Self::word_button(pr, word, false, AskFor::Full)?);
        };
        Self::sync_button(rt, button)
    }

    pub(crate) fn record_draw_lag(state_dir: &StateDir, key: &str, state: &str, gap_secs: i64) {
        tracing::info!(target: "spans", span = "window.lag", ms = gap_secs * 1000, key, state);
        prw_core::log::Logs::new(state_dir).line(
            prw_core::log::ACTIONS,
            &format!("draw lag: {key} {state} {gap_secs} s"),
        );
        if gap_secs > 2 {
            let mut report = prw_errors::Report::new(
                "draw lag",
                "warning",
                &format!("The window showed {key} {state} {gap_secs} s late"),
            );
            report.reporter = "PR Watch".into();
            let _ = report.send(state_dir);
        }
    }

    pub(crate) fn instruction_reply(
        result: Result<InstructionOutcome, InstructionRefusal>,
    ) -> InstructionReply {
        match result {
            Ok(outcome) => InstructionReply::from_outcome(outcome),
            Err(err) => InstructionReply::from_refusal(err),
        }
    }
}
