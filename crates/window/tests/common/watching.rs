// What the Activity, Logs, Sessions, PR reviews and Review queue test files share: a `prw` that answers each read of
// Activity, of each log, of the sessions, of a session's screen, of PR reviews and of the Review queue with the next answer
// it was given (the last one again when they run out) and keeps what it was asked and pressed, the clock fixed so that days
// and ages read the same on every run, and the window built over it.
#![allow(dead_code)]
use eframe::egui;
use egui_kittest::Harness;
use prw_window::accounts::{Access, Accounts};
use prw_window::activity::{ActivityAnswer, ActivityAsk};
use prw_window::addrepo::SeenRepo;
use prw_window::app::App;
use prw_window::errors::{Acknowledge, ErrorsAnswer, Reveal, Summary};
use prw_window::fields::Fields;
use prw_window::health::Health;
use prw_window::logs::{LogName, LogsAnswer, LogsAsk};
use prw_window::merged::{MergedAnswer, MergedPress};
use prw_window::myprs::MyPrs;
use prw_window::prw::{CardAction, Prw, Told};
use prw_window::queue::QueueAnswer;
use prw_window::recent::{RecentAnswer, RecentAsk};
use prw_window::reviewnow::Pressed;
use prw_window::reviews::Reviews;
use prw_window::sessions::{Screen, ScreenSize, SessionsAnswer};
use prw_window::tickets::{Tickets, TicketsRead};
use prw_window::updateline::UpdateLine;
use prw_window::usage::UsageAnswer;
use prw_window::welcome::Welcome;
use prw_window::window::Window;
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
pub const FIELDS_WORLD: &str = include_str!("../worlds/settings-fields.json");
pub const REPOS_WORLD: &str = include_str!("../worlds/settings-repos.json");
pub const CLAUDE_WORLD: &str = include_str!("../worlds/settings-claude.json");
pub const HOW_WORLD: &str = include_str!("../worlds/settings-how.json");
pub const PHONE_WORLD: &str = include_str!("../worlds/settings-phone.json");
pub const UNDO_WORLD: &str = include_str!("../worlds/settings-undo.json");
pub const STATUSES_WORLD: &str = include_str!("../worlds/settings-statuses.json");
pub const DRAFT_WORLD: &str = include_str!("../worlds/ticket-draft.json");
pub const UPDATE_WORLD: &str = include_str!("../worlds/update-line.json");
/// The runs of a PR as the picker lists them, and the panel of the second of them.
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

/// 14:46 on a Monday, in a zone on UTC: the worlds' rows are minutes, a day and three days old.
pub fn fix_clock() {
    std::env::set_var("PRW_NOW", "2026-11-23T14:46:00Z");
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
}

pub fn activity_world() -> ActivityAnswer {
    ActivityAnswer::parse(ACTIVITY_WORLD).expect("valid activity world fixture")
}

pub fn events_world() -> LogsAnswer {
    LogsAnswer::parse(EVENTS_WORLD).expect("valid events world fixture")
}

pub fn errors_world() -> LogsAnswer {
    LogsAnswer::parse(ERRORS_WORLD).expect("valid errors log world fixture")
}

pub fn sessions_world() -> SessionsAnswer {
    SessionsAnswer::parse(SESSIONS_WORLD).expect("valid sessions world fixture")
}

pub fn reviews_world() -> Reviews {
    Reviews::parse(REVIEWS_WORLD).expect("valid reviews world fixture")
}

/// PR reviews with a card under each row: Your turn and Ready (which always show theirs), a running review, a queued PR
/// that waits for its author, an author's turn with failing checks and a dropped approval, and a Quiet row with none.
pub fn cards_world() -> Reviews {
    Reviews::parse(REVIEWS_CARDS_WORLD).expect("valid reviews cards world fixture")
}

