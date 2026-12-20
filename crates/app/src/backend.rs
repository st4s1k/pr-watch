use crate::localterminal::LocalTerminal;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::sync::Arc;

use prw_action::action::{
    Button, ButtonWord, FixButton, LoopButton, ReviewButton, SettingsButton, Tell, TicketButton,
    Told as FixTold,
};
use prw_answers::actions::{MinePress, StagesTarget, SwitchKind, SwitchPress};
use prw_answers::chat::{ChatPress, ChatPressOutcome, ThreadAnswer, TicketChatsAnswer};
use prw_answers::instructions::{InstructionAdd, InstructionEdit, Instructions, TicketDraftFile};
use prw_answers::newticket::{
    AskPress, DraftPress, DraftRead, DraftSaid, NeededAnswer, NeededOpened,
};
use prw_answers::queue::{QueueOutcome, QueuePress};
use prw_answers::refusal::Refusal;
use prw_answers::sessions::ExportTarget;
use prw_answers::tickets::StatusesAnswer;
use prw_answers::whatsnew::WhatsNewAsk;
use prw_backend::action::Buttons;
use prw_backend::cards::CardRoutes;
use prw_backend::chatroutes::ChatRoutes;
use prw_backend::exportpress::ExportPress;
use prw_backend::fixpress::FixPress;
use prw_backend::historyroutes::HistoryRoutes;
use prw_backend::instructroutes::InstructRoutes;
use prw_backend::maproutes::MapRoutes;
use prw_backend::mergepress::MergePress;
use prw_backend::reports::Reports;
use prw_backend::reviewpress::ReviewPress;
use prw_backend::runs::RunPicker;
use prw_backend::sessions::SessionRoutes;
use prw_backend::tickets::TicketRoutes;
use prw_backend::updatepress::UpdatePress;
use prw_backend::usagepress::UsagePress;
use prw_backend::{AppRuntime, Backend};
use prw_sessions::page::Page;
use prw_types::failure::refused;
use prw_types::prkey::{PrKey, PrNumber};
use prw_types::statedir::StateDir;
use prw_window::accounts::{Access, Accounts};
use prw_window::activity::{ActivityAnswer, ActivityAsk};
use prw_window::addrepo::SeenRepo;
use prw_window::appearance::Appearance;
use prw_window::claimask::ClaimQuestion;
use prw_window::did::{DidPanel, DidPicker};
use prw_window::errors::{Acknowledge, ErrorsAnswer, Reveal};
use prw_window::expand::Comments;
use prw_window::fields::Fields;
use prw_window::health::Health;
use prw_window::history::HistoryAnswer;
use prw_window::layout::LayoutStore;
use prw_window::logs::{LogsAnswer, LogsAsk};
use prw_window::merged::{MergedAnswer, MergedPress};
use prw_window::myprs::MyPrs;
use prw_window::panel::{PanelAnswer, PanelPress};
#[cfg(feature = "dev")]
use prw_window::profile::ProfileStore;
use prw_window::prw::{CardAction, Prw, ReadFileError, Told};
use prw_window::query::Query;
use prw_window::queue::QueueAnswer;
use prw_window::rebaseask::RebaseFacts;
use prw_window::recent::{RecentAnswer, RecentAsk};
use prw_window::reviewnow::Pressed;
use prw_window::reviews::Reviews;
use prw_window::sessions::{Screen, ScreenSize, SessionsAnswer};
use prw_window::stages::{StagesAnswer, REVIEW, TICKET};
use prw_window::terminaldata::{TerminalError, TerminalFolder, TerminalSnapshot};
use prw_window::tickets::{Tickets, TicketsRead};
use prw_window::updateline::{InstallDone, UpdateLine};
use prw_window::usage::UsageAnswer;
use prw_window::wake::Wake;
use prw_window::welcome::Welcome;
use prw_window::whatsnew::WhatsNew;
use serde_json::{json, Value};

pub struct BackendPrw {
    pub(crate) runtime: Arc<AppRuntime>,
    pub(crate) wake: Wake,
    terminal: LocalTerminal,
}

