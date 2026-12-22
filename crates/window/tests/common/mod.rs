#![allow(dead_code)]
pub mod bars;
pub mod fixed;
pub mod painted;
pub mod plus;
pub mod watching;
pub mod windowed;

use eframe::egui;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use prw_answers::chat::{ChatPress, ChatPressOutcome, ThreadAnswer, TicketChatsAnswer};
use prw_answers::instructions::TicketDraftFile;
use prw_answers::newticket::{
    AskPress, Draft as AnswerDraft, DraftPress, DraftRead, DraftSaid, NeededAnswer, NeededOpened,
};
use prw_window::app::App;
use prw_window::claimask::ClaimQuestion;
use prw_window::expand::Comments;
use prw_window::layout::LayoutStore;
use prw_window::loginitem::AskedStore;
use prw_window::myprs::MyPrs;
use prw_window::pane::Pane;
use prw_window::prw::{CardAction, Prw, ReadFileError};
use prw_window::stages::StagesAnswer;
use prw_window::tickets::{TicketRow, Tickets, TicketsRead};
use prw_window::window::Window;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};

pub struct FileLayoutStore(pub PathBuf);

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

impl LayoutStore for FileLayoutStore {
    fn read(&self) -> Option<String> {
        std::fs::read_to_string(&self.0).ok()
    }

    fn write(&self, json: String) {
        if let Some(dir) = self.0.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let mut own = self.0.clone().into_os_string();
        own.push(format!(".{}.tmp", std::process::id()));
        let own = PathBuf::from(own);
        let moved = std::fs::write(&own, json).and_then(|()| std::fs::rename(&own, &self.0));
        if moved.is_err() {
            let _ = std::fs::remove_file(&own);
        }
    }
}

pub struct FileAsked(pub PathBuf);

impl AskedStore for FileAsked {
    fn exists(&self) -> bool {
        self.0.exists()
    }

    fn mark(&self) {
        if let Some(dir) = self.0.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(&self.0, "");
    }

    fn clear(&self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[cfg(feature = "dev")]
pub struct FileProfileStore(pub PathBuf);

#[cfg(feature = "dev")]
impl prw_window::profile::ProfileStore for FileProfileStore {
    fn label(&self) -> String {
        self.0.display().to_string()
    }

    fn save(&self, bytes: &[u8]) -> Result<(), prw_window::profile::SaveError> {
        if let Some(dir) = self.0.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        std::fs::write(&self.0, bytes)?;
        Ok(())
    }

    fn load(&self) -> Result<Vec<u8>, prw_window::profile::SaveError> {
        Ok(std::fs::read(&self.0)?)
    }
}

pub fn read_file_sync(path: &std::path::Path) -> Receiver<Result<Vec<u8>, ReadFileError>> {
    let (send, rx) = mpsc::channel();
    let _ = send.send(std::fs::read(path).map_err(|why| ReadFileError(why.to_string())));
    rx
}

pub fn setup(ctx: &egui::Context) {
    Window::setup(ctx);
    prw_ui::loadmeter::fix(ctx, fixed_load);
    prw_ui::collision::watch(ctx);
}

fn fixed_load() -> prw_ui::loadreading::Reading {
    let none = prw_ui::loadreading::Texts {
        ps: String::new(),
        vm_stat: String::new(),
        sysctl: String::new(),
        df_main: String::new(),
        df_builds: None,
    };
    prw_ui::loadreading::Reading::parse([2.0; 3], 8, 16.0, &none, |_| false)
}

pub fn wheel(harness: &mut Harness<'static, App>, at: egui::Pos2, delta: f32) {
    harness.hover_at(at);
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, delta),
        modifiers: egui::Modifiers::NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
    });
    harness.run_steps(3);
}

pub fn wheel_until(harness: &mut Harness<'static, App>, at: egui::Pos2, label: &str, down: bool) {
    let delta = if down { -60.0 } else { 60.0 };
    for _ in 0..80 {
        if harness.query_by_label(label).is_some() {
            return;
        }
        wheel(harness, at, delta);
    }
    panic!("{label} never came into view under {at:?}");
}

