use crate::cells::ROW_HIGH;
use crate::cmds::groomcut::{CutSettler, RealCutSettler};
use crate::discard::Discard;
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
    seen, side, topics, usage, whatsnew, Error,
};
use eframe::egui::{self, style::ScrollAnimation, Context, Id, Key, Modifiers, Ui};
use num_traits::ToPrimitive;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};

pub struct Board {
    pub read: Arc<Value>,
    pub folded: HashSet<String>,
    pub touched: HashMap<String, bool>,
    pub sorts: Sorts,
    pub rows: HashMap<String, usize>,
    pub pages: HashMap<String, usize>,
    pub activity_tab: crate::panes::ActivityTab,
    pub selected: Option<String>,
    pub opened: Option<(String, String)>,
    pub log: bool,
    pub picks: HashMap<String, String>,
    pub day: Option<i64>,
    pub switches: HashMap<String, bool>,
    pub presses: Vec<String>,
    pub restart: restart::Restart,
    pub failed: Vec<seen::Failed>,
    pub news: Option<whatsnew::News>,
    pub seen: seen::Seen,
    pub topics: Option<Vec<topics::Topic>>,
    pub digs: Option<Vec<crate::loops::digs::Dig>>,
    pub tools: Option<PathBuf>,
    pub web: String,
    pub suite: Option<Result<SuiteLog, Error>>,
    pub check: Option<checklog::Open>,
    pub session: Option<sessionview::View>,
    pub stage: Option<(String, StageName)>,
    pub later_seen: HashSet<String>,
    pub read_failed: bool,
    pub read_ms: Option<u64>,
    pub session_high: Option<f32>,
    pub log_high: HashMap<String, f32>,
    pub marks: egui_commonmark::CommonMarkCache,
    pub confirm_cut: Option<String>,
    pub discuss: Option<crate::discuss::Discuss>,
    pub discard: Discard,
    cut_settler: Arc<dyn CutSettler>,
    jobs: SyncSender<Job>,
    pending_jobs: VecDeque<Job>,
    answers: Receiver<Done>,
    logs: SuiteLogChannel,
    undo: HashMap<String, Value>,
    holds: hold::Holds,
    live: Option<live::Live>,
    pub(crate) ctx: Arc<Mutex<Option<egui::Context>>>,
    ctx_set: bool,
}

type SuiteLogChannel = (
    SyncSender<Result<SuiteLog, Error>>,
    Receiver<Result<SuiteLog, Error>>,
);

struct NoopCutSettler;

impl CutSettler for NoopCutSettler {
    fn settle(&self, _id: &str, _pick: &str, _why: &str) -> Result<(), Error> {
        Ok(())
    }
}

enum Work {
    Cmd(Cmd),
    SettleCut {
        settler: Arc<dyn CutSettler>,
        id: String,
        pick: String,
        why: String,
    },
}

struct Job {
    what: String,
    work: Work,
    then: Then,
}

const WIDEST: f32 = 1100.0;

const FAR: f32 = 1e7;

const SESSION: &str = "session high";
const LOG_HIGH: &str = "log high";
const FOLDS: &str = "folds";
const ROWS: &str = "rows";
const CHART: &str = "chart";
const DAY: &str = "day";

const FOLDED: [&str; 9] = [
    "NEXT RELEASE",
    "ESTIMATES",
    "SETTINGS",
    "JOBSET",
    "NOTIFICATIONS",
    "ERRORS",
    "SESSIONS",
    "OTHER SESSIONS",
    "TOOLS",
];

impl Board {
    pub fn new(read: Value) -> Self {
        Self::running(read, Arc::new(Recorder::new()))
    }