impl BackendPrw {
    pub fn new(runtime: Arc<AppRuntime>, wake: Wake) -> Self {
        let terminal = LocalTerminal::new(runtime.state_dir.clone(), wake.clone());
        Self {
            runtime,
            wake,
            terminal,
        }
    }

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
            | CardAction::Queue { .. } => None,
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
            | CardAction::Queue { .. } => None,
        }
    }

    fn press_action(rt: &Arc<AppRuntime>, action: CardAction) -> Result<String, Refusal> {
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
                ..
            } => {
                let button = Self::word_button(Self::pr_key(&repo, number), &word, auto)?;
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
            | CardAction::AutoReview { .. } => unreachable!(),
        }
    }

    fn sync_button(rt: &Arc<AppRuntime>, button: Button<'_>) -> Result<String, Refusal> {
        Buttons::press_button(rt, button, false).map(|pressed| pressed.message)
    }

    pub(crate) fn word_button(
        pr: PrKey,
        word: &str,
        auto: bool,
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
                Button::Review(ReviewButton::Now { pr, auto })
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
                    ticket: String::new(),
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
            return Self::sync_button(rt, Self::word_button(pr, word, false)?);
        };
        Self::sync_button(rt, button)
    }

    fn on_thread<T: Send + 'static>(
        &self,
        ask: impl FnOnce(&Arc<AppRuntime>) -> T + Send + 'static,
    ) -> Receiver<T> {
        let runtime = Arc::clone(&self.runtime);
        self.wake.on_thread(move || ask(&runtime))
    }

    fn why(status: u16, body: &Value) -> String {
        body["message"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map_or_else(|| format!("the app answered {status}"), str::to_string)
    }

    fn accepted(status: u16, body: &Value) -> Option<String> {
        (status == 200 && body["ok"] == true)
            .then(|| body["message"].as_str().unwrap_or_default().to_string())
    }

    fn told(status: u16, body: Value) -> Told {
        Told {
            ok: status == 200 && body["ok"] != json!(false),
            body,
        }
    }

    fn kept_keys(body: &Value) -> Option<BTreeMap<String, String>> {
        serde_json::from_value(body["keys"].clone()).ok()
    }

    fn read<T: Send + 'static>(
        &self,
        path: String,
        what: &'static str,
        parse: fn(&str) -> Result<T, serde_json::Error>,
    ) -> Receiver<Result<T, String>> {
        self.on_thread(move |rt| {
            let (status, body) = Backend::get(rt, &path);
            if status == 200 {
                parse(&body.to_string())
                    .map_err(|err| format!("could not read the {what} answer: {err}"))
            } else {
                Err(Self::why(status, &body))
            }
        })
    }

    fn read_slice<T: Send + 'static>(
        &self,
        pick: fn(&prw_backend::slices::Slices) -> Value,
        fallback: &'static str,
        what: &'static str,
        parse: fn(&str) -> Result<T, serde_json::Error>,
    ) -> Receiver<Result<T, String>> {
        self.on_thread(move |rt| {
            let slice = pick(&rt.slices.load());
            if !slice.is_null() {
                return parse(&slice.to_string())
                    .map_err(|err| format!("could not read the {what} answer: {err}"));
            }
            let (status, body) = Backend::get(rt, fallback);
            if status == 200 {
                parse(&body.to_string())
                    .map_err(|err| format!("could not read the {what} answer: {err}"))
            } else {
                Err(Self::why(status, &body))
            }
        })
    }

    fn read_typed_slice<T: Send + 'static>(
        &self,
        pick: fn(&prw_backend::slices::Slices) -> Value,
        fresh: fn(&StateDir, Value) -> Value,
        from_slice: fn(Value) -> Result<T, serde_json::Error>,
        fallback: fn(&Arc<AppRuntime>) -> Result<T, Refusal>,
        what: &'static str,
    ) -> Receiver<Result<T, String>> {
        self.on_thread(move |rt| {
            let slice = fresh(&rt.state_dir, pick(&rt.slices.load()));
            if !slice.is_null() {
                return from_slice(slice)
                    .map_err(|err| format!("could not read the {what} answer: {err}"));
            }
            fallback(rt).map_err(|r| r.words)
        })
    }

    fn post(&self, path: &'static str, body: Value) -> Receiver<Result<String, String>> {
        self.on_thread(move |rt| {
            let (status, raw) = Backend::post(rt, path, &body);
            Self::accepted(status, &raw).ok_or_else(|| Self::why(status, &raw))
        })
    }

    fn post_install(
        &self,
        path: &'static str,
        body: Value,
    ) -> Receiver<Result<InstallDone, String>> {
        self.on_thread(move |rt| {
            let (status, raw) = Backend::post(rt, path, &body);
            let message = Self::accepted(status, &raw).ok_or_else(|| Self::why(status, &raw))?;
            let installed_app = raw["installedApp"].as_str().map(std::path::PathBuf::from);
            Ok(InstallDone {
                message,
                installed_app,
            })
        })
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
}

