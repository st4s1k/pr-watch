use std::cell::RefCell;
use std::fmt::Debug;
use std::fmt::Write as _;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use flate2::write::GzEncoder;
use flate2::Compression;
use tracing::field::{Field, Visit};
use tracing::{Event, Metadata, Subscriber};
use tracing_subscriber::filter::filter_fn;
use tracing_subscriber::layer::{Context, SubscriberExt};
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::Layer;
use tracing_subscriber::Registry;

use prw_types::clock;
use prw_types::statedir::StateDir;

use crate::spanday::SpanDay;
use crate::spans::Spans;

pub const ACTIONS: &str = "actions";
pub const DASHBOARD: &str = "dashboard";
pub const EVENTS: &str = "events";
pub const STATE_MACHINE: &str = "state-machine";
pub const SETTINGS: &str = "settings";
pub const SPANS: &str = "spans";
const LONGEST: usize = 1000;

static ACTIVE_DIR: Mutex<Option<StateDir>> = Mutex::new(None);
static SAVE_FAIL: OnceLock<SaveFailHook> = OnceLock::new();

pub type SaveFailHook = fn(&StateDir, &str, &str);

pub fn save_failed_to(hook: SaveFailHook) {
    let _ = SAVE_FAIL.set(hook);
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
            let _ = write!(self.0, " {}={value:?}", field.name());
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
        *ACTIVE_DIR
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(self.state.clone());
        let _ = tracing::subscriber::set_global_default(self.subscriber());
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
    let open = || OpenOptions::new().create(true).append(true).open(path);
    let mut opened = open();
    if let (Err(err), Some(folder)) = (&opened, path.parent()) {
        if err.kind() == io::ErrorKind::NotFound {
            #[cfg(test)]
            FOLDER_MAKES.set(FOLDER_MAKES.get() + 1);
            let _ = fs::create_dir_all(folder);
            opened = open();
        }
    }
    if let Ok(mut file) = opened {
        let _ = file.write_all(line.as_bytes());
    }
}

#[derive(Debug, Default, PartialEq)]
pub struct Rotated {
    pub archived: usize,
    pub deleted: usize,
    pub spans: Option<SpanDay>,
}

pub fn expired(day: &str, now: i64, keep_days: u32) -> bool {
    clock::parse(day).is_some_and(|then| now - then > i64::from(keep_days) * clock::DAY)
}

impl Logs<'_> {
    pub fn rotate(&self, keep_days: u32, now: i64) -> io::Result<Rotated> {
        let mut done = Rotated::default();
        let today = clock::day(now);
        let logs = self.state.logs();
        let archive = self.state.archive();
        for entry in fs::read_dir(&logs).into_iter().flatten().flatten() {
            let path = entry.path();
            let Some(name) = path
                .file_name()
                .and_then(|n| n.to_str())
                .and_then(|n| n.strip_suffix(".log"))
            else {
                continue;
            };
            let Some(day) = first_day(&path)?.filter(|day| *day < today) else {
                continue;
            };
            fs::create_dir_all(&archive)?;
            if name == SPANS {
                let bytes = fs::read(&path)?;
                done.spans = Some(SpanDay::read(&day, &String::from_utf8_lossy(&bytes)));
            }
            let part = archive.join(format!("{name}-{day}.part"));
            fs::rename(&path, &part)?;
            append_gzip(&part, &archive.join(format!("{name}-{day}.log.gz")))?;
            fs::remove_file(&part)?;
            done.archived += 1;
        }
        for entry in fs::read_dir(&archive).into_iter().flatten().flatten() {
            let file = entry.file_name().to_string_lossy().into_owned();
            let day = file
                .strip_suffix(".log.gz")
                .and_then(|stem| stem.get(stem.len().saturating_sub(10)..));
            if day.is_some_and(|day| expired(day, now, keep_days)) {
                fs::remove_file(entry.path())?;
                done.deleted += 1;
            }
        }
        Ok(done)
    }
}

fn first_day(path: &Path) -> io::Result<Option<String>> {
    let file = File::open(path)?;
    let meta = file.metadata()?;
    if meta.len() == 0 {
        return Ok(None);
    }
    let mut lines = BufReader::new(file);
    let mut line = Vec::new();
    while lines.read_until(b'\n', &mut line)? > 0 {
        if let Some(day) = day_at_start(&line) {
            return Ok(Some(day));
        }
        line.clear();
    }
    Ok(Some(clock::day(clock::secs(meta.modified()?))))
}

fn day_at_start(line: &[u8]) -> Option<String> {
    let start = std::str::from_utf8(line.get(..10)?).ok()?;
    clock::parse(start).map(clock::day)
}

fn append_gzip(from: &Path, to: &Path) -> io::Result<()> {
    let mut encoder = GzEncoder::new(
        OpenOptions::new().create(true).append(true).open(to)?,
        Compression::default(),
    );
    io::copy(&mut File::open(from)?, &mut encoder)?;
    encoder.finish()?.sync_all()
}

#[cfg(test)]
#[path = "tests/log.rs"]
mod tests;

#[cfg(test)]
#[path = "tests/orlog.rs"]
mod orlog_tests;