    pub fn running(read: Value, runner: Arc<dyn Runner>) -> Self {
        let (jobs, waiting) = sync_channel::<Job>(64);
        let (done, answers) = sync_channel::<Done>(64);
        let ctx: Arc<Mutex<Option<egui::Context>>> = Arc::default();
        let again = Arc::clone(&ctx);
        std::thread::spawn(move || {
            for Job { what, work, then } in waiting {
                let answer = match work {
                    Work::Cmd(steps) => run::run_steps(runner.as_ref(), &steps),
                    Work::SettleCut {
                        settler,
                        id,
                        pick,
                        why,
                    } => {
                        let span = tracing::info_span!(
                            "board:action",
                            cmd = "settle-cut",
                            result = tracing::field::Empty,
                        );
                        let _entered = span.enter();
                        let out = settler.settle(&id, &pick, &why).map(|()| String::new());
                        span.record("result", if out.is_ok() { "ok" } else { "err" });
                        out
                    }
                };
                let _ = done.send(Done { what, then, answer });
                let wakeup = again
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .clone();
                if let Some(ctx) = wakeup {
                    ctx.request_repaint();
                }
            }
        });
        Board {
            read: Arc::new(read),
            folded: FOLDED
                .iter()
                .map(std::string::ToString::to_string)
                .collect(),
            touched: HashMap::new(),
            sorts: Sorts::default(),
            rows: HashMap::new(),
            pages: HashMap::new(),
            activity_tab: crate::panes::ActivityTab::default(),
            selected: None,
            opened: None,
            log: false,
            picks: HashMap::new(),
            day: None,
            switches: HashMap::new(),
            presses: vec![],
            restart: restart::Restart::default(),
            failed: vec![],
            seen: seen::Seen::default(),
            news: None,
            topics: None,
            digs: None,
            tools: None,
            web: String::new(),
            suite: None,
            check: None,
            session: None,
            stage: None,
            later_seen: HashSet::new(),
            read_failed: false,
            read_ms: None,
            session_high: None,
            log_high: HashMap::new(),
            marks: egui_commonmark::CommonMarkCache::default(),
            confirm_cut: None,
            discuss: None,
            discard: Discard::default(),
            cut_settler: Arc::new(NoopCutSettler),
            jobs,
            pending_jobs: VecDeque::new(),
            answers,
            logs: sync_channel(16),
            undo: HashMap::new(),
            holds: hold::Holds::default(),
            live: None,
            ctx,
            ctx_set: false,
        }
    }

    pub fn keep_seen(&mut self, tools: &Path) {
        self.seen = seen::Seen::read(tools);
    }

    pub fn keep_built(&mut self, tools: &Path, built: Option<&str>) {
        self.news = whatsnew::read(tools, built);
    }

    pub fn fail(&mut self, words: impl Into<String>, at: i64) {
        self.failed.push(seen::Failed {
            words: words.into(),
            at,
        });
    }

    pub fn follow(&mut self, live: live::Live) {
        self.live = Some(live);
    }

    pub fn busy(&self, ctx: &egui::Context, what: &str) -> bool {
        if let Some(wait) = self.holds.busy_in() {
            ctx.request_repaint_after(wait);
        }
        self.holds.busy(what)
    }

    pub fn press(&mut self, words: impl Into<String>, cmd: Cmd) {
        let words = words.into();
        if !cmd.is_empty() {
            self.run(&words, cmd, Then::Nothing);
        }
        self.presses.push(words);
    }

    pub fn ask_discuss(&mut self, discuss: crate::discuss::Discuss) {
        self.discuss = Some(discuss);
    }

    pub fn take_discuss(&mut self) -> Option<crate::discuss::Discuss> {
        self.discuss.take()
    }

    fn enqueue_job(&mut self, job: Job) {
        if self.pending_jobs.is_empty() {
            if let Err(TrySendError::Full(job)) = self.jobs.try_send(job) {
                self.pending_jobs.push_back(job);
            }
            return;
        }
        self.pending_jobs.push_back(job);
        self.flush_jobs();
    }

    fn flush_jobs(&mut self) {
        while let Some(job) = self.pending_jobs.pop_front() {
            match self.jobs.try_send(job) {
                Ok(()) => {}
                Err(TrySendError::Full(job)) => {
                    self.pending_jobs.push_front(job);
                    break;
                }
                Err(TrySendError::Disconnected(_)) => break,
            }
        }
    }

