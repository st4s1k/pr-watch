//! Logs: one line per event, `<YYYY-MM-DDTHH:MM:SSZ> <one line, at most 1000 characters>`, through tracing. An
//! event's target names its log (`state-machine`, `events`); any other goes to `actions`. The file is opened for each line, in
//! append mode: it follows the daily step's rename on all three systems, and one line is one write, so the lines of
//! many processes never mix. Logs hold only today: `Logs::rotate` moves each log of an earlier day to
//! `archive/<name>-YYYY-MM-DD.log.gz` and deletes the days past "Keep logs for N days".
use std::cell::RefCell;
use std::fmt::Debug;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

use flate2::write::GzEncoder;
use flate2::Compression;
use tracing::field::{Field, Visit};
use tracing::{Event, Subscriber};
use tracing_subscriber::layer::{Context, SubscriberExt};
use tracing_subscriber::Layer;

use crate::clock;
use crate::statedir::StateDir;

pub const ACTIONS: &str = "actions";
pub const EVENTS: &str = "events";
pub const STATE_MACHINE: &str = "state-machine";
pub const SETTINGS: &str = "settings";
const LONGEST: usize = 1000;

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
            self.0.push_str(&format!(" {}={value:?}", field.name()));
        }
    }
}

impl<S: Subscriber> Layer<S> for Lines {
    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        let mut line = Line::default();
        event.record(&mut line);
        let target = event.metadata().target();
        let name = [STATE_MACHINE, EVENTS]
            .into_iter()
            .find(|name| *name == target)
            .unwrap_or(ACTIONS);
        Logs::new(&self.state_dir).line(name, &line.0);
    }
}

/// The logs of one state folder.
pub struct Logs<'a> {
    state: &'a StateDir,
}

impl<'a> Logs<'a> {
    pub fn new(state: &'a StateDir) -> Self {
        Self { state }
    }

    /// Send tracing's events to the logs in this state folder. Once per process; a second call changes nothing.
    pub fn init(&self) {
        let subscriber = tracing_subscriber::registry().with(Lines {
            state_dir: self.state.clone(),
        });
        let _ = tracing::subscriber::set_global_default(subscriber);
    }
}

thread_local! {
    static CAPTURE: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
}

/// Run `work` and also give back the actions-log lines it wrote on this thread (the check's steps tell what each
/// switch did from them).
pub fn captured<T>(work: impl FnOnce() -> T) -> (T, Vec<String>) {
    CAPTURE.with(|held| *held.borrow_mut() = Some(Vec::new()));
    let done = work();
    let lines = CAPTURE
        .with(|held| held.borrow_mut().take())
        .unwrap_or_default();
    (done, lines)
}

/// One line in the actions log.
pub fn action(line: &str) {
    CAPTURE.with(|held| {
        if let Some(lines) = held.borrow_mut().as_mut() {
            lines.push(line.to_string());
        }
    });
    tracing::info!("{line}");
}

/// One line in the events log: what changed on a PR since the last check.
pub fn event(line: &str) {
    tracing::info!(target: "events", "{line}");
}

impl Logs<'_> {
    /// One line at the end of log `name` (a feature's own log, as Settings keeps its changes). A log that cannot be
    /// written never stops the work.
    pub fn line(&self, name: &str, text: &str) {
        let one_line: String = text
            .chars()
            .map(|c| if c == '\n' || c == '\r' { ' ' } else { c })
            .take(LONGEST)
            .collect();
        let line = format!("{} {one_line}\n", clock::stamp(clock::now()));
        let path = self.state.log(name);
        if let Some(folder) = path.parent() {
            let _ = fs::create_dir_all(folder);
        }
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
            let _ = file.write_all(line.as_bytes());
        }
    }
}

/// What a rotation did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Rotated {
    pub archived: usize,
    pub deleted: usize,
}

/// True when `day` (`YYYY-MM-DD`) is more than `keep_days` before `now`.
pub fn expired(day: &str, now: i64, keep_days: u32) -> bool {
    clock::parse(day).is_some_and(|then| now - then > i64::from(keep_days) * clock::DAY)
}

impl Logs<'_> {
    /// The daily step for the logs: each log of an earlier day goes to the archive, and the archives past `keep_days` go.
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
            let Some(day) = first_day(&path).filter(|day| *day < today) else {
                continue;
            };
            fs::create_dir_all(&archive)?;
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

/// The day (`YYYY-MM-DD`) a log's first line is stamped with.
fn first_day(path: &Path) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    let day = text.get(..10)?;
    clock::parse(day).map(|_| day.to_string())
}

/// `from`'s bytes as one more gzip member at the end of `to` (concatenated members are one valid gzip file).
fn append_gzip(from: &Path, to: &Path) -> io::Result<()> {
    let mut encoder = GzEncoder::new(
        OpenOptions::new().create(true).append(true).open(to)?,
        Compression::default(),
    );
    io::copy(&mut File::open(from)?, &mut encoder)?;
    encoder.finish()?.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_is_expired_past_the_keep_days() {
        let now = clock::parse("2026-11-09").unwrap();
        assert!(!expired("2026-11-02", now, 7), "7 days old is kept");
        assert!(expired("2026-11-01", now, 7), "8 days old goes");
        assert!(!expired("not a day", now, 7));
    }
}
