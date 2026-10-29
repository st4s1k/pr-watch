// The board's window: the dev board's cards, top to bottom, drawn with egui's own widgets from the read of
// `run-queue.sh progress --peek --json` (live.rs keeps it up to date; fixtures/read.json is the read of 2026-10-29 05:58
// the tests draw), with the chart's numbers the terminal board's model makes (usage.chart). Every button runs a
// run-queue.sh command (run.rs) and never edits a file.
mod cards;
mod cells;
mod controls;
mod daychart;
mod dayscale;
mod dayview;
mod flight;
mod fonts;
mod icons;
mod lane;
mod lanecmd;
mod later;
pub mod live;
mod notes;
mod pages;
mod parts;
mod read;
mod run;
mod runners;
mod settings;
mod setup;
mod side;
mod tables;
mod theme;
mod usage;
mod week;
mod weekchart;
mod weektip;

pub use parts::{drawn, Drawn};
pub use run::{cmd, or_else, Cmd, Recorder, Runner, Shell};

use eframe::egui::{self, Ui};
use run::{Done, Then};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

/// The board and what the maintainer did to it: the parts folded, each table's sort, how many rows each list shows
/// and which page, the one row opened in place, the log opened, each choice's and dropdown's pick, the day the Day
/// view shows, each switch, every press, and what runs them
pub struct Board {
    pub read: Value,
    pub folded: HashSet<String>,
    pub sorts: HashMap<String, (usize, bool)>, // a table's column and whether it goes up
    pub rows: HashMap<String, usize>,
    pub pages: HashMap<String, usize>,
    pub opened: Option<(String, String)>, // the one open row: its table's key and its title
    pub log: bool,                        // Sessions' Log opened the log under it
    pub picks: HashMap<String, String>,   // a choice's or a dropdown's name, and what it shows now
    pub day: Option<i64>, // the day the Day view shows, its first hour in ms; none: the one that holds now
    pub switches: HashMap<String, bool>,
    pub presses: Vec<String>,
    pub failed: Vec<String>, // a press that failed, said in Notifications until dismissed
    pub dismissed: HashSet<String>, // the notifications dismissed or marked seen: this window's memory only
    pub suite: Option<Vec<String>>, // the tests job's log, opened under its card
    pub later_seen: HashSet<String>, // the Later tables met: each starts folded once
    pub read_failed: bool,           // the last read failed: the board shows the one before
    jobs: Sender<Job>,               // the commands wait here for the one thread that runs them, in order
    answers: Receiver<Done>,
    live: Option<live::Live>,
    ctx: Arc<Mutex<Option<egui::Context>>>, // to draw again when an answer comes
}

/// A command waiting to run
struct Job {
    what: String,
    steps: Cmd,
    then: Then,
}

/// The saved read, with the chart's numbers the terminal board's model made from it as its usage.chart
pub fn saved() -> Value {
    let mut read: Value =
        serde_json::from_str(include_str!("../fixtures/read.json")).expect("the saved read");
    read["usage"]["chart"] =
        serde_json::from_str(include_str!("../fixtures/chart.json")).expect("the saved chart");
    read
}

/// From this window width the top is two columns; under it, one again
const TWO_COLUMNS: f32 = 1000.0;
/// The board stops growing at this width: a wider window keeps it in the middle, the rest equal margins on both sides
const WIDEST: f32 = 1400.0;
/// The top's left column: as wide as Runners needs (a runner's icons, its name, its state, its share of the week)
const LEFT: f32 = 456.0;
/// Between the two columns, as between the cards
const GAP: f32 = 16.0;

/// Folded at first, as the terminal board's (devboard/hooks/folds.ts), and Settings (the item, 2026-10-29)
const FOLDED: [&str; 5] = ["SETTINGS", "NOTIFICATIONS", "ERRORS", "SESSIONS", "TOOLS"];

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
            read,
            folded: FOLDED.iter().map(|k| k.to_string()).collect(),
            sorts: HashMap::new(),
            rows: HashMap::new(),
            pages: HashMap::new(),
            opened: None,
            log: false,
            picks: HashMap::new(),
            day: None,
            switches: HashMap::new(),
            presses: vec![],
            failed: vec![],
            dismissed: HashSet::new(),
            suite: None,
            later_seen: HashSet::new(),
            read_failed: false,
            jobs,
            answers,
            live: None,
            ctx,
        }
    }

    /// Follows the readings of `live`: each new one replaces the read; folds, sorts and the open row stay
    pub fn follow(&mut self, live: live::Live) {
        self.live = Some(live);
    }

    /// A press: its words are kept, and `cmd` (a run-queue.sh command, none for a press that only changes the view)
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
        let _ = self.jobs.send(Job {
            what: what.to_string(),
            steps,
            then,
        });
    }

    /// What came back since the last frame: new readings, and the answers of commands
    fn take(&mut self) {
        while let Some(reading) = self.live.as_ref().and_then(|l| l.rx.try_recv().ok()) {
            match reading {
                Ok(read) => {
                    self.read = read;
                    self.read_failed = false;
                    // a switch or a pick shows what the files say again (one a command changed, or another way did)
                    self.switches.clear();
                    self.picks.retain(|k, _| k == "chart");
                }
                Err(_) => self.read_failed = true,
            }
        }
        while let Ok(d) = self.answers.try_recv() {
            match (d.answer, d.then) {
                (Err(why), _) => self.failed.push(format!("{} failed: {}", d.what, run::failure_line(&why))),
                (Ok(answer), Then::Suite) => self.suite = Some(run::suite_lines(&answer)),
                (Ok(_), Then::Nothing) => {}
            }
        }
    }

    /// Folds an open part, or opens a folded one
    pub fn fold(&mut self, key: &str) {
        if !self.folded.remove(key) {
            self.folded.insert(key.to_string());
        }
    }

    /// The board's top: Runners, the builds' callout and Stuck, then Usage; on a window from TWO_COLUMNS wide, Usage
    /// beside them, taking all the width they leave, so a wider window grows its chart (the maintainer, 2026-10-29,
    /// quiz "Two columns", then "maybe adaptive?"; Notifications and Errors leave it: quiz "Rest below, width cap")
    fn top(&mut self, ui: &mut Ui) {
        let left = |ui: &mut Ui, b: &mut Board| {
            runners::runners(ui, b);
            runners::band(ui, b);
            runners::stuck(ui, b);
        };
        if ui.ctx().content_rect().width() < TWO_COLUMNS {
            left(ui, self);
            usage::usage(ui, self);
            return;
        }
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            ui.vertical(|ui| {
                ui.set_width(LEFT);
                left(ui, self);
            });
            ui.vertical(|ui| {
                ui.set_width(ui.available_width());
                usage::usage(ui, self);
            });
        });
    }

    /// The cards, top to bottom, in their margin: the top, then Notifications and Errors full width under both its
    /// columns, then the rest
    fn cards(&mut self, ui: &mut Ui) {
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(20, 16))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 10.0;
                self.top(ui);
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
            .frame(
                egui::Frame::new()
                    .fill(theme::BG)
                    .inner_margin(egui::Margin::symmetric(16, 10))
                    .stroke(egui::Stroke::new(1.0, theme::LINE)),
            )
            .show(ui, |ui| runners::header(ui, self));
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::BG))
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
                    });
            });
    }
}

impl eframe::App for Board {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.ui(ui);
    }
}
