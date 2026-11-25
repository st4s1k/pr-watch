// The board as one type: what the maintainer did to it, the commands it runs, the window's set-up and its keys, and what
// it keeps for the next start (the item, 2026-10-30): the cards you folded or opened (a card never touched is as at first),
// each list's rows pick, and the Week or Day pick with its day. Eframe saves on a normal close, so Restart to update keeps
// them too.
use crate::cells::ROW_HIGH;
use crate::cmds::devhome::DevHome;
use crate::fonts;
use crate::jobs::Jobs;
use crate::lane::Lanes;
use crate::now::Press;
use crate::reader::flight::Flight;
use crate::reader::stagelog::Want;
use crate::reader::stages::StageName;
use crate::reader::suitelog::{self, SuiteLog};
use crate::run::{self, Cmd, Done, Recorder, Runner, Then};
use crate::sessionview::{self, Target};
use crate::sources::Sources;
use crate::tablesort::Sorts;
use crate::{
    cards, chart, checklog, confirm, header, hold, live, notes, parts, pin, read, restart, runners,
    seen, side, theme, topics, usage, whatsnew, Error,
};
use eframe::egui::{self, style::ScrollAnimation, Context, Id, Key, Modifiers, Ui};
use egui_system_font_provider::SystemFontProvider;
use serde_json::{json, Value};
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
    pub sorts: Sorts,                   // each table's column and whether it goes up
    pub rows: HashMap<String, usize>,
    pub pages: HashMap<String, usize>, // a cut table's first row shown (pages.rs, wheel.rs)
    pub selected: Option<String>, // the one table that takes the wheel, and shows a border (wheel.rs)
    pub opened: Option<(String, String)>, // the one open row: its table's key and its title
    pub log: bool,                // Sessions' Log opened the log under it
    pub picks: HashMap<String, String>, // a choice's or a dropdown's name, and what it shows now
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
    pub stage: Option<(String, StageName)>,
    pub later_seen: HashSet<String>, // the Later tables met: each starts folded once
    pub read_failed: bool,           // the last read failed: the board shows the one before
    pub session_high: Option<f32>, // the session view's steps area as high as dragged and kept; None: its share of the window
    pub marks: egui_commonmark::CommonMarkCache, // what the open row's Markdown keeps between frames
    jobs: Sender<Job>, // the commands wait here for the one thread that runs them, in order
    answers: Receiver<Done>,
    logs: SuiteLogChannel,        // the suite log's answer
    undo: HashMap<String, Value>, // the read before each press that changed it, until the next read or its answer
    holds: hold::Holds,           // the numbers a box press set, kept over a read for a moment
    live: Option<live::Live>,
    pub(crate) ctx: Arc<Mutex<Option<egui::Context>>>, // to draw again when an answer comes
}

type SuiteLogChannel = (
    Sender<Result<SuiteLog, Error>>,
    Receiver<Result<SuiteLog, Error>>,
);

/// A command waiting to run
struct Job {
    what: String,
    steps: Cmd,
    then: Then,
}

/// The board stops growing at this width: a wider window keeps it in the middle, the rest equal margins on both sides
const WIDEST: f32 = 1100.0;

/// How far Home and End go: past any board
const FAR: f32 = 1e7;

const SESSION: &str = "session high"; // the session view's height, only once dragged
const FOLDS: &str = "folds"; // {card: folded}, only the cards you touched
const ROWS: &str = "rows"; // {list: how many rows}, usize::MAX for all
const CHART: &str = "chart"; // "Week" or "Day"
const DAY: &str = "day"; // the Day view's day, ms

