#![allow(dead_code)]
use super::watching::{Watching, CHAT_DRAFT_WORLD, DID_RUNS_WORLD, DRAFT_WORLD, STATUSES_WORLD};
use super::Told;
use prw_answers::chat::{ChatPress, ChatPressOutcome, ThreadAnswer, TicketChatsAnswer};
use prw_answers::claudetool::{ClaudeAnswer, How, SwitchOutcome};
use prw_answers::did::DidPanelWire;
use prw_answers::instructions::{InstructionAdd, InstructionEdit, TicketDraftFile};
use prw_answers::newticket::{
    AskPress, Draft as AnswerDraft, DraftPress, DraftRead, DraftSaid, DraftWritten, NeededAnswer,
    NeededOpened,
};
use prw_answers::queue::{Cost, QueueOutcome, Raise};
use prw_answers::repostool::{ReposAnswer, ReposPress, ReposPressOutcome};
use prw_answers::ticketpictures::{PictureSize, TicketPicture};
use prw_answers::tickets::StatusesAnswer;
use prw_answers::undo::UndoList;
use prw_answers::uninstall::{Removed, UninstallAsk};
use prw_window::accounts::{Access, Accounts};
use prw_window::activity::{ActivityAnswer, ActivityAsk};
use prw_window::addrepo::SeenRepo;
use prw_window::appearance::Appearance;
use prw_window::claimask::ClaimQuestion;
use prw_window::did::{DidPanel, DidPicker};
use prw_window::errors::ErrorsAnswer;
use prw_window::expand::Comments;
use prw_window::fields::Fields;
use prw_window::health::{Check, Health, Moved};
use prw_window::history::HistoryAnswer;
use prw_window::logs::{LogName, LogsAnswer, LogsAsk, Which};
use prw_window::merged::{MergedPress, MergedPressed};
use prw_window::minepress::MinePress;
use prw_window::myprs::MyPrs;
use prw_window::panel::{PanelAnswer, PanelPress};
use prw_window::prw::{CardAction, Prw, TicketPress};
use prw_window::queue::QueueAnswer;
use prw_window::queuepress::QueuePress;
use prw_window::rebaseask::RebaseFacts;
use prw_window::reviewnow::Pressed;
use prw_window::reviews::Reviews;
use prw_window::sessions::{RunStyle, Screen, ScreenHue, ScreenRun, ScreenSize, SessionsAnswer};
use prw_window::stages::StagesAnswer;
use prw_window::terminaldata::{TermCursor, TerminalError, TerminalFolder, TerminalSnapshot};
use prw_window::tickets::{Tickets, TicketsRead};
use prw_window::updateline::{UpdateInstall, UpdateLine};
use prw_window::usage::UsageAnswer;
use prw_window::welcome::Welcome;
use prw_window::whatsnew::WhatsNew;
use std::any::Any;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};

pub const WORLD: &str = include_str!("../worlds/my-prs.json");
pub const RUNNING_WORLD: &str = include_str!("../worlds/my-prs-review-running.json");
pub const ADD_REPO_WORLD: &str = include_str!("../worlds/add-repo.json");
pub const TICKETS_WORLD: &str = include_str!("../worlds/my-tickets.json");
pub const WAITING_WORLD: &str = include_str!("../worlds/my-tickets-waiting.json");
pub const STARTED_WORLD: &str = include_str!("../worlds/my-tickets-started.json");
pub const ACTIONS_WORLD: &str = include_str!("../worlds/my-tickets-actions.json");
pub const ASKS_WORLD: &str = include_str!("../worlds/my-tickets-asks.json");
pub const NEEDED_WORLD: &str = include_str!("../worlds/needed.json");
pub const CLAIMED_WORLD: &str = include_str!("../worlds/my-tickets-claimed.json");
pub const STAGES_TICKETS_WORLD: &str = include_str!("../worlds/my-tickets-stages.json");
pub const STEPS_TICKETS_WORLD: &str = include_str!("../worlds/my-tickets-steps.json");
pub const STAGES_STORY: &str = include_str!("../worlds/stages-story.json");
pub const STAGES_TICKET: &str = include_str!("../worlds/stages-ticket.json");
pub const STAGES_PR: &str = include_str!("../worlds/stages-pr.json");
pub const STAGES_REVIEW: &str = include_str!("../worlds/stages-review.json");
pub const COMMENTS_WORLD: &str = include_str!("../worlds/ticket-comments.json");
pub const ERRORS_WORLD: &str = include_str!("../worlds/errors.json");
pub const ACTIVITY_WORLD: &str = include_str!("../worlds/activity.json");
pub const EVENTS_WORLD: &str = include_str!("../worlds/logs-events.json");
pub const ERRORS_LOG_WORLD: &str = include_str!("../worlds/logs-errors.json");
pub const REVIEWS_WORLD: &str = include_str!("../worlds/reviews.json");
pub const REVIEWS_CARDS_WORLD: &str = include_str!("../worlds/reviews-cards.json");
pub const REVIEWS_STOPPED_WORLD: &str = include_str!("../worlds/reviews-stopped.json");
pub const REVIEWS_GO_WORLD: &str = include_str!("../worlds/reviews-go.json");
pub const QUEUE_WORLD: &str = include_str!("../worlds/queue.json");
pub const DRAFT_DIFF_WORLD: &str = include_str!("../worlds/draft-diff.json");
pub const UPDATE_WORLD: &str = include_str!("../worlds/update-line.json");
pub const DID_RUN_WORLD: &str = include_str!("../worlds/did-run.json");
pub const USAGE_WORLD: &str = include_str!("../worlds/usage.json");
pub const MERGED_WORLD: &str = include_str!("../worlds/merged.json");
pub const RECENT_WORLD: &str = include_str!("../worlds/recent.json");
pub const SESSIONS_WORLD: &str = include_str!("../worlds/sessions.json");
pub const SESSIONS_STOP_WORLD: &str = include_str!("../worlds/sessions-stop.json");
pub const SCREEN_WORLD: &str = include_str!("../worlds/session-screen.json");

pub fn health_of(fresh: bool) -> Health {
    let check = |id: &str, name: &str, level: &str, text: &str, fix: &str| Check {
        id: id.into(),
        level: level.into(),
        name: name.into(),
        text: text.into(),
        fix: fix.into(),
        ..Default::default()
    };
    let skills = if fresh {
        check(
            "skills",
            "Skills",
            "red",
            "2 skills are older than the app",
            "Press Update skills in Settings.",
        )
    } else {
        check("skills", "Skills", "green", "ok", "")
    };
    let changed = fresh.then(|| {
        vec![Moved {
            id: "skills".into(),
            name: "Skills".into(),
        }]
    });
    Health {
        at: "2026-11-23T14:41:00Z".into(),
        when: "14:41".into(),
        checks: vec![
            check("gh", "GitHub", "green", "signed in as a user", ""),
            check("watcher", "Watcher", "green", "runs every minute", ""),
            skills,
        ],
        changed,
    }
}

