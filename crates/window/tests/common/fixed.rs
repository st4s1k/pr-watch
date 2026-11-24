// `Fixed`: a `prw` that answers every read of the window from the world files (`worlds/`) and keeps the calls it was sent,
// each as the page's own request (`POST /api/action review-now`). The pictures of `look.rs` and the controls test
// (`controls.rs`) are built over it.
#![allow(dead_code)]
use super::watching::Watching;
use prw_window::accounts::{Access, Accounts};
use prw_window::activity::{ActivityAnswer, ActivityAsk};
use prw_window::addrepo::SeenRepo;
use prw_window::appearance::Appearance;
use prw_window::errors::ErrorsAnswer;
use prw_window::expand::Comments;
use prw_window::fields::Fields;
use prw_window::health::{Check, Health, Moved};
use prw_window::logs::{LogName, LogsAnswer, LogsAsk, Which};
use prw_window::merged::MergedPress;
use prw_window::myprs::MyPrs;
use prw_window::panel::{PanelAnswer, PanelPress};
use prw_window::prw::{CardAction, Prw, TicketPress, Told};
use prw_window::queue::QueueAnswer;
use prw_window::rebaseask::RebaseFacts;
use prw_window::reviewnow::Pressed;
use prw_window::reviews::Reviews;
use prw_window::sessions::{Screen, SessionsAnswer};
use prw_window::stages::StagesAnswer;
use prw_window::tickets::{Tickets, TicketsRead};
use prw_window::updateline::UpdateLine;
use prw_window::usage::UsageAnswer;
use prw_window::welcome::Welcome;
use prw_window::whatsnew::WhatsNew;
use std::collections::BTreeMap;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};

pub const WORLD: &str = include_str!("../worlds/my-prs.json");
pub const ADD_REPO_WORLD: &str = include_str!("../worlds/add-repo.json");
pub const TICKETS_WORLD: &str = include_str!("../worlds/my-tickets.json");
pub const WAITING_WORLD: &str = include_str!("../worlds/my-tickets-waiting.json");
pub const STARTED_WORLD: &str = include_str!("../worlds/my-tickets-started.json");
pub const ACTIONS_WORLD: &str = include_str!("../worlds/my-tickets-actions.json");
pub const ASKS_WORLD: &str = include_str!("../worlds/my-tickets-asks.json");
pub const NEEDED_WORLD: &str = include_str!("../worlds/needed.json");
pub const CLAIMED_WORLD: &str = include_str!("../worlds/my-tickets-claimed.json");
pub const STAGES_TICKETS_WORLD: &str = include_str!("../worlds/my-tickets-stages.json");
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
pub const REVIEWS_GO_WORLD: &str = include_str!("../worlds/reviews-go.json");
pub const QUEUE_WORLD: &str = include_str!("../worlds/queue.json");
pub const DRAFT_DIFF_WORLD: &str = include_str!("../worlds/draft-diff.json");
pub const UPDATE_WORLD: &str = include_str!("../worlds/update-line.json");
pub const DID_RUN_WORLD: &str = include_str!("../worlds/did-run.json");
pub const USAGE_WORLD: &str = include_str!("../worlds/usage.json");
pub const MERGED_WORLD: &str = include_str!("../worlds/merged.json");
pub const RECENT_WORLD: &str = include_str!("../worlds/recent.json");
pub const SESSIONS_WORLD: &str = include_str!("../worlds/sessions.json");
pub const SCREEN_WORLD: &str = include_str!("../worlds/session-screen.json");