pub fn words_ink_in<S>(
    harness: &Harness<'static, S>,
    words: &str,
    within: egui::Rect,
) -> Option<egui::Color32> {
    fn walk(shape: &egui::Shape, words: &str, within: egui::Rect) -> Option<egui::Color32> {
        match shape {
            egui::Shape::Vec(items) => items.iter().find_map(|item| walk(item, words, within)),
            egui::Shape::Text(text)
                if text.galley.text() == words
                    && within.contains(text.pos + text.galley.size() * 0.5) =>
            {
                let section = text.galley.job.sections.first()?;
                Some(text.override_text_color.unwrap_or_else(|| {
                    if section.format.color == egui::Color32::PLACEHOLDER {
                        text.fallback_color
                    } else {
                        section.format.color
                    }
                }))
            }
            _ => None,
        }
    }
    harness
        .output()
        .shapes
        .iter()
        .find_map(|clipped| walk(&clipped.shape, words, within))
}

pub fn part_ink<S>(harness: &Harness<'static, S>, words: &str) -> Option<egui::Color32> {
    fn walk(shape: &egui::Shape, words: &str) -> Option<egui::Color32> {
        match shape {
            egui::Shape::Vec(items) => items.iter().find_map(|item| walk(item, words)),
            egui::Shape::Text(text) => {
                let job = &text.galley.job;
                job.sections
                    .iter()
                    .find(|part| {
                        job.text[part.byte_range.start.0..part.byte_range.end.0].contains(words)
                    })
                    .map(|part| part.format.color)
            }
            _ => None,
        }
    }
    harness
        .output()
        .shapes
        .iter()
        .find_map(|clipped| walk(&clipped.shape, words))
}

pub fn label_shown(harness: &Harness<'static, App>, label: &str) -> bool {
    harness.query_all_by_label(label).next().is_some()
}

pub fn pane_shown(harness: &Harness<'static, App>, pane: Pane) -> bool {
    harness.state().on_screen(pane)
}

pub fn tabs(harness: &Harness<'static, App>) -> usize {
    harness.state().state.chats.tabs.len()
}

pub fn scrolled_click(harness: &mut Harness<'static, App>, label: &str) {
    harness.get_by_label(label).scroll_to_me();
    harness.run_steps(3);
    harness.get_by_label(label).click();
}

const WORLD: &str = include_str!("../worlds/my-tickets.json");
const WAITING_WORLD: &str = include_str!("../worlds/my-tickets-waiting.json");
const STARTED_WORLD: &str = include_str!("../worlds/my-tickets-started.json");
const ACTIONS_WORLD: &str = include_str!("../worlds/my-tickets-actions.json");
const STAGES_WORLD: &str = include_str!("../worlds/my-tickets-stages.json");
pub const STAGES_STORY: &str = include_str!("../worlds/stages-story.json");
pub const STAGES_TICKET: &str = include_str!("../worlds/stages-ticket.json");
pub const STAGES_PR: &str = include_str!("../worlds/stages-pr.json");
const COMMENTS: &str = include_str!("../worlds/ticket-comments.json");
pub const ASKS_WORLD: &str = include_str!("../worlds/my-tickets-asks.json");
pub const NEEDED_WORLD: &str = include_str!("../worlds/needed.json");
const DRAFT_WORLD: &str = include_str!("../worlds/ticket-draft.json");

pub type Answer = Result<Tickets, String>;

pub fn world() -> Tickets {
    Tickets::parse(WORLD).expect("valid my-tickets world fixture")
}

pub fn started_world() -> Tickets {
    Tickets::parse(STARTED_WORLD).expect("valid my-tickets-started world fixture")
}

pub fn waiting_world() -> Tickets {
    Tickets::parse(WAITING_WORLD).expect("valid my-tickets-waiting world fixture")
}