pub type Calls = Arc<Mutex<Vec<String>>>;
pub type Held = Arc<Mutex<Vec<mpsc::Sender<Result<String, String>>>>>;
pub type HeldRebase = Arc<Mutex<Vec<mpsc::Sender<Result<RebaseFacts, String>>>>>;
pub type HeldMyPrs = Arc<Mutex<Vec<mpsc::Sender<Result<MyPrs, String>>>>>;

pub type HeldInstallPlus =
    Arc<Mutex<Vec<mpsc::Sender<Result<Option<std::path::PathBuf>, String>>>>>;

#[derive(Default)]
struct FakeTerm {
    next_id: u64,
    tabs: BTreeMap<u64, TerminalSnapshot>,
}

pub struct Fixed {
    pub prs: MyPrs,
    pub tickets: &'static str,
    pub reviews: &'static str,
    pub update: Option<UpdateLine>,
    pub panel: Option<PanelAnswer>,
    pub pressed: Pressed,
    pub accounts: Option<Accounts>,
    pub fields: Fields,
    pub welcome: Option<Welcome>,
    pub look: Option<Appearance>,
    pub needed: Option<&'static str>,
    pub picture: Option<&'static str>,
    pub health: Option<Health>,
    pub history: Option<HistoryAnswer>,
    pub news: Option<WhatsNew>,
    pub reads: BTreeMap<&'static str, &'static str>,
    pub calls: Calls,
    pub held: Option<Held>,
    pub rebase_held: Option<HeldRebase>,
    pub prs_held: Option<HeldMyPrs>,
    pub install_plus_held: Option<HeldInstallPlus>,
    pub hold_presses: Arc<AtomicBool>,
    parked: Arc<Mutex<Vec<Box<dyn Any + Send>>>>,
    terminal: Arc<Mutex<FakeTerm>>,
}

impl Fixed {
    pub fn new(prs: MyPrs, tickets: &'static str, reviews: &'static str) -> Self {
        Fixed {
            prs,
            tickets,
            reviews,
            update: None,
            panel: None,
            pressed: Pressed::default(),
            accounts: None,
            fields: serde_json::from_str(include_str!("../worlds/settings-fields.json"))
                .expect("valid settings fields world fixture"),
            welcome: None,
            look: None,
            needed: None,
            picture: None,
            health: None,
            history: None,
            news: None,
            reads: BTreeMap::new(),
            calls: Calls::default(),
            held: None,
            rebase_held: None,
            prs_held: None,
            install_plus_held: None,
            hold_presses: Arc::new(AtomicBool::new(false)),
            parked: Arc::new(Mutex::new(Vec::new())),
            terminal: Arc::new(Mutex::new(FakeTerm::default())),
        }
    }

