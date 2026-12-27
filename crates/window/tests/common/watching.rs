#![allow(dead_code)]
use super::Told;
use eframe::egui;
use egui_kittest::{kittest::NodeT, Harness, Node};
use prw_answers::chat::{ChatPress, ChatPressOutcome, ThreadAnswer, TicketChatsAnswer};
use prw_answers::claudetool::{ClaudeAnswer, How, SwitchOutcome};
use prw_answers::did::DidPanelWire;
use prw_answers::instructions::{InstructionAdd, InstructionEdit, Instructions, TicketDraftFile};
use prw_answers::newticket::{
    AskPress, Draft as AnswerDraft, DraftPress, DraftRead, DraftSaid, DraftWritten, NeededAnswer,
    NeededOpened,
};
use prw_answers::queue::QueueOutcome;
use prw_answers::repostool::{ReposAnswer, ReposPress, ReposPressOutcome};
use prw_answers::settings::{AutoPickResult, ModelsSnapshot};
use prw_answers::tickets::StatusesAnswer;
use prw_answers::undo::UndoList;
use prw_answers::uninstall::{Removed, UninstallAsk};
use prw_window::accounts::Accounts;
use prw_window::activity::{ActivityAnswer, ActivityAsk};
use prw_window::addrepo::SeenRepo;
use prw_window::app::App;
use prw_window::did::{DidPanel, DidPicker};
use prw_window::errors::{ErrorsAnswer, Reveal, Summary};
use prw_window::fields::Fields;
use prw_window::history::HistoryAnswer;
use prw_window::logs::{LogName, LogsAnswer, LogsAsk};
use prw_window::merged::{MergedAnswer, MergedPress, MergedPressed};
use prw_window::myprs::MyPrs;
use prw_window::prw::{CardAction, Prw};
use prw_window::queue::QueueAnswer;
use prw_window::queuepress::QueuePress;
use prw_window::recent::{RecentAnswer, RecentAsk};
use prw_window::reviewnow::Pressed;
use prw_window::reviews::Reviews;
use prw_window::sessions::{Screen, ScreenSize, SessionsAnswer};
use prw_window::updateline::{Note, UpdateInstall, UpdateLine};
use prw_window::usage::UsageAnswer;
use prw_window::welcome::Welcome;
use prw_window::whatsnew::WhatsNew;
use serde_json::{json, Value};
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};

pub const ACTIVITY_WORLD: &str = include_str!("../worlds/activity.json");
pub const EVENTS_WORLD: &str = include_str!("../worlds/logs-events.json");
pub const ERRORS_WORLD: &str = include_str!("../worlds/logs-errors.json");
pub const SESSIONS_WORLD: &str = include_str!("../worlds/sessions.json");
pub const REVIEWS_WORLD: &str = include_str!("../worlds/reviews.json");
pub const REVIEWS_CARDS_WORLD: &str = include_str!("../worlds/reviews-cards.json");
pub const REVIEWS_GO_WORLD: &str = include_str!("../worlds/reviews-go.json");
pub const QUEUE_WORLD: &str = include_str!("../worlds/queue.json");
pub const USAGE_WORLD: &str = include_str!("../worlds/usage.json");
pub const ACCOUNTS_WORLD: &str = include_str!("../worlds/settings.json");
pub const FIELDS_WORLD: &str = include_str!("../worlds/settings-fields.json");
pub const REPOS_WORLD: &str = include_str!("../worlds/settings-repos.json");
pub const CLAUDE_WORLD: &str = include_str!("../worlds/settings-claude.json");
pub const HOW_WORLD: &str = include_str!("../worlds/settings-how.json");
pub const UNDO_WORLD: &str = include_str!("../worlds/settings-undo.json");
pub const STATUSES_WORLD: &str = include_str!("../worlds/settings-statuses.json");
pub const DRAFT_WORLD: &str = include_str!("../worlds/ticket-draft.json");
pub const UPDATE_WORLD: &str = include_str!("../worlds/update-line.json");
pub const STAGES_REVIEW_WORLD: &str = include_str!("../worlds/stages-review.json");
pub const DID_RUNS_WORLD: &str = include_str!("../worlds/did-runs.json");
pub const DID_RUN_WORLD: &str = include_str!("../worlds/did-run.json");
pub const MERGED_WORLD: &str = include_str!("../worlds/merged.json");
pub const RECENT_WORLD: &str = include_str!("../worlds/recent.json");
pub const SCREEN_WORLD: &str = include_str!("../worlds/session-screen.json");
pub const CHAT_WORLD: &str = include_str!("../worlds/chat-thread.json");
pub const CHAT_DRAFT_WORLD: &str = include_str!("../worlds/chat-draft.json");
pub const TICKET_CHATS_WORLD: &str = include_str!("../worlds/ticket-chats.json");
pub const ENDED_SCREEN_WORLD: &str = include_str!("../worlds/session-screen-ended.json");

pub type Answer<T> = Result<T, String>;

pub fn fix_clock() {
    prw_types::clock::fix("2026-11-23T14:46:00Z");
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
}

pub fn words_of(node: &Node<'_>) -> String {
    let node = node.accesskit_node();
    node.label().or_else(|| node.value()).unwrap_or_default()
}

pub fn activity_world() -> ActivityAnswer {
    serde_json::from_str::<ActivityAnswer>(ACTIVITY_WORLD).expect("valid activity world fixture")
}

pub fn events_world() -> LogsAnswer {
    serde_json::from_str::<LogsAnswer>(EVENTS_WORLD).expect("valid events world fixture")
}

pub fn errors_world() -> LogsAnswer {
    serde_json::from_str::<LogsAnswer>(ERRORS_WORLD).expect("valid errors log world fixture")
}

pub fn sessions_world() -> SessionsAnswer {
    serde_json::from_str::<SessionsAnswer>(SESSIONS_WORLD).expect("valid sessions world fixture")
}

pub fn reviews_world() -> Reviews {
    serde_json::from_str::<Reviews>(REVIEWS_WORLD).expect("valid reviews world fixture")
}

pub fn cards_world() -> Reviews {
    serde_json::from_str::<Reviews>(REVIEWS_CARDS_WORLD).expect("valid reviews cards world fixture")
}

pub fn with_row_in(band: &str, folded: bool) -> Reviews {
    let mut world = cards_world();
    let bands = &mut world.band.bands;
    let me = bands
        .iter_mut()
        .find(|b| b.name == "review_requested")
        .unwrap();
    let first = me.rows[0].clone();
    for at in 0..12 {
        let mut row = first.clone();
        row.key = format!("api#{}", 300 + at);
        row.number = prw_types::PrNumber::new(300 + at);
        me.rows.push(row);
    }
    let target = bands.iter_mut().find(|b| b.name == band).unwrap();
    target.folded = folded;
    let row = &mut target.rows[0];
    row.key = "web#78".into();
    row.repo = "web".into();
    row.number = prw_types::PrNumber::new(78);
    world
}

pub fn go_world() -> Reviews {
    serde_json::from_str::<Reviews>(REVIEWS_GO_WORLD).expect("valid reviews go world fixture")
}

pub fn queue_world() -> QueueAnswer {
    serde_json::from_str::<QueueAnswer>(QUEUE_WORLD).expect("valid queue world fixture")
}

pub fn usage_world() -> UsageAnswer {
    usage_answer(USAGE_WORLD).expect("valid usage world fixture")
}

pub fn usage_answer(body: &str) -> Result<UsageAnswer, serde_json::Error> {
    let mut answer: UsageAnswer = serde_json::from_str(body)?;
    answer.limits.fill_words();
    Ok(answer)
}

pub fn update_world() -> UpdateLine {
    serde_json::from_str(UPDATE_WORLD).expect("valid update line world fixture")
}