/// PR reviews with web #78 as the first row of the band `band`, left folded or open as `folded` says, under a Your turn band of
/// cards tall enough that the rows below it stand out of the pane. Two of these, with the PR in two bands, are a PR that moved
/// between two reads.
pub fn with_row_in(band: &str, folded: bool) -> Reviews {
    let mut world = cards_world();
    let bands = &mut world.band.bands;
    let me = bands.iter_mut().find(|b| b.name == "me").unwrap();
    let first = me.rows[0].clone();
    for at in 0..12 {
        let mut row = first.clone();
        row.key = format!("api#{}", 300 + at);
        row.number = 300 + at;
        me.rows.push(row);
    }
    let target = bands.iter_mut().find(|b| b.name == band).unwrap();
    target.folded = folded;
    let row = &mut target.rows[0];
    row.key = "web#78".into();
    row.repo = "web".into();
    row.number = 78;
    world
}

/// PR reviews with the buttons that start a review: Review now on Your turn beside Move to Quiet, Queued and Go first on
/// the Queued band (one with the line of a pass a limit holds), and Back to Your turn on a Quiet row.
pub fn go_world() -> Reviews {
    Reviews::parse(REVIEWS_GO_WORLD).expect("valid reviews go world fixture")
}

/// The Review queue: PR reviews with a review that runs, one a Pause holds, a PR that waits for its author and one a limit
/// holds, and My PRs with one PR queued.
pub fn queue_world() -> QueueAnswer {
    QueueAnswer::parse(QUEUE_WORLD).expect("valid queue world fixture")
}

/// Usage with the plan read: the week 6 % of PR Watch's 20 % budget, its limits and resume row on, the sessions' table and the
/// chart of the week and the day.
pub fn usage_world() -> UsageAnswer {
    UsageAnswer::parse(USAGE_WORLD).expect("valid usage world fixture")
}

/// The update line of a release that waits: auto-update on, a PR check still running, and two releases of notes.
pub fn update_world() -> UpdateLine {
    UpdateLine::parse(UPDATE_WORLD).expect("valid update line world fixture")
}

/// The plain settings of the other sections of Settings, as `prw` words them for a config with a few things set.
pub fn fields_world() -> Fields {
    Fields::parse(FIELDS_WORLD).expect("valid settings fields world fixture")
}

/// The Merged lists: others' merged PRs (today's five lines, a deleted one, a refused one, one an open PR is on, and one from
/// yesterday that folds) and yours (two lines).
pub fn merged_world() -> MergedAnswer {
    MergedAnswer::parse(MERGED_WORLD).expect("valid merged world fixture")
}

/// Recent: five lines of a page of three, a kind each (new, push, failed with a path, released, update).
pub fn recent_world() -> RecentAnswer {
    RecentAnswer::parse(RECENT_WORLD).expect("valid recent world fixture")
}

pub fn screen_world() -> Screen {
    Screen::parse(SCREEN_WORLD).expect("valid session screen world fixture")
}

pub fn ended_screen_world() -> Screen {
    Screen::parse(ENDED_SCREEN_WORLD).expect("valid ended session screen world fixture")
}

