// A session's steps under the card whose Session was pressed (the item "The devboard shows a session's steps under its card",
// replacing the Ghostty follow window; the maintainer, 2026-11-03: "move B ahead, take it now"). A thread reads the session's
// transcript and sends each whole line; the card draws the steps as rows: the time when the minute changes, a word, one
// headline, and a chevron that opens the whole command and the whole result. An Antigravity session keeps no transcript: its
// steps are the lines the runner writes to <answer>.live, each a row with no chevron. A running session is followed and the list sticks
// to its end; an ended one is read once. Text can be selected and copied. Close stops the thread.
use crate::cards::{chevron, part, Head};
use crate::cells::ROW_HIGH;
use crate::cmds::files::alive;
use crate::cmds::livestream::parse_step;
use crate::controls::Controls;
use crate::icons::Icon;
use crate::reader::sessions::{On, Own, RunnerSession};
use crate::reader::transcripts::{logs_of, record_of};
use crate::steps::{self, Step, Tone};
use crate::theme::{ACCENT, GREEN, LINE, RED, TEXT, TEXT2, TEXT3};
use crate::wheel::Wheel;
use crate::Board;
use eframe::egui::accesskit::Role;
use eframe::egui::{
    self, scroll_area::ScrollSource, vec2, Align, CursorIcon, Label, Layout, RichText, ScrollArea,
    Sense, Stroke, Ui, WidgetInfo,
};
use serde_json::Value;
use std::collections::HashSet;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub(crate) const KEY: &str = "SESSION"; // the part's key, in the board's folds
const SHOWN: usize = 3; // a step's lines shown before its chevron opens the rest
const TIME: f32 = 40.0; // the columns: the time, the word, the chevron
const WORD: f32 = 52.0;
const MARK: f32 = 20.0;
const SHARE: f32 = 0.55; // the steps area's height at first, of the window's
const LEAST: f32 = 96.0; // it drags between this and the window's height less ROOM
const ROOM: f32 = 120.0;
const GRIP: f32 = 6.0; // the strip under the area that drags it
const IDLE: f64 = 3.0; // seconds with nothing new before a session whose process is gone is said to have ended
const NO_LIVE: &str = "No log for this session: the runner kept none.";
const NONE: &str = "No transcript for this session: it ended, or it is no Claude session.";

/// The session to show: its process id and session id (either may be empty), its name, whether Antigravity runs it, and the
/// <answer>.live file whose lines are an Antigravity session's steps (empty for Claude's: it has a transcript)
pub struct Target {
    pub pid: String,
    pub sid: String,
    pub label: String,
    pub agy: bool,
    pub live: PathBuf,
}

impl Target {
    /// A runner's session: its pid, label and live file; Antigravity's when it runs there
    pub fn of_runner(s: &RunnerSession) -> Target {
        let agy = s.runs_on.as_ref().is_ok_and(|on| on.on == On::Antigravity);
        Target {
            pid: s.pid.clone(),
            sid: String::new(),
            label: s.label.clone(),
            agy,
            live: s.live.clone(),
        }
    }

    /// A build session that is over, by its session id: its transcript is read once
    pub fn of_build(sid: &str) -> Target {
        Target {
            pid: String::new(),
            sid: sid.into(),
            label: "build".into(),
            agy: false,
            live: PathBuf::new(),
        }
    }

    /// One of your Claude sessions: its pid and session id; its folder is searched for
    pub fn of_own(x: &Own) -> Target {
        Target {
            pid: x.pid.clone(),
            sid: x.sid.clone(),
            label: x.name.clone(),
            agy: false,
            live: PathBuf::new(),
        }
    }
}

/// What the thread sends
enum Msg {
    Entry(Value), // a whole transcript line
    Step(Step),   // one line of an Antigravity session's live file
    Say(String),  // one line instead of steps
    Tick,         // nothing new; a send that fails tells the thread the card was closed
    Ended,
}

/// The session shown under the card `at`
pub struct View {
    pub at: String,
    pub label: String,
    steps: Vec<Step>,
    open: HashSet<usize>, // the steps opened whole
    said: Option<String>,
    ended: bool,
    fresh: bool, // not drawn yet: it scrolls into view once
    rx: Receiver<Msg>,
}