pub fn actions_world() -> Tickets {
    Tickets::parse(ACTIONS_WORLD).expect("valid my-tickets-actions world fixture")
}

pub fn ticket_row<'a>(world: &'a mut Tickets, key: &str) -> Option<&'a mut TicketRow> {
    fn find<'a>(row: &'a mut TicketRow, key: &str) -> Option<&'a mut TicketRow> {
        if row.key == key {
            return Some(row);
        }
        row.subtasks.iter_mut().find_map(|sub| find(sub, key))
    }
    world
        .groups
        .iter_mut()
        .flat_map(|group| {
            group
                .rows
                .iter_mut()
                .chain(group.sprints.iter_mut().flat_map(|sprint| &mut sprint.rows))
        })
        .find_map(|row| find(row, key))
}

pub fn stages_world() -> Tickets {
    Tickets::parse(STAGES_WORLD).expect("valid my-tickets-stages world fixture")
}

pub fn settle(harness: &mut Harness<'static, App>, done: impl Fn(&Harness<'static, App>) -> bool) {
    for _ in 0..500 {
        if done(harness) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
        harness.run_steps(1);
    }
    panic!("the window never got there");
}

pub fn fresh(name: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("mytickets");
    std::fs::create_dir_all(&dir).unwrap();
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let file = dir.join(format!("{}-{n}-{name}", std::process::id()));
    let _ = std::fs::remove_file(&file);
    file
}

pub struct Jira {
    signed_in: bool,
    answers: Mutex<VecDeque<Answer>>,
    last: Mutex<Answer>,
    reads: Arc<Mutex<Vec<TicketsRead>>>,
    pub actions: Arc<Mutex<Vec<CardAction>>>,
    pub answer_press: Arc<Mutex<Option<PressAnswer>>>,
    pub held: Held,
    pub screens: Arc<Mutex<Vec<String>>>,
    pub stages: Arc<Mutex<Vec<String>>>,
    pub comments: Arc<Mutex<Vec<String>>>,
    pub needed: Arc<Mutex<&'static str>>,
    pub posts: Arc<Mutex<Vec<(String, serde_json::Value)>>>,
    pub told: Arc<Mutex<Told>>,
    pub tool_reads: Arc<Mutex<Vec<String>>>,
}

impl Jira {
    pub fn new(signed_in: bool, answers: Vec<Answer>) -> (Self, Arc<Mutex<Vec<TicketsRead>>>) {
        let reads = Arc::new(Mutex::new(Vec::new()));
        let fake = Jira {
            signed_in,
            answers: Mutex::new(answers.into()),
            last: Mutex::new(Ok(world())),
            reads: Arc::clone(&reads),
            actions: Arc::default(),
            answer_press: Arc::new(Mutex::new(Some(Ok("done".into())))),
            held: Arc::default(),
            screens: Arc::default(),
            stages: Arc::default(),
            comments: Arc::default(),
            needed: Arc::new(Mutex::new(r#"{"asks": []}"#)),
            posts: Arc::default(),
            told: Arc::new(Mutex::new(Told {
                ok: true,
                body: serde_json::json!({"ok": true}),
            })),
            tool_reads: Arc::default(),
        };
        (fake, reads)
    }

    fn tool_read(&self, path: &str) -> Receiver<Told> {
        self.tool_reads.lock().unwrap().push(path.to_string());
        let body = match path.split('?').next().unwrap_or_default() {
            "/api/newticket/needed" => *self.needed.lock().unwrap(),
            "/api/tickets/draft" => DRAFT_WORLD,
            "/api/ticketchat" => r#"{"chats": {}}"#,
            "/api/chat" => watching::CHAT_WORLD,
            "/api/newticket/draft" => watching::CHAT_DRAFT_WORLD,
            other => panic!("the fake `prw` knows no world for {other}"),
        };
        let (send, receive) = mpsc::channel();
        let _ = send.send(Told {
            ok: true,
            body: serde_json::from_str(body).expect("a valid tool world"),
        });
        receive
    }

    fn tool_post(&self, path: String, body: serde_json::Value) -> Receiver<Told> {
        self.posts.lock().unwrap().push((path, body));
        let (send, receive) = mpsc::channel();
        let _ = send.send(self.told.lock().unwrap().clone());
        receive
    }
}

impl Prw for Jira {
    fn session_screen(
        &self,
        id: String,
        _since: String,
    ) -> std::sync::mpsc::Receiver<Result<prw_window::sessions::Screen, String>> {
        self.screens.lock().unwrap().push(id);
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(prw_window::sessions::Screen::default()));
        receive
    }

    fn stages(&self, key: String) -> Receiver<Result<StagesAnswer, String>> {
        self.stages.lock().unwrap().push(key.clone());
        let world = match key.as_str() {
            "ticket:API-212" => Ok(STAGES_STORY),
            "ticket:API-214" => Ok(STAGES_TICKET),
            "api#195" => Ok(STAGES_PR),
            _ => Err("Nothing is kept for this PR.".to_string()),
        };
        let (send, receive) = mpsc::channel();
        let _ =
            send.send(world.map(|body| {
                serde_json::from_str::<StagesAnswer>(body).expect("a valid stages world")
            }));
        receive
    }

    fn comments(&self, key: String) -> Receiver<Result<Comments, String>> {
        self.comments.lock().unwrap().push(key);
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(
            serde_json::from_str::<Comments>(COMMENTS).expect("a valid comments world")
        ));
        receive
    }