    fn park<T: Send + 'static>(&self, send: mpsc::Sender<T>) {
        self.parked.lock().unwrap().push(Box::new(send));
    }

    pub fn holding(mut self) -> (Self, Held) {
        let held = Held::default();
        self.held = Some(Arc::clone(&held));
        (self, held)
    }

    pub fn holding_rebase(mut self) -> (Self, HeldRebase) {
        let held = HeldRebase::default();
        self.rebase_held = Some(Arc::clone(&held));
        (self, held)
    }

    pub fn holding_my_prs(mut self) -> (Self, HeldMyPrs) {
        let held = HeldMyPrs::default();
        self.prs_held = Some(Arc::clone(&held));
        (self, held)
    }

    pub fn holding_install_plus(mut self) -> (Self, HeldInstallPlus) {
        let held = HeldInstallPlus::default();
        self.install_plus_held = Some(Arc::clone(&held));
        (self, held)
    }

    pub fn answering(mut self, path: &'static str, world: &'static str) -> Self {
        self.reads.insert(path, world);
        self
    }

    fn log(&self, call: impl Into<String>) {
        self.calls.lock().unwrap().push(call.into());
    }

    fn world(&self, path: &str, own: &'static str) -> &'static str {
        self.reads.get(path).copied().unwrap_or(own)
    }

    pub fn card_request(action: &CardAction) -> String {
        let action_word = |word: &str| format!("POST /api/action {word}");
        match action {
            CardAction::AutoFix { .. } => action_word("thread-autofix"),
            CardAction::AutoPush { .. } => action_word("thread-autopush"),
            CardAction::Start { .. } => action_word("thread-tell"),
            CardAction::Approve { .. } => "POST /api/approve".into(),
            CardAction::Busy { .. } => action_word("review-busy"),
            CardAction::RepoAutoReview { on, .. } => action_word(if *on {
                "repo-auto-review-on"
            } else {
                "repo-auto-review-off"
            }),
            CardAction::AutoReview { on } => action_word(if *on {
                "auto-review-on"
            } else {
                "auto-review-off"
            }),
            CardAction::HeldMine { .. } => "POST /api/usage/mine".into(),
            CardAction::ReviewNow { .. } => action_word("review-now"),
            CardAction::PrAutoReview { .. } => action_word("pr-auto-review"),
            CardAction::ReviewResume { .. } => action_word("review-resume"),
            CardAction::Queue { .. } => action_word("queue-order"),
            CardAction::Session { word, .. } if word == "export" => {
                "POST /api/terminal/export".into()
            }
            CardAction::Session { word, .. } if word == "ticket-stop" => {
                "POST /api/tickets/stop".into()
            }
            CardAction::Press { word, .. } | CardAction::Session { word, .. } => action_word(word),
            CardAction::Mine { press, .. } => match press {
                MinePress::Mark { .. } | MinePress::ChangeDone { .. } => {
                    action_word("mark-finding")
                }
                MinePress::TeamMark { .. } => "POST /api/teamcomments/mark".into(),
                MinePress::TeamPost { .. } => "POST /api/teamcomments/post".into(),
                MinePress::Tell { .. } => action_word("thread-tell"),
                MinePress::Send { .. } => action_word("thread-send"),
                MinePress::Rerun { .. } => action_word("check-rerun"),
                MinePress::Rebase { .. } => action_word("rebase-now"),
                MinePress::Reviewers { .. } => action_word("pr-reviewers"),
                MinePress::WaitSet { .. } => "POST /api/waits/set".into(),
                MinePress::WaitClear { .. } => "POST /api/waits/clear".into(),
                MinePress::AfterClear => "POST /api/waits/after/clear".into(),
                MinePress::ConditionMet { .. } => "POST /api/waits/met".into(),
            },
            CardAction::Ticket { press, .. } => {
                let act = match press {
                    TicketPress::Stop => "stop",
                    TicketPress::Start { .. } => "start",
                    TicketPress::Unclaim => "unclaim",
                    TicketPress::Mine => "mine",
                    TicketPress::Unblock => "unblock",
                    TicketPress::JiraMove { .. } => "jiramove",
                    TicketPress::Auto { .. } => "auto",
                    TicketPress::Build => "build",
                    TicketPress::Answer { .. } => "answer",
                    TicketPress::Choose { .. } => "choose",
                    TicketPress::Steps { .. } => "steps",
                    TicketPress::QuestionDismiss { .. } => "question-dismiss",
                    TicketPress::Mark { .. } => "mark",
                };
                format!("POST /api/tickets/{act}")
            }
            CardAction::ChatClear => "POST /api/chat/clear".into(),
            CardAction::DraftDiscard { .. } => "POST /api/newticket/discard".into(),
        }
    }

    fn answer_of(body: &serde_json::Value) -> Option<Told> {
        let raise = body["action"] == "at-once" && body["ack"] != true;
        raise.then(|| Told {
            ok: false,
            body: serde_json::json!({
                "ok": false, "message": "Add another PR review worker?",
                "ask": {
                    "title": "Add another PR review worker?",
                    "sub": "3 reviews would run at the same time, each using your Claude usage.",
                    "queue": body["queue"], "n": body["n"], "yes": "Add a worker",
                    "costs": [{"reviews": "PR reviews", "mb": null, "of": null}], "least": 5, "always": false, "past": 4,
                }
            }),
        })
    }

    pub fn merged_request(press: &MergedPress) -> &'static str {
        match press {
            MergedPress::Remove(_) => "POST /api/merged/remove",
            MergedPress::Branch(_) => "POST /api/merged/branch",
            MergedPress::Clear(_) => "POST /api/merged/clear",
            MergedPress::Branches(_) => "POST /api/merged/branches",
            MergedPress::Hand(..) => "POST /api/merged/hand",
        }
    }

    pub fn panel_request(press: &PanelPress) -> String {
        match press {
            PanelPress::PowerOn => "POST /api/action power-on".into(),
            PanelPress::Shutdown { .. } => "POST /api/action shutdown".into(),
            PanelPress::Interval { .. } => "POST /api/action interval".into(),
            PanelPress::Hours { .. } => "POST /api/action hours".into(),
            PanelPress::Switch { id, on } => {
                format!("POST /api/action {id}-{}", if *on { "on" } else { "off" })
            }
            PanelPress::PauseNoteSeen => "POST /api/action pause-note-seen".into(),
            PanelPress::ProviderNoteSeen => "POST /api/action provider-note-seen".into(),
            PanelPress::DismissPlusMigration => "POST /api/action migration-plus-dismiss".into(),
            PanelPress::TakeWatcher => "POST /api/action take-watcher".into(),
        }
    }

    fn tool_read(&self, path: &str) -> Receiver<Told> {
        self.log(format!("GET {path}"));
        let (send, receive) = mpsc::channel();
        let key = path.split('?').next().unwrap_or_default();
        let one_run = path.contains("&at=");
        let world = match (key, self.needed) {
            ("/api/newticket/needed", Some(world)) => Some(world),
            ("/api/did", _) if one_run => Some(DID_RUN_WORLD),
            _ => self.reads.get(key).copied(),
        };
        let told = match world {
            Some(world) => Told {
                ok: true,
                body: serde_json::from_str(world).expect("a valid tool world"),
            },
            None => Watching::tool_world(key),
        };
        let _ = send.send(told);
        receive
    }

    fn tool_post(&self, path: &str, body: &serde_json::Value) -> Receiver<Told> {
        match body["do"].as_str().or(body["action"].as_str()) {
            Some(word) => self.log(format!("POST {path} {word}")),
            None => self.log(format!("POST {path}")),
        }
        let (send, receive) = mpsc::channel();
        if self.hold_presses.load(Ordering::SeqCst) {
            self.park(send);
        } else {
            let _ = send.send(Self::answer_of(body).unwrap_or_else(|| Watching::tool_done(path)));
        }
        receive
    }
}

impl Prw for Fixed {
    fn read_file(
        &self,
        path: std::path::PathBuf,
    ) -> Receiver<Result<Vec<u8>, prw_window::prw::ReadFileError>> {
        crate::common::read_file_sync(&path)
    }

    fn layout_store(&self, path: std::path::PathBuf) -> Box<dyn prw_window::layout::LayoutStore> {
        Box::new(crate::common::FileLayoutStore(path))
    }

    fn statuses(&self) -> Receiver<Result<StatusesAnswer, String>> {
        self.log("GET /api/tickets/jiramoves");
        let (send, receive) = mpsc::channel();
        let _ = send.send(
            serde_json::from_str::<StatusesAnswer>(
                self.world("/api/tickets/jiramoves", STATUSES_WORLD),
            )
            .map_err(|err| err.to_string()),
        );
        receive
    }

    fn statuses_again(&self) -> Receiver<Result<StatusesAnswer, String>> {
        self.log("POST /api/tickets/jiramoves/read");
        let (send, receive) = mpsc::channel();
        let _ = send.send(
            serde_json::from_str::<StatusesAnswer>(
                self.world("/api/tickets/jiramoves/read", STATUSES_WORLD),
            )
            .map_err(|err| err.to_string()),
        );
        receive
    }

