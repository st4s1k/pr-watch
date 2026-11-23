// What the My tickets test files share: the worlds (`prw`'s `/api/tickets` answers), a `prw` that answers each read of
// the tickets with the next answer it was given and keeps what it was asked and pressed, and the window built over it.
// Each test file uses some of it, so what a file leaves alone is not dead.
#![allow(dead_code)]
pub mod watching;

use eframe::egui;
use egui_kittest::Harness;
use prw_window::accounts::{Access, Accounts};
use prw_window::addrepo::SeenRepo;
use prw_window::app::App;
use prw_window::myprs::MyPrs;
use prw_window::pane::Pane;
use prw_window::prw::{CardAction, Prw};
use prw_window::tickets::{Tickets, TicketsRead};
use prw_window::welcome::Welcome;
use prw_window::window::Window;
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};

const WORLD: &str = include_str!("../worlds/my-tickets.json");
const WAITING_WORLD: &str = include_str!("../worlds/my-tickets-waiting.json");
const STARTED_WORLD: &str = include_str!("../worlds/my-tickets-started.json");
const ACTIONS_WORLD: &str = include_str!("../worlds/my-tickets-actions.json");

pub type Answer = Result<Tickets, String>;

pub fn world() -> Tickets {
    Tickets::parse(WORLD).expect("valid my-tickets world fixture")
}

/// Tickets with work started: a ticket at Build with its plan and Stop, and a story that works its subtask API-182.
pub fn started_world() -> Tickets {
    Tickets::parse(STARTED_WORLD).expect("valid my-tickets-started world fixture")
}

/// The same tickets with two rows that wait for you, standing in the band above the first sprint.
pub fn waiting_world() -> Tickets {
    Tickets::parse(WAITING_WORLD).expect("valid my-tickets-waiting world fixture")
}

/// Tickets with a button of every weight: Start, Resume, Give back, Move, the note, Start in my session, Open terminal.
pub fn actions_world() -> Tickets {
    Tickets::parse(ACTIONS_WORLD).expect("valid my-tickets-actions world fixture")
}

pub fn fresh(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("mytickets");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(name);
    let _ = std::fs::remove_file(&file);
    file
}

/// A `prw` that answers each read of the tickets with the next answer it was given (the last one again when they run
/// out) and keeps the kinds of read it was asked for. My PRs answers with Jira signed in or out; the rest never answers.
pub struct Jira {
    signed_in: bool,
    answers: Mutex<VecDeque<Answer>>,
    last: Mutex<Answer>,
    reads: Arc<Mutex<Vec<TicketsRead>>>,
    /// The presses sent to `prw`, each answered at once.
    pub actions: Arc<Mutex<Vec<CardAction>>>,
    /// What a press is answered with: "done", or why it was refused; None holds it, with no answer until one is sent in
    /// `held`.
    pub answer_press: Arc<Mutex<Option<PressAnswer>>>,
    /// The way to answer each press that was held, in the order they came.
    pub held: Held,
    /// The ids of the sessions whose screens were asked for, in order. A screen is answered at once, and it has ended.
    pub screens: Arc<Mutex<Vec<String>>>,
}

impl Jira {
    pub fn new(signed_in: bool, answers: Vec<Answer>) -> (Self, Arc<Mutex<Vec<TicketsRead>>>) {
        let reads = Arc::new(Mutex::new(Vec::new()));
        let fake = Jira {
            signed_in,
            answers: Mutex::new(answers.into()),
            last: Mutex::new(Ok(world())),
            reads: reads.clone(),
            actions: Arc::default(),
            answer_press: Arc::new(Mutex::new(Some(Ok("done".into())))),
            held: Arc::default(),
            screens: Arc::default(),
        };
        (fake, reads)
    }
}

impl Prw for Jira {
    fn reviews(&self) -> std::sync::mpsc::Receiver<Result<prw_window::reviews::Reviews, String>> {
        std::sync::mpsc::channel().1
    }

    fn sessions(
        &self,
        _page: usize,
    ) -> std::sync::mpsc::Receiver<Result<prw_window::sessions::SessionsAnswer, String>> {
        std::sync::mpsc::channel().1
    }

