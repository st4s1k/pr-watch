use crate::accounts::{Access, Accounts};
use crate::activity::{ActivityAnswer, ActivityAsk};
use crate::addrepo::SeenRepo;
use crate::appearance::Appearance;
use crate::claimask::ClaimQuestion;
use crate::did::{DidPanel, DidPicker};
use crate::errors::{Acknowledge, ErrorsAnswer, Reveal};
use crate::expand::Comments;
use crate::fields::Fields;
use crate::health::Health;
use crate::history::HistoryAnswer;
use crate::layout::{LayoutStore, MemLayoutStore};
use crate::logs::{LogsAnswer, LogsAsk};
use crate::merged::{MergedAnswer, MergedPress};
use crate::minepress::{MinePress, MinePressUi};
use crate::myprs::MyPrs;
use crate::panel::{PanelAnswer, PanelPress};
use crate::pending::{Control, Flight, Intent, Listed};
#[cfg(feature = "dev")]
use crate::profile::{MemProfileStore, ProfileStore};
use crate::queue::QueueAnswer;
use crate::queuepress::{QueuePress, QueuePressUi};
use crate::rebaseask::RebaseFacts;
use crate::recent::{RecentAnswer, RecentAsk};
use crate::reviewnow::Pressed;
use crate::reviews::Reviews;
use crate::sessions::{Screen, ScreenSize, SessionsAnswer};
use crate::stages::StagesAnswer;
use crate::terminaldata::{TerminalError, TerminalFolder, TerminalSnapshot};
use crate::tickets::{Tickets, TicketsRead};
use crate::updateline::{InstallDone, UpdateLine};
use crate::usage::UsageAnswer;
use crate::welcome::Welcome;
use crate::whatsnew::WhatsNew;
use prw_answers::chat::{ChatPress, ChatPressOutcome, ThreadAnswer, TicketChatsAnswer};
use prw_answers::claudetool::{ClaudeAnswer, How, SwitchOutcome};
use prw_answers::instructions::{
    InstructionAdd, InstructionEdit, InstructionReply, TicketDraftFile,
};
pub use prw_answers::newticket::AskPress;
use prw_answers::newticket::{DraftPress, DraftRead, DraftSaid, NeededAnswer, NeededOpened};
use prw_answers::queue::QueueOutcome;
use prw_answers::repostool::{ReposAnswer, ReposPress, ReposPressOutcome};
use prw_answers::tickets::StatusesAnswer;
pub use prw_answers::tickets::TicketPress;
use prw_answers::undo::UndoList;
use prw_answers::uninstall::{Removed, UninstallAsk};
use prw_types::prkey::{PrKey, PrNumber};
use prw_types::StateVersion;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct ReadFileError(pub String);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CardAction {
    AutoFix {
        key: String,
        repo: String,
        number: PrNumber,
        on: bool,
    },
    AutoPush {
        key: String,
        repo: String,
        number: PrNumber,
        on: bool,
    },
    Press {
        key: String,
        repo: String,
        number: PrNumber,
        word: String,
        auto: bool,
    },
    Start {
        key: String,
        repo: String,
        number: PrNumber,
    },
    Approve {
        key: String,
        repo: String,
        number: PrNumber,
        head: String,
    },
    Session {
        id: String,
        repo: Option<String>,
        pr: Option<PrNumber>,
        key: String,
        word: String,
    },
    Busy {
        key: String,
        repo: String,
        number: PrNumber,
        how: String,
        always: bool,
    },
    HeldMine {
        key: String,
    },
    ReviewNow {
        key: String,
        repo: String,
        number: PrNumber,
        auto: bool,
    },
    ReviewResume {
        key: String,
        repo: String,
        number: PrNumber,
        force: bool,
    },
    PrAutoReview {
        key: String,
        repo: String,
        number: PrNumber,
        on: bool,
    },
    Ticket {
        key: String,
        version: Option<StateVersion>,
        press: TicketPress,
    },
    Mine {
        key: String,
        repo: String,
        number: PrNumber,
        press: MinePress,
    },
    RepoAutoReview {
        repo: String,
        on: bool,
    },
    AutoReview {
        on: bool,
    },
    Queue {
        press: QueuePress,
    },
}