    fn add_instruction(
        &self,
        _add: InstructionAdd,
    ) -> Receiver<Result<prw_window::claudetool::InstructionReply, String>> {
        self.log("POST /api/tickets/instructions/add");
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(prw_window::claudetool::InstructionReply {
            ok: true,
            ..Default::default()
        }));
        receive
    }

    fn edit_instruction(
        &self,
        _edit: InstructionEdit,
    ) -> Receiver<Result<prw_window::claudetool::InstructionReply, String>> {
        self.log("POST /api/tickets/instructions/edit");
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(prw_window::claudetool::InstructionReply {
            ok: true,
            ..Default::default()
        }));
        receive
    }

    fn remove_instruction(
        &self,
        _id: i64,
    ) -> Receiver<Result<prw_window::claudetool::InstructionReply, String>> {
        self.log("POST /api/tickets/instructions/remove");
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(prw_window::claudetool::InstructionReply {
            ok: true,
            ..Default::default()
        }));
        receive
    }

    fn pick_mine_instruction(
        &self,
        _skill: String,
    ) -> Receiver<Result<prw_window::claudetool::InstructionReply, String>> {
        self.log("POST /api/tickets/instructions/mine");
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(prw_window::claudetool::InstructionReply {
            ok: true,
            ..Default::default()
        }));
        receive
    }

    fn edit_learned_instruction(
        &self,
        _scope: String,
        _text: String,
    ) -> Receiver<Result<prw_window::claudetool::InstructionReply, String>> {
        self.log("POST /api/tickets/instructions/learned/edit");
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(prw_window::claudetool::InstructionReply {
            ok: true,
            ..Default::default()
        }));
        receive
    }

    fn remove_learned_instruction(
        &self,
        _scope: String,
    ) -> Receiver<Result<prw_window::claudetool::InstructionReply, String>> {
        self.log("POST /api/tickets/instructions/learned/remove");
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(prw_window::claudetool::InstructionReply {
            ok: true,
            ..Default::default()
        }));
        receive
    }

    fn ticket_draft(&self, key: String, name: String) -> Receiver<Result<TicketDraftFile, String>> {
        self.log(format!("GET /api/tickets/draft?key={key}&name={name}"));
        let (send, receive) = mpsc::channel();
        let _ = send.send(
            serde_json::from_str::<TicketDraftFile>(self.world("/api/tickets/draft", DRAFT_WORLD))
                .map_err(|err| err.to_string()),
        );
        receive
    }

    fn needed_asks(&self) -> Receiver<Result<NeededAnswer, String>> {
        self.log("GET /api/newticket/needed");
        let raw = self
            .needed
            .unwrap_or_else(|| self.world("/api/newticket/needed", r#"{"asks": []}"#));
        let (send, receive) = mpsc::channel();
        let _ = send.send(serde_json::from_str::<NeededAnswer>(raw).map_err(|err| err.to_string()));
        receive
    }

    fn needed_press(&self, press: AskPress) -> Receiver<Result<Option<NeededOpened>, String>> {
        let (path, is_open) = match &press {
            AskPress::Open { .. } => ("POST /api/newticket/needed/open", true),
            AskPress::Dismiss { .. } => ("POST /api/newticket/needed/dismiss", false),
        };
        self.log(path);
        let (send, receive) = mpsc::channel();
        if self.hold_presses.load(Ordering::SeqCst) {
            self.park(send);
        } else if is_open {
            let _ = send.send(Ok(Some(NeededOpened {
                chat_id: "ab12cd34".into(),
            })));
        } else {
            let _ = send.send(Ok(None));
        }
        receive
    }

    fn newticket_draft(&self, chat: String) -> Receiver<Result<DraftRead, String>> {
        self.log(format!("GET /api/newticket/draft?chat={chat}"));
        let raw = self.world("/api/newticket/draft", CHAT_DRAFT_WORLD);
        let (send, receive) = mpsc::channel();
        let answer = if let Ok(value) = serde_json::from_str::<serde_json::Value>(raw) {
            if value["ok"] == false {
                if value["written"].is_object() {
                    serde_json::from_value::<DraftWritten>(value["written"].clone())
                        .map(DraftRead::Written)
                        .map_err(|err| err.to_string())
                } else {
                    Ok(DraftRead::Missing)
                }
            } else {
                serde_json::from_value::<AnswerDraft>(value)
                    .map(|d| DraftRead::Draft(Box::new(d)))
                    .map_err(|err| err.to_string())
            }
        } else {
            Err("invalid draft world".into())
        };
        let _ = send.send(answer);
        receive
    }

    fn newticket_press(
        &self,
        _chat: String,
        _version: Option<i64>,
        press: DraftPress,
    ) -> Receiver<Result<DraftSaid, String>> {
        let path = match press {
            DraftPress::Create { .. } => "POST /api/newticket/create",
            DraftPress::Update => "POST /api/newticket/update",
            DraftPress::Discard => "POST /api/newticket/discard",
            DraftPress::Unlink { .. } => "POST /api/newticket/unlink",
            DraftPress::Title { .. } => "POST /api/newticket/title",
        };
        self.log(path);
        let (send, receive) = mpsc::channel();
        if self.hold_presses.load(Ordering::SeqCst) {
            self.park(send);
        } else {
            let _ = send.send(Ok(DraftSaid {
                ok: true,
                message: "Saved.".into(),
                ..Default::default()
            }));
        }
        receive
    }

    fn ticket_mark(
        &self,
        _key: String,
        _marks: Vec<serde_json::Value>,
    ) -> Receiver<Result<String, String>> {
        self.log("POST /api/tickets/mark");
        let (send, receive) = mpsc::channel();
        if self.hold_presses.load(Ordering::SeqCst) {
            self.park(send);
        } else {
            let _ = send.send(Ok("Saved.".into()));
        }
        receive
    }

    fn ticket_build(&self, _key: String) -> Receiver<Result<String, String>> {
        self.log("POST /api/tickets/build");
        let (send, receive) = mpsc::channel();
        if self.hold_presses.load(Ordering::SeqCst) {
            self.park(send);
        } else {
            let _ = send.send(Ok("Saved.".into()));
        }
        receive
    }

    fn chat_read(&self, id: String, since: i64) -> Receiver<Result<ThreadAnswer, String>> {
        let encoded = prw_answers::wire::PercentEncode::encode(&id);
        let path = if since == 0 {
            format!("/api/chat?id={encoded}")
        } else {
            format!("/api/chat?id={encoded}&since={since}")
        };
        Watching::map_rx(self.tool_read(&path), |told| {
            Watching::parse_thread_told(&told)
        })
    }

    fn chat_press(&self, press: ChatPress) -> Receiver<Result<ChatPressOutcome, String>> {
        let path = Watching::chat_press_path(&press).to_string();
        let body = Watching::chat_press_body(&press);
        Watching::map_rx(
            self.tool_post(&path, &body),
            Watching::parse_chat_outcome_told,
        )
    }

    fn ticket_chats(&self, keys: Vec<String>) -> Receiver<Result<TicketChatsAnswer, String>> {
        let joined = keys.join(",");
        let path = format!(
            "/api/ticketchat?keys={}",
            prw_answers::wire::PercentEncode::encode(&joined)
        );
        Watching::map_rx(self.tool_read(&path), Watching::parse_ticket_chats_told)
    }

    fn fields_found(&self, _find: String) -> Receiver<Result<Fields, String>> {
        self.log("GET /api/settings/fields?find");
        self.fields()
    }

    fn repos_tool(&self) -> Receiver<Result<ReposAnswer, String>> {
        Watching::map_rx(self.tool_read("/api/settings/repos"), |told| {
            Watching::read_told(&told)
        })
    }

    fn repos_tool_press(&self, press: ReposPress) -> Receiver<Result<ReposPressOutcome, String>> {
        let body = serde_json::to_value(&press).unwrap_or_else(|_| serde_json::json!({}));
        Watching::map_rx(self.tool_post("/api/settings/repos", &body), |told| {
            Ok(Watching::parse_repos_press_told(&told))
        })
    }

    fn claude_tool(&self) -> Receiver<Result<ClaudeAnswer, String>> {
        Watching::map_rx(self.tool_read("/api/settings/ai-provider"), |told| {
            Watching::read_told(&told)
        })
    }

    fn claude_how(&self, name: String) -> Receiver<Result<How, String>> {
        let path = format!("/api/settings/ai-provider/how?name={name}");
        Watching::map_rx(self.tool_read(&path), |told| Watching::read_told(&told))
    }

    fn claude_switch(&self, which: String, on: bool) -> Receiver<Result<SwitchOutcome, String>> {
        let body = serde_json::json!({"which": which, "on": on});
        Watching::map_rx(
            self.tool_post("/api/settings/ai-provider/switch", &body),
            Watching::ok_read_told,
        )
    }

    fn claude_reveal(&self, name: String, file: String) -> Receiver<Result<String, String>> {
        let body = serde_json::json!({"name": name, "file": file});
        Watching::map_rx(
            self.tool_post("/api/settings/ai-provider/reveal", &body),
            |told| Watching::ok_msg_told(&told),
        )
    }

    fn claude_rules(&self) -> Receiver<Result<String, String>> {
        Watching::map_rx(
            self.tool_post("/api/settings/ai-provider/rules", &serde_json::json!({})),
            |told| Watching::ok_msg_told(&told),
        )
    }

    fn undo_list(&self) -> Receiver<Result<UndoList, String>> {
        Watching::map_rx(self.tool_read("/api/settings/undo"), |told| {
            Watching::read_told(&told)
        })
    }

    fn undo_rollback(&self, mark: String) -> Receiver<Result<String, String>> {
        Watching::map_rx(
            self.tool_post("/api/config/rollback", &serde_json::json!({"mark": mark})),
            |told| Watching::ok_msg_told(&told),
        )
    }

    fn uninstall(&self, ask: UninstallAsk) -> Receiver<Result<Removed, String>> {
        Watching::map_rx(
            self.tool_post("/api/setup/uninstall", &Watching::uninstall_body(ask)),
            |told| Watching::parse_uninstall_told(&told),
        )
    }

    fn look(&self) -> Receiver<Result<Appearance, String>> {
        match &self.look {
            Some(look) => {
                let (send, receive) = mpsc::channel();
                let _ = send.send(Ok(look.clone()));
                receive
            }
            None => mpsc::channel().1,
        }
    }

    fn keep_look(&self, _look: Appearance) -> Receiver<Result<String, String>> {
        self.log("POST /api/ui");
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(String::new()));
        receive
    }

    fn update_line(&self) -> Receiver<Result<UpdateLine, String>> {
        let (send, receive) = mpsc::channel();
        match &self.update {
            Some(line) => {
                let _ = send.send(Ok(line.clone()));
            }
            None => return mpsc::channel().1,
        }
        receive
    }

    fn update_now(&self) -> Receiver<Result<UpdateInstall, String>> {
        self.log("POST /api/update");
        mpsc::channel().1
    }

    fn install_plus(&self) -> Receiver<Result<Option<std::path::PathBuf>, String>> {
        self.log("POST /api/update/plus");
        let (send, receive) = mpsc::channel();
        if let Some(held) = &self.install_plus_held {
            held.lock().unwrap().push(send);
        } else {
            let _ = send.send(Ok(None));
        }
        receive
    }

    fn update_check(&self) -> Receiver<Result<String, String>> {
        self.log("POST /api/update/check");
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok("up to date".into()));
        receive
    }

    fn news_since_seen(&self) -> Receiver<Result<Option<WhatsNew>, String>> {
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(self.news.clone()));
        receive
    }

    fn whats_new(&self, version: String) -> Receiver<Result<WhatsNew, String>> {
        self.log("GET /api/whatsnew");
        let (send, receive) = mpsc::channel();
        let body = serde_json::json!({"ok": true, "more": false, "entries": [{
            "title": format!("{version} · 2026-11-23"), "lines": [],
            "parts": [{"title": "The window stays in the menu bar", "lines": ["Closing it hides it."]}],
        }]});
        let _ = send.send(
            serde_json::from_str::<WhatsNew>(&body.to_string()).map_err(|why| why.to_string()),
        );
        receive
    }

    fn panel(&self) -> Receiver<Result<PanelAnswer, String>> {
        let (send, receive) = mpsc::channel();
        match &self.panel {
            Some(panel) => {
                let _ = send.send(Ok(panel.clone()));
            }
            None => return mpsc::channel().1,
        }
        receive
    }

    fn panel_press(&self, press: PanelPress) -> Receiver<Result<String, String>> {
        self.log(Self::panel_request(&press));
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(String::new()));
        receive
    }

    fn review_now(
        &self,
        _pr: prw_types::PrKey,
        _auto: bool,
        _ask: prw_types::AskFor,
    ) -> Receiver<Result<Pressed, String>> {
        self.log("POST /api/action review-now");
        let (send, receive) = mpsc::channel();
        if self.hold_presses.load(Ordering::SeqCst) {
            self.park(send);
        } else {
            let _ = send.send(Ok(self.pressed.clone()));
        }
        receive
    }

    fn review_resume(
        &self,
        _pr: prw_types::PrKey,
        _force: bool,
    ) -> Receiver<Result<QueueOutcome, String>> {
        self.log("POST /api/action review-resume");
        let (send, receive) = mpsc::channel();
        if self.hold_presses.load(Ordering::SeqCst) {
            self.park(send);
        } else {
            let _ = send.send(Ok(QueueOutcome::Done(String::new())));
        }
        receive
    }

    fn queue_press(&self, press: QueuePress) -> Receiver<Result<QueueOutcome, String>> {
        let word = match &press {
            QueuePress::Order { .. } | QueuePress::Reset => "queue-order",
            QueuePress::Workers { .. } => "at-once",
        };
        self.log(format!("POST /api/action {word}"));
        let (send, receive) = mpsc::channel();
        if self.hold_presses.load(Ordering::SeqCst) {
            self.park(send);
        } else {
            let outcome = match press {
                QueuePress::Workers {
                    queue,
                    n,
                    ack: false,
                } => QueueOutcome::Raise(Raise {
                    title: "Add another PR review worker?".into(),
                    sub: "3 reviews would run at the same time, each using your Claude usage."
                        .into(),
                    queue,
                    n,
                    yes: "Add a worker".into(),
                    costs: vec![Cost {
                        reviews: "PR reviews".into(),
                        mb: None,
                        of: None,
                    }],
                    least: 5,
                    always: false,
                    past: 4,
                }),
                QueuePress::Order { .. }
                | QueuePress::Reset
                | QueuePress::Workers { ack: true, .. } => QueueOutcome::Done("Saved.".into()),
            };
            let _ = send.send(Ok(outcome));
        }
        receive
    }

    fn did_runs(&self, pr: prw_types::PrKey) -> Receiver<Result<DidPicker, String>> {
        self.log(format!(
            "GET /api/did?repo={}&pr={}",
            pr.repo(),
            pr.number().get()
        ));
        let (send, receive) = mpsc::channel();
        let _ = send.send(
            serde_json::from_str::<DidPicker>(self.world("/api/did", DID_RUNS_WORLD))
                .map_err(|err| err.to_string()),
        );
        receive
    }

    fn did_panel(&self, pr: prw_types::PrKey, at: String) -> Receiver<Result<DidPanel, String>> {
        self.log(format!(
            "GET /api/did?repo={}&pr={}&at={at}",
            pr.repo(),
            pr.number().get()
        ));
        let (send, receive) = mpsc::channel();
        let _ = send.send(
            serde_json::from_str::<DidPanelWire>(self.world("/api/did?at", DID_RUN_WORLD))
                .map(|wire| wire.panel)
                .map_err(|err| err.to_string()),
        );
        receive
    }

    fn activity(&self, _ask: ActivityAsk) -> Receiver<Result<ActivityAnswer, String>> {
        self.log("GET /api/activity");
        let (send, receive) = mpsc::channel();
        let _ = send.send(
            serde_json::from_str::<ActivityAnswer>(self.world("/api/activity", ACTIVITY_WORLD))
                .map_err(|err| err.to_string()),
        );
        receive
    }

    fn logs(&self, ask: LogsAsk) -> Receiver<Result<LogsAnswer, String>> {
        self.log("GET /api/logs");
        let world = match ask.name {
            LogName::Events => self.world("/api/logs", EVENTS_WORLD),
            LogName::Errors => self.world("/api/logs/errors", ERRORS_LOG_WORLD),
        };
        let (send, receive) = mpsc::channel();
        let mut answer = serde_json::from_str::<LogsAnswer>(world).map_err(|err| err.to_string());
        if let (Ok(answer), true) = (&mut answer, ask.which != Which::Last) {
            answer.lines.clear();
            answer.older = false;
        }
        let _ = send.send(answer);
        receive
    }

    fn sessions(&self, _page: usize) -> Receiver<Result<SessionsAnswer, String>> {
        self.log("GET /api/sessions");
        let (send, receive) = mpsc::channel();
        let _ = send.send(
            serde_json::from_str::<SessionsAnswer>(self.world("/api/sessions", SESSIONS_WORLD))
                .map_err(|err| err.to_string()),
        );
        receive
    }

    fn usage(&self) -> Receiver<Result<UsageAnswer, String>> {
        self.log("GET /api/usage");
        let (send, receive) = mpsc::channel();
        let _ = send.send(
            super::watching::usage_answer(self.world("/api/usage", USAGE_WORLD))
                .map_err(|err| err.to_string()),
        );
        receive
    }

    fn queue(&self) -> Receiver<Result<QueueAnswer, String>> {
        self.log("GET /api/queue");
        let (send, receive) = mpsc::channel();
        let _ = send.send(
            serde_json::from_str::<QueueAnswer>(self.world("/api/queue", QUEUE_WORLD))
                .map_err(|err| err.to_string()),
        );
        receive
    }

    fn reviews(&self) -> Receiver<Result<Reviews, String>> {
        self.log("GET /api/reviews");
        let (send, receive) = mpsc::channel();
        let _ =
            send.send(serde_json::from_str::<Reviews>(self.reviews).map_err(|err| err.to_string()));
        receive
    }

    fn merged_press(&self, press: MergedPress) -> Receiver<Result<MergedPressed, String>> {
        self.log(Self::merged_request(&press));
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(MergedPressed::default()));
        receive
    }

    fn merged(
        &self,
        _repo: Option<String>,
    ) -> Receiver<Result<prw_window::merged::MergedAnswer, String>> {
        let (send, receive) = mpsc::channel();
        let _ = send.send(
            serde_json::from_str::<prw_window::merged::MergedAnswer>(
                self.world("/api/merged", MERGED_WORLD),
            )
            .map_err(|err| err.to_string()),
        );
        receive
    }

    fn history(&self, _open: bool) -> Receiver<Result<HistoryAnswer, String>> {
        self.log("GET /api/history");
        let (send, receive) = mpsc::channel();
        match &self.history {
            Some(answer) => {
                let _ = send.send(Ok(answer.clone()));
            }
            None => self.park(send),
        }
        receive
    }

    fn recent(
        &self,
        _ask: prw_window::recent::RecentAsk,
    ) -> Receiver<Result<prw_window::recent::RecentAnswer, String>> {
        let (send, receive) = mpsc::channel();
        let _ = send.send(
            serde_json::from_str::<prw_window::recent::RecentAnswer>(
                self.world("/api/recent", RECENT_WORLD),
            )
            .map_err(|err| err.to_string()),
        );
        receive
    }

    fn session_screen(&self, _id: String, _since: String) -> Receiver<Result<Screen, String>> {
        self.log("GET /api/sessions/screen");
        let (send, receive) = mpsc::channel();
        let _ = send.send(
            serde_json::from_str::<Screen>(self.world("/api/sessions/screen", SCREEN_WORLD))
                .map_err(|err| err.to_string()),
        );
        receive
    }

    fn session_size(
        &self,
        _id: String,
        _cols: u16,
        _rows: u16,
    ) -> Receiver<Result<ScreenSize, String>> {
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(ScreenSize { cols: 80, rows: 24 }));
        receive
    }

    fn session_keys(&self, _id: String, _keys: String) -> Receiver<Result<String, String>> {
        self.log("POST /api/sessions/keys");
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok("sent".into()));
        receive
    }

    fn stages(&self, key: String) -> Receiver<Result<StagesAnswer, String>> {
        self.log("GET /api/stages");
        let own = match key.as_str() {
            "ticket:API-212" => STAGES_STORY,
            "ticket:API-214" => STAGES_TICKET,
            review if review.starts_with("review:") => STAGES_REVIEW,
            _ => STAGES_PR,
        };
        let world = self.world("/api/stages", own);
        let (send, receive) = mpsc::channel();
        let _ =
            send.send(serde_json::from_str::<StagesAnswer>(world).map_err(|err| err.to_string()));
        receive
    }

    fn rebase_ask(&self, keys: Vec<String>) -> Receiver<Result<RebaseFacts, String>> {
        self.log("GET /api/action rebase-now ask");
        let (send, receive) = mpsc::channel();
        if let Some(held) = &self.rebase_held {
            held.lock().unwrap().push(send);
            return receive;
        }
        let prs: Vec<serde_json::Value> = keys
            .iter()
            .map(|key| {
                serde_json::json!({"key": key, "branch": "feature/retry", "base": "main", "behind": 3,
                    "approvals": ["lena"], "follow": []})
            })
            .collect();
        let facts = serde_json::json!({"ok": true, "prs": prs, "refused": []}).to_string();
        let _ =
            send.send(serde_json::from_str::<RebaseFacts>(&facts).map_err(|err| err.to_string()));
        receive
    }

    fn claim_ask(&self, key: String) -> Receiver<Result<ClaimQuestion, String>> {
        self.log("GET /api/tickets/unclaim ask");
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(ClaimQuestion {
            title: format!("Claim {key} for PR Watch?"),
            sub: "ORD-734-orders has it, idle since 01:22.\nPR Watch looks after #52 again, and may rebase and push it. The session keeps running and is told.".into(),
        }));
        receive
    }

    fn ticket_pictures(&self, _key: String) -> Receiver<Result<Vec<TicketPicture>, String>> {
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(self
            .picture
            .iter()
            .map(|name| TicketPicture {
                id: "1".into(),
                name: (*name).into(),
            })
            .collect()));
        receive
    }

    fn ticket_picture(&self, _id: String, _size: PictureSize) -> Receiver<Result<Vec<u8>, String>> {
        let (send, receive) = mpsc::channel();
        let mut bytes = std::io::Cursor::new(Vec::new());
        let drawn = image::RgbaImage::from_pixel(48, 24, image::Rgba([90, 120, 160, 255]))
            .write_to(&mut bytes, image::ImageFormat::Png);
        let _ = send.send(
            drawn
                .map(|()| bytes.into_inner())
                .map_err(|err| err.to_string()),
        );
        receive
    }

    fn comments(&self, _key: String) -> Receiver<Result<Comments, String>> {
        self.log("GET /api/tickets/comments");
        let (send, receive) = mpsc::channel();
        let _ = send
            .send(serde_json::from_str::<Comments>(COMMENTS_WORLD).map_err(|err| err.to_string()));
        receive
    }

    fn tickets(&self, read: TicketsRead) -> Receiver<Result<Tickets, String>> {
        self.log(match read {
            TicketsRead::Kept => "GET /api/tickets",
            TicketsRead::Opened | TicketsRead::Now => "POST /api/tickets/read",
        });
        let (send, receive) = mpsc::channel();
        let _ = send.send(Tickets::parse(self.tickets).map_err(|err| err.to_string()));
        receive
    }

    fn welcome(&self) -> Receiver<Result<Welcome, String>> {
        let (send, receive) = mpsc::channel();
        if let Some(answer) = &self.welcome {
            let _ = send.send(Ok(answer.clone()));
        } else {
            std::mem::forget(send);
        }
        receive
    }

    fn keys(&self) -> Receiver<Result<BTreeMap<String, String>, String>> {
        let (send, receive) = mpsc::channel();
        let kept = [("check-now".to_string(), "Cmd+K".to_string())];
        let _ = send.send(Ok(BTreeMap::from(kept)));
        receive
    }

    fn keep_keys(&self, _keys: BTreeMap<String, String>) -> Receiver<Result<String, String>> {
        self.log("POST /api/keys");
        mpsc::channel().1
    }

    fn check_now(&self) -> Receiver<Result<String, String>> {
        self.log("POST /api/action run");
        mpsc::channel().1
    }

    fn my_prs(&self) -> Receiver<Result<MyPrs, String>> {
        self.log("GET /api/my-prs");
        let (send, receive) = mpsc::channel();
        match &self.prs_held {
            Some(held) => held.lock().unwrap().push(send),
            None => {
                let _ = send.send(Ok(self.prs.clone()));
            }
        }
        receive
    }

    fn card_action(&self, action: CardAction) -> Receiver<Result<String, String>> {
        self.log(Self::card_request(&action));
        let (send, receive) = mpsc::channel();
        match &self.held {
            Some(held) => held.lock().unwrap().push(send),
            None if self.hold_presses.load(Ordering::SeqCst) => self.park(send),
            None => {
                let _ = send.send(Ok(String::new()));
            }
        }
        receive
    }

    fn seen_repos(&self) -> Receiver<Result<Vec<SeenRepo>, String>> {
        let (send, receive) = mpsc::channel();
        let _ = send.send(
            serde_json::from_str::<prw_answers::settings::SeenReposAnswer>(
                self.world("/api/repos/seen", ADD_REPO_WORLD),
            )
            .map(|answer| answer.repos)
            .map_err(|err| err.to_string()),
        );
        receive
    }

    fn add_repo(&self, _repo: String) -> Receiver<Result<String, String>> {
        self.log("POST /api/repos/add");
        mpsc::channel().1
    }

    fn fields(&self) -> Receiver<Result<prw_window::fields::Fields, String>> {
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(self.fields.clone()));
        receive
    }

    fn accounts(&self) -> Receiver<Result<Accounts, String>> {
        let (send, receive) = mpsc::channel();
        let answer = match &self.accounts {
            Some(accounts) => Ok(accounts.clone()),
            None => serde_json::from_str(include_str!("../worlds/settings.json"))
                .map_err(|err| err.to_string()),
        };
        let _ = send.send(answer);
        receive
    }

    fn set_setting(&self, key: String, _value: String) -> Receiver<Result<String, String>> {
        self.log(format!("POST /api/settings/set {key}"));
        mpsc::channel().1
    }

    fn auto_pick_models(&self) -> Receiver<Result<prw_answers::settings::AutoPickResult, String>> {
        self.log("POST /api/settings/models/auto-pick");
        let (send, receive) = mpsc::channel();
        if self.hold_presses.load(Ordering::SeqCst) {
            self.park(send);
        } else {
            let _ = send.send(Ok(prw_answers::settings::AutoPickResult {
                cli: "claude".into(),
                cli_name: "Claude Code".into(),
                updated: 3,
                summary: "Updated 3 model slots for Claude Code.".into(),
                snapshot: prw_answers::settings::ModelsSnapshot {
                    cli: "claude".into(),
                    slots: BTreeMap::new(),
                },
            }));
        }
        receive
    }

    fn restore_models(
        &self,
        _snapshot: prw_answers::settings::ModelsSnapshot,
    ) -> Receiver<Result<String, String>> {
        self.log("POST /api/settings/models/restore");
        let (send, receive) = mpsc::channel();
        if self.hold_presses.load(Ordering::SeqCst) {
            self.park(send);
        } else {
            let _ = send.send(Ok("Restored prior models for Claude Code.".into()));
        }
        receive
    }

    fn sign_in_target(&self, target: String) -> Receiver<Result<String, String>> {
        let _ = target;
        self.log("POST /api/settings/sign-in");
        mpsc::channel().1
    }

    fn save_github_token(&self, _host: String, _token: String) -> Receiver<Result<String, String>> {
        self.log("POST /api/settings/github/token");
        mpsc::channel().1
    }

    fn send_sign_in_code(
        &self,
        _target: String,
        _code: String,
    ) -> Receiver<Result<String, String>> {
        self.log("POST /api/settings/sign-in/code");
        mpsc::channel().1
    }

    fn send_sign_in_enter(&self, _target: String) -> Receiver<Result<String, String>> {
        self.log("POST /api/settings/sign-in/code");
        mpsc::channel().1
    }

    fn cancel_sign_in(&self, _target: String) -> Receiver<Result<String, String>> {
        self.log("POST /api/settings/sign-in/cancel");
        mpsc::channel().1
    }

    fn check_access(&self) -> Receiver<Result<Access, String>> {
        self.log("POST /api/settings/github/access");
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(Access {
            ok: true,
            message: "GitHub access is fine. 2 repos read.".into(),
            fields: std::collections::BTreeMap::new(),
            lines: Vec::new(),
        }));
        receive
    }

    fn test_jira(
        &self,
        _site: String,
        _email: String,
        _token: String,
    ) -> Receiver<Result<String, String>> {
        self.log("POST /api/settings/jira/test");
        mpsc::channel().1
    }

    fn save_jira_login(&self, _email: String, _token: String) -> Receiver<Result<String, String>> {
        self.log("POST /api/settings/jira/login");
        mpsc::channel().1
    }

    fn errors(&self) -> Receiver<Result<ErrorsAnswer, String>> {
        self.log("GET /api/errors");
        let (send, receive) = mpsc::channel();
        let _ = send.send(
            serde_json::from_str::<ErrorsAnswer>(self.world("/api/errors", ERRORS_WORLD))
                .map_err(|err| err.to_string()),
        );
        receive
    }

    fn acknowledge_errors(
        &self,
        _which: prw_window::errors::Acknowledge,
    ) -> std::sync::mpsc::Receiver<Result<String, String>> {
        self.log("POST /api/errors/acknowledge");
        std::sync::mpsc::channel().1
    }

    fn undo_learned(&self, _rev_id: String) -> Receiver<Result<String, String>> {
        self.log("POST /api/activity/learned/undo");
        mpsc::channel().1
    }

    fn promote_learned(&self, _rev_id: String, _accept: bool) -> Receiver<Result<String, String>> {
        self.log("POST /api/activity/learned/promote");
        mpsc::channel().1
    }

    fn health(&self, fresh: bool) -> Receiver<Result<Health, String>> {
        self.log(if fresh {
            "GET /api/health?fresh=1"
        } else {
            "GET /api/health"
        });
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(self.health.clone().unwrap_or_else(|| health_of(fresh))));
        receive
    }

    fn reveal(
        &self,
        reveal: prw_window::errors::Reveal,
    ) -> std::sync::mpsc::Receiver<Result<String, String>> {
        self.log(format!("POST /api/action {}", reveal.word()));
        std::sync::mpsc::channel().1
    }

    fn terminal_spawn(
        &self,
        _cwd: std::path::PathBuf,
        size: ScreenSize,
    ) -> Result<u64, TerminalError> {
        let mut term = self.terminal.lock().unwrap();
        term.next_id += 1;
        let id = term.next_id;
        term.tabs.insert(
            id,
            TerminalSnapshot {
                rows: vec![vec![ScreenRun {
                    text: "ready $ ".into(),
                    fg: ScreenHue::Text,
                    bg: ScreenHue::Ground,
                    bold: false,
                    dim: false,
                    style: RunStyle::default(),
                }]],
                cursor: TermCursor {
                    row: 0,
                    col: 8,
                    visible: true,
                },
                size,
                version: 1,
                bracketed_paste: false,
                exited: None,
            },
        );
        Ok(id)
    }

    fn terminal_clear(&self, id: u64) {
        let mut term = self.terminal.lock().unwrap();
        if let Some(snap) = term.tabs.get_mut(&id) {
            snap.rows.clear();
            snap.cursor = TermCursor {
                row: 0,
                col: 0,
                visible: true,
            };
            snap.version += 1;
        }
    }

    fn terminal_close(&self, id: u64) {
        self.terminal.lock().unwrap().tabs.remove(&id);
    }

    fn terminal_close_all(&self) {
        self.terminal.lock().unwrap().tabs.clear();
    }

    fn terminal_snapshot(&self, id: u64, since_version: Option<u64>) -> Option<TerminalSnapshot> {
        let term = self.terminal.lock().unwrap();
        let snap = term.tabs.get(&id)?;
        (since_version != Some(snap.version)).then(|| snap.clone())
    }

    fn terminal_folders(&self) -> Vec<TerminalFolder> {
        vec![
            TerminalFolder {
                label: "Home".into(),
                path: std::path::PathBuf::from("/fake/Home"),
                repo: None,
                pr: None,
            },
            TerminalFolder {
                label: "workspace".into(),
                path: std::path::PathBuf::from("/fake/workspace"),
                repo: None,
                pr: None,
            },
        ]
    }
}