impl Prw for BackendPrw {
    fn check_now(&self) -> Receiver<Result<String, String>> {
        self.on_thread(|rt| {
            Buttons::press_button_async_blocking(rt, Button::Loop(LoopButton::Run), false)
                .map(|p| p.message)
                .map_err(|r| r.words)
        })
    }

    fn my_prs(&self) -> Receiver<Result<MyPrs, String>> {
        self.read_typed_slice(
            |s| s.my_prs.clone(),
            prw_backend::slices::Slices::config_stamped,
            serde_json::from_value,
            |rt| CardRoutes::my_prs_typed(&rt.state_dir, &rt.registry, &*rt.parts, Some(rt)),
            "My PRs",
        )
    }

    fn reviews(&self) -> Receiver<Result<Reviews, String>> {
        self.read_typed_slice(
            |s| s.reviews.clone(),
            |_, s| s,
            serde_json::from_value,
            |rt| CardRoutes::reviews_typed(&rt.state_dir, &rt.registry, &*rt.parts, Some(rt)),
            "PR reviews",
        )
    }

    fn queue(&self) -> Receiver<Result<QueueAnswer, String>> {
        self.read_typed_slice(
            |s| s.queue.clone(),
            |_, s| s,
            serde_json::from_value,
            |rt| CardRoutes::queue_typed(&rt.state_dir, &rt.registry, &*rt.parts, Some(rt)),
            "Review queue",
        )
    }

    fn panel(&self) -> Receiver<Result<PanelAnswer, String>> {
        self.read_typed_slice(
            |s| s.panel.clone(),
            |_, s| s,
            serde_json::from_value,
            |rt| CardRoutes::panel_typed(&rt.state_dir, &rt.registry, &*rt.parts, Some(rt)),
            "menu-bar panel",
        )
    }

    fn panel_press(&self, press: PanelPress) -> Receiver<Result<String, String>> {
        self.on_thread(move |rt| Self::press_panel_sync(rt, press).map_err(|r| r.words))
    }

    fn usage(&self) -> Receiver<Result<UsageAnswer, String>> {
        self.on_thread(|rt| {
            Ok(
                UsagePress::usage_typed(&rt.state_dir, &*rt.parts).unwrap_or_else(|r| {
                    UsageAnswer {
                        ok: false,
                        message: r.words,
                        ..UsageAnswer::default()
                    }
                }),
            )
        })
    }

    fn look(&self) -> Receiver<Result<Appearance, String>> {
        self.read_slice(
            |s| {
                if s.ui.is_null() {
                    Value::Null
                } else {
                    json!({"ui": s.ui})
                }
            },
            "/api/ui",
            "look",
            Appearance::parse,
        )
    }

    fn keep_look(&self, look: Appearance) -> Receiver<Result<String, String>> {
        self.post("/api/ui", look.body())
    }

    fn update_line(&self) -> Receiver<Result<UpdateLine, String>> {
        self.read("/api/update/line".into(), "update line", UpdateLine::parse)
    }

    fn merged(&self, repo: Option<String>) -> Receiver<Result<MergedAnswer, String>> {
        self.on_thread(move |rt| {
            CardRoutes::merged_typed(
                &rt.state_dir,
                &rt.registry,
                &*rt.parts,
                Some(rt),
                repo.as_deref(),
            )
            .map_err(|r| r.words)
        })
    }

