use crate::common::fixed::Fixed;
use prw_answers::chat::{ChatPress, ChatPressOutcome, ThreadAnswer, TicketChatsAnswer};
use prw_answers::claudetool::{ClaudeAnswer, How, SwitchOutcome};
use prw_answers::instructions::{
    InstructionAdd, InstructionEdit, InstructionReply, TicketDraftFile,
};
use prw_answers::newticket::{
    AskPress, DraftPress, DraftRead, DraftSaid, NeededAnswer, NeededOpened,
};
use prw_answers::queue::QueueOutcome;
use prw_answers::repostool::{ReposAnswer, ReposPress, ReposPressOutcome};
use prw_answers::settings::{AutoPickResult, ModelsSnapshot};
use prw_answers::slack::MentionsAnswer;
use prw_answers::ticketpictures::{PictureSize, TicketPicture};
use prw_answers::tickets::StatusesAnswer;
use prw_answers::undo::UndoList;
use prw_answers::uninstall::{Removed, UninstallAsk};
use prw_types::prkey::PrKey;
use prw_window::accounts::{Access, Accounts};
use prw_window::activity::{ActivityAnswer, ActivityAsk};
use prw_window::addrepo::SeenRepo;
use prw_window::appearance::Appearance;
use prw_window::claimask::ClaimQuestion;
use prw_window::did::{DidPanel, DidPicker};
use prw_window::errors::{Acknowledge, ErrorsAnswer, Reveal, Summary};
use prw_window::expand::Comments;
use prw_window::fields::Fields;
use prw_window::health::Health;
use prw_window::history::HistoryAnswer;
use prw_window::logs::{LogsAnswer, LogsAsk};
use prw_window::merged::{MergedAnswer, MergedPress, MergedPressed};
use prw_window::myprs::MyPrs;
use prw_window::panel::{PanelAnswer, PanelPress};
use prw_window::prw::{CardAction, Prw, ReadFileError};
use prw_window::queue::QueueAnswer;
use prw_window::queuepress::QueuePress;
use prw_window::rebaseask::RebaseFacts;
use prw_window::recent::{RecentAnswer, RecentAsk};
use prw_window::reviewnow::Pressed;
use prw_window::reviews::Reviews;
use prw_window::sessions::{Screen, ScreenSize, SessionsAnswer};
use prw_window::stages::StagesAnswer;
use prw_window::tickets::{Tickets, TicketsRead};
use prw_window::updateline::{UpdateInstall, UpdateLine};
use prw_window::usage::UsageAnswer;
use prw_window::welcome::Welcome;
use prw_window::whatsnew::WhatsNew;
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, Mutex, MutexGuard};

type Deliver = Box<dyn FnOnce(Option<&str>) + Send>;

struct Pending {
    id: usize,
    route: String,
    deliver: Deliver,
}

pub struct Released {
    pub id: usize,
    pub route: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    Oldest,
    Newest,
}

#[derive(Default)]
struct Queue {
    hold: bool,
    pending: VecDeque<Pending>,
    sent: Vec<String>,
}

impl Queue {
    fn send(&mut self, route: &str) -> usize {
        self.sent.push(route.to_string());
        self.sent.len() - 1
    }
}

#[derive(Clone, Default)]
pub struct LateGate {
    queue: Arc<Mutex<Queue>>,
}

impl LateGate {
    fn queue(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap()
    }

    pub fn start_holding(&self) {
        self.queue().hold = true;
    }

    pub fn sent_count(&self) -> usize {
        self.queue().sent.len()
    }

    pub fn sent_since(&self, from: usize) -> Vec<String> {
        self.queue().sent[from..].to_vec()
    }

    pub fn open_count(&self, route: &str) -> usize {
        let queue = self.queue();
        queue
            .pending
            .iter()
            .filter(|item| item.route == route)
            .count()
    }

    pub fn first_pending(&self, from: usize, is_own: impl Fn(&str) -> bool) -> Option<Released> {
        let queue = self.queue();
        let first = queue
            .pending
            .iter()
            .find(|item| item.id >= from && is_own(&item.route))?;
        Some(Released {
            id: first.id,
            route: first.route.clone(),
        })
    }