    pub fn run(&mut self, what: &str, steps: Cmd, then: Then) {
        if let Some(args) = steps.first() {
            let read = Arc::make_mut(&mut self.read);
            if let Some(old) = Press::apply(read, args) {
                if old["usage"] != read["usage"] || old["settings"] != read["settings"] {
                    chart::Chart::fill(read);
                }
                self.undo.insert(what.to_string(), old);
            }
            self.holds.note(what, args);
        }
        self.enqueue_job(Job {
            what: what.to_string(),
            work: Work::Cmd(steps),
            then,
        });
    }

    #[must_use]
    pub fn with_cut_settler(mut self, settler: Arc<dyn CutSettler>) -> Self {
        self.cut_settler = settler;
        self
    }

    pub fn settle_cut(
        &mut self,
        what: &str,
        lane: &str,
        title: &str,
        id: &str,
        pick: &str,
        why: &str,
    ) {
        let old = self.read.as_ref().clone();
        let read = Arc::make_mut(&mut self.read);
        if let Some(list) = read
            .pointer_mut(&format!("/parked/{lane}/rows"))
            .and_then(Value::as_array_mut)
        {
            list.retain(|x| x["title"].as_str() != Some(title));
        }
        self.undo.insert(what.to_string(), old);
        self.enqueue_job(Job {
            what: what.to_string(),
            work: Work::SettleCut {
                settler: Arc::clone(&self.cut_settler),
                id: id.to_string(),
                pick: pick.to_string(),
                why: why.to_string(),
            },
            then: Then::Nothing,
        });
    }

    pub fn reading(&mut self, reading: live::Reading) {
        match reading {
            Ok(mut read) => {
                let held_changed = if self.holds.any() {
                    let usage_before = read.get("usage").cloned();
                    let settings_before = read.get("settings").cloned();
                    self.holds.over(&mut read);
                    read.get("usage") != usage_before.as_ref()
                        || read.get("settings") != settings_before.as_ref()
                } else {
                    false
                };
                if held_changed
                    || (read["usage"]["chart"].is_null()
                        && !read["usage"]["series"]["Ok"].is_null())
                    || (read.get("pace").is_none()
                        && crate::usage::UsageCard::active_pool(&read::settings(&read)).is_some())
                {
                    chart::Chart::fill(&mut read);
                }
                if self.tools.is_some() {
                    if let Some(v) = read
                        .get("topics")
                        .filter(|v| self.topics.is_none() || self.read.get("topics") != Some(*v))
                    {
                        if let Ok(t) = serde::Deserialize::deserialize(v) {
                            self.topics = Some(t);
                        }
                    }
                    if let Some(v) = read
                        .get("digs")
                        .filter(|v| self.digs.is_none() || self.read.get("digs") != Some(*v))
                    {
                        if let Ok(d) = serde::Deserialize::deserialize(v) {
                            self.digs = Some(d);
                        }
                    }
                } else {
                    self.topics = None;
                    self.digs = None;
                }
                self.discard
                    .later(std::mem::replace(&mut self.read, Arc::new(read)));
                self.discard.later(std::mem::take(&mut self.undo));
                self.read_failed = false;
                if !self.holds.any() {
                    self.switches.clear();
                    let draft_spend =
                        self.read["usage"]["gate"]["spend"].as_f64().unwrap_or(0.0) <= 0.0;
                    self.picks.retain(|k, _| {
                        k == "chart"
                            || k == crate::settings::BY_SIZE_SOURCE
                            || k == crate::jobset::JOBS_SOURCE
                            || k == crate::costtable::ESTIMATES_SOURCE
                            || (draft_spend && matches!(k.as_str(), "spend until" | "spend at"))
                    });
                }
            }
            Err(_) => self.read_failed = true,
        }
    }