pub fn accounts_world() -> Accounts {
    serde_json::from_str(ACCOUNTS_WORLD).expect("valid accounts world fixture")
}

pub fn fields_world() -> Fields {
    serde_json::from_str(FIELDS_WORLD).expect("valid settings fields world fixture")
}

pub fn fields_with(key: &str, value: &str) -> Fields {
    let mut fields = fields_world();
    fields
        .sections
        .values_mut()
        .flatten()
        .flat_map(|setting| &mut setting.parts)
        .find(|part| part.key == key)
        .expect("the world has the setting")
        .value = value.into();
    fields
}

pub fn merged_world() -> MergedAnswer {
    serde_json::from_str::<MergedAnswer>(MERGED_WORLD).expect("valid merged world fixture")
}

pub fn recent_world() -> RecentAnswer {
    serde_json::from_str::<RecentAnswer>(RECENT_WORLD).expect("valid recent world fixture")
}

pub fn screen_world() -> Screen {
    serde_json::from_str::<Screen>(SCREEN_WORLD).expect("valid session screen world fixture")
}

pub fn ended_screen_world() -> Screen {
    serde_json::from_str::<Screen>(ENDED_SCREEN_WORLD)
        .expect("valid ended session screen world fixture")
}

#[derive(Default)]
pub struct Seen {
    pub activity: Vec<ActivityAsk>,
    pub logs: Vec<LogsAsk>,
    pub revealed: Vec<Reveal>,
    pub sessions: Vec<usize>,
    pub screens: Vec<String>,
    pub sinces: Vec<String>,
    pub sizes: Vec<(String, u16, u16)>,
    pub held_sizes: Vec<Sender<Answer<ScreenSize>>>,
    pub screen_now: Option<Screen>,
    pub keys: Vec<(String, String)>,
    pub stages: Vec<String>,
    pub reviews: usize,
    pub my_prs_reads: usize,
    pub queue: usize,
    pub usage: usize,
    pub fields: usize,
    pub settings: Vec<(String, String)>,
    pub checks: usize,
    pub presses: Vec<CardAction>,
    pub held: Vec<Sender<Answer<String>>>,
    pub holding_queue: bool,
    pub held_queue: Vec<Sender<Answer<QueueAnswer>>>,
    pub holding_reviews: bool,
    pub held_reviews: Vec<Sender<Answer<Reviews>>>,
    pub review_now: Vec<(String, prw_types::PrNumber)>,
    pub review_now_auto: Vec<bool>,
    pub review_now_asks: Vec<prw_types::AskFor>,
    pub held_now: Vec<Sender<Answer<Pressed>>>,
    pub update_reads: usize,
    pub updates: usize,
    pub held_updates: Vec<Sender<Answer<UpdateInstall>>>,
    pub merged_reads: Vec<Option<String>>,
    pub history_reads: Vec<bool>,
    pub merged_presses: Vec<MergedPress>,
    pub held_merged: Vec<Sender<Answer<MergedPressed>>>,
    pub recent: Vec<RecentAsk>,
    pub recent_pages: Option<usize>,
    pub queue_presses: Vec<QueuePress>,
    pub held_queue_presses: Vec<Sender<Answer<QueueOutcome>>>,
    pub tool_reads: Vec<String>,
    pub tool_posts: Vec<(String, serde_json::Value)>,
    pub held_tools: Vec<Sender<Told>>,
    pub held_reads: Vec<Sender<Told>>,
    pub finds: Vec<String>,
    pub added: Vec<String>,
    pub lags: Vec<(String, String, i64)>,
    pub opened: Vec<PathBuf>,
    pub held_opens: Vec<Sender<Answer<String>>>,
    pub news_asks: usize,
    pub news_marks: usize,
    pub held_welcome: Option<Sender<Answer<Welcome>>>,
    pub auto_pick_calls: usize,
    pub held_auto_pick: Vec<Sender<Answer<AutoPickResult>>>,
    pub restored: Vec<ModelsSnapshot>,
}

pub fn posted(seen: &Arc<Mutex<Seen>>, path: &str) -> Vec<serde_json::Value> {
    seen.lock()
        .unwrap()
        .tool_posts
        .iter()
        .filter(|(at, _)| at == path)
        .map(|(_, body)| body.clone())
        .collect()
}

pub fn answer_open(seen: &Arc<Mutex<Seen>>, answer: Answer<String>) {
    seen.lock()
        .unwrap()
        .held_opens
        .pop()
        .expect("an open on its way")
        .send(answer)
        .unwrap();
}

#[allow(clippy::unnecessary_wraps)]
pub fn part<T: serde::de::DeserializeOwned>(json: serde_json::Value) -> Option<T> {
    Some(serde_json::from_value(json).expect("the test card's part parses"))
}

struct Queue<T> {
    next: VecDeque<Answer<T>>,
    last: Answer<T>,
}

impl<T: Clone> Queue<T> {
    fn new(answers: Vec<Answer<T>>, first: Answer<T>) -> Self {
        Queue {
            next: answers.into(),
            last: first,
        }
    }

    fn take(&mut self) -> Answer<T> {
        if let Some(next) = self.next.pop_front() {
            self.last = next;
        }
        self.last.clone()
    }
}

#[derive(Default)]
struct SizeHolds {
    refusing: bool,
    holding: bool,
}

#[derive(PartialEq, Eq)]
enum Hold {
    Presses,
    ReviewNow,
    MergedPresses,
    Updates,
    AutoPick,
}

pub struct Watching {
    activity: Mutex<Queue<ActivityAnswer>>,
    events: Mutex<Queue<LogsAnswer>>,
    errors: Mutex<Queue<LogsAnswer>>,
    sessions: Mutex<Queue<SessionsAnswer>>,
    screens: Mutex<Queue<Screen>>,
    reviews: Mutex<Queue<Reviews>>,
    queue: Mutex<Queue<QueueAnswer>>,
    usage: Mutex<Queue<UsageAnswer>>,
    fields: Mutex<Queue<Fields>>,
    keys: Mutex<BTreeMap<String, String>>,
    settings: Mutex<Queue<String>>,
    review_now: Mutex<Queue<Pressed>>,
    added: Mutex<Queue<String>>,
    visible: Vec<SeenRepo>,
    tool_reads: Mutex<BTreeMap<String, Queue<Told>>>,
    tool_posts: Mutex<BTreeMap<String, Queue<Told>>>,
    queue_press: Mutex<Queue<QueueOutcome>>,
    update: Mutex<Queue<UpdateLine>>,
    update_now: Mutex<Queue<UpdateInstall>>,
    merged: Mutex<Queue<MergedAnswer>>,
    history: Mutex<Queue<HistoryAnswer>>,
    merged_press: Mutex<Queue<MergedPressed>>,
    merged_after: Mutex<Option<Queue<MergedAnswer>>>,
    recent: Mutex<Queue<RecentAnswer>>,
    sized: Mutex<ScreenSize>,
    sizes: SizeHolds,
    open_errors: usize,
    accounts: Option<Accounts>,
    holding_tool: Option<String>,
    holding_read: Option<String>,
    holds: Vec<Hold>,
    holding_queue_press: bool,
    checking: bool,
    changes: Mutex<Option<Receiver<()>>>,
    news: Vec<Note>,
    news_after_update: Option<WhatsNew>,
    holding_welcome: bool,
    auto_pick: Mutex<Queue<AutoPickResult>>,
    restore_models: Mutex<Queue<String>>,
    pub seen: Arc<Mutex<Seen>>,
}