    fn claim_ask(&self, key: String) -> Receiver<Result<ClaimQuestion, String>> {
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(ClaimQuestion {
            title: format!("Claim {key} for PR Watch?"),
            sub: "ORD-734-orders has it, idle since 01:22.\nPR Watch looks after #52 again, and may rebase and push it. The session keeps running and is told.".into(),
        }));
        receive
    }

    fn tickets(&self, read: TicketsRead) -> Receiver<Answer> {
        self.reads.lock().unwrap().push(read);
        let mut last = self.last.lock().unwrap();
        if let Some(next) = self.answers.lock().unwrap().pop_front() {
            *last = next;
        }
        let (send, receive) = mpsc::channel();
        let _ = send.send(last.clone());
        receive
    }

    fn my_prs(&self) -> Receiver<Result<MyPrs, String>> {
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(MyPrs {
            jira_signed_in: self.signed_in,
            ..MyPrs::default()
        }));
        receive
    }

    fn ticket_draft(&self, key: String, name: String) -> Receiver<Result<TicketDraftFile, String>> {
        self.tool_reads
            .lock()
            .unwrap()
            .push(format!("/api/tickets/draft?key={key}&name={name}"));
        let (send, receive) = mpsc::channel();
        let _ = send.send(
            serde_json::from_str::<TicketDraftFile>(DRAFT_WORLD).map_err(|err| err.to_string()),
        );
        receive
    }

    fn needed_asks(&self) -> Receiver<Result<NeededAnswer, String>> {
        self.tool_reads
            .lock()
            .unwrap()
            .push("/api/newticket/needed".into());
        let body = *self.needed.lock().unwrap();
        let (send, receive) = mpsc::channel();
        let _ =
            send.send(serde_json::from_str::<NeededAnswer>(body).map_err(|err| err.to_string()));
        receive
    }

    fn needed_press(&self, press: AskPress) -> Receiver<Result<Option<NeededOpened>, String>> {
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
        self.posts.lock().unwrap().push((path.into(), body));
        let told = self.told.lock().unwrap().clone();
        let (send, receive) = mpsc::channel();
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
        let _ = send.send(answer);
        receive
    }

    fn newticket_draft(&self, chat: String) -> Receiver<Result<DraftRead, String>> {
        self.tool_reads
            .lock()
            .unwrap()
            .push(format!("/api/newticket/draft?chat={chat}"));
        let (send, receive) = mpsc::channel();
        let draft = serde_json::from_str::<AnswerDraft>(watching::CHAT_DRAFT_WORLD)
            .map(|d| DraftRead::Draft(Box::new(d)))
            .map_err(|err| err.to_string());
        let _ = send.send(draft);
        receive
    }

    fn newticket_press(
        &self,
        chat: String,
        version: Option<i64>,
        press: DraftPress,
    ) -> Receiver<Result<DraftSaid, String>> {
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
        self.posts.lock().unwrap().push((path.into(), body));
        let told = self.told.lock().unwrap().clone();
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(DraftSaid {
            ok: told.ok,
            message: told.message(),
            link: told.body["link"].as_str().unwrap_or_default().to_string(),
            duplicate: told.body["duplicate"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
            changed: told.body["changed"] == true,
            version: told.body["version"].as_i64(),
        }));
        receive
    }

    fn ticket_mark(
        &self,
        key: String,
        marks: Vec<serde_json::Value>,
    ) -> Receiver<Result<String, String>> {
        self.posts.lock().unwrap().push((
            "/api/tickets/mark".into(),
            serde_json::json!({"key": key, "marks": marks}),
        ));
        let told = self.told.lock().unwrap().clone();
        let (send, receive) = mpsc::channel();
        let _ = send.send(if told.ok {
            Ok(told.message())
        } else {
            Err(told.message())
        });
        receive
    }

    fn ticket_build(&self, key: String) -> Receiver<Result<String, String>> {
        self.posts
            .lock()
            .unwrap()
            .push(("/api/tickets/build".into(), serde_json::json!({"key": key})));
        let told = self.told.lock().unwrap().clone();
        let (send, receive) = mpsc::channel();
        let _ = send.send(if told.ok {
            Ok(told.message())
        } else {
            Err(told.message())
        });
        receive
    }

    fn chat_read(&self, id: String, since: i64) -> Receiver<Result<ThreadAnswer, String>> {
        let encoded = prw_answers::wire::PercentEncode::encode(&id);
        let path = if since == 0 {
            format!("/api/chat?id={encoded}")
        } else {
            format!("/api/chat?id={encoded}&since={since}")
        };
        watching::Watching::map_rx(self.tool_read(&path), |told| {
            watching::Watching::parse_thread_told(&told)
        })
    }

    fn chat_press(&self, press: ChatPress) -> Receiver<Result<ChatPressOutcome, String>> {
        let path = watching::Watching::chat_press_path(&press).to_string();
        watching::Watching::map_rx(
            self.tool_post(path, watching::Watching::chat_press_body(&press)),
            watching::Watching::parse_chat_outcome_told,
        )
    }

    fn ticket_chats(&self, keys: Vec<String>) -> Receiver<Result<TicketChatsAnswer, String>> {
        let joined = keys.join(",");
        let path = format!(
            "/api/ticketchat?keys={}",
            prw_answers::wire::PercentEncode::encode(&joined)
        );
        watching::Watching::map_rx(
            self.tool_read(&path),
            watching::Watching::parse_ticket_chats_told,
        )
    }

    fn card_action(&self, action: CardAction) -> Receiver<Result<String, String>> {
        self.actions.lock().unwrap().push(action);
        let (send, receive) = mpsc::channel();
        match self.answer_press.lock().unwrap().clone() {
            Some(answer) => {
                let _ = send.send(answer);
            }
            None => self.held.lock().unwrap().push(send),
        }
        receive
    }
}