impl View {
    fn new(at: &str, label: &str, rx: Receiver<Msg>) -> View {
        View {
            at: at.into(),
            label: label.into(),
            steps: vec![],
            open: HashSet::new(),
            said: None,
            ended: false,
            fresh: true,
            rx,
        }
    }

    /// The steps of these transcript entries, with no thread behind them
    pub fn from_entries(at: &str, label: &str, entries: &[Value]) -> View {
        let mut view = View::new(at, label, channel().1);
        entries.iter().for_each(|e| steps::add(&mut view.steps, e));
        view
    }

    /// Follows the session of `t` on a thread of its own, from the transcript under `claude`; `ctx` draws again when
    /// something comes
    pub fn open(
        claude: &Path,
        at: &str,
        t: Target,
        ctx: Arc<Mutex<Option<egui::Context>>>,
    ) -> View {
        let (tx, rx) = channel();
        let (label, claude) = (t.label.clone(), claude.to_path_buf());
        std::thread::spawn(move || {
            let send = |m: Msg| {
                let quiet = matches!(m, Msg::Tick);
                let sent = tx.send(m).is_ok();
                if sent && !quiet {
                    if let Some(ctx) = ctx.lock().unwrap().as_ref() {
                        ctx.request_repaint();
                    }
                }
                sent
            };
            work(&claude, &t, &send);
        });
        View::new(at, &label, rx)
    }

    /// What the thread sent since the last frame
    fn poll(&mut self) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Entry(e) => steps::add(&mut self.steps, &e),
                Msg::Step(s) => self.steps.push(s),
                Msg::Say(s) => self.said = Some(s),
                Msg::Ended => self.ended = true,
                Msg::Tick => {}
            }
        }
    }

    /// The part's title: the state is said only while steps are followed
    fn title(&self) -> String {
        let state = match (&self.said, self.ended) {
            (Some(_), _) => "",
            (None, true) => " · ended",
            (None, false) => " · running",
        };
        format!("Session · {}{state}", self.label)
    }
}

/// The thread's life: find the transcript (an Antigravity session's live file), then follow it until the session is gone or the
/// card is closed
fn work(claude: &Path, t: &Target, send: &impl Fn(Msg) -> bool) {
    let numbered = t.pid.parse::<i32>().ok().filter(|p| *p > 0);
    let running = || numbered.is_some_and(alive);
    if t.agy {
        if t.live.as_os_str().is_empty() {
            send(Msg::Say(NO_LIVE.into()));
            return;
        }
        let idle = if numbered.is_some() { IDLE } else { 0.0 };
        let wait = &mut || {
            std::thread::sleep(Duration::from_millis(500));
            send(Msg::Tick)
        };
        let step = &mut |line: &[u8]| {
            let line = String::from_utf8_lossy(line);
            parse_step(&line).map_or(true, |(at, word, head)| {
                send(Msg::Step(Step {
                    at: at.into(),
                    word: word.into(),
                    head: head.into(),
                    whole: head.into(),
                    ..Step::default()
                }))
            })
        };
        if follow_lines(&t.live, running, step, wait, idle) {
            send(Msg::Ended);
        }
        return;
    }
    // the pid's record names the session now (a /clear or a resume changes its id); the id given is the fallback
    let find = || {
        let (sid, cwd) = record_of(claude, &t.pid)
            .ok()
            .or_else(|| (!t.sid.is_empty()).then(|| (t.sid.clone(), String::new())))?;
        logs_of(claude, &sid, &cwd).into_iter().next()
    };
    let mut path = find();
    while path.is_none() && running() {
        std::thread::sleep(Duration::from_secs(1));
        if !send(Msg::Tick) {
            return;
        }
        path = find();
    }
    let Some(path) = path else {
        send(Msg::Say(NONE.into()));
        return;
    };
    let idle = if numbered.is_some() { IDLE } else { 0.0 }; // no process to wait for: read once
    let wait = &mut || {
        std::thread::sleep(Duration::from_millis(500));
        send(Msg::Tick)
    };
    if follow(&path, running, &mut |e| send(Msg::Entry(e)), wait, idle) {
        send(Msg::Ended);
    }
}