impl Watching {
    pub fn new() -> (Self, Arc<Mutex<Seen>>) {
        let seen = Arc::new(Mutex::new(Seen::default()));
        let fake = Watching {
            activity: Mutex::new(Queue::new(vec![], Ok(activity_world()))),
            events: Mutex::new(Queue::new(vec![], Ok(events_world()))),
            errors: Mutex::new(Queue::new(vec![], Ok(errors_world()))),
            sessions: Mutex::new(Queue::new(vec![], Ok(sessions_world()))),
            screens: Mutex::new(Queue::new(vec![], Ok(screen_world()))),
            reviews: Mutex::new(Queue::new(vec![], Ok(reviews_world()))),
            queue: Mutex::new(Queue::new(vec![], Ok(queue_world()))),
            usage: Mutex::new(Queue::new(vec![], Ok(usage_world()))),
            fields: Mutex::new(Queue::new(vec![], Ok(fields_world()))),
            keys: Mutex::new(BTreeMap::new()),
            settings: Mutex::new(Queue::new(vec![], Ok("Saved.".into()))),
            review_now: Mutex::new(Queue::new(vec![], Ok(Pressed::default()))),
            added: Mutex::new(Queue::new(vec![], Ok("added".into()))),
            visible: Vec::new(),
            tool_reads: Mutex::new(BTreeMap::new()),
            tool_posts: Mutex::new(BTreeMap::new()),
            queue_press: Mutex::new(Queue::new(vec![], Ok(QueueOutcome::Done("Saved.".into())))),
            update: Mutex::new(Queue::new(vec![], Ok(UpdateLine::default()))),
            update_now: Mutex::new(Queue::new(
                vec![],
                Ok(UpdateInstall::ok("updated v1.261.16 -> v1.261.17")),
            )),
            merged: Mutex::new(Queue::new(vec![], Ok(merged_world()))),
            history: Mutex::new(Queue::new(vec![], Ok(HistoryAnswer::default()))),
            merged_press: Mutex::new(Queue::new(vec![], Ok(MergedPressed::default()))),
            merged_after: Mutex::new(None),
            recent: Mutex::new(Queue::new(vec![], Ok(RecentAnswer::default()))),
            sized: Mutex::new(ScreenSize { cols: 80, rows: 24 }),
            sizes: SizeHolds::default(),
            open_errors: 2,
            accounts: None,
            holding_tool: None,
            holding_read: None,
            holds: Vec::new(),
            holding_queue_press: false,
            checking: false,
            changes: Mutex::new(None),
            news: Vec::new(),
            news_after_update: None,
            holding_welcome: false,
            auto_pick: Mutex::new(Queue::new(
                vec![],
                Ok(AutoPickResult {
                    cli: "claude".into(),
                    cli_name: "Claude Code".into(),
                    updated: 3,
                    summary: "Updated 3 model slots for Claude Code.".into(),
                    snapshot: ModelsSnapshot {
                        cli: "claude".into(),
                        slots: BTreeMap::new(),
                    },
                }),
            )),
            restore_models: Mutex::new(Queue::new(
                vec![],
                Ok("Restored prior models for Claude Code.".into()),
            )),
            seen: Arc::clone(&seen),
        };
        (fake, seen)
    }

    pub fn with_changes(self) -> (Self, Sender<()>) {
        let (send, receive) = mpsc::channel();
        *self.changes.lock().unwrap() = Some(receive);
        (self, send)
    }

    pub fn activity_answers(self, answers: Vec<Answer<ActivityAnswer>>) -> Self {
        *self.activity.lock().unwrap() = Queue::new(answers, Ok(activity_world()));
        self
    }

    pub fn log_answers(self, name: LogName, answers: Vec<Answer<LogsAnswer>>) -> Self {
        let first = match name {
            LogName::Events => events_world(),
            LogName::Errors => errors_world(),
        };
        let queue = Queue::new(answers, Ok(first));
        match name {
            LogName::Events => *self.events.lock().unwrap() = queue,
            LogName::Errors => *self.errors.lock().unwrap() = queue,
        }
        self
    }

    pub fn session_answers(self, answers: Vec<Answer<SessionsAnswer>>) -> Self {
        *self.sessions.lock().unwrap() = Queue::new(answers, Ok(sessions_world()));
        self
    }

    pub fn screen_answers(self, answers: Vec<Answer<Screen>>) -> Self {
        *self.screens.lock().unwrap() = Queue::new(answers, Ok(screen_world()));
        self
    }

    pub fn review_answers(self, answers: Vec<Answer<Reviews>>) -> Self {
        *self.reviews.lock().unwrap() = Queue::new(answers, Ok(reviews_world()));
        self
    }

    pub fn queue_answers(self, answers: Vec<Answer<QueueAnswer>>) -> Self {
        *self.queue.lock().unwrap() = Queue::new(answers, Ok(queue_world()));
        self
    }

    pub fn usage_answers(self, answers: Vec<Answer<UsageAnswer>>) -> Self {
        *self.usage.lock().unwrap() = Queue::new(answers, Ok(usage_world()));
        self
    }

    pub fn field_answers(self, answers: Vec<Answer<Fields>>) -> Self {
        *self.fields.lock().unwrap() = Queue::new(answers, Ok(fields_world()));
        self
    }

    pub fn with_keys(self, keys: BTreeMap<String, String>) -> Self {
        *self.keys.lock().unwrap() = keys;
        self
    }

    pub fn setting_answers(self, answers: Vec<Answer<String>>) -> Self {
        *self.settings.lock().unwrap() = Queue::new(answers, Ok("Saved.".into()));
        self
    }

    pub fn review_now_answers(self, answers: Vec<Answer<Pressed>>) -> Self {
        *self.review_now.lock().unwrap() = Queue::new(answers, Ok(Pressed::default()));
        self
    }

    pub fn with_news(mut self, news: Vec<Note>) -> Self {
        self.news = news;
        self
    }

    pub fn with_news_after_update(mut self, news: WhatsNew) -> Self {
        self.news_after_update = Some(news);
        self
    }

    pub fn holding_welcome(mut self) -> Self {
        self.holding_welcome = true;
        self
    }

    pub fn auto_pick_answers(self, answers: Vec<Answer<AutoPickResult>>) -> Self {
        *self.auto_pick.lock().unwrap() = Queue::new(answers, Ok(AutoPickResult::default()));
        self
    }

    pub fn holding_auto_pick(mut self) -> Self {
        self.holds.push(Hold::AutoPick);
        self
    }

    pub fn restore_models_answers(self, answers: Vec<Answer<String>>) -> Self {
        *self.restore_models.lock().unwrap() = Queue::new(answers, Ok("Restored.".into()));
        self
    }

    pub fn update_answers(self, answers: Vec<Answer<UpdateLine>>) -> Self {
        *self.update.lock().unwrap() = Queue::new(answers, Ok(UpdateLine::default()));
        self
    }

    pub fn update_now_answers(self, answers: Vec<Answer<String>>) -> Self {
        let answers = answers
            .into_iter()
            .map(|answer| answer.map(UpdateInstall::ok))
            .collect();
        *self.update_now.lock().unwrap() = Queue::new(answers, Ok(UpdateInstall::ok("updated")));
        self
    }

    pub fn update_now_install_answers(self, answers: Vec<Answer<UpdateInstall>>) -> Self {
        *self.update_now.lock().unwrap() = Queue::new(answers, Ok(UpdateInstall::ok("updated")));
        self
    }

    pub fn holding_updates(mut self) -> Self {
        self.holds.push(Hold::Updates);
        self
    }

    pub fn merged_answers(self, answers: Vec<Answer<MergedAnswer>>) -> Self {
        *self.merged.lock().unwrap() = Queue::new(answers, Ok(merged_world()));
        self
    }

    pub fn history_answers(self, answers: Vec<Answer<HistoryAnswer>>) -> Self {
        *self.history.lock().unwrap() = Queue::new(answers, Ok(HistoryAnswer::default()));
        self
    }

    pub fn merged_after_press(self, answer: MergedAnswer) -> Self {
        self.merged_after_presses(vec![answer])
    }