pub type Reads = Arc<Mutex<Vec<TicketsRead>>>;
pub type Actions = Arc<Mutex<Vec<CardAction>>>;
pub type PressAnswer = Result<String, String>;
pub type Held = Arc<Mutex<Vec<Sender<PressAnswer>>>>;

pub fn reads_of(reads: &Reads) -> Vec<TicketsRead> {
    reads.lock().unwrap().clone()
}

pub fn window_at(layout: PathBuf, prw: Jira) -> Harness<'static, App> {
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, setup)
        .with_size(egui::vec2(1400.0, 900.0))
        .with_accessibility_check(true)
        .build_eframe(|_cc| App::new(layout, Box::new(prw)));
    harness.run_steps(3);
    harness
}

pub fn tickets_window(name: &str, answers: Vec<Answer>) -> (Harness<'static, App>, Reads) {
    let (harness, reads, _) = window_with(name, answers);
    (harness, reads)
}

pub fn window_with(name: &str, answers: Vec<Answer>) -> (Harness<'static, App>, Reads, Actions) {
    let (harness, reads, handles) = window_answering(name, answers);
    (harness, reads, handles.actions)
}

pub struct Handles {
    pub actions: Actions,
    pub answer: Arc<Mutex<Option<PressAnswer>>>,
    pub held: Held,
    pub screens: Arc<Mutex<Vec<String>>>,
    pub stages: Arc<Mutex<Vec<String>>>,
    pub comments: Arc<Mutex<Vec<String>>>,
    pub needed: Arc<Mutex<&'static str>>,
    pub posts: Arc<Mutex<Vec<(String, serde_json::Value)>>>,
    pub told: Arc<Mutex<Told>>,
    pub tool_reads: Arc<Mutex<Vec<String>>>,
}