/// What `path` holds from byte `seen` on
fn read_from(path: &Path, seen: u64) -> Vec<u8> {
    let mut got = Vec::new();
    if let Ok(mut file) = std::fs::File::open(path) {
        if file.seek(SeekFrom::Start(seen)).is_ok() {
            let _ = file.read_to_end(&mut got);
        }
    }
    got
}

/// Gives `got` each whole line of `path` that is an object, then each new one, until `alive()` is false and nothing came
/// for `idle` seconds (true) or `got` or `wait` says stop (false). `wait` is half a second. Bytes, not text: a line cut
/// mid-letter waits whole for its end
pub fn follow(
    path: &Path,
    alive: impl Fn() -> bool,
    got: &mut impl FnMut(Value) -> bool,
    wait: &mut impl FnMut() -> bool,
    idle: f64,
) -> bool {
    let mut line = |bytes: &[u8]| {
        serde_json::from_slice::<Value>(bytes)
            .ok()
            .filter(Value::is_object)
            .map_or(true, &mut *got)
    };
    follow_lines(path, alive, &mut line, wait, idle)
}

/// `follow` for any file of lines: gives `got` each whole line of `path` (its bytes, without the newline), then each new one
fn follow_lines(
    path: &Path,
    alive: impl Fn() -> bool,
    got: &mut impl FnMut(&[u8]) -> bool,
    wait: &mut impl FnMut() -> bool,
    idle: f64,
) -> bool {
    let (mut seen, mut rest, mut quiet) = (0u64, Vec::<u8>::new(), 0.0);
    loop {
        let more = read_from(path, seen);
        seen += more.len() as u64;
        rest.extend(more);
        let mut whole = 0;
        while let Some(end) = rest.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = rest.drain(..=end).collect();
            whole += 1;
            if !got(&line[..end]) {
                return false;
            }
        }
        quiet = if whole > 0 { 0.0 } else { quiet + 0.5 };
        if !alive() && quiet >= idle {
            return true;
        }
        if !wait() {
            return false;
        }
    }
}

/// A box `width` wide and one row high, its content at its left
fn column(ui: &mut Ui, width: f32, content: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(
        vec2(width, ROW_HIGH),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_min_size(vec2(width, ROW_HIGH));
            content(ui);
        },
    );
}

/// A line of a step: selectable, wrapped
fn line(ui: &mut Ui, words: &str, colour: egui::Color32, mono: bool) {
    let mut text = RichText::new(words).color(colour);
    if mono {
        text = text.monospace();
    }
    ui.add(Label::new(text).wrap().selectable(true));
}

impl View {
    /// The session's part, when it is the one opened under the card `at`
    pub fn under(ui: &mut Ui, b: &mut Board, at: &str) {
        let Some(view) = b.session.as_mut().filter(|v| v.at == at) else {
            return;
        };
        view.poll();
        let title = view.title();
        let top = ui.cursor().top();
        let window = ui.ctx().content_rect().height();
        let most = (window - ROOM).max(LEAST);
        let high = b.session_high.unwrap_or(SHARE * window).clamp(LEAST, most);
        let mut moved = 0.0;
        let mut steps = None;
        part(
            ui,
            b,
            false,
            Head::new(KEY, &title),
            |ui, b| {
                if Controls::quiet(ui, b, Icon::Close, "Close", "session", true, vec![]) {
                    b.session = None;
                }
            },
            |ui, b| {
                if let Some(view) = b.session.as_mut() {
                    let selected = b.selected.as_deref() == Some(KEY);
                    (moved, steps) = view.show(ui, high, selected);
                    if let Some(area) = steps {
                        if Wheel::select(ui, b, KEY, area) {
                            Wheel::keep(ui, area); // the steps took what they could; the board gets no rest
                        }
                    }
                }
            },
        );
        if moved != 0.0 {
            b.session_high = Some((high + moved).clamp(LEAST, most));
        }
        if let Some(view) = b.session.as_mut().filter(|v| v.fresh) {
            view.fresh = false;
            let shown = egui::Rect::from_min_max(
                egui::pos2(ui.max_rect().left(), top),
                egui::pos2(ui.max_rect().right(), ui.min_rect().bottom()),
            );
            ui.scroll_to_rect(shown, Some(Align::TOP)); // a press from the top finds it
        }
    }