    fn history(&self, open: bool) -> Receiver<Result<HistoryAnswer, String>> {
        self.on_thread(move |rt| {
            HistoryRoutes::history_typed(&rt.state_dir, &rt.registry, &*rt.parts, Some(rt), open)
                .map_err(|r| r.words)
        })
    }

    fn merged_press(&self, press: MergedPress) -> Receiver<Result<String, String>> {
        self.on_thread(move |rt| MergePress::merged_press_typed(rt, &press).map_err(|r| r.words))
    }

    fn recent(&self, ask: RecentAsk) -> Receiver<Result<RecentAnswer, String>> {
        self.on_thread(move |rt| {
            CardRoutes::recent_typed(&rt.state_dir, &rt.registry, &*rt.parts, Some(rt), &ask)
                .map_err(|r| r.words)
        })
    }

    fn update_now(&self) -> Receiver<Result<InstallDone, String>> {
        self.post_install("/api/update", json!({}))
    }

    fn update_now_edition(&self, edition: Option<String>) -> Receiver<Result<InstallDone, String>> {
        let body = match edition {
            Some(edition) => json!({"edition": edition}),
            None => json!({}),
        };
        self.post_install("/api/update", body)
    }

    fn install_plus(&self) -> Receiver<Result<InstallDone, String>> {
        self.post_install("/api/update/plus", json!({}))
    }

    fn update_check(&self) -> Receiver<Result<String, String>> {
        self.post("/api/update/check", json!({}))
    }

    fn whats_new(&self, version: String) -> Receiver<Result<WhatsNew, String>> {
        self.on_thread(move |rt| {
            Ok(UpdatePress::whatsnew_typed(
                &*rt.parts,
                &WhatsNewAsk::At(version),
            ))
        })
    }

    fn card_action(&self, action: CardAction) -> Receiver<Result<String, String>> {
        self.on_thread(move |rt| Self::press_action(rt, action).map_err(|r| r.words))
    }

    fn review_now(&self, pr: prw_types::PrKey, auto: bool) -> Receiver<Result<Pressed, String>> {
        self.on_thread(move |rt| {
            ReviewPress::review_now_typed(rt, pr, auto).map_err(|r| r.line_or_message().to_string())
        })
    }

    fn review_resume(&self, pr: PrKey, force: bool) -> Receiver<Result<QueueOutcome, String>> {
        self.on_thread(move |rt| ReviewPress::resume_typed(rt, pr, force).map_err(|r| r.words))
    }

    fn queue_press(&self, press: QueuePress) -> Receiver<Result<QueueOutcome, String>> {
        self.on_thread(move |rt| ReviewPress::queue_press_typed(rt, &press).map_err(|r| r.words))
    }

    fn did_runs(&self, pr: PrKey) -> Receiver<Result<DidPicker, String>> {
        self.on_thread(move |rt| {
            RunPicker::did_picker_typed(&rt.state_dir, &pr).map_err(|r| r.words)
        })
    }

    fn did_panel(&self, pr: PrKey, at: String) -> Receiver<Result<DidPanel, String>> {
        self.on_thread(move |rt| {
            RunPicker::did_panel_typed(&rt.state_dir, &pr, &at)
                .map(|wire| wire.panel)
                .map_err(|r| r.words)
        })
    }

    fn seen_repos(&self) -> Receiver<Result<Vec<SeenRepo>, String>> {
        self.on_thread(|rt| {
            let (status, body) = Backend::get(rt, "/api/repos/seen");
            if status == 200 {
                SeenRepo::parse(&body.to_string()).map_err(|err| err.to_string())
            } else {
                Err(Self::why(status, &body))
            }
        })
    }

    fn add_repo(&self, repo: String) -> Receiver<Result<String, String>> {
        self.post("/api/repos/add", json!({"repo": repo}))
    }

    fn accounts(&self) -> Receiver<Result<Accounts, String>> {
        self.read("/api/settings".into(), "Settings", Accounts::parse)
    }

    fn fields(&self) -> Receiver<Result<Fields, String>> {
        self.read("/api/settings/fields".into(), "Settings", Fields::parse)
    }

