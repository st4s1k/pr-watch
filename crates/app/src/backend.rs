use crate::localterminal::LocalTerminal;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::sync::Arc;

use prw_action::action::{Button, LoopButton, TicketButton};
use prw_answers::accounts::SignInSend;
use prw_answers::actions::StagesTarget;
use prw_answers::chat::{ChatPress, ChatPressOutcome, ThreadAnswer, TicketChatsAnswer};
use prw_answers::claudetool::{ClaudeAnswer, How, SwitchOutcome};
use prw_answers::instructions::{
    InstructionAdd, InstructionEdit, InstructionReply, TicketDraftFile,
};
use prw_answers::newticket::{
    AskPress, DraftPress, DraftRead, DraftSaid, NeededAnswer, NeededOpened,
};
use prw_answers::queue::{QueueOutcome, QueuePress};
use prw_answers::repostool::{ReposAnswer, ReposPress, ReposPressOutcome};
use prw_answers::ticketpictures::{PictureSize, TicketPicture};
use prw_answers::tickets::StatusesAnswer;
use prw_answers::undo::UndoList;
use prw_answers::uninstall::{Removed, UninstallAsk};
use prw_answers::whatsnew::WhatsNewAsk;
use prw_backend::accountspress::AccountRoutes;
use prw_backend::action::Buttons;
use prw_backend::cards::CardRoutes;
use prw_backend::chatroutes::ChatRoutes;
use prw_backend::historyroutes::HistoryRoutes;
use prw_backend::installpress::InstallPress;
use prw_backend::instructroutes::InstructRoutes;
use prw_backend::keyspress::KeyRoutes;
use prw_backend::lookpress::LookPress;
use prw_backend::maproutes::MapRoutes;
use prw_backend::mergepress::MergePress;
use prw_backend::reports::Reports;
use prw_backend::repospress::RepoRoutes;
use prw_backend::reviewpress::ReviewPress;
use prw_backend::runs::RunPicker;
use prw_backend::sessions::SessionRoutes;
use prw_backend::settingspress::SettingsPress;
use prw_backend::slices::SliceStore;
use prw_backend::tickets::TicketRoutes;
use prw_backend::toolspress::ToolRoutes;
use prw_backend::updatepress::UpdatePress;
use prw_backend::usagepress::UsagePress;
use prw_backend::welcomepress::WelcomeRoutes;
use prw_backend::AppRuntime;
use prw_core::process;
use prw_types::prkey::{PrKey, PrNumber};
use prw_window::accounts::{Access, Accounts};
use prw_window::activity::{ActivityAnswer, ActivityAsk};
use prw_window::addrepo::SeenRepo;
use prw_window::appearance::Appearance;
use prw_window::chataddress::ChatAddress;
use prw_window::claimask::ClaimQuestion;
use prw_window::did::{DidPanel, DidPicker};
use prw_window::errors::{Acknowledge, ErrorsAnswer, Reveal, Summary};
use prw_window::expand::Comments;
use prw_window::fields::Fields;
use prw_window::health::Health;
use prw_window::history::HistoryAnswer;
use prw_window::layout::LayoutStore;
use prw_window::logs::{LogsAnswer, LogsAsk};
use prw_window::merged::{MergedAnswer, MergedPress, MergedPressed};
use prw_window::myprs::MyPrs;
use prw_window::panel::{PanelAnswer, PanelPress};
#[cfg(feature = "dev")]
use prw_window::profile::ProfileStore;
use prw_window::prw::{CardAction, Prw, ReadFileError};
use prw_window::queue::QueueAnswer;
use prw_window::rebaseask::RebaseFacts;
use prw_window::recent::{RecentAnswer, RecentAsk};
use prw_window::reviewnow::Pressed;
use prw_window::reviews::Reviews;
use prw_window::sessions::{Screen, ScreenSize, SessionsAnswer};
use prw_window::stages::{StagesAnswer, REVIEW, TICKET};
use prw_window::terminaldata::{TerminalError, TerminalFolder, TerminalSnapshot};
use prw_window::tickets::{Tickets, TicketsRead};
use prw_window::updateline::UpdateLine;
use prw_window::usage::UsageAnswer;
use prw_window::wake::Wake;
use prw_window::welcome::Welcome;
use prw_window::whatsnew::WhatsNew;
use serde_json::{json, Value};

