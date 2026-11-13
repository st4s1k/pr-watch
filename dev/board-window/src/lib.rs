// The board's window: the dev board's cards, top to bottom, drawn with egui's own widgets from the read of
// the window's own reader (reader/; live.rs keeps it up to date; slow.rs runs git fetch and the usage call
// beside it; the tests draw the day case, tests/progress/day, read in their own process), with the
// chart's numbers: the window makes all of usage.chart itself (chart.rs). Every button runs a `prw-dev run` command
// (run.rs) and never edits a file.
mod after;
mod app;
mod area;
mod budget;
pub mod bundle;
pub mod cmds;
pub mod control;
pub mod devchat;
pub mod pictures;
mod checklog;
pub mod seen;
pub mod session;
pub mod cards;
mod cells;
pub mod chart;
pub mod limitmarks;
pub mod limits;
mod clock;
mod columns;
mod confirm;
mod controls;
pub mod curve;
mod daychart;
pub mod dayscale;
pub mod days;
pub mod dayview;
mod daywho;
pub mod dockpath;
mod flight;
mod nosession;
mod fonts;
mod gate;
mod gatebox;
mod gaterow;
mod gatewords;
pub mod githooks;
pub mod guard;
pub mod node;
pub mod notetime;
pub mod held;
pub mod pngopen;
pub mod pngread;
pub mod away;
pub mod openquestion;
pub mod settledue;
pub mod header;
mod hold;
mod icons;
pub mod icon;
mod jobs;
pub mod jobset;
mod keepsteps;
mod lane;
mod lanecmd;
pub mod lanehead;
mod kept;
mod keys;
mod later;
mod links;
pub mod loadmeter;
pub mod live;
mod notes;
mod now;
pub mod once;
mod pages;
mod wheel;
mod parts;
mod paths;
mod pin;
mod pause;
pub mod progress;
pub mod quota;
mod queuecard;
pub mod read;
pub mod queue;
pub mod reader;
pub mod restart;
mod room;
pub mod rowstate;
mod run;
pub mod runners;
pub mod settings;
pub mod settle;
pub mod ship;
pub mod testsjob;
pub mod watchdog;
pub mod error;
pub mod errors;
pub use error::Error;
pub mod loops;
pub mod toolsland;
pub mod workertab;
mod sources;
mod sessionrow;
pub mod sessionview;
pub mod setup;
mod side;
mod spin;
mod steps;
pub mod slow;
pub mod stalewait;
pub mod stamp;
mod status;
mod suite;
mod tables;
mod tablesort;
mod rowmenu;
pub mod theme;
mod testruns;
mod tips;
pub mod topics;
mod topicscard;
mod tree;
pub mod usage;
mod week;
pub mod weekchart;
mod whatsnew;
mod weektip;
mod widths;
mod zigzag;

pub use parts::{drawn, Drawn};
pub use links::web;
pub use pin::heads;
pub use tables::hovered_row;
pub use run::{cmd, or_else, Cmd, Recorder, Runner, Shell};
pub use runners::band_words;
pub use status::{summary, watchdog_words};

use eframe::egui::{self, Ui};
use reader::suitelog::SuiteLog;
use run::{Done, Then};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

/// The board and what the maintainer did to it: the parts folded, each table's sort, how many rows each list shows
/// and which page, the one row opened in place, the log opened, each choice's and dropdown's pick, the day the Day
/// view shows, each switch, every press, and what runs them
pub struct Board {
    pub read: Arc<Value>,
    pub folded: HashSet<String>,
    pub touched: HashMap<String, bool>, // the parts you folded or opened, and whether each is folded now (kept)
    pub sorts: HashMap<String, (usize, bool)>, // a table's column and whether it goes up
    pub rows: HashMap<String, usize>,
    pub pages: HashMap<String, usize>, // a cut table's first row shown (pages.rs, wheel.rs)
    pub selected: Option<String>, // the one table that takes the wheel, and shows a border (wheel.rs)
    pub opened: Option<(String, String)>, // the one open row: its table's key and its title
    pub log: bool,                        // Sessions' Log opened the log under it
    pub picks: HashMap<String, String>,   // a choice's or a dropdown's name, and what it shows now
    pub day: Option<i64>, // the day the Day view shows, its first hour in ms; none: the one that holds now
    pub switches: HashMap<String, bool>,
    pub presses: Vec<String>,
    pub restart: restart::Restart, // Restart to update: main has newer program code, and the build runs
    pub failed: Vec<seen::Failed>, // a press that failed, said in Notifications until dismissed
    pub news: Option<whatsnew::News>, // what changed since the last window, told once in Notifications
    pub seen: seen::Seen, // the notifications dismissed or marked seen: kept in state/.board-seen.json once keep_seen ran, else memory only
    pub topics: Option<Vec<topics::Topic>>, // dev/topics read at each regular read (topicscard.rs); None: read again at the next frame
    pub tools: Option<PathBuf>, // the tools folder: the suite log is read from there, on a thread of its own
    pub web: String, // pr-watch's web address, for the links to a release's page and a commit's (links.rs); "" when unknown
    pub suite: Option<Result<SuiteLog, Error>>, // the tests job's log, opened under its card, or why it cannot be
    pub check: Option<checklog::Open>, // the check's log, opened under In flight by a press on Check (checklog.rs)
    pub session: Option<sessionview::View>, // the session whose steps show under a card (sessionview.rs)
    pub later_seen: HashSet<String>, // the Later tables met: each starts folded once
    pub read_failed: bool,           // the last read failed: the board shows the one before
    pub session_high: Option<f32>,   // the session view's steps area as high as dragged and kept; None: its share of the window
    pub marks: egui_commonmark::CommonMarkCache, // what the open row's Markdown keeps between frames
    jobs: Sender<Job>,               // the commands wait here for the one thread that runs them, in order
    answers: Receiver<Done>,
    logs: (Sender<Result<SuiteLog, Error>>, Receiver<Result<SuiteLog, Error>>), // the suite log's answer
    undo: HashMap<String, Value>, // the read before each press that changed it, until the next read or its answer
    holds: hold::Holds,           // the numbers a box press set, kept over a read for a moment
    live: Option<live::Live>,
    ctx: Arc<Mutex<Option<egui::Context>>>, // to draw again when an answer comes
}