/// What the window asked of its `prw`, kept for a test to read.
#[derive(Default)]
pub struct Seen {
    pub activity: Vec<ActivityAsk>,
    pub logs: Vec<LogsAsk>,
    pub revealed: Vec<Reveal>,
    /// The pages of the sessions asked for, in order.
    pub sessions: Vec<usize>,
    /// The ids of the sessions whose screens were asked for, in order.
    pub screens: Vec<String>,
    /// The session ids and the columns and rows they were sized to, in order.
    pub sizes: Vec<(String, u16, u16)>,
    /// The keys of the Stages maps asked for, in order.
    pub stages: Vec<String>,
    /// How many times PR reviews was read.
    pub reviews: usize,
    /// How many times the Review queue was read.
    pub queue: usize,
    /// How many times Usage was read.
    pub usage: usize,
    /// How many times the plain settings were read.
    pub fields: usize,
    /// The settings saved, in order: the key and the value sent.
    pub settings: Vec<(String, String)>,
    /// How many checks of everything were asked for.
    pub checks: usize,
    /// The presses sent to `prw`, in order.
    pub presses: Vec<CardAction>,
    /// The way to answer each press that was held, in the order they came.
    pub held: Vec<Sender<Answer<String>>>,
    /// Whether the next reads of PR reviews wait for the test's answer (`held_reviews`) instead of being answered at once.
    pub holding_reviews: bool,
    /// The way to answer each read of PR reviews that was held, in the order they came.
    pub held_reviews: Vec<Sender<Answer<Reviews>>>,
    /// The PRs Review now was pressed on (repo and number), in order.
    pub review_now: Vec<(String, u32)>,
    /// The way to answer each Review now that was held (`holding_review_now`), in the order they came.
    pub held_now: Vec<Sender<Answer<Pressed>>>,
    /// How many times the update line was read.
    pub update_reads: usize,
    /// How many times Update now was pressed.
    pub updates: usize,
    /// The repo each read of the Merged lists was narrowed to, in order.
    pub merged_reads: Vec<Option<String>>,
    /// The presses on the Merged lists sent to `prw`, in order.
    pub merged_presses: Vec<MergedPress>,
    /// The way to answer each Merged press that was held (`holding_merged`), in the order they came.
    pub held_merged: Vec<Sender<Answer<String>>>,
    /// What Recent was asked for, in order.
    pub recent: Vec<RecentAsk>,
    /// How many pages Recent has, whatever the answers say: set by a test to make pages go.
    pub recent_pages: Option<usize>,
    /// The addresses of the tools read, in order, with their query.
    pub tool_reads: Vec<String>,
    /// The addresses of the tools pressed and what was sent, in order.
    pub tool_posts: Vec<(String, serde_json::Value)>,
    pub held_tools: Vec<Sender<Told>>,
    /// The searches the fields were read with, in order.
    pub finds: Vec<String>,
    /// The repos typed and added from Settings, in order.
    pub added: Vec<String>,
}

/// The answers one kind of read is given: each read gets the next, the last again when they run out.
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
    settings: Mutex<Queue<String>>,
    review_now: Mutex<Queue<Pressed>>,
    added: Mutex<Queue<String>>,
    tool_reads: Mutex<BTreeMap<String, Queue<Told>>>,
    tool_posts: Mutex<BTreeMap<String, Queue<Told>>>,
    update: Mutex<Queue<UpdateLine>>,
    update_now: Mutex<Queue<String>>,
    merged: Mutex<Queue<MergedAnswer>>,
    merged_press: Mutex<Queue<String>>,
    merged_after: Mutex<Option<MergedAnswer>>,
    recent: Mutex<Queue<RecentAnswer>>,
    /// The size the session's terminal has now: each sizing answers it and takes the new one.
    sized: Mutex<ScreenSize>,
    open_errors: usize,
    holding_tool: Option<String>,
    /// Whether a Merged press waits for its answer (`Seen::held_merged`) instead of being answered at once.
    holding_merged: bool,
    /// Whether a press waits for its answer (`Seen::held`) instead of being answered at once.
    holding: bool,
    /// Whether Review now waits for its answer (`Seen::held_now`) instead of being answered at once.
    holding_now: bool,
    /// Whether Check now answers at once; it never answers otherwise.
    checking: bool,
    pub seen: Arc<Mutex<Seen>>,
}