pub struct TicketPressUi;

impl TicketPressUi {
    pub fn control(press: &TicketPress) -> Control {
        let word = match press {
            TicketPress::Auto { .. } => return Control::TicketAuto,
            TicketPress::Choose {
                question, choice, ..
            } => return Control::Ticket(format!("choose:{question}:{choice}")),
            TicketPress::Stop => "stop",
            TicketPress::Start { .. } => "start",
            TicketPress::Unclaim => "unclaim",
            TicketPress::Mine => "mine",
            TicketPress::JiraMove { yes: true, .. } => "move",
            TicketPress::JiraMove { yes: false, .. } => "not-now",
            TicketPress::Build => "build",
            TicketPress::Answer { .. } => "answer",
            TicketPress::Steps { does, step } => {
                return Control::Ticket(match does.as_str() {
                    "done" => "steps-done".into(),
                    "give" => format!("step-give:{step}"),
                    _ => format!("step-tick:{step}"),
                })
            }
            TicketPress::QuestionDismiss { id } => {
                return Control::Ticket(format!("question-dismiss:{id}"));
            }
        };
        Control::Ticket(word.to_string())
    }

    pub fn intent(press: &TicketPress) -> Intent {
        let words = match press {
            TicketPress::Auto { on } => return Intent::On(*on),
            TicketPress::Answer { text } => return Intent::Picked(text.clone()),
            TicketPress::Stop => "Stopping\u{2026}",
            TicketPress::Start { full: Some(_) } | TicketPress::Mine => "Starting\u{2026}",
            TicketPress::Start { full: None } => "Resuming\u{2026}",
            TicketPress::Unclaim => "Claiming\u{2026}",
            TicketPress::JiraMove { yes: true, .. } => "Moving\u{2026}",
            TicketPress::Steps { does, .. } if does == "done" => "Moving\u{2026}",
            TicketPress::Build => "Building\u{2026}",
            TicketPress::JiraMove { yes: false, .. }
            | TicketPress::Choose { .. }
            | TicketPress::Steps { .. } => "Sending\u{2026}",
            TicketPress::QuestionDismiss { .. } => "Dismissing\u{2026}",
        };
        Intent::Words(words)
    }
}

impl CardAction {
    #[must_use]
    pub fn with_auto_review(mut self) -> CardAction {
        if let CardAction::ReviewNow { auto, .. } | CardAction::Press { auto, .. } = &mut self {
            *auto = true;
        }
        self
    }

    pub fn keys(&self) -> Vec<(Control, String)> {
        let word = |word: &str, target: &String| (Control::Word(word.to_string()), target.clone());
        let in_each_list = |word: &str, target: &String| {
            [Control::Word, Control::Review, Control::Queue]
                .map(|control| (control(word.to_string()), target.clone()))
                .to_vec()
        };
        let one = match self {
            CardAction::AutoFix { key, .. } => (Control::AutoFix, key.clone()),
            CardAction::AutoPush { key, .. } => (Control::AutoPush, key.clone()),
            CardAction::RepoAutoReview { repo, .. } => (Control::RepoAutoReview, repo.clone()),
            CardAction::AutoReview { .. } => (Control::AutoReview, String::new()),
            CardAction::PrAutoReview { key, .. } => {
                return [Listed::MyPrs, Listed::Reviews]
                    .map(|list| (Control::PrAutoReview(list), key.clone()))
                    .to_vec()
            }
            CardAction::Press { key, word: w, .. } => return in_each_list(w, key),
            CardAction::Session { id, word: w, .. } => (Control::Session(w.clone()), id.clone()),
            CardAction::Busy { key, .. } => (Control::Review("busy".into()), key.clone()),
            CardAction::HeldMine { key } => return in_each_list("held-mine", key),
            CardAction::ReviewNow { key, .. } => {
                (Control::Review("review-now".into()), key.clone())
            }
            CardAction::ReviewResume { key, .. } => {
                (Control::Review("review-resume".into()), key.clone())
            }
            CardAction::Start { key, .. } => word("start", key),
            CardAction::Approve { key, .. } => (Control::Review("approve".into()), key.clone()),
            CardAction::Mine {
                press: MinePress::Rebase { keys },
                ..
            } => {
                return keys
                    .iter()
                    .map(|key| (Control::Rebase, key.clone()))
                    .collect()
            }
            CardAction::Mine { key, press, .. } => (press.control(), key.clone()),
            CardAction::Ticket { key, press, .. } => {
                let mut keys = vec![(TicketPressUi::control(press), key.clone())];
                if *press == TicketPress::Stop {
                    keys.push(word("ticket-stop", key));
                } else if *press == TicketPress::Unclaim {
                    keys.push(word("ticket-unclaim", key));
                }
                return keys;
            }
            CardAction::Queue { press } => return press.keys(),
        };
        vec![one]
    }