    fn session_screen(
        &self,
        id: String,
    ) -> std::sync::mpsc::Receiver<Result<prw_window::sessions::Screen, String>> {
        self.screens.lock().unwrap().push(id);
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(prw_window::sessions::Screen::default()));
        receive
    }

    fn activity(
        &self,
        _ask: prw_window::activity::ActivityAsk,
    ) -> std::sync::mpsc::Receiver<Result<prw_window::activity::ActivityAnswer, String>> {
        std::sync::mpsc::channel().1
    }

    fn logs(
        &self,
        _ask: prw_window::logs::LogsAsk,
    ) -> std::sync::mpsc::Receiver<Result<prw_window::logs::LogsAnswer, String>> {
        std::sync::mpsc::channel().1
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

    fn check_now(&self) -> Receiver<String> {
        mpsc::channel().1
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

    fn seen_repos(&self) -> Receiver<Result<Vec<SeenRepo>, String>> {
        mpsc::channel().1
    }

    fn add_repo(&self, _repo: String) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn accounts(&self) -> Receiver<Result<Accounts, String>> {
        mpsc::channel().1
    }

    fn set_setting(&self, _key: String, _value: String) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn sign_in(&self) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn check_access(&self) -> Receiver<Result<Access, String>> {
        mpsc::channel().1
    }

    fn test_jira(
        &self,
        _site: String,
        _email: String,
        _token: String,
    ) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn save_jira_login(&self, _email: String, _token: String) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn keys(&self) -> Receiver<Result<BTreeMap<String, String>, String>> {
        mpsc::channel().1
    }

    fn keep_keys(&self, _keys: BTreeMap<String, String>) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn welcome(&self) -> Receiver<Result<Welcome, String>> {
        mpsc::channel().1
    }

    fn errors(
        &self,
    ) -> std::sync::mpsc::Receiver<Result<prw_window::errors::ErrorsAnswer, String>> {
        std::sync::mpsc::channel().1
    }

    fn acknowledge_errors(
        &self,
        _which: prw_window::errors::Acknowledge,
    ) -> std::sync::mpsc::Receiver<Result<String, String>> {
        std::sync::mpsc::channel().1
    }

    fn health(
        &self,
        _fresh: bool,
    ) -> std::sync::mpsc::Receiver<Result<prw_window::health::Health, String>> {
        std::sync::mpsc::channel().1
    }

    fn reveal(
        &self,
        _reveal: prw_window::errors::Reveal,
    ) -> std::sync::mpsc::Receiver<Result<String, String>> {
        std::sync::mpsc::channel().1
    }
}

pub type Reads = Arc<Mutex<Vec<TicketsRead>>>;
pub type Actions = Arc<Mutex<Vec<CardAction>>>;
/// What `prw serve` says to a press: its words, or why it refused.
pub type PressAnswer = Result<String, String>;
/// The way to answer each press that was held.
pub type Held = Arc<Mutex<Vec<Sender<PressAnswer>>>>;

pub fn reads_of(reads: &Reads) -> Vec<TicketsRead> {
    reads.lock().unwrap().clone()
}

pub fn window_at(layout: PathBuf, prw: Jira) -> Harness<'static, App> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .with_context_setup(Window::setup)
        .with_accessibility_check(true)
        .build_eframe(|_cc| App::new(layout, Box::new(prw)));
    harness.run_steps(3);
    harness
}

/// The window with Jira signed in and the My tickets pane shown, and what its `prw` was asked.
pub fn tickets_window(name: &str, answers: Vec<Answer>) -> (Harness<'static, App>, Reads) {
    let (harness, reads, _) = window_with(name, answers);
    (harness, reads)
}

/// The same window, and what its `prw` was asked to press as well.
pub fn window_with(name: &str, answers: Vec<Answer>) -> (Harness<'static, App>, Reads, Actions) {
    let (harness, reads, handles) = window_answering(name, answers);
    (harness, reads, handles.actions)
}

/// How a test reaches the `prw` the window was built over: what it was pressed, and how a press is answered.
pub struct Handles {
    pub actions: Actions,
    pub answer: Arc<Mutex<Option<PressAnswer>>>,
    pub held: Held,
    /// The ids of the sessions whose screens were asked for.
    pub screens: Arc<Mutex<Vec<String>>>,
}

impl Handles {
    /// Answers the press `held` that came first, as `prw serve` would when it is done.
    pub fn answer_first_held(&self, answer: PressAnswer) {
        let sender = self.held.lock().unwrap().remove(0);
        sender.send(answer).unwrap();
    }
}

/// The same window, with the handles to change how its `prw` answers a press.
pub fn window_answering(
    name: &str,
    answers: Vec<Answer>,
) -> (Harness<'static, App>, Reads, Handles) {
    let (prw, reads) = Jira::new(true, answers);
    let handles = Handles {
        actions: prw.actions.clone(),
        answer: prw.answer_press.clone(),
        held: prw.held.clone(),
        screens: prw.screens.clone(),
    };
    let mut harness = window_at(fresh(name), prw);
    harness.state_mut().focus_pane(Pane::Tickets);
    harness.run_steps(10);
    (harness, reads, handles)
}