    pub fn merged_after_presses(self, answers: Vec<MergedAnswer>) -> Self {
        let answers = answers.into_iter().map(Ok).collect();
        *self.merged_after.lock().unwrap() = Some(Queue::new(answers, Ok(merged_world())));
        self
    }

    pub fn merged_press_answers(self, answers: Vec<Answer<MergedPressed>>) -> Self {
        *self.merged_press.lock().unwrap() = Queue::new(answers, Ok(MergedPressed::default()));
        self
    }

    pub fn holding_merged_presses(mut self) -> Self {
        self.holds.push(Hold::MergedPresses);
        self
    }

    pub fn recent_answers(self, answers: Vec<Answer<RecentAnswer>>) -> Self {
        *self.recent.lock().unwrap() = Queue::new(answers, Ok(recent_world()));
        self
    }

    pub fn seeing(mut self, repos: Vec<SeenRepo>) -> Self {
        self.visible = repos;
        self
    }

    pub fn add_answers(self, answers: Vec<Answer<String>>) -> Self {
        *self.added.lock().unwrap() = Queue::new(answers, Ok("added".into()));
        self
    }

    pub fn tool_read_answers(self, path: &str, answers: Vec<Told>) -> Self {
        let first = Self::tool_world(path);
        self.tool_reads.lock().unwrap().insert(
            path.to_string(),
            Queue::new(answers.into_iter().map(Ok).collect(), Ok(first)),
        );
        self
    }

    pub fn tool_post_answers(self, path: &str, answers: Vec<Told>) -> Self {
        let first = Self::tool_done(path);
        self.tool_posts.lock().unwrap().insert(
            path.to_string(),
            Queue::new(answers.into_iter().map(Ok).collect(), Ok(first)),
        );
        self
    }

    pub fn tool_world(path: &str) -> Told {
        let world = match path {
            "/api/settings/ai-provider" => CLAUDE_WORLD,
            "/api/settings/ai-provider/how" => HOW_WORLD,
            "/api/settings/repos" => REPOS_WORLD,
            "/api/tickets/jiramoves" | "/api/tickets/jiramoves/read" => STATUSES_WORLD,
            "/api/settings/undo" => UNDO_WORLD,
            "/api/newticket/needed" => r#"{"asks": []}"#,
            "/api/tickets/draft" => DRAFT_WORLD,
            "/api/did" => DID_RUNS_WORLD,
            "/api/did?at" => DID_RUN_WORLD,
            "/api/chat" => CHAT_WORLD,
            "/api/newticket/draft" => CHAT_DRAFT_WORLD,
            "/api/ticketchat" => TICKET_CHATS_WORLD,
            other => panic!("the fake `prw` knows no world for {other}"),
        };
        Told {
            ok: true,
            body: serde_json::from_str(world).expect("a valid tool world"),
        }
    }

    pub fn tool_done(path: &str) -> Told {
        let mut body = serde_json::json!({"ok": true, "message": "Saved."});
        match path {
            "/api/settings/repos" => body["view"] = Self::tool_world(path).body,
            "/api/tickets/jiramoves/read" => body = Self::tool_world(path).body,
            "/api/chat/open" | "/api/newticket/needed/open" => {
                body["chat"] = Self::tool_world("/api/chat").body["chat"].clone();
            }
            _ => {}
        }
        Told { ok: true, body }
    }

    pub fn holding_review_now(mut self) -> Self {
        self.holds.push(Hold::ReviewNow);
        self
    }

    pub fn holding_presses(mut self) -> Self {
        self.holds.push(Hold::Presses);
        self
    }

    pub fn refusing_sizes(mut self) -> Self {
        self.sizes.refusing = true;
        self
    }

    pub fn holding_sizes(mut self) -> Self {
        self.sizes.holding = true;
        self
    }

    pub fn queue_press_answers(self, answers: Vec<Answer<QueueOutcome>>) -> Self {
        *self.queue_press.lock().unwrap() =
            Queue::new(answers, Ok(QueueOutcome::Done("Saved.".into())));
        self
    }

    pub fn holding_queue_presses(mut self) -> Self {
        self.holding_queue_press = true;
        self
    }

    pub fn with_accounts(mut self, accounts: Accounts) -> Self {
        self.accounts = Some(accounts);
        self
    }

    pub fn holding_tool_posts(mut self, path: &str) -> Self {
        self.holding_tool = Some(path.to_string());
        self
    }

    pub fn holding_tool_reads(mut self, path: &str) -> Self {
        self.holding_read = Some(path.to_string());
        self
    }

    pub fn answering_checks(mut self) -> Self {
        self.checking = true;
        self
    }

    fn answered<T>(answer: T) -> Receiver<T> {
        let (send, receive) = mpsc::channel();
        let _ = send.send(answer);
        receive
    }
    fn take_tool_read(&self, key: &str, logged: String) -> Told {
        self.seen.lock().unwrap().tool_reads.push(logged);
        let mut all = self.tool_reads.lock().unwrap();
        let queue = all
            .entry(key.to_string())
            .or_insert_with(|| Queue::new(vec![], Ok(Self::tool_world(key))));
        queue.take().expect("a tool read answers")
    }

    fn take_tool_post(&self, path: &str, body: serde_json::Value) -> Receiver<Told> {
        self.tool_post(path, body)
    }

    fn post_instructions(
        &self,
        path: &str,
        body: serde_json::Value,
    ) -> Receiver<Answer<prw_window::claudetool::InstructionReply>> {
        let mut seen = self.seen.lock().unwrap();
        seen.tool_posts.push((path.to_string(), body));
        drop(seen);
        let mut all = self.tool_posts.lock().unwrap();
        let queue = all
            .entry(path.to_string())
            .or_insert_with(|| Queue::new(vec![], Ok(Self::tool_done(path))));
        let told = queue.take().expect("a tool press answers");
        let instructions = if told.body["instructions"].is_object() {
            match serde_json::from_value(told.body["instructions"].clone()) {
                Ok(parsed) => parsed,
                Err(err) => return Self::answered(Err(err.to_string())),
            }
        } else {
            Instructions::default()
        };
        Self::answered(Ok(prw_window::claudetool::InstructionReply {
            ok: told.ok,
            message: told.message(),
            instructions,
        }))
    }

