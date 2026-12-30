use std::cell::RefCell;
use std::fmt::Debug;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use tracing::field::{Field, Visit};
use tracing::{Event, Metadata, Subscriber};
use tracing_subscriber::filter::filter_fn;
use tracing_subscriber::layer::{Context, SubscriberExt};
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::Layer;
use tracing_subscriber::Registry;

use prw_types::clock;
use prw_types::statedir::StateDir;

use crate::spans::Spans;

pub const ACTIONS: &str = "actions";
pub const DASHBOARD: &str = "dashboard";
pub const EVENTS: &str = "events";
pub const STATE_MACHINE: &str = "state-machine";
pub const SETTINGS: &str = "settings";
pub const SPANS: &str = "spans";
const LONGEST: usize = 1000;

static ACTIVE_DIR: Mutex<Option<StateDir>> = Mutex::new(None);
static SILENCED: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
static SAVE_FAIL: OnceLock<SaveFailHook> = OnceLock::new();

pub type SaveFailHook = fn(&StateDir, &str, &str);

pub fn save_failed_to(hook: SaveFailHook) {
    if SAVE_FAIL.set(hook).is_err() {
        tracing::debug!("save fail hook already set");
    }
}

pub trait OrLog {
    #[track_caller]
    fn or_log(self, what: &str);
}

impl<T, E: std::fmt::Display> OrLog for Result<T, E> {
    #[track_caller]
    fn or_log(self, what: &str) {
        if let Err(why) = self {
            let at = std::panic::Location::caller();
            let place = format!("{}:{}", at.file(), at.line());
            action(&format!("save failed ({what}) at {place}: {why}"));
            if let (Some(dir), Some(hook)) = (active_dir(), SAVE_FAIL.get()) {
                hook(&dir, what, &format!("{why} ({place})"));
            }
        }
    }
}

pub(crate) fn active_dir() -> Option<StateDir> {
    ACTIVE_DIR
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

fn is_silenced(path: &Path) -> bool {
    SILENCED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .any(|dir| path.starts_with(dir))
}

struct Lines {
    state_dir: StateDir,
}

#[derive(Default)]
struct Line(String);

impl Visit for Line {
    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        if field.name() == "message" {
            self.0.insert_str(0, &format!("{value:?}"));
        } else {
            let entry = format!(" {}={value:?}", field.name());
            self.0.push_str(&entry);
        }
    }
}

impl Lines {
    fn ours(meta: &Metadata<'_>) -> bool {
        let target = meta.target();
        target.starts_with("prw_") || target == EVENTS || target == STATE_MACHINE
    }
}

impl<S: Subscriber + for<'a> LookupSpan<'a>> Layer<S> for Lines {
    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        let mut line = Line::default();
        event.record(&mut line);
        let target = event.metadata().target();
        let name = [STATE_MACHINE, EVENTS]
            .into_iter()
            .find(|name| *name == target)
            .unwrap_or(ACTIONS);
        let dir = active_dir().unwrap_or_else(|| self.state_dir.clone());
        if is_silenced(&dir) {
            return;
        }
        Logs::new(&dir).line(name, &line.0);
    }
}

pub struct Logs<'a> {
    state: &'a StateDir,
}

impl<'a> Logs<'a> {
    pub fn new(state: &'a StateDir) -> Self {
        Self { state }
    }

    pub fn init(&self) {
        SILENCED
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .retain(|dir| dir.as_path() != &**self.state);
        *ACTIVE_DIR
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(self.state.clone());
        if tracing::subscriber::set_global_default(self.subscriber()).is_err() {
            tracing::debug!("global tracing subscriber already set");
        }
    }

    pub fn silence(&self) {
        let mut active = ACTIVE_DIR
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if active.as_ref().is_some_and(|dir| **dir == **self.state) {
            *active = None;
        }
        drop(active);
        let mut silenced = SILENCED
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let path = self.state.to_path_buf();
        if !silenced.iter().any(|kept| kept == &path) {
            silenced.push(path);
        }
    }

    fn subscriber(&self) -> impl Subscriber + Send + Sync {
        tracing_subscriber::registry()
            .with(self.layer())
            .with(Spans::active(self.state).layer())
    }

    fn layer(&self) -> impl Layer<Registry> {
        Lines {
            state_dir: self.state.clone(),
        }
        .with_filter(filter_fn(Lines::ours))
    }
}

thread_local! {
    static CAPTURE: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
}

pub fn captured<T>(work: impl FnOnce() -> T) -> (T, Vec<String>) {
    CAPTURE.with(|held| *held.borrow_mut() = Some(Vec::new()));
    let done = work();
    let lines = CAPTURE
        .with(|held| held.borrow_mut().take())
        .unwrap_or_default();
    (done, lines)
}

pub fn action(line: &str) {
    CAPTURE.with(|held| {
        if let Some(lines) = held.borrow_mut().as_mut() {
            lines.push(line.to_string());
        }
    });
    tracing::info!("{line}");
}

pub fn part_ran<E: std::fmt::Display>(step: &str, part: &str, done: Result<(), E>) {
    if let Err(why) = done {
        action(&format!("{step}: {part}: {why}"));
    }
}

pub fn event(line: &str) {
    tracing::info!(target: "events", "{line}");
}

impl Logs<'_> {
    pub fn line(&self, name: &str, text: &str) {
        let safe = crate::redact::Redact(text).text();
        let one_line: String = safe
            .chars()
            .map(|c| if c == '\n' || c == '\r' { ' ' } else { c })
            .take(LONGEST)
            .collect();
        let line = format!("{} {one_line}\n", clock::stamp(clock::now()));
        append(&self.state.log(name), &line);
    }
}

#[cfg(test)]
thread_local! {
    static FOLDER_MAKES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(crate) fn reset_folder_makes() {
    FOLDER_MAKES.set(0);
}

#[cfg(test)]
pub(crate) fn folder_makes() -> usize {
    FOLDER_MAKES.get()
}

pub(crate) fn append(path: &Path, line: &str) {
    if is_silenced(path) {
        return;
    }
    let open = || OpenOptions::new().create(true).append(true).open(path);
    let mut opened = open();
    if let (Err(err), Some(folder)) = (&opened, path.parent()) {
        if err.kind() == io::ErrorKind::NotFound {
            #[cfg(test)]
            FOLDER_MAKES.set(FOLDER_MAKES.get() + 1);
            if fs::create_dir_all(folder).is_ok() {
                opened = open();
            }
        }
    }
    if let Ok(mut file) = opened {
        if let Err(why) = file.write_all(line.as_bytes()) {
            eprintln!("pr-watch log write failed ({}): {why}", path.display());
        }
    }
}

#[cfg(test)]
#[path = "tests/log.rs"]
mod tests;

#[cfg(test)]
#[path = "tests/orlog.rs"]
mod orlog_tests;