    pub fn intent(&self) -> Option<Intent> {
        match self {
            CardAction::AutoFix { on, .. }
            | CardAction::AutoPush { on, .. }
            | CardAction::RepoAutoReview { on, .. }
            | CardAction::AutoReview { on }
            | CardAction::PrAutoReview { on, .. } => Some(Intent::On(*on)),
            CardAction::Ticket { press, .. } => Some(TicketPressUi::intent(press)),
            CardAction::Mine { press, .. } => press.intent(),
            CardAction::Press { word, .. } | CardAction::Session { word, .. } => {
                Some(Intent::Words(Self::pressing(word)))
            }
            CardAction::Start { .. } => Some(Intent::Words("Starting\u{2026}")),
            CardAction::Approve { .. } => Some(Intent::Words("Approving\u{2026}")),
            CardAction::Busy { how, .. } if how == "wait" => Some(Intent::Words("Queuing\u{2026}")),
            CardAction::Busy { .. } => Some(Intent::Words(Self::pressing("review-now"))),
            CardAction::HeldMine { .. } => Some(Intent::Words("Opening\u{2026}")),
            CardAction::ReviewNow { .. } => Some(Intent::Words("Queuing\u{2026}")),
            CardAction::ReviewResume { .. } => Some(Intent::Words("Resuming\u{2026}")),
            CardAction::Queue { press } => Some(press.intent()),
        }
    }

    pub fn send(self, prw: &dyn Prw) -> Box<dyn Flight> {
        match self {
            CardAction::ReviewNow {
                repo, number, auto, ..
            } => {
                let pr = repo
                    .parse()
                    .map_or_else(|_| PrKey::empty(number), |name| PrKey::new(name, number));
                Box::new(prw.review_now(pr, auto))
            }
            CardAction::ReviewResume {
                repo,
                number,
                force,
                ..
            } => {
                let pr = repo
                    .parse()
                    .map_or_else(|_| PrKey::empty(number), |name| PrKey::new(name, number));
                Box::new(prw.review_resume(pr, force))
            }
            CardAction::Queue { press } => Box::new(prw.queue_press(press)),
            action => Box::new(prw.card_action(action)),
        }
    }