    pub(crate) fn chat_press_path(press: &ChatPress) -> &'static str {
        match press {
            ChatPress::Open { .. } => "/api/chat/open",
            ChatPress::Send { .. } => "/api/chat/send",
            ChatPress::Stop { .. } => "/api/chat/stop",
            ChatPress::Model { .. } => "/api/chat/model",
            ChatPress::Close { .. } => "/api/chat/close",
            ChatPress::Clear { .. } => "/api/chat/clear",
            ChatPress::Undo { .. } => "/api/chat/undo",
            ChatPress::Seen { .. } => "/api/chat/seen",
            ChatPress::Widget { .. } => "/api/chat/widget",
            ChatPress::WidgetClose { .. } => "/api/chat/widget/close",
        }
    }

    pub(crate) fn chat_press_body(press: &ChatPress) -> Value {
        match press {
            ChatPress::Open { args } => json!({"args": args}),
            ChatPress::Send { id, send } => {
                if send.start
                    && send.text.is_empty()
                    && send.texts.is_empty()
                    && send.files.is_empty()
                {
                    return json!({"id": id, "start": true});
                }
                let mut body = json!({
                    "id": id,
                    "text": send.text,
                    "texts": send.texts,
                    "files": send.files,
                });
                if send.start {
                    body["start"] = json!(true);
                }
                body
            }
            ChatPress::Stop { id } | ChatPress::Close { id } | ChatPress::Clear { id } => {
                json!({"id": id})
            }
            ChatPress::Model { id, model, effort } => {
                json!({"id": id, "model": model, "effort": effort})
            }
            ChatPress::Undo { id, n }
            | ChatPress::Seen { id, n }
            | ChatPress::WidgetClose { id, n } => {
                json!({"id": id, "n": n})
            }
            ChatPress::Widget { id, action } => {
                let mut body = json!({
                    "id": id,
                    "n": action.n,
                    "label": action.label,
                    "action": {
                        "name": action.name,
                        "sourceComponentId": action.source_component_id,
                        "context": action.context,
                    },
                });
                if !action.key.is_empty() {
                    body["key"] = json!(action.key);
                }
                body
            }
        }
    }

    fn chat_press_outcome(value: Value) -> ChatPressOutcome {
        ChatPressOutcome {
            chat_id: value["chat"]["id"].as_str().map(str::to_string),
            stored_n: value["messages"][0]["n"].as_i64(),
            raw: value,
        }
    }

    pub(crate) fn map_rx<T: Send + 'static>(
        rx: Receiver<Told>,
        f: impl FnOnce(Told) -> Answer<T> + Send + 'static,
    ) -> Receiver<Answer<T>> {
        match rx.try_recv() {
            Ok(told) => Self::answered(f(told)),
            Err(mpsc::TryRecvError::Disconnected) => Self::answered(Err("no answer".into())),
            Err(mpsc::TryRecvError::Empty) => {
                let (send, receive) = mpsc::channel();
                std::thread::spawn(move || {
                    let mapped = match rx.recv() {
                        Ok(told) => f(told),
                        Err(_) => Err("no answer".into()),
                    };
                    let _ = send.send(mapped);
                });
                receive
            }
        }
    }

    pub(crate) fn parse_thread_told(told: &Told) -> Answer<ThreadAnswer> {
        if told.ok {
            serde_json::from_value::<ThreadAnswer>(told.body.clone())
                .map_err(|err| format!("could not read the chat: {err}"))
        } else {
            Err(told.message())
        }
    }

    pub(crate) fn parse_chat_outcome_told(told: Told) -> Answer<ChatPressOutcome> {
        if told.ok {
            Ok(Self::chat_press_outcome(told.body))
        } else {
            Err(told.message())
        }
    }

    pub(crate) fn parse_ticket_chats_told(told: Told) -> Answer<TicketChatsAnswer> {
        if told.ok {
            serde_json::from_value::<TicketChatsAnswer>(told.body).map_err(|err| err.to_string())
        } else {
            Err(told.message())
        }
    }

    pub(crate) fn read_told<T: serde::de::DeserializeOwned>(told: &Told) -> Answer<T> {
        told.read::<T>("").map_err(|err| err.to_string())
    }

    pub(crate) fn ok_read_told<T: serde::de::DeserializeOwned>(told: Told) -> Answer<T> {
        if told.ok {
            serde_json::from_value(told.body).map_err(|err| err.to_string())
        } else {
            Err(told.message())
        }
    }

    pub(crate) fn ok_msg_told(told: &Told) -> Answer<String> {
        if told.ok {
            Ok(told.message())
        } else {
            Err(told.message())
        }
    }

    pub(crate) fn parse_repos_press_told(told: &Told) -> ReposPressOutcome {
        let mut outcome: ReposPressOutcome =
            serde_json::from_value(told.body.clone()).unwrap_or_default();
        outcome.ok = told.ok;
        if outcome.message.is_empty() {
            outcome.message = told.message();
        }
        outcome
    }

    pub(crate) fn uninstall_body(ask: UninstallAsk) -> serde_json::Value {
        let mut body = serde_json::json!({"keep": ask.keep});
        if ask.in_app {
            body["inApp"] = serde_json::json!(true);
        }
        body
    }

    pub(crate) fn parse_uninstall_told(told: &Told) -> Answer<Removed> {
        if told.ok {
            serde_json::from_value(told.body.clone()).map_err(|err| err.to_string())
        } else {
            let first = told.body["lines"]
                .as_array()
                .and_then(|lines| lines.first())
                .and_then(|line| line.as_str())
                .map(str::to_string);
            Err(first.unwrap_or_else(|| told.message()))
        }
    }

    fn tool_read(&self, path: &str) -> Receiver<Told> {
        self.seen.lock().unwrap().tool_reads.push(path.to_string());
        let mut key = path.split('?').next().unwrap_or_default().to_string();
        if path.contains("&at=") {
            key.push_str("?at");
        }
        if self.holding_read.as_deref() == Some(key.as_str()) {
            let (send, receive) = mpsc::channel();
            self.seen.lock().unwrap().held_reads.push(send);
            return receive;
        }
        let mut all = self.tool_reads.lock().unwrap();
        let queue = all
            .entry(key.clone())
            .or_insert_with(|| Queue::new(vec![], Ok(Self::tool_world(&key))));
        let told = queue.take().expect("a tool read answers");
        Self::answered(told)
    }

    fn tool_post(&self, path: &str, body: serde_json::Value) -> Receiver<Told> {
        let mut seen = self.seen.lock().unwrap();
        seen.tool_posts.push((path.to_string(), body));
        if self.holding_tool.as_deref() == Some(path) {
            let (send, receive) = mpsc::channel();
            seen.held_tools.push(send);
            return receive;
        }
        drop(seen);
        let mut all = self.tool_posts.lock().unwrap();
        let queue = all
            .entry(path.to_string())
            .or_insert_with(|| Queue::new(vec![], Ok(Self::tool_done(path))));
        let told = queue.take().expect("a tool press answers");
        Self::answered(told)
    }
}

impl Prw for Watching {
    fn read_file(
        &self,
        path: PathBuf,
    ) -> Receiver<Result<Vec<u8>, prw_window::prw::ReadFileError>> {
        crate::common::read_file_sync(&path)
    }

    fn layout_store(&self, path: PathBuf) -> Box<dyn prw_window::layout::LayoutStore> {
        Box::new(crate::common::FileLayoutStore(path))
    }

    fn activity(&self, ask: ActivityAsk) -> Receiver<Answer<ActivityAnswer>> {
        self.seen.lock().unwrap().activity.push(ask.clone());
        let answer = self.activity.lock().unwrap().take().map(|mut answer| {
            answer.page = ask.page.min(answer.pages).max(1);
            answer
        });
        Self::answered(answer)
    }

    fn logs(&self, ask: LogsAsk) -> Receiver<Answer<LogsAnswer>> {
        self.seen.lock().unwrap().logs.push(ask);
        let queue = match ask.name {
            LogName::Events => &self.events,
            LogName::Errors => &self.errors,
        };
        let answer = queue.lock().unwrap().take();
        Self::answered(answer)
    }

    fn sessions(&self, page: usize) -> Receiver<Answer<SessionsAnswer>> {
        self.seen.lock().unwrap().sessions.push(page);
        let answer = self.sessions.lock().unwrap().take().map(|mut answer| {
            answer.page = page.min(answer.pages).max(1);
            answer
        });
        Self::answered(answer)
    }

    fn stages(&self, key: String) -> Receiver<Answer<prw_window::stages::StagesAnswer>> {
        self.seen.lock().unwrap().stages.push(key);
        let answer = serde_json::from_str::<prw_window::stages::StagesAnswer>(STAGES_REVIEW_WORLD)
            .map_err(|why| why.to_string());
        Self::answered(answer)
    }

    fn session_screen(&self, id: String, since: String) -> Receiver<Answer<Screen>> {
        let mut seen = self.seen.lock().unwrap();
        seen.screens.push(id);
        seen.sinces.push(since);
        if let Some(screen) = seen.screen_now.clone() {
            if let Some(sent) = seen.screen_now.as_mut().filter(|now| now.adds) {
                sent.rows.drain(..sent.history);
                sent.history = 0;
            }
            return Self::answered(Ok(screen));
        }
        let answer = self.screens.lock().unwrap().take();
        Self::answered(answer)
    }