    pub fn take(&mut self) {
        if let Some(live) = &self.live {
            live.frames.mark();
        }
        self.flush_jobs();
        while let Ok(log) = self.logs.1.try_recv() {
            self.suite = Some(log);
        }
        if let Some(reading) = self.live.as_ref().and_then(|l| l.rx.try_take()) {
            self.reading(reading);
        }
        self.read_ms = self
            .live
            .as_ref()
            .map(|l| l.took.load(Ordering::Relaxed))
            .filter(|ms| *ms > 0);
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
                let _ = live.wake.try_send(());
            }
            match (d.answer, d.then) {
                (Err(why), _) => {
                    if let Some(old) = old {
                        self.discard
                            .later(std::mem::replace(&mut self.read, Arc::new(old)));
                    }
                    self.fail(
                        format!("{} failed: {}", d.what, run::failure_line(&why.to_string())),
                        jiff::Timestamp::now().as_millisecond(),
                    );
                }
                (Ok(_), Then::Nothing | Then::Restart) => {
                    if let Some(old) = old {
                        self.discard.later(old);
                    }
                }
            }
        }
    }

    pub fn fold(&mut self, key: &str) {
        let folded = !self.folded.remove(key);
        if folded {
            self.folded.insert(key.to_string());
        }
        self.touched.insert(key.to_string(), folded);
    }

    fn cards(&mut self, ui: &mut Ui) {
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(cards::SIDE, cards::TOP))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                usage::UsageCard::usage(ui, self);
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

    pub fn connect_live(tools: &std::path::Path, ctx: &egui::Context) -> Self {
        let shell = Arc::new(crate::Shell {
            tools: tools.to_path_buf(),
        });
        let mut board = Board::running(Value::Null, shell);
        board.cut_settler = Arc::new(RealCutSettler {
            tools: tools.to_path_buf(),
        });
        board.tools = Some(tools.to_path_buf());
        board.keep_seen(tools);
        board.keep_built(tools, restart::BUILT);
        board.web = crate::Links::web(tools.parent().unwrap_or(tools));
        let mut live = live::start(tools, Some(ctx.clone()));
        board.restart.newer = Arc::new(restart::Newer::waking(Arc::new(Mutex::new(Some(
            ctx.clone(),
        )))));
        live.slow = Some(crate::slow::start(
            tools,
            crate::slow::Calls::of(tools),
            live.wake.clone(),
        ));
        board.follow(live);
        board.remember_ctx(ctx);
        board
    }

    fn remember_ctx(&mut self, ctx: &egui::Context) {
        if !self.ctx_set {
            *self
                .ctx
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(ctx.clone());
            self.ctx_set = true;
        }
    }

    pub fn tick(&mut self, ctx: &egui::Context) {
        self.remember_ctx(ctx);
        self.take();
        self.logic(ctx);
        parts::start(ctx);
    }

    pub fn logic(&mut self, _ctx: &egui::Context) {}

    pub fn tray_press(&mut self, ctx: &egui::Context, press: crate::tray::menu::Press) {
        use crate::tray::menu::Press;
        match press {
            Press::PauseAll => self.press("Pause all", run::cmd(&["pause"])),
            Press::ResumeAll => {
                let steps = runners::resume_calls(&self.read);
                self.run("Resume all", steps, run::Then::Nothing);
            }
            Press::StopNow => {
                if self.read.is_null() {
                    confirm::want_stop_now(ctx);
                } else {
                    confirm::ask(ctx, runners::stop_now(self, run::cmd(&["stop-all", "now"])));
                }
            }
            Press::StopAfter => self.press("Stop after", run::cmd(&["stop-all", "after"])),
            Press::StartAll => self.press("Start all", run::cmd(&["start"])),
            Press::Open | Press::Quit => {}
        }
    }

    pub fn ui(&mut self, ui: &mut Ui) {
        self.remember_ctx(ui.ctx());
        self.take();
        Self::set_up(ui.ctx());
        let t = prw_ui::theme::tokens(ui.ctx());
        parts::start(ui.ctx());
        egui::Panel::top("header")
            .frame(
                egui::Frame::new()
                    .fill(t.bg)
                    .inner_margin(egui::Margin::symmetric(cards::SIDE - 4, 4)),
            )
            .show(ui, |ui| header::Header::show(ui, self));
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(t.bg))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            ui.set_max_width(ui.available_width().min(WIDEST));
                            ui.vertical(|ui| self.cards(ui));
                        });
                        Self::scroll_by_keys(ui);
                        pin::pinned(ui, self);
                    });
            });
        if !self.read.is_null() && confirm::take_stop_now(ui.ctx()) {
            confirm::ask(
                ui.ctx(),
                runners::stop_now(self, run::cmd(&["stop-all", "now"])),
            );
        }
        confirm::show(ui, self);
    }

    pub fn read_suite(&mut self, tag: &str) {
        let Some(tools) = self.tools.clone() else {
            self.suite = Some(Err(Error::Unread("the tools folder is not known".into())));
            return;
        };
        let (tag, send, again) = (tag.to_string(), self.logs.0.clone(), Arc::clone(&self.ctx));
        std::thread::spawn(move || {
            let _ = send.try_send(suitelog::read(&tools, &tag));
            let wakeup = again
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone();
            if let Some(ctx) = wakeup {
                ctx.request_repaint();
            }
        });
    }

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

    pub fn open_session(&mut self, at: &str, t: Target) {
        if self.session.as_ref().is_some_and(|v| v.is_same(at, &t))
            && !self.folded.contains(sessionview::KEY)
        {
            self.session = None;
            return;
        }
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
            Arc::clone(&self.ctx),
        ));
    }

    pub fn stage_open(&self, at: &str, name: StageName) -> bool {
        let named = self
            .stage
            .as_ref()
            .is_some_and(|(lane, open)| lane == at && *open == name);
        named
            && match name {
                StageName::Plan | StageName::Build => {
                    self.session.as_ref().is_some_and(|v| v.at == at)
                }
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
            StageName::Plan | StageName::Build => {
                let over = f.stages.iter().find(|s| {
                    s.name == name
                        && (!s.session.is_empty() || (s.agy && !s.live.as_os_str().is_empty()))
                });
                let label = name.word().to_lowercase();
                match (over, read::runner_session(&self.read, at)) {
                    (Some(s), _) => self.open_session(
                        at,
                        Target::of_ended(&s.session, &label, s.agy, s.live.clone()),
                    ),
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
                self.rows
                    .insert(key, usize::try_from(n).unwrap_or(usize::MAX));
            }
        }
        for (key, h) in object(s, LOG_HIGH) {
            if let Some(h) = h.as_f64().and_then(|v| v.to_f32()) {
                self.log_high.insert(key, h);
            }
        }
        if let Some(chart) = s
            .get_string(CHART)
            .filter(|c| matches!(c.as_str(), "Week" | "Day" | "5h"))
        {
            self.picks.insert("chart".into(), chart);
        }
        self.day = s.get_string(DAY).and_then(|d| d.parse().ok());
    }

    fn keep(&self, s: &mut dyn eframe::Storage) {
        match self.session_high {
            Some(high) => s.set_string(SESSION, high.to_string()),
            None => s.remove_string(SESSION),
        }
        s.set_string(FOLDS, json!(self.touched).to_string());
        s.set_string(ROWS, json!(self.rows).to_string());
        s.set_string(LOG_HIGH, json!(self.log_high).to_string());
        match self.picks.get("chart") {
            Some(chart) => s.set_string(CHART, chart.clone()),
            None => s.remove_string(CHART),
        }
        match self.day {
            Some(day) => s.set_string(DAY, day.to_string()),
            None => s.remove_string(DAY),
        }
    }

    pub(crate) fn set_up(ctx: &Context) {
        let done = Id::unique("board-window-set-up");
        if ctx.data(|d| d.get_temp::<bool>(done)).is_none() {
            prw_ui::theme::install(ctx, &prw_ui::theme::SPRING_NIGHT);
            fonts::Fonts::install(ctx);
            egui_extras::install_image_loaders(ctx);
            ctx.data_mut(|d| d.insert_temp(done, true));
        }
    }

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
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, key)) {
                ui.scroll_with_delta_animation(egui::vec2(0.0, by), ScrollAnimation::none());
            }
        }
    }
}

impl eframe::App for Board {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.logic(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.ui(ui);
    }

    fn save(&mut self, s: &mut dyn eframe::Storage) {
        self.keep(s);
    }

    fn persist_egui_memory(&self) -> bool {
        false
    }
}

fn object(s: &dyn eframe::Storage, key: &str) -> serde_json::Map<String, Value> {
    s.get_string(key)
        .and_then(|v| serde_json::from_str::<Value>(&v).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}