    fn pressing(word: &str) -> &'static str {
        match word {
            "conflict-solve" => "Solving\u{2026}",
            "review-now" | "review-mine" => "Starting the review\u{2026}",
            "merge-again" => "Merging\u{2026}",
            "check-again" => "Trying the fix again\u{2026}",
            "pr-push" => "Pushing\u{2026}",
            "pr-ready" => "Marking it ready\u{2026}",
            "review-stop" | "pr-stop" | "ticket-stop" => "Stopping\u{2026}",
            "review-pause" => "Pausing\u{2026}",
            "review-resume" | "pr-resume" => "Resuming\u{2026}",
            "quiet-move" => "Moving\u{2026}",
            "review-close" | "end-rogue" | "session-end" => "Ending\u{2026}",
            "export" => "Exporting\u{2026}",
            _ => "Sending\u{2026}",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Told {
    pub ok: bool,
    pub body: serde_json::Value,
}

impl Told {
    pub fn failed(why: &str) -> Told {
        Told {
            ok: false,
            body: serde_json::json!({"message": why}),
        }
    }

    pub fn message(&self) -> String {
        self.body["message"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    }

    pub fn read<T: serde::de::DeserializeOwned>(&self, key: &str) -> Result<T, ToldError> {
        let part = if key.is_empty() {
            &self.body
        } else {
            &self.body[key]
        };
        serde_json::from_value(part.clone()).map_err(|why| ToldError::Unread {
            what: if key.is_empty() { "tool" } else { key }.to_string(),
            why,
        })
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ToldError {
    #[error("could not read the {what} answer: {why}")]
    Unread {
        what: String,
        why: serde_json::Error,
    },
}
pub(crate) fn never<T>() -> Receiver<T> {
    std::sync::mpsc::sync_channel(0).1
}

fn no_answer<T>(value: T) -> Receiver<T> {
    let (send, receive) = std::sync::mpsc::sync_channel(1);
    let _ = send.send(value);
    receive
}

pub trait Prw {
    fn check_now(&self) -> Receiver<Result<String, String>> {
        never()
    }

    fn my_prs(&self) -> Receiver<Result<MyPrs, String>> {
        never()
    }

    fn reviews(&self) -> Receiver<Result<Reviews, String>> {
        never()
    }

    fn queue(&self) -> Receiver<Result<QueueAnswer, String>> {
        never()
    }

    fn panel(&self) -> Receiver<Result<PanelAnswer, String>> {
        no_answer(Err("no answer".into()))
    }

    fn panel_press(&self, _press: PanelPress) -> Receiver<Result<String, String>> {
        never()
    }

    fn usage(&self) -> Receiver<Result<UsageAnswer, String>> {
        never()
    }

    fn card_action(&self, _action: CardAction) -> Receiver<Result<String, String>> {
        never()
    }

    fn review_now(&self, _pr: PrKey, _auto: bool) -> Receiver<Result<Pressed, String>> {
        never()
    }

    fn review_resume(&self, _pr: PrKey, _force: bool) -> Receiver<Result<QueueOutcome, String>> {
        never()
    }

    fn queue_press(&self, _press: QueuePress) -> Receiver<Result<QueueOutcome, String>> {
        never()
    }

    fn did_runs(&self, _pr: PrKey) -> Receiver<Result<DidPicker, String>> {
        never()
    }

    fn did_panel(&self, _pr: PrKey, _at: String) -> Receiver<Result<DidPanel, String>> {
        never()
    }

    fn seen_repos(&self) -> Receiver<Result<Vec<SeenRepo>, String>> {
        never()
    }

    fn add_repo(&self, _repo: String) -> Receiver<Result<String, String>> {
        never()
    }

    fn accounts(&self) -> Receiver<Result<Accounts, String>> {
        never()
    }

    fn fields(&self) -> Receiver<Result<Fields, String>> {
        never()
    }

    fn fields_found(&self, _find: String) -> Receiver<Result<Fields, String>> {
        self.fields()
    }

    fn set_setting(&self, _key: String, _value: String) -> Receiver<Result<String, String>> {
        never()
    }

    fn sign_in_target(&self, _target: String) -> Receiver<Result<String, String>> {
        never()
    }

    fn save_github_token(&self, _host: String, _token: String) -> Receiver<Result<String, String>> {
        never()
    }

    fn send_sign_in_code(
        &self,
        _target: String,
        _code: String,
    ) -> Receiver<Result<String, String>> {
        never()
    }

    fn send_sign_in_enter(&self, _target: String) -> Receiver<Result<String, String>> {
        never()
    }

    fn cancel_sign_in(&self, _target: String) -> Receiver<Result<String, String>> {
        never()
    }

    fn check_access(&self) -> Receiver<Result<Access, String>> {
        never()
    }

    fn test_jira(
        &self,
        _site: String,
        _email: String,
        _token: String,
    ) -> Receiver<Result<String, String>> {
        never()
    }

    fn save_jira_login(&self, _email: String, _token: String) -> Receiver<Result<String, String>> {
        never()
    }

    fn keys(&self) -> Receiver<Result<BTreeMap<String, String>, String>> {
        never()
    }

    fn keep_keys(&self, _keys: BTreeMap<String, String>) -> Receiver<Result<String, String>> {
        never()
    }

    fn look(&self) -> Receiver<Result<Appearance, String>> {
        never()
    }

    fn keep_look(&self, _look: Appearance) -> Receiver<Result<String, String>> {
        never()
    }

    fn welcome(&self) -> Receiver<Result<Welcome, String>> {
        never()
    }

    fn tickets(&self, _read: TicketsRead) -> Receiver<Result<Tickets, String>> {
        never()
    }

    fn errors(&self) -> Receiver<Result<ErrorsAnswer, String>> {
        never()
    }

    fn acknowledge_errors(&self, _which: Acknowledge) -> Receiver<Result<String, String>> {
        never()
    }

    fn health(&self, _fresh: bool) -> Receiver<Result<Health, String>> {
        never()
    }

    fn activity(&self, _ask: ActivityAsk) -> Receiver<Result<ActivityAnswer, String>> {
        never()
    }

    fn undo_learned(&self, _rev_id: String) -> Receiver<Result<String, String>> {
        never()
    }

    fn promote_learned(&self, _rev_id: String, _accept: bool) -> Receiver<Result<String, String>> {
        never()
    }

    fn logs(&self, _ask: LogsAsk) -> Receiver<Result<LogsAnswer, String>> {
        never()
    }

    fn sessions(&self, _page: usize) -> Receiver<Result<SessionsAnswer, String>> {
        never()
    }

    fn session_screen(&self, _id: String, _since: String) -> Receiver<Result<Screen, String>> {
        never()
    }

    fn session_size(
        &self,
        _id: String,
        _cols: u16,
        _rows: u16,
    ) -> Receiver<Result<ScreenSize, String>> {
        never()
    }

    fn session_keys(&self, _id: String, _keys: String) -> Receiver<Result<String, String>> {
        never()
    }

    fn update_line(&self) -> Receiver<Result<UpdateLine, String>> {
        never()
    }

    fn merged(&self, _repo: Option<String>) -> Receiver<Result<MergedAnswer, String>> {
        never()
    }

    fn history(&self, _open: bool) -> Receiver<Result<HistoryAnswer, String>> {
        never()
    }

    fn merged_press(&self, _press: MergedPress) -> Receiver<Result<String, String>> {
        never()
    }

    fn recent(&self, _ask: RecentAsk) -> Receiver<Result<RecentAnswer, String>> {
        never()
    }

    fn update_now(&self) -> Receiver<Result<InstallDone, String>> {
        never()
    }

    fn update_now_edition(
        &self,
        _edition: Option<String>,
    ) -> Receiver<Result<InstallDone, String>> {
        self.update_now()
    }

    fn install_plus(&self) -> Receiver<Result<InstallDone, String>> {
        never()
    }

    fn update_check(&self) -> Receiver<Result<String, String>> {
        no_answer(Err("no answer".into()))
    }

    fn whats_new(&self, _version: String) -> Receiver<Result<WhatsNew, String>> {
        no_answer(Err("no answer".into()))
    }

    fn stages(&self, _key: String) -> Receiver<Result<StagesAnswer, String>> {
        never()
    }

    fn rebase_ask(&self, _keys: Vec<String>) -> Receiver<Result<RebaseFacts, String>> {
        never()
    }

    fn claim_ask(&self, _key: String) -> Receiver<Result<ClaimQuestion, String>> {
        never()
    }

    fn comments(&self, _key: String) -> Receiver<Result<Comments, String>> {
        never()
    }

    fn reveal(&self, _reveal: Reveal) -> Receiver<Result<String, String>> {
        never()
    }

    fn statuses(&self) -> Receiver<Result<StatusesAnswer, String>> {
        never()
    }

    fn statuses_again(&self) -> Receiver<Result<StatusesAnswer, String>> {
        never()
    }

    fn add_instruction(&self, _add: InstructionAdd) -> Receiver<Result<InstructionReply, String>> {
        never()
    }

    fn edit_instruction(
        &self,
        _edit: InstructionEdit,
    ) -> Receiver<Result<InstructionReply, String>> {
        never()
    }

    fn remove_instruction(&self, _id: i64) -> Receiver<Result<InstructionReply, String>> {
        never()
    }

    fn pick_mine_instruction(&self, _skill: String) -> Receiver<Result<InstructionReply, String>> {
        never()
    }

    fn edit_learned_instruction(
        &self,
        _scope: String,
        _text: String,
    ) -> Receiver<Result<InstructionReply, String>> {
        never()
    }

    fn remove_learned_instruction(
        &self,
        _scope: String,
    ) -> Receiver<Result<InstructionReply, String>> {
        never()
    }

    fn ticket_draft(
        &self,
        _key: String,
        _name: String,
    ) -> Receiver<Result<TicketDraftFile, String>> {
        never()
    }

    fn needed_asks(&self) -> Receiver<Result<NeededAnswer, String>> {
        never()
    }

    fn needed_press(&self, _press: AskPress) -> Receiver<Result<Option<NeededOpened>, String>> {
        never()
    }

    fn newticket_draft(&self, _chat: String) -> Receiver<Result<DraftRead, String>> {
        never()
    }

    fn newticket_press(
        &self,
        _chat: String,
        _version: Option<i64>,
        _press: DraftPress,
    ) -> Receiver<Result<DraftSaid, String>> {
        never()
    }

    fn ticket_mark(
        &self,
        _key: String,
        _marks: Vec<serde_json::Value>,
    ) -> Receiver<Result<String, String>> {
        never()
    }

    fn ticket_build(&self, _key: String) -> Receiver<Result<String, String>> {
        never()
    }

    fn chat_read(&self, _id: String, _since: i64) -> Receiver<Result<ThreadAnswer, String>> {
        never()
    }

    fn chat_press(&self, _press: ChatPress) -> Receiver<Result<ChatPressOutcome, String>> {
        never()
    }

    fn ticket_chats(&self, _keys: Vec<String>) -> Receiver<Result<TicketChatsAnswer, String>> {
        never()
    }

    fn repos_tool(&self) -> Receiver<Result<ReposAnswer, String>> {
        never()
    }

    fn repos_tool_press(&self, _press: ReposPress) -> Receiver<Result<ReposPressOutcome, String>> {
        never()
    }

    fn claude_tool(&self) -> Receiver<Result<ClaudeAnswer, String>> {
        never()
    }

    fn claude_how(&self, _name: String) -> Receiver<Result<How, String>> {
        never()
    }

    fn claude_switch(&self, _which: String, _on: bool) -> Receiver<Result<SwitchOutcome, String>> {
        never()
    }

    fn claude_reveal(&self, _name: String, _file: String) -> Receiver<Result<String, String>> {
        never()
    }

    fn claude_rules(&self) -> Receiver<Result<String, String>> {
        never()
    }

    fn undo_list(&self) -> Receiver<Result<UndoList, String>> {
        never()
    }

    fn undo_rollback(&self, _mark: String) -> Receiver<Result<String, String>> {
        never()
    }

    fn uninstall(&self, _ask: UninstallAsk) -> Receiver<Result<Removed, String>> {
        never()
    }

    fn tool_read(&self, _path: String) -> Receiver<Told> {
        never()
    }

    fn tool_post(&self, _path: String, _body: serde_json::Value) -> Receiver<Told> {
        never()
    }

    fn changes(&self) -> Option<Receiver<()>> {
        None
    }

    fn draw_lag(&self, _key: &str, _state: &str, _gap_secs: i64) {}

    fn drawn(&self) {}

    fn read_file(&self, _path: PathBuf) -> Receiver<Result<Vec<u8>, ReadFileError>> {
        never()
    }

    fn layout_store(&self, _path: PathBuf) -> Box<dyn LayoutStore> {
        Box::new(MemLayoutStore)
    }

    #[cfg(feature = "dev")]
    fn profile_store(&self, _path: PathBuf) -> Box<dyn ProfileStore> {
        Box::new(MemProfileStore::default())
    }

    fn terminal_spawn(&self, _cwd: PathBuf, _size: ScreenSize) -> Result<u64, TerminalError> {
        Err(TerminalError("no local terminal".into()))
    }

    fn terminal_write(&self, _id: u64, _bytes: Vec<u8>) {}

    fn terminal_resize(&self, _id: u64, _size: ScreenSize) {}

    fn terminal_clear(&self, _id: u64) {}

    fn terminal_close(&self, _id: u64) {}

    fn terminal_close_all(&self) {}

    fn terminal_snapshot(&self, _id: u64, _since_version: Option<u64>) -> Option<TerminalSnapshot> {
        None
    }

    fn terminal_folders(&self) -> Vec<TerminalFolder> {
        Vec::new()
    }
}