/// Folded at first, as the terminal board's (it was devboard/hooks/folds.ts), and the Settings parts (the item, 2026-10-29)
const FOLDED: [&str; 7] = [
    "SETTINGS",
    "JOBSET",
    "NOTIFICATIONS",
    "ERRORS",
    "SESSIONS",
    "OTHER SESSIONS",
    "TOOLS",
];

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
            sorts: Sorts::default(),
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
            stage: None,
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
        self.failed.push(seen::Failed {
            words: words.into(),
            at,
        });
    }

    /// Follows the readings of `live`: each new one replaces the read; folds, sorts and the open row stay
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
            if let Some(old) = Press::apply(Arc::make_mut(&mut self.read), args) {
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
                chart::Chart::fill(&mut read);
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
                    self.fail(
                        format!("{} failed: {}", d.what, run::failure_line(&why.to_string())),
                        jiff::Timestamp::now().as_millisecond(),
                    );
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
                usage::UsageCard::usage(ui, self); // the top, in one column at every width: Usage first (the maintainer, 2026-11-08: "I hate the vertical split in two columns, both barely fit, move the usage on top")
                cards::line(ui);
                runners::runners(ui, self);
                runners::band(ui, self);
                Jobs::card(ui, self);
                Sources::card(ui, self);
                notes::notifications(ui, self);
                notes::errors(ui, self);
                side::Side::sessions(ui, self);
                side::Side::released(ui, self);
                Lanes::show(ui, self);
            });
    }

    /// The whole board: the header bar, fixed, over the cards that scroll
    pub fn ui(&mut self, ui: &mut Ui) {
        *self.ctx.lock().unwrap() = Some(ui.ctx().clone());
        self.take();
        Self::set_up(ui.ctx());
        parts::start(ui.ctx());
        egui::Panel::top("header")
            // the board's surface and no outline: the panel's own line under it is the one between it and the board
            .frame(
                egui::Frame::new()
                    .fill(theme::SURFACE)
                    .inner_margin(egui::Margin::symmetric(cards::SIDE - 4, 4)),
            )
            .show(ui, |ui| header::Header::show(ui, self));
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
                        Self::scroll_by_keys(ui); // after the cards: a list inside one (Sessions') would take the keys first
                        pin::pinned(ui, self); // last, over the cards
                    });
            });
        // the menu bar icon's Stop now: once the first read is in, or "No runner session runs now." would be said wrongly
        if !self.read.is_null() && confirm::take_stop_now(ui.ctx()) {
            if let Some(tools) = &self.tools {
                let _ =
                    std::fs::remove_file(DevHome::of(tools).join("state").join(crate::once::ASK));
            }
            confirm::ask(
                ui.ctx(),
                runners::stop_now(self, run::cmd(&["stop-all", "now"])),
            );
        }
        confirm::show(ui, self); // a question over everything, while one waits
    }

    /// Reads the suite log of the release `tag` on a thread of its own (a log is up to 4000 lines); its answer is opened under the
    /// tests card at the next frame. It runs no command
    pub fn read_suite(&mut self, tag: &str) {
        let Some(tools) = self.tools.clone() else {
            self.suite = Some(Err(Error::Unread("the tools folder is not known".into())));
            return;
        };
        let (tag, send, again) = (tag.to_string(), self.logs.0.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let _ = send.send(suitelog::read(&tools, &tag));
            if let Some(ctx) = again.lock().unwrap().as_ref() {
                ctx.request_repaint();
            }
        });
    }

    /// What the reader could not read, one line each: the read's, and the reason the open suite log cannot be shown
    pub fn unread(&self) -> Vec<String> {
        let mut lines = read::unread(&self.read);
        lines.extend(
            self.suite
                .as_ref()
                .and_then(|s| s.as_ref().err())
                .map(|why| format!("Suite log: {why}")),
        );
        lines
    }

    /// Shows the session `t` under the card `at` (a part's key, or "SESSIONS"); one session shows at a time
    pub fn open_session(&mut self, at: &str, t: Target) {
        if self.check.as_ref().is_some_and(|o| o.is_at(at)) {
            self.check = None;
        }
        if self.stage.as_ref().is_some_and(|(lane, _)| lane == at) {
            self.stage = None;
        }
        self.folded.remove(sessionview::KEY);
        self.session = Some(sessionview::View::open(
            &crate::cmds::files::claude_dir(),
            at,
            t,
            self.ctx.clone(),
        ));
    }

    /// The Quota popup opened: reads Antigravity's quota on a thread of its own (a read under a minute old is used again), then
    /// asks for a read of the state
    pub fn read_quota(&self) {
        let (Some(tools), Some(live)) = (self.tools.clone(), &self.live) else {
            return;
        };
        let wake = live.wake.clone();
        std::thread::spawn(move || {
            crate::quota_read::QuotaRead::read_live(
                &tools,
                &crate::reader::agy::key().unwrap_or_default(),
            );
            let _ = wake.send(());
        });
    }

    pub fn stage_open(&self, at: &str, name: StageName) -> bool {
        let named = self
            .stage
            .as_ref()
            .is_some_and(|(lane, open)| lane == at && *open == name);
        named
            && match name {
                StageName::Build => self.session.as_ref().is_some_and(|v| v.at == at),
                _ => self
                    .check
                    .as_ref()
                    .is_some_and(|o| o.is_at(at) && o.stage() == name),
            }
    }

    fn shut_stage(&mut self, at: &str) {
        self.check = None;
        if self.session.as_ref().is_some_and(|v| v.at == at) {
            self.session = None;
        }
        self.stage = None;
    }

    pub fn press_stage(&mut self, at: &str, name: StageName, f: &Flight) {
        let was_open = self.stage_open(at, name);
        self.shut_stage(at);
        if was_open {
            return;
        }
        match name {
            StageName::Build => {
                let over = f
                    .stages
                    .iter()
                    .find(|s| s.name == StageName::Build && !s.session.is_empty());
                match (over, read::runner_session(&self.read, at)) {
                    (Some(s), _) => self.open_session(at, Target::of_build(&s.session)),
                    (None, Some(s)) => self.open_session(at, Target::of_runner(&s)),
                    (None, None) => {}
                }
            }
            StageName::Check | StageName::Push | StageName::Release => {
                if let Some(want) = Want::of(f, name) {
                    self.folded
                        .remove(&format!("{} CHECK LOG", at.to_uppercase()));
                    self.check = Some(checklog::Open::read(self, at, &want, None));
                }
            }
            StageName::Merge | StageName::Live => {}
        }
        self.stage = Some((at.to_string(), name));
        if !self.stage_open(at, name) {
            self.stage = None;
        }
    }

    pub fn sync_stage(&mut self, at: &str, f: Option<&Flight>) {
        let Some(open) = self.check.take_if(|o| o.is_at(at)) else {
            return;
        };
        match f.and_then(|f| Want::of(f, open.stage())) {
            Some(want) if open.keeps(&want) => self.check = Some(open),
            Some(want) if open.follows(&want) => self.check = Some(open.renewed(self, &want)),
            _ => {
                if self.stage.as_ref().is_some_and(|(lane, _)| lane == at) {
                    self.stage = None;
                }
            }
        }
    }

    /// What the last run kept
    pub fn restore(&mut self, s: &dyn eframe::Storage) {
        self.session_high = s.get_string(SESSION).and_then(|h| h.parse().ok());
        for (key, folded) in object(s, FOLDS) {
            let Some(folded) = folded.as_bool() else {
                continue;
            };
            self.touched.insert(key.clone(), folded);
            if folded {
                self.folded.insert(key);
            } else {
                self.folded.remove(&key);
            }
        }
        for (key, n) in object(s, ROWS) {
            if let Some(n) = n.as_u64() {
                self.rows.insert(key, n as usize);
            }
        }
        if let Some(chart) = s.get_string(CHART).filter(|c| c == "Week" || c == "Day") {
            self.picks.insert("chart".into(), chart);
        }
        self.day = s.get_string(DAY).and_then(|d| d.parse().ok());
    }

    /// Writes what the next start restores
    fn keep(&self, s: &mut dyn eframe::Storage) {
        match self.session_high {
            Some(high) => s.set_string(SESSION, high.to_string()),
            None => s.remove_string(SESSION),
        }
        s.set_string(FOLDS, json!(self.touched).to_string());
        s.set_string(ROWS, json!(self.rows).to_string());
        match self.picks.get("chart") {
            Some(chart) => s.set_string(CHART, chart.clone()),
            None => s.remove_string(CHART),
        }
        match self.day {
            Some(day) => s.set_string(DAY, day.to_string()),
            None => s.remove_string(DAY),
        }
    }

    /// The window's set-up, once: its style (theme.rs), its fonts (the system's own, fonts.rs; the system's fallback fonts
    /// fill in any mark they lack), and egui_extras' image loaders, which draw the SVG icons (icons.rs)
    pub(crate) fn set_up(ctx: &Context) {
        let done = Id::unique("board-window-set-up");
        if ctx.data(|d| d.get_temp::<bool>(done)).is_none() {
            theme::style(ctx);
            fonts::Fonts::install(ctx);
            ctx.add_font_provider(Arc::new(SystemFontProvider::new()));
            egui_extras::install_image_loaders(ctx);
            ctx.data_mut(|d| d.insert_temp(done, true));
        }
    }

    /// The board scrolls by key (the maintainer's terminal board did, input.ts; the item, 2026-10-30): Up and Down a row,
    /// PageUp and PageDown a window less a row, Home and End to the ends. Nothing scrolls while a box or a field has the
    /// keyboard, or a menu is open
    fn scroll_by_keys(ui: &Ui) {
        let ctx = ui.ctx();
        if ctx.text_edit_focused() || egui::Popup::is_any_open(ctx) {
            return;
        }
        let page = ui.clip_rect().height() - ROW_HIGH;
        let keys = [
            (Key::ArrowUp, ROW_HIGH),
            (Key::ArrowDown, -ROW_HIGH),
            (Key::PageUp, page),
            (Key::PageDown, -page),
            (Key::Home, FAR),
            (Key::End, -FAR),
        ];
        for (key, by) in keys {
            // positive moves the content down, so the board shows what is above
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, key)) {
                ui.scroll_with_delta_animation(egui::vec2(0.0, by), ScrollAnimation::none());
            }
        }
    }
}

impl eframe::App for Board {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.ui(ui);
    }

    fn save(&mut self, s: &mut dyn eframe::Storage) {
        self.keep(s);
    }

    fn persist_egui_memory(&self) -> bool {
        false // only what board.rs keeps is kept, nothing else changes
    }
}

/// An object kept under `key`, empty when none or not an object
fn object(s: &dyn eframe::Storage, key: &str) -> serde_json::Map<String, Value> {
    s.get_string(key)
        .and_then(|v| serde_json::from_str::<Value>(&v).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}