/// A command waiting to run
struct Job {
    what: String,
    steps: Cmd,
    then: Then,
}

/// The board stops growing at this width: a wider window keeps it in the middle, the rest equal margins on both sides
const WIDEST: f32 = 1100.0;

/// Folded at first, as the terminal board's (it was devboard/hooks/folds.ts), and the Settings parts (the item, 2026-10-29)
const FOLDED: [&str; 6] = ["SETTINGS", "JOBSET", "NOTIFICATIONS", "ERRORS", "SESSIONS", "TOOLS"];

impl Board {
    /// A board that runs nothing: its buttons only record their press
    pub fn new(read: Value) -> Self {
        Self::running(read, Arc::new(Recorder::new()))
    }

    /// A board whose buttons run their command with `runner`
    pub fn running(read: Value, runner: Arc<dyn Runner>) -> Self {
        let (jobs, waiting) = channel::<Job>();
        let (done, answers) = channel::<Done>();
        let ctx: Arc<Mutex<Option<egui::Context>>> = Arc::default();
        let again = ctx.clone();
        // one thread runs the commands one after the other, so two quick picks reach the disk in the order they were made
        std::thread::spawn(move || {
            for Job { what, steps, then } in waiting {
                let answer = run::run_steps(runner.as_ref(), &steps);
                let _ = done.send(Done { what, then, answer });
                if let Some(ctx) = again.lock().unwrap().as_ref() {
                    ctx.request_repaint();
                }
            }
        });
        Board {
            read: Arc::new(read),
            folded: FOLDED.iter().map(|k| k.to_string()).collect(),
            touched: HashMap::new(),
            sorts: HashMap::new(),
            rows: HashMap::new(),
            pages: HashMap::new(),
            selected: None,
            opened: None,
            log: false,
            picks: HashMap::new(),
            day: None,
            switches: HashMap::new(),
            presses: vec![],
            restart: Default::default(),
            failed: vec![],
            seen: seen::Seen::default(),
            news: None,
            topics: None,
            tools: None,
            web: String::new(),
            suite: None,
            check: None,
            session: None,
            later_seen: HashSet::new(),
            read_failed: false,
            session_high: None,
            marks: Default::default(),
            jobs,
            answers,
            logs: channel(),
            undo: HashMap::new(),
            holds: Default::default(),
            live: None,
            ctx,
        }
    }

    /// Follows the readings of `live`: each new one replaces the read; folds, sorts and the open row stay
    /// Keeps the seen marks in `tools/state/.board-seen.json`, reading the ones kept
    pub fn keep_seen(&mut self, tools: &Path) {
        self.seen = seen::Seen::read(tools);
    }

    /// Reads the commit the last window showed from `tools/state/.board-built` and writes `built`, the commit this one is
    /// built from: what changed in between is one note in Notifications (whatsnew.rs)
    pub fn keep_built(&mut self, tools: &Path, built: Option<&str>) {
        self.news = whatsnew::read(tools, built);
    }

    /// A press failed: told in Notifications, with its time, so the same press failing later is a new note
    pub fn fail(&mut self, words: impl Into<String>, at: i64) {
        self.failed.push(seen::Failed { words: words.into(), at });
    }

    pub fn follow(&mut self, live: live::Live) {
        self.live = Some(live);
    }

    /// True while the press `what` has run long enough to grey its button (hold.rs); asks for a frame when one will
    pub fn busy(&self, ctx: &egui::Context, what: &str) -> bool {
        if let Some(wait) = self.holds.busy_in() {
            ctx.request_repaint_after(wait);
        }
        self.holds.busy(what)
    }