    fn session_size(&self, id: String, cols: u16, rows: u16) -> Receiver<Answer<ScreenSize>> {
        self.seen.lock().unwrap().sizes.push((id, cols, rows));
        if self.sizes.holding {
            let (send, receive) = mpsc::channel();
            self.seen.lock().unwrap().held_sizes.push(send);
            return receive;
        }
        if self.sizes.refusing {
            return Self::answered(Err(
                "session review-api-212 runs an older host that takes no size".into(),
            ));
        }
        let was = std::mem::replace(&mut *self.sized.lock().unwrap(), ScreenSize { cols, rows });
        Self::answered(Ok(was))
    }

    fn session_keys(&self, id: String, keys: String) -> Receiver<Answer<String>> {
        self.seen.lock().unwrap().keys.push((id, keys));
        Self::answered(Ok("sent".into()))
    }

    fn reviews(&self) -> Receiver<Answer<Reviews>> {
        let mut seen = self.seen.lock().unwrap();
        seen.reviews += 1;
        if seen.holding_reviews {
            let (send, receive) = mpsc::channel();
            seen.held_reviews.push(send);
            return receive;
        }
        drop(seen);
        let answer = self.reviews.lock().unwrap().take();
        Self::answered(answer)
    }

    fn queue(&self) -> Receiver<Answer<QueueAnswer>> {
        let mut seen = self.seen.lock().unwrap();
        seen.queue += 1;
        if seen.holding_queue {
            let (send, receive) = mpsc::channel();
            seen.held_queue.push(send);
            return receive;
        }
        drop(seen);
        let answer = self.queue.lock().unwrap().take();
        Self::answered(answer)
    }

    fn whats_new(&self, _version: String) -> Receiver<Answer<WhatsNew>> {
        Self::answered(Ok(WhatsNew {
            ok: true,
            entries: self.news.clone(),
            ..WhatsNew::default()
        }))
    }

    fn news_since_seen(&self) -> Receiver<Answer<Option<WhatsNew>>> {
        self.seen.lock().unwrap().news_asks += 1;
        Self::answered(Ok(self.news_after_update.clone()))
    }

    fn news_seen(&self) -> Receiver<Answer<String>> {
        self.seen.lock().unwrap().news_marks += 1;
        Self::answered(Ok(String::new()))
    }

    fn welcome(&self) -> Receiver<Answer<Welcome>> {
        if self.holding_welcome {
            let (send, receive) = mpsc::channel();
            self.seen.lock().unwrap().held_welcome = Some(send);
            receive
        } else if self.news_after_update.is_some() {
            Self::answered(Ok(Welcome::default()))
        } else {
            mpsc::channel().1
        }
    }

    fn update_line(&self) -> Receiver<Answer<UpdateLine>> {
        self.seen.lock().unwrap().update_reads += 1;
        let answer = self.update.lock().unwrap().take();
        Self::answered(answer)
    }

    fn merged(&self, repo: Option<String>) -> Receiver<Answer<MergedAnswer>> {
        let mut seen = self.seen.lock().unwrap();
        seen.merged_reads.push(repo);
        let pressed = !seen.merged_presses.is_empty();
        drop(seen);
        let after = self
            .merged_after
            .lock()
            .unwrap()
            .as_mut()
            .filter(|_| pressed)
            .map(Queue::take);
        let answer = after.unwrap_or_else(|| self.merged.lock().unwrap().take());
        Self::answered(answer)
    }

    fn history(&self, open: bool) -> Receiver<Answer<HistoryAnswer>> {
        self.seen.lock().unwrap().history_reads.push(open);
        let answer = self.history.lock().unwrap().take();
        Self::answered(answer)
    }

    fn merged_press(&self, press: MergedPress) -> Receiver<Answer<MergedPressed>> {
        let mut seen = self.seen.lock().unwrap();
        seen.merged_presses.push(press);
        if self.holds.contains(&Hold::MergedPresses) {
            let (send, receive) = mpsc::channel();
            seen.held_merged.push(send);
            return receive;
        }
        drop(seen);
        let answer = self.merged_press.lock().unwrap().take();
        Self::answered(answer)
    }

    fn recent(&self, ask: RecentAsk) -> Receiver<Answer<RecentAnswer>> {
        let mut seen = self.seen.lock().unwrap();
        seen.recent.push(ask.clone());
        let pages = seen.recent_pages;
        drop(seen);
        let answer = self.recent.lock().unwrap().take().map(|mut answer| {
            answer.pages = pages.unwrap_or(answer.pages);
            answer.page = ask.page.min(answer.pages).max(1);
            answer
        });
        Self::answered(answer)
    }

    fn update_now(&self) -> Receiver<Answer<UpdateInstall>> {
        let mut seen = self.seen.lock().unwrap();
        seen.updates += 1;
        if self.holds.contains(&Hold::Updates) {
            let (send, receive) = mpsc::channel();
            seen.held_updates.push(send);
            return receive;
        }
        drop(seen);
        Self::answered(self.update_now.lock().unwrap().take())
    }

    fn open_path(&self, path: PathBuf) -> Receiver<Answer<String>> {
        let mut seen = self.seen.lock().unwrap();
        seen.opened.push(path);
        let (send, receive) = mpsc::channel();
        seen.held_opens.push(send);
        receive
    }

    fn reveal(&self, reveal: Reveal) -> Receiver<Answer<String>> {
        self.seen.lock().unwrap().revealed.push(reveal);
        Self::answered(Ok("Shown in Finder".into()))
    }

    fn errors(&self) -> Receiver<Answer<ErrorsAnswer>> {
        Self::answered(Ok(ErrorsAnswer {
            summary: Summary {
                open: self.open_errors,
                worst: Some("error".into()),
            },
            ..ErrorsAnswer::default()
        }))
    }

    fn my_prs(&self) -> Receiver<Answer<MyPrs>> {
        self.seen.lock().unwrap().my_prs_reads += 1;
        Self::answered(Ok(MyPrs::default()))
    }

    fn check_now(&self) -> Receiver<Result<String, String>> {
        if !self.checking {
            return mpsc::channel().1;
        }
        self.seen.lock().unwrap().checks += 1;
        Self::answered(Ok("Checked".to_string()))
    }

    fn review_now(
        &self,
        pr: prw_types::PrKey,
        auto: bool,
        ask: prw_types::AskFor,
    ) -> Receiver<Answer<Pressed>> {
        let mut seen = self.seen.lock().unwrap();
        seen.review_now.push((pr.repo().to_string(), pr.number()));
        seen.review_now_auto.push(auto);
        seen.review_now_asks.push(ask);
        if self.holds.contains(&Hold::ReviewNow) {
            let (send, receive) = mpsc::channel();
            seen.held_now.push(send);
            return receive;
        }
        drop(seen);
        let answer = self.review_now.lock().unwrap().take();
        Self::answered(answer)
    }

    fn did_runs(&self, pr: prw_types::PrKey) -> Receiver<Answer<DidPicker>> {
        self.seen.lock().unwrap().tool_reads.push(format!(
            "/api/did?repo={}&pr={}",
            pr.repo(),
            pr.number().get()
        ));
        Self::answered(
            serde_json::from_str::<DidPicker>(DID_RUNS_WORLD).map_err(|why| why.to_string()),
        )
    }

    fn did_panel(&self, pr: prw_types::PrKey, at: String) -> Receiver<Answer<DidPanel>> {
        self.seen.lock().unwrap().tool_reads.push(format!(
            "/api/did?repo={}&pr={}&at={at}",
            pr.repo(),
            pr.number().get()
        ));
        Self::answered(
            serde_json::from_str::<DidPanelWire>(DID_RUN_WORLD)
                .map(|wire| wire.panel)
                .map_err(|why| why.to_string()),
        )
    }