    pub fn release(&self, turn: Turn, error: Option<&str>) -> Option<Released> {
        let item = {
            let mut queue = self.queue();
            match turn {
                Turn::Oldest => queue.pending.pop_front(),
                Turn::Newest => queue.pending.pop_back(),
            }
        }?;
        (item.deliver)(error);
        Some(Released {
            id: item.id,
            route: item.route,
        })
    }

    pub fn inject_duplicate(&self, route: &str) {
        let mut queue = self.queue();
        let id = queue.send(route);
        queue.pending.push_back(Pending {
            id,
            route: route.to_string(),
            deliver: Box::new(|_| {}),
        });
    }
}

pub struct Late {
    inner: Fixed,
    gate: LateGate,
}

impl Late {
    pub fn wrap(inner: Fixed) -> (Self, LateGate) {
        let gate = LateGate::default();
        let late = Late {
            inner,
            gate: gate.clone(),
        };
        (late, gate)
    }

    fn held<T: Send + 'static>(
        &self,
        method: &str,
        ok_when_closed: Option<T>,
        ask: impl FnOnce(&Fixed) -> Receiver<Result<T, String>>,
    ) -> Receiver<Result<T, String>> {
        let logged = self.inner.calls.lock().unwrap().len();
        let rx = ask(&self.inner);
        let route = match self.inner.calls.lock().unwrap().get(logged) {
            Some(route) => route.clone(),
            None => method.to_string(),
        };
        let mut queue = self.gate.queue();
        let id = queue.send(&route);
        let answer = match (rx.try_recv(), ok_when_closed) {
            (Ok(answer), _) => answer,
            (Err(TryRecvError::Disconnected), Some(ok)) => Ok(ok),
            (Err(_), _) => return rx,
        };
        let (tx, out) = mpsc::channel();
        if queue.hold {
            let deliver = Box::new(move |err: Option<&str>| {
                let _ = tx.send(err.map_or(answer, |why| Err(why.to_string())));
            });
            queue.pending.push_back(Pending { id, route, deliver });
        } else {
            let _ = tx.send(answer);
        }
        out
    }
}

macro_rules! hold_every_answer {
    (@ok) => { None };
    (@ok $ok:expr) => { Some($ok) };
    ($($method:ident($($arg:ident: $ty:ty),*) -> $answer:ty $(= $ok:expr)?;)*) => {
        pub const HELD: &[&str] = &[$(stringify!($method)),*];

        impl Prw for Late {
            fn read_file(&self, path: PathBuf) -> Receiver<Result<Vec<u8>, ReadFileError>> {
                self.inner.read_file(path)
            }

            fn layout_store(&self, path: PathBuf) -> Box<dyn prw_window::layout::LayoutStore> {
                self.inner.layout_store(path)
            }

            $(fn $method(&self $(, $arg: $ty)*) -> Receiver<Result<$answer, String>> {
                self.held(
                    stringify!($method),
                    hold_every_answer!(@ok $($ok)?),
                    |inner| inner.$method($($arg),*),
                )
            })*
        }
    };
}