    fn fields_found(&self, find: String) -> Receiver<Result<Fields, String>> {
        let path = if find.trim().is_empty() {
            "/api/settings/fields".to_string()
        } else {
            format!("/api/settings/fields?find={}", Query::encoded(find.trim()))
        };
        self.read(path, "Settings", Fields::parse)
    }

    fn set_setting(&self, key: String, value: String) -> Receiver<Result<String, String>> {
        self.post("/api/settings/set", json!({"key": key, "value": value}))
    }

    fn save_github_token(&self, host: String, token: String) -> Receiver<Result<String, String>> {
        self.post(
            "/api/settings/github/token",
            json!({"host": host, "token": token}),
        )
    }

    fn sign_in_target(&self, target: String) -> Receiver<Result<String, String>> {
        self.post("/api/settings/sign-in", json!({"target": target}))
    }

    fn send_sign_in_code(&self, target: String, code: String) -> Receiver<Result<String, String>> {
        self.post(
            "/api/settings/sign-in/code",
            json!({"target": target, "code": code}),
        )
    }

    fn send_sign_in_enter(&self, target: String) -> Receiver<Result<String, String>> {
        self.post(
            "/api/settings/sign-in/code",
            json!({"target": target, "enter": true}),
        )
    }

    fn cancel_sign_in(&self, target: String) -> Receiver<Result<String, String>> {
        self.post("/api/settings/sign-in/cancel", json!({"target": target}))
    }

    fn check_access(&self) -> Receiver<Result<Access, String>> {
        self.on_thread(|rt| {
            let (status, body) = Backend::post(rt, "/api/settings/github/access", &json!({}));
            if status == 200 {
                Access::parse(&body.to_string())
                    .map_err(|err| format!("could not read GitHub access answer: {err}"))
            } else {
                Err(Self::why(status, &body))
            }
        })
    }

    fn test_jira(
        &self,
        site: String,
        email: String,
        token: String,
    ) -> Receiver<Result<String, String>> {
        self.post(
            "/api/settings/jira/test",
            json!({"site": site, "email": email, "token": token}),
        )
    }

    fn save_jira_login(&self, email: String, token: String) -> Receiver<Result<String, String>> {
        self.post(
            "/api/settings/jira/login",
            json!({"email": email, "token": token}),
        )
    }

    fn keys(&self) -> Receiver<Result<BTreeMap<String, String>, String>> {
        self.on_thread(|rt| {
            let (status, body) = Backend::get(rt, "/api/keys");
            if status == 200 {
                Self::kept_keys(&body).ok_or_else(|| "could not read the keys answer".to_string())
            } else {
                Err(Self::why(status, &body))
            }
        })
    }

    fn keep_keys(&self, keys: BTreeMap<String, String>) -> Receiver<Result<String, String>> {
        self.post("/api/keys", json!({"keys": keys}))
    }

    fn welcome(&self) -> Receiver<Result<Welcome, String>> {
        self.read("/api/welcome".into(), "Welcome", Welcome::parse)
    }

    fn tickets(&self, read: TicketsRead) -> Receiver<Result<Tickets, String>> {
        self.on_thread(move |rt| {
            let result = match read {
                TicketsRead::Kept => TicketRoutes::tab_typed(&rt.state_dir, &*rt.parts),
                TicketsRead::Opened => TicketRoutes::tab_read_typed(rt, false),
                TicketsRead::Now => TicketRoutes::tab_read_typed(rt, true),
            };
            result.map_err(|r| r.words)
        })
    }

    fn errors(&self) -> Receiver<Result<ErrorsAnswer, String>> {
        self.on_thread(|rt| {
            Reports::errors_typed(&rt.state_dir)
                .map(|panel| panel.answer)
                .map_err(|r| r.words)
        })
    }

    fn acknowledge_errors(&self, which: Acknowledge) -> Receiver<Result<String, String>> {
        self.on_thread(move |rt| {
            Reports::acknowledge_typed(rt, &which)
                .map(|panel| panel.message.unwrap_or_default())
                .map_err(|r| r.words)
        })
    }

    fn health(&self, fresh: bool) -> Receiver<Result<Health, String>> {
        self.on_thread(move |rt| {
            Ok(Reports::health_typed(&rt.state_dir, &rt.registry, &*rt.parts, fresh).health)
        })
    }