    /// The steps in an area `high` tall, and the grip under it; how far the grip was dragged this frame
    fn show(&mut self, ui: &mut Ui, high: f32, selected: bool) -> (f32, Option<egui::Rect>) {
        if let Some(said) = &self.said {
            ui.label(RichText::new(said).color(TEXT3));
            return (0.0, None);
        }
        if self.steps.is_empty() {
            ui.label(RichText::new("No steps yet.").color(TEXT3));
        }
        let wheel = ScrollSource {
            mouse_wheel: selected,
            ..ScrollSource::default()
        }; // only a selected view takes the wheel
        let area = ScrollArea::vertical()
            .id_salt("session steps")
            .scroll_source(wheel)
            .max_height(high)
            .min_scrolled_height(high)
            .stick_to_bottom(true)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 0.0);
                let mut last = "";
                for (i, step) in self.steps.iter().enumerate() {
                    let open = self.open.contains(&i);
                    if row(ui, i, step, open, step.at != last) {
                        if !self.open.remove(&i) {
                            self.open.insert(i);
                        }
                    }
                    last = &step.at;
                    ui.add_space(4.0);
                }
            });
        (grip(ui), Some(area.inner_rect))
    }
}

/// The strip under the steps that drags their height, as the border between the top's columns does: a line, the accent
/// while the pointer is on it; how far it moved this frame
fn grip(ui: &mut Ui) -> f32 {
    let (strip, drag) = ui.allocate_exact_size(vec2(ui.available_width(), GRIP), Sense::drag());
    drag.widget_info(|| WidgetInfo::labeled(Role::Splitter, true, "Session height"));
    let active = drag.hovered() || drag.dragged();
    if active {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeRow);
    }
    let colour = if active { ACCENT } else { LINE };
    ui.painter()
        .hline(strip.x_range(), strip.center().y, Stroke::new(1.0, colour));
    drag.drag_delta().y
}

/// One step: the row, then what hangs under it; true when its chevron was pressed. `time` says the minute changed
fn row(ui: &mut Ui, i: usize, step: &Step, open: bool, time: bool) -> bool {
    let words = matches!(step.word.as_str(), "claude" | "think" | "prompt");
    let mono = !words;
    let more = step.whole != step.head || step.lines.len() > SHOWN;
    let mut pressed = false;
    ui.horizontal_top(|ui| {
        column(ui, TIME, |ui| {
            if time {
                ui.label(RichText::new(&step.at).color(TEXT3));
            }
        });
        column(ui, WORD, |ui| {
            ui.label(RichText::new(&step.word).color(if step.error { RED } else { TEXT3 }));
        });
        column(ui, MARK, |ui| {
            if more {
                pressed = chevron(
                    ui,
                    if open { 1.0 } else { 0.0 },
                    12.0,
                    &format!("step {}", i + 1),
                );
            }
        });
        let loud = matches!(step.word.as_str(), "claude" | "prompt"); // Claude's own words read first
        let head = RichText::new(&step.head).color(if loud { TEXT } else { TEXT2 });
        if words {
            ui.add(Label::new(head).wrap().selectable(true));
        } else {
            ui.add(Label::new(head).truncate().selectable(true))
                .on_hover_text(&step.head);
        }
    });
    let hang = TIME + WORD + MARK + 3.0 * ui.spacing().item_spacing.x;
    let below = |ui: &mut Ui| {
        if open && step.whole != step.head {
            line(ui, &step.whole, TEXT3, mono);
        }
        let shown = if open {
            step.lines.len()
        } else {
            step.lines.len().min(SHOWN)
        };
        for (tone, words) in &step.lines[..shown] {
            let colour = match (step.error, tone) {
                (true, _) | (_, Tone::Minus) => RED,
                (_, Tone::Plus) => GREEN,
                (_, Tone::Plain) => TEXT3,
            };
            line(ui, words, colour, mono);
        }
    };
    if (open && step.whole != step.head) || !step.lines.is_empty() {
        ui.horizontal_top(|ui| {
            ui.add_space(hang);
            ui.vertical(below);
        });
    }
    pressed
}