    fn queue_press(&self, press: QueuePress) -> Receiver<Answer<QueueOutcome>> {
        let mut seen = self.seen.lock().unwrap();
        seen.queue_presses.push(press);
        if self.holding_queue_press {
            let (send, receive) = mpsc::channel();
            seen.held_queue_presses.push(send);
            return receive;
        }
        drop(seen);
        let answer = self.queue_press.lock().unwrap().take();
        Self::answered(answer)
    }

    fn card_action(&self, action: CardAction) -> Receiver<Answer<String>> {
        let mut seen = self.seen.lock().unwrap();
        seen.presses.push(action);
        if self.holds.contains(&Hold::Presses) {
            let (send, receive) = mpsc::channel();
            seen.held.push(send);
            return receive;
        }
        Self::answered(Ok("Done".into()))
    }

    fn seen_repos(&self) -> Receiver<Answer<Vec<SeenRepo>>> {
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(self.visible.clone()));
        receive
    }

    fn add_repo(&self, repo: String) -> Receiver<Answer<String>> {
        self.seen.lock().unwrap().added.push(repo);
        let answer = self.added.lock().unwrap().take();
        Self::answered(answer)
    }

    fn set_setting(&self, key: String, value: String) -> Receiver<Answer<String>> {
        self.seen.lock().unwrap().settings.push((key, value));
        let answer = self.settings.lock().unwrap().take();
        Self::answered(answer)
    }

    fn auto_pick_models(&self) -> Receiver<Answer<AutoPickResult>> {
        let mut seen = self.seen.lock().unwrap();
        seen.auto_pick_calls += 1;
        if self.holds.contains(&Hold::AutoPick) {
            let (send, receive) = mpsc::channel();
            seen.held_auto_pick.push(send);
            return receive;
        }
        drop(seen);
        Self::answered(self.auto_pick.lock().unwrap().take())
    }

    fn restore_models(&self, snapshot: ModelsSnapshot) -> Receiver<Answer<String>> {
        self.seen.lock().unwrap().restored.push(snapshot);
        Self::answered(self.restore_models.lock().unwrap().take())
    }

    fn accounts(&self) -> Receiver<Answer<Accounts>> {
        let (send, receive) = mpsc::channel();
        match &self.accounts {
            Some(accounts) => {
                let _ = send.send(Ok(accounts.clone()));
            }
            None => std::mem::forget(send),
        }
        receive
    }

    fn fields(&self) -> Receiver<Answer<Fields>> {
        self.seen.lock().unwrap().fields += 1;
        let answer = self.fields.lock().unwrap().take();
        Self::answered(answer)
    }

    fn statuses(&self) -> Receiver<Answer<StatusesAnswer>> {
        let told = self.take_tool_read(
            "/api/tickets/jiramoves",
            "/api/tickets/jiramoves".to_string(),
        );
        let answer = if told.ok {
            told.read::<StatusesAnswer>("")
                .map_err(|err| err.to_string())
        } else {
            Err(told.message())
        };
        Self::answered(answer)
    }

    fn statuses_again(&self) -> Receiver<Answer<StatusesAnswer>> {
        let rx = self.take_tool_post("/api/tickets/jiramoves/read", serde_json::json!({}));
        let told = rx.recv().unwrap_or_else(|_| Told::failed("no answer"));
        let answer = if told.ok {
            told.read::<StatusesAnswer>("")
                .map_err(|err| err.to_string())
        } else {
            Err(told.message())
        };
        Self::answered(answer)
    }

    fn add_instruction(
        &self,
        add: InstructionAdd,
    ) -> Receiver<Answer<prw_window::claudetool::InstructionReply>> {
        self.post_instructions(
            "/api/tickets/instructions/add",
            serde_json::json!({
                "kind": add.kind,
                "where": add.place,
                "value": add.value,
                "step": add.step,
                "mode": add.mode,
            }),
        )
    }

    fn edit_instruction(
        &self,
        edit: InstructionEdit,
    ) -> Receiver<Answer<prw_window::claudetool::InstructionReply>> {
        self.post_instructions(
            "/api/tickets/instructions/edit",
            serde_json::json!({
                "id": edit.id,
                "where": edit.place,
                "value": edit.value,
            }),
        )
    }

    fn remove_instruction(
        &self,
        id: i64,
    ) -> Receiver<Answer<prw_window::claudetool::InstructionReply>> {
        self.post_instructions(
            "/api/tickets/instructions/remove",
            serde_json::json!({"id": id}),
        )
    }

    fn pick_mine_instruction(
        &self,
        skill: String,
    ) -> Receiver<Answer<prw_window::claudetool::InstructionReply>> {
        self.post_instructions(
            "/api/tickets/instructions/mine",
            serde_json::json!({"skill": skill}),
        )
    }

    fn edit_learned_instruction(
        &self,
        scope: String,
        text: String,
    ) -> Receiver<Answer<prw_window::claudetool::InstructionReply>> {
        self.post_instructions(
            "/api/tickets/instructions/learned/edit",
            serde_json::json!({"scope": scope, "text": text}),
        )
    }

    fn remove_learned_instruction(
        &self,
        scope: String,
    ) -> Receiver<Answer<prw_window::claudetool::InstructionReply>> {
        self.post_instructions(
            "/api/tickets/instructions/learned/remove",
            serde_json::json!({"scope": scope}),
        )
    }

    fn ticket_draft(&self, key: String, name: String) -> Receiver<Answer<TicketDraftFile>> {
        let told = self.take_tool_read(
            "/api/tickets/draft",
            format!("/api/tickets/draft?key={key}&name={name}"),
        );
        let answer = if told.ok {
            told.read::<TicketDraftFile>("")
                .map_err(|err| err.to_string())
        } else {
            Err(told.message())
        };
        Self::answered(answer)
    }

    fn needed_asks(&self) -> Receiver<Answer<NeededAnswer>> {
        let told =
            self.take_tool_read("/api/newticket/needed", "/api/newticket/needed".to_string());
        let answer = if told.ok {
            told.read::<NeededAnswer>("").map_err(|err| err.to_string())
        } else {
            Err(told.message())
        };
        Self::answered(answer)
    }

    fn needed_press(&self, press: AskPress) -> Receiver<Answer<Option<NeededOpened>>> {
        let (path, body, is_open) = match &press {
            AskPress::Open { id, how } => (
                "/api/newticket/needed/open",
                serde_json::json!({"id": id, "how": how.as_str()}),
                true,
            ),
            AskPress::Dismiss { id } => (
                "/api/newticket/needed/dismiss",
                serde_json::json!({"id": id}),
                false,
            ),
        };
        let rx = self.take_tool_post(path, body);
        let told = rx.recv().unwrap_or_else(|_| Told::failed("no answer"));
        let answer = if !told.ok {
            Err(told.message())
        } else if is_open {
            Ok(Some(NeededOpened {
                chat_id: told.body["chat"]["id"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string(),
            }))
        } else {
            Ok(None)
        };
        Self::answered(answer)
    }

    fn newticket_draft(&self, chat: String) -> Receiver<Answer<DraftRead>> {
        let told = self.take_tool_read(
            "/api/newticket/draft",
            format!("/api/newticket/draft?chat={chat}"),
        );
        let answer = if told.ok {
            serde_json::from_value::<AnswerDraft>(told.body.clone())
                .map(|d| DraftRead::Draft(Box::new(d)))
                .map_err(|err| err.to_string())
        } else if told.body["written"].is_object() {
            serde_json::from_value::<DraftWritten>(told.body["written"].clone())
                .map(DraftRead::Written)
                .map_err(|err| err.to_string())
        } else {
            Ok(DraftRead::Missing)
        };
        Self::answered(answer)
    }

    fn newticket_press(
        &self,
        chat: String,
        version: Option<i64>,
        press: DraftPress,
    ) -> Receiver<Answer<DraftSaid>> {
        let (path, body) = match &press {
            DraftPress::Create { anyway: true } => (
                "/api/newticket/create",
                serde_json::json!({"chat": chat, "version": version, "anyway": true}),
            ),
            DraftPress::Create { anyway: false } => (
                "/api/newticket/create",
                serde_json::json!({"chat": chat, "version": version}),
            ),
            DraftPress::Update => (
                "/api/newticket/update",
                serde_json::json!({"chat": chat, "version": version}),
            ),
            DraftPress::Discard => (
                "/api/newticket/discard",
                serde_json::json!({"chat": chat, "version": version}),
            ),
            DraftPress::Unlink { key } => (
                "/api/newticket/unlink",
                serde_json::json!({"chat": chat, "version": version, "key": key}),
            ),
            DraftPress::Title { summary } => (
                "/api/newticket/title",
                serde_json::json!({"chat": chat, "version": version, "summary": summary}),
            ),
        };
        let rx = self.take_tool_post(path, body);
        let told = rx.recv().unwrap_or_else(|_| Told::failed("no answer"));
        Self::answered(Ok(DraftSaid {
            ok: told.ok,
            message: told.message(),
            link: told.body["link"].as_str().unwrap_or_default().to_string(),
            duplicate: told.body["duplicate"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
            changed: told.body["changed"] == true,
            version: told.body["version"].as_i64(),
        }))
    }

    fn ticket_mark(&self, key: String, marks: Vec<serde_json::Value>) -> Receiver<Answer<String>> {
        let rx = self.take_tool_post(
            "/api/tickets/mark",
            serde_json::json!({"key": key, "marks": marks}),
        );
        Self::map_rx(rx, |told| {
            if told.ok {
                Ok(told.message())
            } else {
                Err(told.message())
            }
        })
    }

    fn ticket_build(&self, key: String) -> Receiver<Answer<String>> {
        let rx = self.take_tool_post("/api/tickets/build", serde_json::json!({"key": key}));
        let told = rx.recv().unwrap_or_else(|_| Told::failed("no answer"));
        Self::answered(if told.ok {
            Ok(told.message())
        } else {
            Err(told.message())
        })
    }

    fn chat_read(&self, id: String, since: i64) -> Receiver<Answer<ThreadAnswer>> {
        let encoded = prw_answers::wire::PercentEncode::encode(&id);
        let path = if since == 0 {
            format!("/api/chat?id={encoded}")
        } else {
            format!("/api/chat?id={encoded}&since={since}")
        };
        let rx = self.tool_read(&path);
        Self::map_rx(rx, |told| Self::parse_thread_told(&told))
    }

    fn chat_press(&self, press: ChatPress) -> Receiver<Answer<ChatPressOutcome>> {
        let path = Self::chat_press_path(&press);
        let body = Self::chat_press_body(&press);
        let rx = self.tool_post(path, body);
        Self::map_rx(rx, Self::parse_chat_outcome_told)
    }

    fn ticket_chats(&self, keys: Vec<String>) -> Receiver<Answer<TicketChatsAnswer>> {
        let joined = keys.join(",");
        let path = format!(
            "/api/ticketchat?keys={}",
            prw_answers::wire::PercentEncode::encode(&joined)
        );
        let rx = self.tool_read(&path);
        Self::map_rx(rx, Self::parse_ticket_chats_told)
    }

    fn repos_tool(&self) -> Receiver<Answer<ReposAnswer>> {
        let rx = self.tool_read("/api/settings/repos");
        Self::map_rx(rx, |told| Self::read_told(&told))
    }

    fn repos_tool_press(&self, press: ReposPress) -> Receiver<Answer<ReposPressOutcome>> {
        let body = serde_json::to_value(&press).unwrap_or_else(|_| serde_json::json!({}));
        let rx = self.tool_post("/api/settings/repos", body);
        Self::map_rx(rx, |told| Ok(Self::parse_repos_press_told(&told)))
    }

    fn claude_tool(&self) -> Receiver<Answer<ClaudeAnswer>> {
        let rx = self.tool_read("/api/settings/ai-provider");
        Self::map_rx(rx, |told| Self::read_told(&told))
    }

    fn claude_how(&self, name: String) -> Receiver<Answer<How>> {
        let path = format!("/api/settings/ai-provider/how?name={name}");
        let rx = self.tool_read(&path);
        Self::map_rx(rx, |told| Self::read_told(&told))
    }

    fn claude_switch(&self, which: String, on: bool) -> Receiver<Answer<SwitchOutcome>> {
        let body = serde_json::json!({"which": which, "on": on});
        let rx = self.tool_post("/api/settings/ai-provider/switch", body);
        Self::map_rx(rx, Self::ok_read_told)
    }

    fn claude_reveal(&self, name: String, file: String) -> Receiver<Answer<String>> {
        let body = serde_json::json!({"name": name, "file": file});
        let rx = self.tool_post("/api/settings/ai-provider/reveal", body);
        Self::map_rx(rx, |told| Self::ok_msg_told(&told))
    }

    fn claude_rules(&self) -> Receiver<Answer<String>> {
        let rx = self.tool_post("/api/settings/ai-provider/rules", serde_json::json!({}));
        Self::map_rx(rx, |told| Self::ok_msg_told(&told))
    }

    fn undo_list(&self) -> Receiver<Answer<UndoList>> {
        let rx = self.tool_read("/api/settings/undo");
        Self::map_rx(rx, |told| Self::read_told(&told))
    }

    fn undo_rollback(&self, mark: String) -> Receiver<Answer<String>> {
        let rx = self.tool_post("/api/config/rollback", serde_json::json!({"mark": mark}));
        Self::map_rx(rx, |told| Self::ok_msg_told(&told))
    }

    fn uninstall(&self, ask: UninstallAsk) -> Receiver<Answer<Removed>> {
        let rx = self.tool_post("/api/setup/uninstall", Self::uninstall_body(ask));
        Self::map_rx(rx, |told| Self::parse_uninstall_told(&told))
    }

    fn fields_found(&self, find: String) -> Receiver<Answer<Fields>> {
        self.seen.lock().unwrap().finds.push(find.clone());
        self.fields()
    }

    fn usage(&self) -> Receiver<Answer<UsageAnswer>> {
        self.seen.lock().unwrap().usage += 1;
        let answer = self.usage.lock().unwrap().take();
        Self::answered(answer)
    }

    fn keys(&self) -> Receiver<Answer<BTreeMap<String, String>>> {
        Self::answered(Ok(self.keys.lock().unwrap().clone()))
    }

    fn changes(&self) -> Option<Receiver<()>> {
        self.changes.lock().unwrap().take()
    }

    fn draw_lag(&self, key: &str, state: &str, gap_secs: i64) {
        self.seen
            .lock()
            .unwrap()
            .lags
            .push((key.to_string(), state.to_string(), gap_secs));
    }
}

pub fn fresh(name: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("watching");
    std::fs::create_dir_all(&dir).unwrap();
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let file = dir.join(format!("{}-{n}-{name}", std::process::id()));
    let _ = std::fs::remove_file(&file);
    file
}

pub fn window(name: &str, prw: impl Prw + 'static) -> Harness<'static, App> {
    window_sized(name, prw, egui::vec2(1400.0, 900.0))
}

pub fn window_sized(
    name: &str,
    prw: impl Prw + 'static,
    size: egui::Vec2,
) -> Harness<'static, App> {
    window_on(fresh(name), prw, size)
}

pub fn window_on(
    layout: PathBuf,
    prw: impl Prw + 'static,
    size: egui::Vec2,
) -> Harness<'static, App> {
    fix_clock();
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(size)
            .with_accessibility_check(true)
            .build_eframe(move |_cc| App::new(layout, Box::new(prw)));
    harness.run_steps(3);
    harness
}