    fn activity(&self, ask: ActivityAsk) -> Receiver<Result<ActivityAnswer, String>> {
        self.on_thread(move |rt| Ok(Reports::activity_typed(&rt.state_dir, &ask)))
    }

    fn undo_learned(&self, rev_id: String) -> Receiver<Result<String, String>> {
        self.on_thread(move |rt| Reports::learned_undo_typed(rt, &rev_id).map_err(|r| r.words))
    }

    fn promote_learned(&self, rev_id: String, accept: bool) -> Receiver<Result<String, String>> {
        self.on_thread(move |rt| {
            Reports::learned_promote_typed(rt, &rev_id, accept).map_err(|r| r.words)
        })
    }

    fn logs(&self, ask: LogsAsk) -> Receiver<Result<LogsAnswer, String>> {
        self.on_thread(move |rt| {
            Reports::logs_sheet_typed(&rt.state_dir, &ask).map_err(|r| r.words)
        })
    }

    fn sessions(&self, page: usize) -> Receiver<Result<SessionsAnswer, String>> {
        self.on_thread(move |rt| {
            SessionRoutes::list_typed(&rt.state_dir, &*rt.parts, page).map_err(|r| r.words)
        })
    }

    fn session_screen(&self, id: String, since: String) -> Receiver<Result<Screen, String>> {
        self.on_thread(move |rt| {
            SessionRoutes::screen_typed(&rt.state_dir, &*rt.parts, &id, &since).map_err(|r| r.words)
        })
    }

    fn session_size(
        &self,
        id: String,
        cols: u16,
        rows: u16,
    ) -> Receiver<Result<ScreenSize, String>> {
        self.on_thread(move |rt| {
            SessionRoutes::size_typed(&*rt.parts, &id, cols, rows).map_err(|r| r.words)
        })
    }

    fn session_keys(&self, id: String, keys: String) -> Receiver<Result<String, String>> {
        self.on_thread(move |rt| {
            SessionRoutes::keys_typed(&*rt.parts, &id, &keys)
                .map(|()| String::new())
                .map_err(|r| r.words)
        })
    }

    fn chat_read(&self, id: String, since: i64) -> Receiver<Result<ThreadAnswer, String>> {
        self.on_thread(move |rt| {
            #[cfg(feature = "dev")]
            if let Some(dev) = crate::devchat::DevChatApi::for_tools(&rt.state_dir) {
                if let Some(res) = dev.read_chat(&id, since) {
                    return res.map_err(|r| r.words);
                }
            }
            ChatRoutes::read_typed(&rt.state_dir, &*rt.parts, &id, since).map_err(|r| r.words)
        })
    }

    fn chat_press(&self, press: ChatPress) -> Receiver<Result<ChatPressOutcome, String>> {
        self.on_thread(move |rt| {
            #[cfg(feature = "dev")]
            if let Some(dev) = crate::devchat::DevChatApi::for_tools(&rt.state_dir) {
                if let Some(res) = dev.handle_press(&press) {
                    return res.map_err(|r| r.words);
                }
            }
            ChatRoutes::press_typed(rt, &press).map_err(|r| r.words)
        })
    }

    fn ticket_chats(&self, keys: Vec<String>) -> Receiver<Result<TicketChatsAnswer, String>> {
        self.on_thread(move |rt| {
            let refs: Vec<&str> = keys.iter().map(String::as_str).collect();
            ChatRoutes::ticket_chats_typed(&rt.state_dir, &*rt.parts, &refs).map_err(|r| r.words)
        })
    }

    fn stages(&self, key: String) -> Receiver<Result<StagesAnswer, String>> {
        self.on_thread(move |rt| {
            let target = match (key.strip_prefix(TICKET), key.strip_prefix(REVIEW)) {
                (Some(ticket), _) => StagesTarget::Ticket(ticket.to_string()),
                (None, review) => {
                    let raw = review.unwrap_or(&key);
                    let pr = raw
                        .parse()
                        .unwrap_or_else(|_| PrKey::empty(PrNumber::new(0)));
                    if review.is_some() {
                        StagesTarget::Review(pr)
                    } else {
                        StagesTarget::Pr(pr)
                    }
                }
            };
            MapRoutes::stages_typed(&rt.state_dir, &rt.registry, &target).map_err(|r| r.words)
        })
    }