/// PR Watch's checks as `/api/health` gives them: three green, and after Check again (`fresh`) the skills one red with its
/// fix.
pub fn health_of(fresh: bool) -> Health {
    let check = |id: &str, name: &str, level: &str, text: &str, fix: &str| Check {
        id: id.into(),
        level: level.into(),
        name: name.into(),
        text: text.into(),
        fix: fix.into(),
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
    // a new run says what moved: the skills check, once it is red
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

/// The calls a `Fixed` was sent, each as the page's own request: its method, its address and the word that tells it apart (the
/// action word, the setting's key), as the controls list writes them.
pub type Calls = Arc<Mutex<Vec<String>>>;
pub type Held = Arc<Mutex<Vec<mpsc::Sender<Result<String, String>>>>>;
pub type HeldRebase = Arc<Mutex<Vec<mpsc::Sender<Result<RebaseFacts, String>>>>>;
pub type HeldMyPrs = Arc<Mutex<Vec<mpsc::Sender<Result<MyPrs, String>>>>>;

/// A `prw` that answers `/api/my-prs` with a fixed world, `/api/tickets` with a world file and `/api/reviews` with another, and
/// never finishes Check now. It keeps the calls it was sent (`calls`). The update line and the menu-bar panel are read only
/// when a world is given for them, so the pictures of the window stay as they were.
pub struct Fixed {
    pub prs: MyPrs,
    pub tickets: &'static str,
    pub reviews: &'static str,
    pub update: Option<UpdateLine>,
    pub panel: Option<PanelAnswer>,
    /// What `prw` answers a Review now with: its words, and the question when every worker is busy.
    pub pressed: Pressed,
    /// The accounts Settings shows, when the controls test gives the world others than `worlds/settings.json`.
    pub accounts: Option<Accounts>,
    /// The look `prw` keeps (the theme), when the controls test gives the world one.
    pub look: Option<Appearance>,
    /// The asks for a ticket `GET /api/newticket/needed` gives; none unless the controls test gives the world some.
    pub needed: Option<&'static str>,
    pub health: Option<Health>,
    /// The world a tool's address answers with instead of its usual one, by address (`/api/chat`).
    pub reads: BTreeMap<&'static str, &'static str>,
    pub calls: Calls,
    pub held: Option<Held>,
    pub rebase_held: Option<HeldRebase>,
    pub prs_held: Option<HeldMyPrs>,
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
            look: None,
            needed: None,
            health: None,
            reads: BTreeMap::new(),
            calls: Calls::default(),
            held: None,
            rebase_held: None,
            prs_held: None,
        }
    }

    pub fn holding(mut self) -> (Self, Held) {
        let held = Held::default();
        self.held = Some(held.clone());
        (self, held)
    }

    pub fn holding_rebase(mut self) -> (Self, HeldRebase) {
        let held = HeldRebase::default();
        self.rebase_held = Some(held.clone());
        (self, held)
    }

    pub fn holding_my_prs(mut self) -> (Self, HeldMyPrs) {
        let held = HeldMyPrs::default();
        self.prs_held = Some(held.clone());
        (self, held)
    }

    /// A tool's address answered with `world`.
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

    /// The page's request that a card action is, as `Served::request` makes it.
    pub fn card_request(action: &CardAction) -> String {
        let action_word = |word: &str| format!("POST /api/action {word}");
        match action {
            CardAction::AutoFix { .. } => action_word("thread-autofix"),
            CardAction::AutoPush { .. } => action_word("thread-autopush"),
            CardAction::Press { word, .. } => action_word(word),
            CardAction::Start { .. } => action_word("thread-tell"),
            CardAction::Approve { .. } => "POST /api/approve".into(),
            CardAction::Busy { .. } => action_word("review-busy"),
            CardAction::RepoAutoReview { on, .. } => action_word(if *on {
                "repo-auto-review-on"
            } else {
                "repo-auto-review-off"
            }),
            CardAction::HeldMine { .. } => "POST /api/usage/mine".into(),
            CardAction::Session { word, .. } if word == "export" => {
                "POST /api/terminal/export".into()
            }
            CardAction::Session { word, .. } => action_word(word),
            CardAction::Mine {
                repo,
                number,
                press,
                ..
            } => {
                let (path, body) = press.wire(repo, *number);
                match body["action"].as_str() {
                    Some(word) => format!("POST {path} {word}"),
                    None => format!("POST {path}"),
                }
            }
            CardAction::Ticket { press, .. } => {
                let act = match press {
                    TicketPress::Stop => "stop",
                    TicketPress::Start { .. } => "start",
                    TicketPress::Unclaim => "unclaim",
                    TicketPress::Mine => "mine",
                    TicketPress::JiraMove { .. } => "jiramove",
                    TicketPress::Auto { .. } => "auto",
                    TicketPress::Build => "build",
                    TicketPress::Answer { .. } => "answer",
                    TicketPress::Choose { .. } => "choose",
                };
                format!("POST /api/tickets/{act}")
            }
        }
    }

    /// What `prw` answers a press that is not simply done: a raise of the workers without its yes is answered with the question.
    fn answer_of(body: &serde_json::Value) -> Option<prw_window::prw::Told> {
        let raise = body["action"] == "at-once" && body["ack"] != true;
        raise.then(|| prw_window::prw::Told {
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

    /// The page's request that a press of the Merged lists is.
    pub fn merged_request(press: &MergedPress) -> &'static str {
        match press {
            MergedPress::Remove(_) => "POST /api/merged/remove",
            MergedPress::Branch(_) => "POST /api/merged/branch",
            MergedPress::Clear(_) => "POST /api/merged/clear",
            MergedPress::Branches(_) => "POST /api/merged/branches",
        }
    }

    /// The page's request that a press of the menu-bar panel is.
    pub fn panel_request(press: &PanelPress) -> String {
        match press {
            PanelPress::PowerOn => "POST /api/action power-on".into(),
            PanelPress::Shutdown { .. } => "POST /api/action shutdown".into(),
            PanelPress::Interval { .. } => "POST /api/action interval".into(),
            PanelPress::Switch { id, on } => {
                format!("POST /api/action {id}-{}", if *on { "on" } else { "off" })
            }
            PanelPress::PauseNoteSeen => "POST /api/action pause-note-seen".into(),
            PanelPress::TakeWatcher => "POST /api/action take-watcher".into(),
        }
    }
}

impl Prw for Fixed {
    /// A Settings tool's world, as its address gives it.
    fn tool_read(&self, path: String) -> Receiver<Told> {
        self.log(format!("GET {path}"));
        let (send, receive) = mpsc::channel();
        let key = path.split('?').next().unwrap_or_default();
        // a PR's runs, or with `at` one run's panel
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

    /// A press of a Settings tool, done, with the view after it where the tool has one.
    fn tool_post(&self, path: String, body: serde_json::Value) -> Receiver<Told> {
        // the Repos & rules tool has one address for every press, and the press names itself in `do`; the page's own
        // `/api/action` names it in `action`
        match body["do"].as_str().or(body["action"].as_str()) {
            Some(word) => self.log(format!("POST {path} {word}")),
            None => self.log(format!("POST {path}")),
        }
        let (send, receive) = mpsc::channel();
        let _ = send.send(Self::answer_of(&body).unwrap_or_else(|| Watching::tool_done(&path)));
        receive
    }

    fn fields_found(&self, _find: String) -> Receiver<Result<Fields, String>> {
        self.log("GET /api/settings/fields?find");
        self.fields()
    }

    /// The look, when the controls test gives the world one.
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

    /// The update line, when the controls test gives the world one.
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

    fn update_now(&self) -> Receiver<Result<String, String>> {
        self.log("POST /api/update");
        mpsc::channel().1
    }

    /// Looks for an update, and finds none.
    fn update_check(&self) -> Receiver<Result<String, String>> {
        self.log("POST /api/update/check");
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok("up to date".into()));
        receive
    }

    /// The notes of the version asked for: one release with one part.
    fn whats_new(&self, version: String) -> Receiver<Result<WhatsNew, String>> {
        self.log("GET /api/whatsnew");
        let (send, receive) = mpsc::channel();
        let body = serde_json::json!({"ok": true, "more": false, "entries": [{
            "title": format!("{version} · 2026-11-23"), "lines": [],
            "parts": [{"title": "The window stays in the menu bar", "lines": ["Closing it hides it."]}],
        }]});
        let _ = send.send(WhatsNew::parse(&body.to_string()).map_err(|why| why.to_string()));
        receive
    }

    /// The menu-bar panel, when the controls test gives the world one.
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

    fn review_now(&self, _repo: String, _number: u32) -> Receiver<Result<Pressed, String>> {
        self.log("POST /api/action review-now");
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(self.pressed.clone()));
        receive
    }

    /// What PR Watch did, as `/api/activity` gives it: the first of three pages.
    fn activity(&self, _ask: ActivityAsk) -> Receiver<Result<ActivityAnswer, String>> {
        self.log("GET /api/activity");
        let (send, receive) = mpsc::channel();
        let _ = send.send(
            ActivityAnswer::parse(self.world("/api/activity", ACTIVITY_WORLD))
                .map_err(|err| err.to_string()),
        );
        receive
    }

    /// The events log or the errors log, as `/api/logs` gives its last lines.
    fn logs(&self, ask: LogsAsk) -> Receiver<Result<LogsAnswer, String>> {
        self.log("GET /api/logs");
        let world = match ask.name {
            LogName::Events => self.world("/api/logs", EVENTS_WORLD),
            LogName::Errors => ERRORS_LOG_WORLD,
        };
        let (send, receive) = mpsc::channel();
        let mut answer = LogsAnswer::parse(world).map_err(|err| err.to_string());
        if let (Ok(answer), true) = (&mut answer, ask.which != Which::Last) {
            answer.lines.clear(); // a follow or older lines: nothing new, nothing older
            answer.older = false;
        }
        let _ = send.send(answer);
        receive
    }

    /// The sessions world, as `/api/sessions` gives its first page.
    fn sessions(&self, _page: usize) -> Receiver<Result<SessionsAnswer, String>> {
        self.log("GET /api/sessions");
        let (send, receive) = mpsc::channel();
        let _ = send.send(
            SessionsAnswer::parse(self.world("/api/sessions", SESSIONS_WORLD))
                .map_err(|err| err.to_string()),
        );
        receive
    }

    /// The Usage world, as `/api/usage` gives it.
    fn usage(&self) -> Receiver<Result<UsageAnswer, String>> {
        self.log("GET /api/usage");
        let (send, receive) = mpsc::channel();
        let _ = send.send(
            UsageAnswer::parse(self.world("/api/usage", USAGE_WORLD))
                .map_err(|err| err.to_string()),
        );
        receive
    }

    /// The Review queue world, as `/api/queue` gives its two queues.
    fn queue(&self) -> Receiver<Result<QueueAnswer, String>> {
        self.log("GET /api/queue");
        let (send, receive) = mpsc::channel();
        let _ = send.send(
            QueueAnswer::parse(self.world("/api/queue", QUEUE_WORLD))
                .map_err(|err| err.to_string()),
        );
        receive
    }

    /// The PR reviews world, as `/api/reviews` gives its bands.
    fn reviews(&self) -> Receiver<Result<Reviews, String>> {
        self.log("GET /api/reviews");
        let (send, receive) = mpsc::channel();
        let _ = send.send(Reviews::parse(self.reviews).map_err(|err| err.to_string()));
        receive
    }

    /// The merged lists world, as `/api/merged` gives them.
    fn merged_press(&self, press: MergedPress) -> Receiver<Result<String, String>> {
        self.log(Self::merged_request(&press));
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(String::new()));
        receive
    }

    fn merged(
        &self,
        _repo: Option<String>,
    ) -> Receiver<Result<prw_window::merged::MergedAnswer, String>> {
        let (send, receive) = mpsc::channel();
        let _ = send.send(
            prw_window::merged::MergedAnswer::parse(MERGED_WORLD).map_err(|err| err.to_string()),
        );
        receive
    }

    /// The Recent world, as `/api/recent` gives its first page.
    fn recent(
        &self,
        _ask: prw_window::recent::RecentAsk,
    ) -> Receiver<Result<prw_window::recent::RecentAnswer, String>> {
        let (send, receive) = mpsc::channel();
        let _ = send.send(
            prw_window::recent::RecentAnswer::parse(RECENT_WORLD).map_err(|err| err.to_string()),
        );
        receive
    }

    /// A live screen with colours, as `/api/sessions/screen` gives it.
    fn session_screen(&self, _id: String) -> Receiver<Result<Screen, String>> {
        self.log("GET /api/sessions/screen");
        let (send, receive) = mpsc::channel();
        let _ = send.send(Screen::parse(SCREEN_WORLD).map_err(|err| err.to_string()));
        receive
    }

    /// The Stages map of a story, a ticket or a PR, as `/api/stages` gives it.
    fn stages(&self, key: String) -> Receiver<Result<StagesAnswer, String>> {
        self.log("GET /api/stages");
        let world = match key.as_str() {
            "ticket:API-212" => self.world("/api/stages", STAGES_STORY),
            "ticket:API-214" => STAGES_TICKET,
            review if review.starts_with("review:") => STAGES_REVIEW,
            _ => STAGES_PR,
        };
        let (send, receive) = mpsc::channel();
        let _ = send.send(StagesAnswer::parse(world).map_err(|err| err.to_string()));
        receive
    }

    /// What Rebase now would do, as `prw` reads it from GitHub: each key is one PR, behind main by 3. The ask changes
    /// nothing, so it is logged as a read.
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
        let _ = send.send(RebaseFacts::parse(&facts).map_err(|err| err.to_string()));
        receive
    }

    /// The Jira comments of a ticket, as `/api/tickets/comments` gives them.
    fn comments(&self, _key: String) -> Receiver<Result<Comments, String>> {
        self.log("GET /api/tickets/comments");
        let (send, receive) = mpsc::channel();
        let _ = send.send(Comments::parse(COMMENTS_WORLD).map_err(|err| err.to_string()));
        receive
    }

    /// Your tickets from a world file, as `/api/tickets` gives them.
    fn tickets(&self, read: TicketsRead) -> Receiver<Result<Tickets, String>> {
        self.log(match read {
            TicketsRead::Kept => "GET /api/tickets",
            TicketsRead::Opened | TicketsRead::Now => "POST /api/tickets/read",
        });
        let (send, receive) = mpsc::channel();
        let _ = send.send(Tickets::parse(self.tickets).map_err(|err| err.to_string()));
        receive
    }

    /// Never answers, and does not drop out either: the read stays in flight, so a picture shows the answer it was given.
    fn welcome(&self) -> Receiver<Result<Welcome, String>> {
        let (send, receive) = mpsc::channel();
        std::mem::forget(send);
        receive
    }

    /// One key changed, as `prw` would give it back: Check now on Cmd+K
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

    fn check_now(&self) -> Receiver<String> {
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
            None => {
                let _ = send.send(Ok(String::new()));
            }
        }
        receive
    }

    fn seen_repos(&self) -> Receiver<Result<Vec<SeenRepo>, String>> {
        let (send, receive) = mpsc::channel();
        let _ = send.send(SeenRepo::parse(ADD_REPO_WORLD).map_err(|err| err.to_string()));
        receive
    }

    fn add_repo(&self, _repo: String) -> Receiver<Result<String, String>> {
        self.log("POST /api/repos/add");
        mpsc::channel().1
    }

    /// The plain settings of the other sections, as `/api/settings/fields` gives them.
    fn fields(&self) -> Receiver<Result<prw_window::fields::Fields, String>> {
        let (send, receive) = mpsc::channel();
        let _ = send.send(
            prw_window::fields::Fields::parse(include_str!("../worlds/settings-fields.json"))
                .map_err(|err| err.to_string()),
        );
        receive
    }

    fn accounts(&self) -> Receiver<Result<Accounts, String>> {
        let (send, receive) = mpsc::channel();
        let answer = match &self.accounts {
            Some(accounts) => Ok(accounts.clone()),
            None => Accounts::parse(include_str!("../worlds/settings.json"))
                .map_err(|err| err.to_string()),
        };
        let _ = send.send(answer);
        receive
    }

    fn set_setting(&self, key: String, _value: String) -> Receiver<Result<String, String>> {
        self.log(format!("POST /api/settings/set {key}"));
        mpsc::channel().1
    }

    fn sign_in(&self) -> Receiver<Result<String, String>> {
        self.log("POST /api/settings/github/sign-in");
        mpsc::channel().1
    }

    fn check_access(&self) -> Receiver<Result<Access, String>> {
        self.log("POST /api/settings/github/access");
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(Access {
            ok: true,
            message: "GitHub access is fine. gh is logged in as me, and 2 repos read.".into(),
            fields: Default::default(),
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

    /// The errors world, as `/api/errors` gives it.
    fn errors(&self) -> Receiver<Result<ErrorsAnswer, String>> {
        self.log("GET /api/errors");
        let (send, receive) = mpsc::channel();
        let _ = send.send(
            ErrorsAnswer::parse(self.world("/api/errors", ERRORS_WORLD))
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

    /// Health all green, and after Check again (`fresh`) with one check red.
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
}