use crate::backendpress::BackendPress;

pub struct BackendPrw {
    pub(crate) runtime: Arc<AppRuntime>,
    pub(crate) wake: Wake,
    terminal: LocalTerminal,
}

struct DevRoutes;

#[cfg(feature = "dev")]
impl DevRoutes {
    fn sessions(
        rt: &Arc<AppRuntime>,
        page: usize,
    ) -> Result<SessionsAnswer, prw_answers::refusal::Refusal> {
        match crate::devchat::DevChatApi::for_tools(&rt.state_dir) {
            Some(dev) => dev.sessions(rt.parts.sessions(), page),
            None => SessionRoutes::list_typed(&rt.state_dir, &*rt.parts, page),
        }
    }

    fn screen(
        rt: &Arc<AppRuntime>,
        id: &str,
        since: &str,
    ) -> Result<Screen, prw_answers::refusal::Refusal> {
        crate::devchat::DevChatApi::for_tools(&rt.state_dir)
            .and_then(|dev| dev.session_screen(id, since))
            .unwrap_or_else(|| SessionRoutes::screen_typed(&rt.state_dir, &*rt.parts, id, since))
    }

    fn size(
        rt: &Arc<AppRuntime>,
        id: &str,
        cols: u16,
        rows: u16,
    ) -> Result<ScreenSize, prw_answers::refusal::Refusal> {
        crate::devchat::DevChatApi::for_tools(&rt.state_dir)
            .and_then(|dev| dev.session_size(id, cols, rows))
            .unwrap_or_else(|| SessionRoutes::size_typed(&*rt.parts, id, cols, rows))
    }

    fn keys(
        rt: &Arc<AppRuntime>,
        id: &str,
        keys: &str,
    ) -> Result<(), prw_answers::refusal::Refusal> {
        crate::devchat::DevChatApi::for_tools(&rt.state_dir)
            .and_then(|dev| dev.session_keys(id, keys))
            .unwrap_or_else(|| SessionRoutes::keys_typed(&*rt.parts, id, keys))
    }

    fn chat_read(
        rt: &Arc<AppRuntime>,
        id: &str,
        since: i64,
    ) -> Result<ThreadAnswer, prw_answers::refusal::Refusal> {
        crate::devchat::DevChatApi::for_tools(&rt.state_dir)
            .and_then(|dev| dev.read_chat(id, since))
            .unwrap_or_else(|| ChatRoutes::read_typed(&rt.state_dir, &*rt.parts, id, since))
    }

    fn chat_press(
        rt: &Arc<AppRuntime>,
        press: &ChatPress,
    ) -> Result<ChatPressOutcome, prw_answers::refusal::Refusal> {
        crate::devchat::DevChatApi::for_tools(&rt.state_dir)
            .and_then(|dev| dev.handle_press(press))
            .unwrap_or_else(|| ChatRoutes::press_typed(rt, press))
    }
}

#[cfg(not(feature = "dev"))]
impl DevRoutes {
    fn sessions(
        rt: &Arc<AppRuntime>,
        page: usize,
    ) -> Result<SessionsAnswer, prw_answers::refusal::Refusal> {
        SessionRoutes::list_typed(&rt.state_dir, &*rt.parts, page)
    }

    fn screen(
        rt: &Arc<AppRuntime>,
        id: &str,
        since: &str,
    ) -> Result<Screen, prw_answers::refusal::Refusal> {
        SessionRoutes::screen_typed(&rt.state_dir, &*rt.parts, id, since)
    }

    fn size(
        rt: &Arc<AppRuntime>,
        id: &str,
        cols: u16,
        rows: u16,
    ) -> Result<ScreenSize, prw_answers::refusal::Refusal> {
        SessionRoutes::size_typed(&*rt.parts, id, cols, rows)
    }

    fn keys(
        rt: &Arc<AppRuntime>,
        id: &str,
        keys: &str,
    ) -> Result<(), prw_answers::refusal::Refusal> {
        SessionRoutes::keys_typed(&*rt.parts, id, keys)
    }