hold_every_answer! {
    check_now() -> String = String::new();
    my_prs() -> MyPrs;
    reviews() -> Reviews;
    queue() -> QueueAnswer;
    panel() -> PanelAnswer;
    panel_press(press: PanelPress) -> String;
    usage() -> UsageAnswer;
    card_action(action: CardAction) -> String;
    review_now(pr: PrKey, auto: bool, ask: prw_types::AskFor) -> Pressed;
    review_resume(pr: PrKey, force: bool) -> QueueOutcome;
    queue_press(press: QueuePress) -> QueueOutcome;
    did_runs(pr: PrKey) -> DidPicker;
    did_panel(pr: PrKey, at: String) -> DidPanel;
    seen_repos() -> Vec<SeenRepo>;
    add_repo(repo: String) -> String = String::new();
    accounts() -> Accounts;
    fields() -> Fields;
    fields_found(find: String) -> Fields;
    set_setting(key: String, value: String) -> String = String::new();
    auto_pick_models() -> AutoPickResult;
    restore_models(snapshot: ModelsSnapshot) -> String;
    sign_in_target(target: String) -> String = String::new();
    save_github_token(host: String, token: String) -> String = String::new();
    send_sign_in_code(target: String, code: String) -> String = String::new();
    send_sign_in_enter(target: String) -> String = String::new();
    cancel_sign_in(target: String) -> String = String::new();
    check_access() -> Access;
    test_jira(site: String, email: String, token: String) -> String = String::new();
    save_jira_login(email: String, token: String) -> String = String::new();
    test_slack(token: String) -> String = String::new();
    save_slack_token(token: String) -> String = String::new();
    start_slack_pkce(client_id: String) -> String = String::new();
    cancel_slack_pkce() -> String = String::new();
    mentions() -> MentionsAnswer = MentionsAnswer::default();
    mark_slack_read(channel: String, upto_ts: String) -> String = String::new();
    keys() -> BTreeMap<String, String>;
    keep_keys(keys: BTreeMap<String, String>) -> String = String::new();
    look() -> Appearance;
    keep_look(look: Appearance) -> String;
    welcome() -> Welcome;
    tickets(read: TicketsRead) -> Tickets;
    errors() -> ErrorsAnswer;
    errors_summary() -> Summary;
    acknowledge_errors(which: Acknowledge) -> String = String::new();
    health(fresh: bool) -> Health;
    activity(ask: ActivityAsk) -> ActivityAnswer;
    undo_learned(rev_id: String) -> String = String::new();
    promote_learned(rev_id: String, accept: bool) -> String = String::new();
    logs(ask: LogsAsk) -> LogsAnswer;
    sessions(page: usize) -> SessionsAnswer;
    session_screen(id: String, since: String) -> Screen;
    session_size(id: String, cols: u16, rows: u16) -> ScreenSize;
    session_keys(id: String, keys: String) -> String;
    update_line() -> UpdateLine;
    merged(repo: Option<String>) -> MergedAnswer;
    history(open: bool) -> HistoryAnswer;
    merged_press(press: MergedPress) -> MergedPressed;
    recent(ask: RecentAsk) -> RecentAnswer;
    update_now() -> UpdateInstall = UpdateInstall::default();
    install_plus() -> Option<PathBuf>;
    update_check() -> String;
    whats_new(version: String) -> WhatsNew;
    news_since_seen() -> Option<WhatsNew>;
    news_seen() -> String;
    stages(key: String) -> StagesAnswer;
    rebase_ask(keys: Vec<String>) -> RebaseFacts;
    claim_ask(key: String) -> ClaimQuestion;
    comments(key: String) -> Comments;
    ticket_pictures(key: String) -> Vec<TicketPicture>;
    ticket_picture(id: String, size: PictureSize) -> Vec<u8>;
    reveal(reveal: Reveal) -> String = String::new();
    statuses() -> StatusesAnswer;
    statuses_again() -> StatusesAnswer;
    add_instruction(add: InstructionAdd) -> InstructionReply;
    edit_instruction(edit: InstructionEdit) -> InstructionReply;
    remove_instruction(id: i64) -> InstructionReply;
    pick_mine_instruction(skill: String) -> InstructionReply;
    edit_learned_instruction(scope: String, text: String) -> InstructionReply;
    remove_learned_instruction(scope: String) -> InstructionReply;
    ticket_draft(key: String, name: String) -> TicketDraftFile;
    needed_asks() -> NeededAnswer;
    needed_press(press: AskPress) -> Option<NeededOpened>;
    newticket_draft(chat: String) -> DraftRead;
    newticket_press(chat: String, version: Option<i64>, press: DraftPress) -> DraftSaid;
    ticket_mark(key: String, marks: Vec<serde_json::Value>) -> String;
    ticket_build(key: String) -> String;
    chat_read(id: String, since: i64) -> ThreadAnswer;
    chat_press(press: ChatPress) -> ChatPressOutcome;
    ticket_chats(keys: Vec<String>) -> TicketChatsAnswer;
    repos_tool() -> ReposAnswer;
    repos_tool_press(press: ReposPress) -> ReposPressOutcome;
    claude_tool() -> ClaudeAnswer;
    claude_how(name: String) -> How;
    claude_switch(which: String, on: bool) -> SwitchOutcome;
    claude_reveal(name: String, file: String) -> String;
    claude_rules() -> String;
    undo_list() -> UndoList;
    undo_rollback(mark: String) -> String;
    uninstall(ask: UninstallAsk) -> Removed;
    open_path(path: PathBuf) -> String = String::new();
}