    fn rebase_ask(&self, keys: Vec<String>) -> Receiver<Result<RebaseFacts, String>> {
        self.on_thread(move |rt| Buttons::rebase_ask_typed(rt, &keys).map_err(|r| r.words))
    }

    fn claim_ask(&self, key: String) -> Receiver<Result<ClaimQuestion, String>> {
        self.on_thread(move |rt| {
            TicketRoutes::claim_ask_typed(&rt.state_dir, &key).map_err(|r| r.words)
        })
    }

    fn comments(&self, key: String) -> Receiver<Result<Comments, String>> {
        self.on_thread(move |rt| {
            TicketRoutes::comments_typed(&rt.state_dir, &*rt.parts, &key).map_err(|r| r.words)
        })
    }

    fn reveal(&self, reveal: Reveal) -> Receiver<Result<String, String>> {
        self.on_thread(move |rt| Buttons::press_reveal(rt, reveal).map_err(|r| r.words))
    }

    fn statuses(&self) -> Receiver<Result<StatusesAnswer, String>> {
        self.on_thread(|rt| TicketRoutes::moves_typed(rt, false).map_err(|r| r.words))
    }

    fn statuses_again(&self) -> Receiver<Result<StatusesAnswer, String>> {
        self.on_thread(|rt| TicketRoutes::moves_typed(rt, true).map_err(|r| r.words))
    }

    fn add_instruction(&self, add: InstructionAdd) -> Receiver<Result<Instructions, String>> {
        self.on_thread(move |rt| {
            InstructRoutes::add_typed(rt, &add)
                .map(|o| o.instructions)
                .map_err(|e| e.refusal.words)
        })
    }

    fn edit_instruction(&self, edit: InstructionEdit) -> Receiver<Result<Instructions, String>> {
        self.on_thread(move |rt| {
            InstructRoutes::edit_typed(rt, &edit)
                .map(|o| o.instructions)
                .map_err(|e| e.refusal.words)
        })
    }

    fn remove_instruction(&self, id: i64) -> Receiver<Result<Instructions, String>> {
        self.on_thread(move |rt| {
            InstructRoutes::remove_typed(rt, id)
                .map(|o| o.instructions)
                .map_err(|e| e.refusal.words)
        })
    }

    fn pick_mine_instruction(&self, skill: String) -> Receiver<Result<Instructions, String>> {
        self.on_thread(move |rt| {
            InstructRoutes::mine_typed(rt, &skill)
                .map(|o| o.instructions)
                .map_err(|e| e.refusal.words)
        })
    }

    fn edit_learned_instruction(
        &self,
        scope: String,
        text: String,
    ) -> Receiver<Result<Instructions, String>> {
        self.on_thread(move |rt| {
            InstructRoutes::edit_learned_typed(rt, &scope, &text)
                .map(|o| o.instructions)
                .map_err(|e| e.refusal.words)
        })
    }

    fn remove_learned_instruction(&self, scope: String) -> Receiver<Result<Instructions, String>> {
        self.on_thread(move |rt| {
            InstructRoutes::remove_learned_typed(rt, &scope)
                .map(|o| o.instructions)
                .map_err(|e| e.refusal.words)
        })
    }

    fn ticket_draft(&self, key: String, name: String) -> Receiver<Result<TicketDraftFile, String>> {
        self.on_thread(move |rt| {
            InstructRoutes::draft_typed(&rt.state_dir, &key, &name).map_err(|r| r.words)
        })
    }

    fn needed_asks(&self) -> Receiver<Result<NeededAnswer, String>> {
        self.on_thread(|rt| {
            ChatRoutes::needed_typed(&rt.state_dir, &*rt.parts).map_err(|r| r.words)
        })
    }

    fn needed_press(&self, press: AskPress) -> Receiver<Result<Option<NeededOpened>, String>> {
        self.on_thread(move |rt| match press {
            AskPress::Open { id, how } => ChatRoutes::needed_open_typed(rt, &id, how)
                .map(Some)
                .map_err(|r| r.words),
            AskPress::Dismiss { id } => ChatRoutes::needed_dismiss_typed(rt, &id)
                .map(|()| None)
                .map_err(|r| r.words),
        })
    }