    fn chat_read(
        rt: &Arc<AppRuntime>,
        id: &str,
        since: i64,
    ) -> Result<ThreadAnswer, prw_answers::refusal::Refusal> {
        ChatRoutes::read_typed(&rt.state_dir, &*rt.parts, id, since)
    }

    fn chat_press(
        rt: &Arc<AppRuntime>,
        press: &ChatPress,
    ) -> Result<ChatPressOutcome, prw_answers::refusal::Refusal> {
        ChatRoutes::press_typed(rt, press)
    }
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

    fn on_thread<T: Send + 'static>(
        &self,
        ask: impl FnOnce(&Arc<AppRuntime>) -> T + Send + 'static,
    ) -> Receiver<T> {
        let runtime = Arc::clone(&self.runtime);
        self.wake
            .on_thread(move || process::beside_the_check(|| ask(&runtime)))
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
        self.on_thread(|rt| {
            if let Some(my_prs) = rt.fresh_slices().and_then(|kept| kept.my_prs.clone()) {
                return Ok(SliceStore::stamp_my_prs(&rt.state_dir, my_prs));
            }
            CardRoutes::my_prs_typed(&rt.state_dir, &rt.registry, &*rt.parts, Some(rt))
                .map_err(|r| r.words)
        })
    }

    fn reviews(&self) -> Receiver<Result<Reviews, String>> {
        self.on_thread(|rt| {
            if let Some(reviews) = rt.fresh_slices().and_then(|kept| kept.reviews.clone()) {
                return Ok(reviews);
            }
            CardRoutes::reviews_typed(&rt.state_dir, &rt.registry, &*rt.parts, Some(rt))
                .map_err(|r| r.words)
        })
    }

    fn queue(&self) -> Receiver<Result<QueueAnswer, String>> {
        self.on_thread(|rt| {
            if let Some(queue) = rt.slices.load().queue.clone() {
                return Ok(queue);
            }
            CardRoutes::queue_typed(&rt.state_dir, &rt.registry, &*rt.parts, Some(rt))
                .map_err(|r| r.words)
        })
    }

    fn panel(&self) -> Receiver<Result<PanelAnswer, String>> {
        self.on_thread(|rt| {
            if let Some(panel) = rt.slices.load().panel.clone() {
                return Ok(panel);
            }
            CardRoutes::panel_typed(&rt.state_dir, &rt.registry, &*rt.parts, Some(rt))
                .map_err(|r| r.words)
        })
    }

    fn panel_press(&self, press: PanelPress) -> Receiver<Result<String, String>> {
        self.on_thread(move |rt| BackendPress::press_panel_sync(rt, press).map_err(|r| r.words))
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
        self.on_thread(|rt| {
            let ui = rt
                .slices
                .load()
                .ui
                .clone()
                .unwrap_or_else(|| LookPress::look_typed(&rt.state_dir));
            Ok(Appearance::from_look(&ui))
        })
    }

    fn keep_look(&self, look: Appearance) -> Receiver<Result<String, String>> {
        self.on_thread(move |rt| {
            LookPress::save_typed(rt, &look.to_look())
                .map(|_| String::new())
                .map_err(|r| r.words)
        })
    }

    fn update_line(&self) -> Receiver<Result<UpdateLine, String>> {
        self.on_thread(|rt| {
            UpdatePress::line_typed(&rt.state_dir, &*rt.parts, Some(rt)).map_err(|r| r.words)
        })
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

    fn merged_press(&self, press: MergedPress) -> Receiver<Result<MergedPressed, String>> {
        self.on_thread(move |rt| MergePress::merged_press_typed(rt, &press).map_err(|r| r.words))
    }

    fn recent(&self, ask: RecentAsk) -> Receiver<Result<RecentAnswer, String>> {
        self.on_thread(move |rt| {
            CardRoutes::recent_typed(&rt.state_dir, &rt.registry, &*rt.parts, Some(rt), &ask)
                .map_err(|r| r.words)
        })
    }

    fn update_now(&self) -> Receiver<Result<String, String>> {
        self.on_thread(|rt| UpdatePress::apply_install_typed(rt).map_err(|r| r.words))
    }

    fn install_plus(&self) -> Receiver<Result<Option<PathBuf>, String>> {
        self.on_thread(|rt| UpdatePress::install_plus_done_typed(rt).map_err(|r| r.words))
    }

    fn update_check(&self) -> Receiver<Result<String, String>> {
        self.on_thread(|rt| match UpdatePress::check_typed(rt) {
            Ok(done) => Ok(done.message),
            Err((_, done)) => Err(done.message),
        })
    }

    fn whats_new(&self, version: String) -> Receiver<Result<WhatsNew, String>> {
        self.on_thread(move |rt| {
            Ok(UpdatePress::whatsnew_typed(
                &*rt.parts,
                &WhatsNewAsk::At(version),
            ))
        })
    }

    fn news_since_seen(&self) -> Receiver<Result<Option<WhatsNew>, String>> {
        self.on_thread(|rt| UpdatePress::news_since_seen(rt).map_err(|r| r.words))
    }

    fn news_seen(&self) -> Receiver<Result<String, String>> {
        self.on_thread(|rt| UpdatePress::news_seen(rt).map_err(|r| r.words))
    }

    fn card_action(&self, action: CardAction) -> Receiver<Result<String, String>> {
        self.on_thread(move |rt| BackendPress::press_action(rt, action).map_err(|r| r.words))
    }

    fn review_now(
        &self,
        pr: prw_types::PrKey,
        auto: bool,
        ask: prw_types::AskFor,
    ) -> Receiver<Result<Pressed, String>> {
        self.on_thread(move |rt| {
            ReviewPress::review_now_typed(rt, pr, auto, ask)
                .map_err(|r| r.line_or_message().to_string())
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
            RepoRoutes::seen_typed(&rt.state_dir, &*rt.parts)
                .map(|answer| answer.repos)
                .map_err(|r| r.words)
        })
    }

    fn add_repo(&self, repo: String) -> Receiver<Result<String, String>> {
        self.on_thread(move |rt| RepoRoutes::add_typed(rt, &repo).map_err(|r| r.words))
    }

    fn accounts(&self) -> Receiver<Result<Accounts, String>> {
        self.on_thread(|rt| {
            AccountRoutes::settings_typed(&rt.state_dir, &*rt.parts, Some(&rt.sign_in))
                .map_err(|r| r.words)
        })
    }

    fn fields(&self) -> Receiver<Result<Fields, String>> {
        self.fields_found(String::new())
    }

    fn fields_found(&self, find: String) -> Receiver<Result<Fields, String>> {
        self.on_thread(move |rt| {
            AccountRoutes::fields_typed(&rt.state_dir, &*rt.parts, find.trim()).map_err(|r| r.words)
        })
    }

    fn set_setting(&self, key: String, value: String) -> Receiver<Result<String, String>> {
        self.on_thread(move |rt| {
            AccountRoutes::set_typed(rt, &key, &json!(value))
                .map(|saved| saved.message)
                .map_err(|refused| refused.message)
        })
    }

    fn save_github_token(&self, host: String, token: String) -> Receiver<Result<String, String>> {
        self.on_thread(move |rt| {
            AccountRoutes::github_token_typed(rt, &host, &token).map_err(|r| r.words)
        })
    }

    fn sign_in_target(&self, target: String) -> Receiver<Result<String, String>> {
        self.on_thread(move |rt| {
            AccountRoutes::sign_in_target_typed(rt, &target)
                .map(|_| String::new())
                .map_err(|r| r.words)
        })
    }

    fn send_sign_in_code(&self, target: String, code: String) -> Receiver<Result<String, String>> {
        self.on_thread(move |rt| {
            AccountRoutes::sign_in_code_typed(rt, &target, &SignInSend::Code(code))
                .map(|_| String::new())
                .map_err(|r| r.words)
        })
    }

    fn send_sign_in_enter(&self, target: String) -> Receiver<Result<String, String>> {
        self.on_thread(move |rt| {
            AccountRoutes::sign_in_code_typed(rt, &target, &SignInSend::Enter)
                .map(|_| String::new())
                .map_err(|r| r.words)
        })
    }

    fn cancel_sign_in(&self, target: String) -> Receiver<Result<String, String>> {
        self.on_thread(move |rt| {
            AccountRoutes::sign_in_cancel_typed(rt, &target).map_err(|r| r.words)
        })
    }

    fn check_access(&self) -> Receiver<Result<Access, String>> {
        self.on_thread(|rt| {
            AccountRoutes::access_typed(&rt.state_dir, &*rt.parts).map_err(|r| r.words)
        })
    }

    fn test_jira(
        &self,
        site: String,
        email: String,
        token: String,
    ) -> Receiver<Result<String, String>> {
        self.on_thread(move |rt| {
            AccountRoutes::jira_test_typed(rt, &site, &email, &token).map_err(|r| r.words)
        })
    }

    fn save_jira_login(&self, email: String, token: String) -> Receiver<Result<String, String>> {
        self.on_thread(move |rt| {
            AccountRoutes::jira_login_typed(rt, &email, &token).map_err(|r| r.words)
        })
    }

    fn keys(&self) -> Receiver<Result<BTreeMap<String, String>, String>> {
        self.on_thread(|rt| {
            KeyRoutes::read_typed(&rt.state_dir)
                .map(|answer| answer.keys)
                .map_err(|r| r.words)
        })
    }

    fn keep_keys(&self, keys: BTreeMap<String, String>) -> Receiver<Result<String, String>> {
        self.on_thread(move |rt| KeyRoutes::keep_typed(rt, &keys).map_err(|r| r.words))
    }

    fn welcome(&self) -> Receiver<Result<Welcome, String>> {
        self.on_thread(|rt| {
            WelcomeRoutes::welcome_typed(&rt.state_dir, &*rt.parts).map_err(|r| r.words)
        })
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

    fn errors_summary(&self) -> Receiver<Result<Summary, String>> {
        self.on_thread(|rt| Reports::summary_typed(&rt.state_dir, Some(rt)).map_err(|r| r.words))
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
        self.on_thread(move |rt| DevRoutes::sessions(rt, page).map_err(|r| r.words))
    }

    fn session_screen(&self, id: String, since: String) -> Receiver<Result<Screen, String>> {
        self.on_thread(move |rt| DevRoutes::screen(rt, &id, &since).map_err(|r| r.words))
    }

    fn session_size(
        &self,
        id: String,
        cols: u16,
        rows: u16,
    ) -> Receiver<Result<ScreenSize, String>> {
        self.on_thread(move |rt| DevRoutes::size(rt, &id, cols, rows).map_err(|r| r.words))
    }

    fn session_keys(&self, id: String, keys: String) -> Receiver<Result<String, String>> {
        self.on_thread(move |rt| {
            DevRoutes::keys(rt, &id, &keys)
                .map(|()| String::new())
                .map_err(|r| r.words)
        })
    }

    fn chat_read(&self, id: String, since: i64) -> Receiver<Result<ThreadAnswer, String>> {
        self.on_thread(move |rt| DevRoutes::chat_read(rt, &id, since).map_err(|r| r.words))
    }

    fn chat_press(&self, press: ChatPress) -> Receiver<Result<ChatPressOutcome, String>> {
        self.on_thread(move |rt| DevRoutes::chat_press(rt, &press).map_err(|r| r.words))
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

    fn ticket_pictures(&self, key: String) -> Receiver<Result<Vec<TicketPicture>, String>> {
        self.on_thread(move |rt| {
            TicketRoutes::pictures_typed(&*rt.parts, &key).map_err(|r| r.words)
        })
    }

    fn ticket_picture(&self, id: String, size: PictureSize) -> Receiver<Result<Vec<u8>, String>> {
        self.on_thread(move |rt| {
            TicketRoutes::picture_typed(&*rt.parts, &id, size).map_err(|r| r.words)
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

    fn add_instruction(&self, add: InstructionAdd) -> Receiver<Result<InstructionReply, String>> {
        self.on_thread(move |rt| {
            Ok(BackendPress::instruction_reply(InstructRoutes::add_typed(
                rt, &add,
            )))
        })
    }

    fn edit_instruction(
        &self,
        edit: InstructionEdit,
    ) -> Receiver<Result<InstructionReply, String>> {
        self.on_thread(move |rt| {
            Ok(BackendPress::instruction_reply(InstructRoutes::edit_typed(
                rt, &edit,
            )))
        })
    }

    fn remove_instruction(&self, id: i64) -> Receiver<Result<InstructionReply, String>> {
        self.on_thread(move |rt| {
            Ok(BackendPress::instruction_reply(
                InstructRoutes::remove_typed(rt, id),
            ))
        })
    }

    fn pick_mine_instruction(&self, skill: String) -> Receiver<Result<InstructionReply, String>> {
        self.on_thread(move |rt| {
            Ok(BackendPress::instruction_reply(InstructRoutes::mine_typed(
                rt, &skill,
            )))
        })
    }

    fn edit_learned_instruction(
        &self,
        scope: String,
        text: String,
    ) -> Receiver<Result<InstructionReply, String>> {
        self.on_thread(move |rt| {
            Ok(BackendPress::instruction_reply(
                InstructRoutes::edit_learned_typed(rt, &scope, &text),
            ))
        })
    }

    fn remove_learned_instruction(
        &self,
        scope: String,
    ) -> Receiver<Result<InstructionReply, String>> {
        self.on_thread(move |rt| {
            Ok(BackendPress::instruction_reply(
                InstructRoutes::remove_learned_typed(rt, &scope),
            ))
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

    fn repos_tool(&self) -> Receiver<Result<ReposAnswer, String>> {
        self.on_thread(|rt| ToolRoutes::repos_typed(&rt.state_dir, &*rt.parts).map_err(|r| r.words))
    }

    fn repos_tool_press(&self, press: ReposPress) -> Receiver<Result<ReposPressOutcome, String>> {
        self.on_thread(move |rt| Ok(ToolRoutes::repos_press_typed(rt, &press)))
    }

    fn claude_tool(&self) -> Receiver<Result<ClaudeAnswer, String>> {
        self.on_thread(|rt| ToolRoutes::claude_typed(&rt.state_dir).map_err(|r| r.words))
    }

    fn claude_how(&self, name: String) -> Receiver<Result<How, String>> {
        self.on_thread(move |rt| ToolRoutes::how_typed(&rt.state_dir, &name).map_err(|r| r.words))
    }

    fn claude_switch(&self, which: String, on: bool) -> Receiver<Result<SwitchOutcome, String>> {
        self.on_thread(move |rt| ToolRoutes::switch_typed(rt, &which, on).map_err(|r| r.words))
    }

    fn claude_reveal(&self, name: String, file: String) -> Receiver<Result<String, String>> {
        self.on_thread(move |rt| ToolRoutes::reveal_typed(rt, &name, &file).map_err(|r| r.words))
    }

    fn claude_rules(&self) -> Receiver<Result<String, String>> {
        self.on_thread(|rt| ToolRoutes::rules_typed(rt).map_err(|r| r.words))
    }

    fn undo_list(&self) -> Receiver<Result<UndoList, String>> {
        self.on_thread(|rt| ToolRoutes::undo_typed(&rt.state_dir, &*rt.parts).map_err(|r| r.words))
    }

    fn undo_rollback(&self, mark: String) -> Receiver<Result<String, String>> {
        self.on_thread(move |rt| {
            SettingsPress::rollback_message_typed(rt, &mark).map_err(|r| r.words)
        })
    }

    fn uninstall(&self, ask: UninstallAsk) -> Receiver<Result<Removed, String>> {
        self.on_thread(move |rt| {
            rt.block_on(InstallPress::uninstall_typed(Arc::clone(rt), &ask))
                .map_err(|r| r.words)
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
        self.on_thread(move |rt| {
            BackendPress::record_draw_lag(&rt.state_dir, &key, &state, gap_secs);
        });
    }

    fn drawn(&self) {
        self.runtime.drawn();
    }

    fn read_file(&self, path: PathBuf) -> Receiver<Result<Vec<u8>, ReadFileError>> {
        self.wake
            .on_thread(move || std::fs::read(&path).map_err(|why| ReadFileError(why.to_string())))
    }

    fn open_path(&self, path: PathBuf) -> Receiver<Result<String, String>> {
        self.wake.on_thread(move || {
            ChatAddress::open_file(&path)
                .map(|()| String::new())
                .map_err(|why| why.to_string())
        })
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