impl Watching {
    /// A `prw` that answers every read with the worlds, and says two errors are open.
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
            settings: Mutex::new(Queue::new(vec![], Ok("Saved.".into()))),
            review_now: Mutex::new(Queue::new(vec![], Ok(Pressed::default()))),
            added: Mutex::new(Queue::new(vec![], Ok("added".into()))),
            tool_reads: Mutex::new(BTreeMap::new()),
            tool_posts: Mutex::new(BTreeMap::new()),
            update: Mutex::new(Queue::new(vec![], Ok(UpdateLine::default()))),
            update_now: Mutex::new(Queue::new(
                vec![],
                Ok("updated v1.261.16 -> v1.261.17".into()),
            )),
            merged: Mutex::new(Queue::new(vec![], Ok(merged_world()))),
            merged_press: Mutex::new(Queue::new(vec![], Ok("Done".into()))),
            merged_after: Mutex::new(None),
            recent: Mutex::new(Queue::new(vec![], Ok(RecentAnswer::default()))),
            sized: Mutex::new(ScreenSize { cols: 80, rows: 24 }),
            open_errors: 2,
            holding_tool: None,
            holding_merged: false,
            holding: false,
            holding_now: false,
            checking: false,
            seen: seen.clone(),
        };
        (fake, seen)
    }

    /// The answers of Activity, one for each read.
    pub fn activity_answers(self, answers: Vec<Answer<ActivityAnswer>>) -> Self {
        *self.activity.lock().unwrap() = Queue::new(answers, Ok(activity_world()));
        self
    }

    /// The answers of one log, one for each read.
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

    /// The answers of the sessions, one for each read.
    pub fn session_answers(self, answers: Vec<Answer<SessionsAnswer>>) -> Self {
        *self.sessions.lock().unwrap() = Queue::new(answers, Ok(sessions_world()));
        self
    }

    /// The answers of a session's screen, one for each read.
    pub fn screen_answers(self, answers: Vec<Answer<Screen>>) -> Self {
        *self.screens.lock().unwrap() = Queue::new(answers, Ok(screen_world()));
        self
    }

    /// The answers of PR reviews, one for each read.
    pub fn review_answers(self, answers: Vec<Answer<Reviews>>) -> Self {
        *self.reviews.lock().unwrap() = Queue::new(answers, Ok(reviews_world()));
        self
    }

    /// The answers of the Review queue, one for each read.
    pub fn queue_answers(self, answers: Vec<Answer<QueueAnswer>>) -> Self {
        *self.queue.lock().unwrap() = Queue::new(answers, Ok(queue_world()));
        self
    }

    /// The answers of Usage, one for each read.
    pub fn usage_answers(self, answers: Vec<Answer<UsageAnswer>>) -> Self {
        *self.usage.lock().unwrap() = Queue::new(answers, Ok(usage_world()));
        self
    }

    /// The answers of the plain settings, one for each read.
    pub fn field_answers(self, answers: Vec<Answer<Fields>>) -> Self {
        *self.fields.lock().unwrap() = Queue::new(answers, Ok(fields_world()));
        self
    }

    /// The answers of a saved setting, one for each save: `Saved.`, or the rule that refuses it.
    pub fn setting_answers(self, answers: Vec<Answer<String>>) -> Self {
        *self.settings.lock().unwrap() = Queue::new(answers, Ok("Saved.".into()));
        self
    }

    /// The answers of Review now, one for each press.
    pub fn review_now_answers(self, answers: Vec<Answer<Pressed>>) -> Self {
        *self.review_now.lock().unwrap() = Queue::new(answers, Ok(Pressed::default()));
        self
    }

    /// The answers of the update line, one for each read.
    pub fn update_answers(self, answers: Vec<Answer<UpdateLine>>) -> Self {
        *self.update.lock().unwrap() = Queue::new(answers, Ok(UpdateLine::default()));
        self
    }

    /// The answers of Update now, one for each press.
    pub fn update_now_answers(self, answers: Vec<Answer<String>>) -> Self {
        *self.update_now.lock().unwrap() = Queue::new(answers, Ok("updated".into()));
        self
    }

    /// The answers of the Merged lists, one for each read.
    pub fn merged_answers(self, answers: Vec<Answer<MergedAnswer>>) -> Self {
        *self.merged.lock().unwrap() = Queue::new(answers, Ok(merged_world()));
        self
    }

    /// What every read of the Merged lists answers once a press was sent: the lists as `prw` leaves them.
    pub fn merged_after_press(self, answer: MergedAnswer) -> Self {
        *self.merged_after.lock().unwrap() = Some(answer);
        self
    }

    /// The answers of the presses on the Merged lists, one for each press.
    pub fn merged_press_answers(self, answers: Vec<Answer<String>>) -> Self {
        *self.merged_press.lock().unwrap() = Queue::new(answers, Ok("Done".into()));
        self
    }

    /// A Merged press gets no answer until the test sends one through `Seen::held_merged`.
    pub fn holding_merged_presses(mut self) -> Self {
        self.holding_merged = true;
        self
    }

    /// The answers of Recent, one for each read.
    pub fn recent_answers(self, answers: Vec<Answer<RecentAnswer>>) -> Self {
        *self.recent.lock().unwrap() = Queue::new(answers, Ok(recent_world()));
        self
    }

    /// The answers of a typed repo's add, one for each add.
    pub fn add_answers(self, answers: Vec<Answer<String>>) -> Self {
        *self.added.lock().unwrap() = Queue::new(answers, Ok("added".into()));
        self
    }

    /// The answers a tool's address gives to its reads, one for each read (the last again when they run out).
    pub fn tool_read_answers(self, path: &str, answers: Vec<Told>) -> Self {
        let first = Self::tool_world(path);
        self.tool_reads.lock().unwrap().insert(
            path.to_string(),
            Queue::new(answers.into_iter().map(Ok).collect(), Ok(first)),
        );
        self
    }

    /// The answers a tool's address gives to its presses, one for each press.
    pub fn tool_post_answers(self, path: &str, answers: Vec<Told>) -> Self {
        let first = Self::tool_done(path);
        self.tool_posts.lock().unwrap().insert(
            path.to_string(),
            Queue::new(answers.into_iter().map(Ok).collect(), Ok(first)),
        );
        self
    }

    /// What the worlds say of each tool's address.
    pub fn tool_world(path: &str) -> Told {
        let world = match path {
            "/api/phone" => PHONE_WORLD,
            "/api/settings/claude" => CLAUDE_WORLD,
            "/api/settings/claude/how" => HOW_WORLD,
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

    /// What a press is answered with unless a test says otherwise: done, with the view after it where the tool has one.
    pub fn tool_done(path: &str) -> Told {
        let mut body = serde_json::json!({"ok": true, "message": "Saved."});
        match path {
            "/api/settings/repos" => body["view"] = Self::tool_world(path).body,
            "/api/tickets/jiramoves/read" => body = Self::tool_world(path).body,
            "/api/phone" => body["phone"] = Self::tool_world("/api/phone").body,
            "/api/chat/open" | "/api/newticket/needed/open" => {
                body["chat"] = Self::tool_world("/api/chat").body["chat"].clone();
            }
            _ => {}
        }
        Told { ok: true, body }
    }

    /// A Review now gets no answer until the test sends one through `Seen::held_now`.
    pub fn holding_review_now(mut self) -> Self {
        self.holding_now = true;
        self
    }

    /// A press gets no answer until the test sends one through `Seen::held`.
    pub fn holding_presses(mut self) -> Self {
        self.holding = true;
        self
    }

    pub fn holding_tool_posts(mut self, path: &str) -> Self {
        self.holding_tool = Some(path.to_string());
        self
    }

    /// Check now answers at once, with a word.
    pub fn answering_checks(mut self) -> Self {
        self.checking = true;
        self
    }

    fn answered<T>(answer: T) -> Receiver<T> {
        let (send, receive) = mpsc::channel();
        let _ = send.send(answer);
        receive
    }
}

impl Prw for Watching {
    /// The next answer, with the page `prw` clamps to: the one asked for, or the last.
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

    /// The next answer, with the page `prw` clamps to: the one asked for, or the last.
    fn sessions(&self, page: usize) -> Receiver<Answer<SessionsAnswer>> {
        self.seen.lock().unwrap().sessions.push(page);
        let answer = self.sessions.lock().unwrap().take().map(|mut answer| {
            answer.page = page.min(answer.pages).max(1);
            answer
        });
        Self::answered(answer)
    }

    /// The Stages map of a teammate's PR you review, whatever key is asked for: the keys asked for are kept.
    fn stages(&self, key: String) -> Receiver<Answer<prw_window::stages::StagesAnswer>> {
        self.seen.lock().unwrap().stages.push(key);
        let answer = prw_window::stages::StagesAnswer::parse(STAGES_REVIEW_WORLD)
            .map_err(|why| why.to_string());
        Self::answered(answer)
    }

    fn session_screen(&self, id: String) -> Receiver<Answer<Screen>> {
        self.seen.lock().unwrap().screens.push(id);
        let answer = self.screens.lock().unwrap().take();
        Self::answered(answer)
    }

    fn session_size(&self, id: String, cols: u16, rows: u16) -> Receiver<Answer<ScreenSize>> {
        self.seen.lock().unwrap().sizes.push((id, cols, rows));
        let was = std::mem::replace(&mut *self.sized.lock().unwrap(), ScreenSize { cols, rows });
        Self::answered(Ok(was))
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
        self.seen.lock().unwrap().queue += 1;
        let answer = self.queue.lock().unwrap().take();
        Self::answered(answer)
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
        let after = self.merged_after.lock().unwrap().clone();
        let answer = match after {
            Some(after) if pressed => Ok(after),
            _ => self.merged.lock().unwrap().take(),
        };
        Self::answered(answer)
    }

    fn merged_press(&self, press: MergedPress) -> Receiver<Answer<String>> {
        let mut seen = self.seen.lock().unwrap();
        seen.merged_presses.push(press);
        if self.holding_merged {
            let (send, receive) = mpsc::channel();
            seen.held_merged.push(send);
            return receive;
        }
        drop(seen);
        let answer = self.merged_press.lock().unwrap().take();
        Self::answered(answer)
    }

    /// The next answer, with the page `prw` clamps to: the one asked for, or the last.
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

    fn update_now(&self) -> Receiver<Answer<String>> {
        self.seen.lock().unwrap().updates += 1;
        let answer = self.update_now.lock().unwrap().take();
        Self::answered(answer)
    }

    fn reveal(&self, reveal: Reveal) -> Receiver<Answer<String>> {
        self.seen.lock().unwrap().revealed.push(reveal);
        Self::answered(Ok("Shown in Finder".into()))
    }

    /// Only the count of open errors, which the pane's link says.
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
        Self::answered(Ok(MyPrs::default()))
    }

    fn check_now(&self) -> Receiver<String> {
        if !self.checking {
            return mpsc::channel().1;
        }
        self.seen.lock().unwrap().checks += 1;
        Self::answered("Checked".to_string())
    }

    fn review_now(&self, repo: String, number: u32) -> Receiver<Answer<Pressed>> {
        let mut seen = self.seen.lock().unwrap();
        seen.review_now.push((repo, number));
        if self.holding_now {
            let (send, receive) = mpsc::channel();
            seen.held_now.push(send);
            return receive;
        }
        drop(seen);
        let answer = self.review_now.lock().unwrap().take();
        Self::answered(answer)
    }

    fn card_action(&self, action: CardAction) -> Receiver<Answer<String>> {
        let mut seen = self.seen.lock().unwrap();
        seen.presses.push(action);
        if self.holding {
            let (send, receive) = mpsc::channel();
            seen.held.push(send);
            return receive;
        }
        Self::answered(Ok("Done".into()))
    }

    fn seen_repos(&self) -> Receiver<Answer<Vec<SeenRepo>>> {
        mpsc::channel().1
    }

    fn add_repo(&self, repo: String) -> Receiver<Answer<String>> {
        self.seen.lock().unwrap().added.push(repo);
        let answer = self.added.lock().unwrap().take();
        Self::answered(answer)
    }

    fn accounts(&self) -> Receiver<Answer<Accounts>> {
        mpsc::channel().1
    }

    fn set_setting(&self, key: String, value: String) -> Receiver<Answer<String>> {
        self.seen.lock().unwrap().settings.push((key, value));
        let answer = self.settings.lock().unwrap().take();
        Self::answered(answer)
    }

    fn fields(&self) -> Receiver<Answer<Fields>> {
        self.seen.lock().unwrap().fields += 1;
        let answer = self.fields.lock().unwrap().take();
        Self::answered(answer)
    }

    fn tool_read(&self, path: String) -> Receiver<Told> {
        self.seen.lock().unwrap().tool_reads.push(path.clone());
        let mut key = path.split('?').next().unwrap_or_default().to_string();
        if path.contains("&at=") {
            key.push_str("?at"); // one run of a PR, not its runs
        }
        let mut all = self.tool_reads.lock().unwrap();
        let queue = all
            .entry(key.clone())
            .or_insert_with(|| Queue::new(vec![], Ok(Self::tool_world(&key))));
        let told = queue.take().expect("a tool read answers");
        Self::answered(told)
    }

    fn tool_post(&self, path: String, body: serde_json::Value) -> Receiver<Told> {
        let mut seen = self.seen.lock().unwrap();
        seen.tool_posts.push((path.clone(), body));
        if self.holding_tool.as_deref() == Some(path.as_str()) {
            let (send, receive) = mpsc::channel();
            seen.held_tools.push(send);
            return receive;
        }
        drop(seen);
        let mut all = self.tool_posts.lock().unwrap();
        let queue = all
            .entry(path.clone())
            .or_insert_with(|| Queue::new(vec![], Ok(Self::tool_done(&path))));
        let told = queue.take().expect("a tool press answers");
        Self::answered(told)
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

    fn sign_in(&self) -> Receiver<Answer<String>> {
        mpsc::channel().1
    }

    fn check_access(&self) -> Receiver<Answer<Access>> {
        mpsc::channel().1
    }

    fn test_jira(&self, _site: String, _email: String, _token: String) -> Receiver<Answer<String>> {
        mpsc::channel().1
    }

    fn save_jira_login(&self, _email: String, _token: String) -> Receiver<Answer<String>> {
        mpsc::channel().1
    }

    fn keys(&self) -> Receiver<Answer<BTreeMap<String, String>>> {
        mpsc::channel().1
    }

    fn keep_keys(&self, _keys: BTreeMap<String, String>) -> Receiver<Answer<String>> {
        mpsc::channel().1
    }

    fn welcome(&self) -> Receiver<Answer<Welcome>> {
        mpsc::channel().1
    }

    fn tickets(&self, _read: TicketsRead) -> Receiver<Answer<Tickets>> {
        mpsc::channel().1
    }

    fn acknowledge_errors(&self, _which: Acknowledge) -> Receiver<Answer<String>> {
        mpsc::channel().1
    }

    fn health(&self, _fresh: bool) -> Receiver<Answer<Health>> {
        mpsc::channel().1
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

/// The window over `prw`, with its first reads in.
pub fn window(name: &str, prw: Watching) -> Harness<'static, App> {
    window_sized(name, prw, egui::vec2(1400.0, 900.0))
}

/// The window over `prw` at `size`, with its first reads in.
pub fn window_sized(name: &str, prw: Watching, size: egui::Vec2) -> Harness<'static, App> {
    fix_clock();
    let layout = fresh(name);
    let mut harness = Harness::builder()
        .with_size(size)
        .with_context_setup(Window::setup)
        .with_accessibility_check(true)
        .build_eframe(move |_cc| App::new(layout, Box::new(prw)));
    harness.run_steps(3);
    harness
}