    fn newticket_draft(&self, chat: String) -> Receiver<Result<DraftRead, String>> {
        self.on_thread(move |rt| {
            ChatRoutes::draft_typed(&rt.state_dir, &*rt.parts, &chat).map_err(|r| r.words)
        })
    }

    fn newticket_press(
        &self,
        chat: String,
        version: Option<i64>,
        press: DraftPress,
    ) -> Receiver<Result<DraftSaid, String>> {
        self.on_thread(move |rt| {
            ChatRoutes::press_draft_typed(rt, &chat, version, &press)
                .map(|reply| reply.said)
                .map_err(|r| r.words)
        })
    }

    fn ticket_mark(&self, key: String, marks: Vec<Value>) -> Receiver<Result<String, String>> {
        self.on_thread(move |rt| {
            TicketRoutes::press_typed(rt, TicketButton::Mark { key: &key, marks }, None)
                .map(|o| o.message)
                .map_err(|e| e.refusal.words)
        })
    }

    fn ticket_build(&self, key: String) -> Receiver<Result<String, String>> {
        self.on_thread(move |rt| {
            TicketRoutes::press_typed(rt, TicketButton::Build(&key), None)
                .map(|o| o.message)
                .map_err(|e| e.refusal.words)
        })
    }

    fn tool_read(&self, path: String) -> Receiver<Told> {
        self.on_thread(move |rt| {
            let (status, body) = Backend::get(rt, &path);
            Self::told(status, body)
        })
    }

    fn tool_post(&self, path: String, body: Value) -> Receiver<Told> {
        self.on_thread(move |rt| {
            let (status, reply) = Backend::post(rt, &path, &body);
            Self::told(status, reply)
        })
    }

    fn changes(&self) -> Option<Receiver<()>> {
        let (send, receive) = std::sync::mpsc::sync_channel(1);
        let wake = self.wake.clone();
        self.runtime.set_change_hook(Arc::new(move || {
            let _ = send.try_send(());
            wake.now();
        }));
        Some(receive)
    }

    fn draw_lag(&self, key: &str, state: &str, gap_secs: i64) {
        let (key, state) = (key.to_string(), state.to_string());
        self.on_thread(move |rt| Self::record_draw_lag(&rt.state_dir, &key, &state, gap_secs));
    }

    fn drawn(&self) {
        self.runtime.drawn();
    }

    fn read_file(&self, path: PathBuf) -> Receiver<Result<Vec<u8>, ReadFileError>> {
        self.wake
            .on_thread(move || std::fs::read(&path).map_err(|why| ReadFileError(why.to_string())))
    }

    fn layout_store(&self, path: PathBuf) -> Box<dyn LayoutStore> {
        Box::new(crate::layoutstore::FileLayoutStore::new(path))
    }

    #[cfg(feature = "dev")]
    fn profile_store(&self, path: PathBuf) -> Box<dyn ProfileStore> {
        Box::new(crate::profilestore::FileProfileStore(path))
    }

    fn terminal_spawn(&self, cwd: PathBuf, size: ScreenSize) -> Result<u64, TerminalError> {
        self.terminal.spawn(&cwd, size)
    }

    fn terminal_write(&self, id: u64, bytes: Vec<u8>) {
        self.terminal.write(id, bytes);
    }

    fn terminal_resize(&self, id: u64, size: ScreenSize) {
        self.terminal.resize(id, size);
    }

    fn terminal_clear(&self, id: u64) {
        self.terminal.clear(id);
    }

    fn terminal_close(&self, id: u64) {
        self.terminal.close(id);
    }

    fn terminal_close_all(&self) {
        self.terminal.close_all();
    }

    fn terminal_snapshot(&self, id: u64, since_version: Option<u64>) -> Option<TerminalSnapshot> {
        self.terminal.snapshot(id, since_version)
    }

    fn terminal_folders(&self) -> Vec<TerminalFolder> {
        self.terminal.folders()
    }
}

#[cfg(test)]
#[path = "tests/backend.rs"]
mod tests;