impl Handles {
    pub fn answer_first_held(&self, answer: PressAnswer) {
        let sender = self.held.lock().unwrap().remove(0);
        sender.send(answer).unwrap();
    }
}

pub fn window_answering(
    name: &str,
    answers: Vec<Answer>,
) -> (Harness<'static, App>, Reads, Handles) {
    let (prw, reads) = Jira::new(true, answers);
    let handles = Handles {
        actions: Arc::clone(&prw.actions),
        answer: Arc::clone(&prw.answer_press),
        held: Arc::clone(&prw.held),
        screens: Arc::clone(&prw.screens),
        stages: Arc::clone(&prw.stages),
        comments: Arc::clone(&prw.comments),
        needed: Arc::clone(&prw.needed),
        posts: Arc::clone(&prw.posts),
        told: Arc::clone(&prw.told),
        tool_reads: Arc::clone(&prw.tool_reads),
    };
    let mut harness = window_at(fresh(name), prw);
    harness.state_mut().focus_pane(Pane::Tickets);
    harness.run_steps(10);
    (harness, reads, handles)
}

pub fn push_texts<'a>(
    shape: &'a egui::epaint::Shape,
    found: &mut Vec<&'a egui::epaint::TextShape>,
) {
    match shape {
        egui::epaint::Shape::Text(text) => found.push(text),
        egui::epaint::Shape::Vec(shapes) => {
            for inner in shapes {
                push_texts(inner, found);
            }
        }
        _ => {}
    }
}

pub fn push_rects(
    shape: &egui::epaint::Shape,
    found: &mut Vec<(egui::Rect, egui::Color32, egui::Stroke)>,
) {
    match shape {
        egui::epaint::Shape::Rect(rect) => found.push((rect.rect, rect.fill, rect.stroke)),
        egui::epaint::Shape::Vec(shapes) => {
            for inner in shapes {
                push_rects(inner, found);
            }
        }
        _ => {}
    }
}

pub fn press_last(harness: &mut Harness<'static, App>, label: &str) {
    harness
        .query_all_by_label(label)
        .last()
        .unwrap_or_else(|| panic!("no {label:?}"))
        .click();
    harness.run_steps(10);
}

pub fn settings_window(
    name: &str,
    section: prw_window::settings::Section,
    prw: watching::Watching,
) -> Harness<'static, App> {
    let mut harness = watching::window(name, prw);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().state.settings.section = section;
    harness.state_mut().focus_pane(Pane::Settings);
    harness.run_steps(8);
    harness
}

pub fn answered<T>(answer: T) -> Receiver<T> {
    let (send, receive) = mpsc::channel();
    let _ = send.send(answer);
    receive
}