    /// A press: its words are kept, and `cmd` (a `prw-dev run` command, none for a press that only changes the view)
    /// runs on a thread of its own
    pub fn press(&mut self, words: impl Into<String>, cmd: Cmd) {
        let words = words.into();
        if !cmd.is_empty() {
            self.run(&words, cmd, Then::Nothing);
        }
        self.presses.push(words);
    }

    /// Runs `steps` for `what`; its answer comes back to `take` through the board's channel
    pub fn run(&mut self, what: &str, steps: Cmd, then: Then) {
        // the window shows the press at once; the next read confirms it, a failed command brings the old state back
        if let Some(args) = steps.first() {
            if let Some(old) = now::apply(Arc::make_mut(&mut self.read), args) {
                self.undo.insert(what.to_string(), old);
            }
            self.holds.note(what, args); // kept over each read while the command runs, and for a moment after
        }
        let _ = self.jobs.send(Job {
            what: what.to_string(),
            steps,
            then,
        });
    }

    /// A new reading replaces the read; a failed one is kept as a flag, the read before stays
    pub fn reading(&mut self, reading: live::Reading) {
        match reading {
            Ok(mut read) => {
                chart::fill(&mut read);
                self.holds.over(&mut read);
                self.read = Arc::new(read);
                self.topics = None;
                self.undo.clear();
                self.read_failed = false;
                // a switch or a pick shows what the files say again (one a command changed, or another way did), but not
                // while a press is held: its value stays
                if !self.holds.any() {
                    self.switches.clear();
                    self.picks.retain(|k, _| k == "chart");
                }
            }
            Err(_) => self.read_failed = true,
        }
    }

    /// What came back since the last frame: new readings, the suite log, and the answers of commands
    fn take(&mut self) {
        while let Ok(log) = self.logs.1.try_recv() {
            self.suite = Some(log);
        }
        while let Some(reading) = self.live.as_ref().and_then(|l| l.rx.try_recv().ok()) {
            self.reading(reading);
        }
        while let Ok(d) = self.answers.try_recv() {
            let old = self.undo.remove(&d.what);
            if d.then == Then::Restart {
                restart::answered(self, d.answer.is_ok());
            }
            if d.answer.is_ok() {
                self.holds.answered(&d.what);
            } else {
                self.holds.failed(&d.what);
            }
            if let Some(live) = &self.live {
                let _ = live.wake.send(()); // the answer is in the files now: read at once
            }
            match (d.answer, d.then) {
                (Err(why), _) => {
                    if let Some(old) = old {
                        self.read = Arc::new(old);
                    }
                    self.fail(format!("{} failed: {}", d.what, run::failure_line(&why.to_string())), jiff::Timestamp::now().as_millisecond());
                }
                (Ok(_), Then::Nothing | Then::Restart) => {}
            }
        }
    }

    /// Folds an open part, or opens a folded one
    pub fn fold(&mut self, key: &str) {
        let folded = !self.folded.remove(key);
        if folded {
            self.folded.insert(key.to_string());
        }
        self.touched.insert(key.to_string(), folded);
    }

    /// The cards, top to bottom, in their margin: the top, then Notifications and Errors full width under both its
    /// columns, then the rest
    fn cards(&mut self, ui: &mut Ui) {
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(cards::SIDE, cards::TOP))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0; // the air over and under a line between sections
                columns::top(ui, self);
                notes::notifications(ui, self);
                notes::errors(ui, self);
                side::waiting(ui, self);
                side::sessions(ui, self);
                side::released(ui, self);
                lane::all(ui, self);
            });
    }

    /// The whole board: the header bar, fixed, over the cards that scroll
    pub fn ui(&mut self, ui: &mut Ui) {
        *self.ctx.lock().unwrap() = Some(ui.ctx().clone());
        self.take();
        setup::once(ui.ctx());
        parts::start(ui.ctx());
        egui::Panel::top("header")
            // the board's surface and no outline: the panel's own line under it is the one between it and the board
            .frame(
                egui::Frame::new()
                    .fill(theme::SURFACE)
                    .inner_margin(egui::Margin::symmetric(cards::SIDE - 4, 4)),
            )
            .show(ui, |ui| header::header(ui, self));
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::SURFACE))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        // WIDEST wide at most, in the middle of a wider window: the rest is margin on both sides (the
                        // maintainer, 2026-10-29, quiz "Rest below, width cap")
                        ui.vertical_centered(|ui| {
                            ui.set_max_width(ui.available_width().min(WIDEST));
                            ui.vertical(|ui| self.cards(ui)); // the cards line up at the column's left again
                        });
                        keys::scroll(ui); // after the cards: a list inside one (Sessions') would take the keys first
                        pin::pinned(ui, self); // last, over the cards
                    });
            });
        confirm::show(ui, self); // a question over everything, while one waits
    }
}
