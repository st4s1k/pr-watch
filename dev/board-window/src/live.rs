use crate::cmds::devhome::DevHome;
use crate::error::Error;
use crate::filechange::FileChange;
use crate::reader::{Kept, Moment, MomentEnv};
use crate::snapshot::Snapshot;
use eframe::egui::Context;
use notify::{Config, PollWatcher, RecursiveMode, Watcher};
use prw_types::seen::{Passed, Seen};
use serde_json::json;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, RecvTimeoutError, SyncSender};
use std::sync::{Arc, Condvar, Mutex, Weak};
use std::time::{Duration, Instant};

pub const MIN_GAP: Duration = Duration::from_millis(250);
const QUIET: Duration = Duration::from_millis(60);
const EVERY: Duration = Duration::from_secs(30);
const SEEN_FOR: Duration = Duration::from_secs(2);
const POLL_EVERY: Duration = Duration::from_millis(50);
const WATCHED: [&str; 4] = ["state", "queue", "sessions", "topics"];

#[derive(Clone, Copy)]
pub struct Pace {
    pub net: Duration,
    pub seen_for: Duration,
}

impl Pace {
    pub const LIVE: Pace = Pace {
        net: EVERY,
        seen_for: SEEN_FOR,
    };
    pub const ALWAYS_SEEN: Pace = Pace {
        net: EVERY,
        seen_for: Duration::MAX,
    };
}

pub type Reading = Result<Arc<Snapshot>, Error>;

fn same(a: &Reading, b: &Reading) -> bool {
    match (a, b) {
        (Ok(x), Ok(y)) => x.same(y),
        (Err(x), Err(y)) => x.to_string() == y.to_string(),
        _ => false,
    }
}

struct Inner<T> {
    value: Option<T>,
    closed: bool,
}

struct Slot<T> {
    inner: Mutex<Inner<T>>,
    ready: Condvar,
}

pub struct Latest<T> {
    slot: Arc<Slot<T>>,
}

pub struct LatestSender<T> {
    slot: Weak<Slot<T>>,
}

pub fn latest<T>() -> (LatestSender<T>, Latest<T>) {
    let slot = Arc::new(Slot {
        inner: Mutex::new(Inner {
            value: None,
            closed: false,
        }),
        ready: Condvar::new(),
    });
    let tx = LatestSender {
        slot: Arc::downgrade(&slot),
    };
    (tx, Latest { slot })
}

impl<T> LatestSender<T> {
    pub fn put(&self, value: T) -> Result<(), T> {
        let Some(slot) = self.slot.upgrade() else {
            return Err(value);
        };
        let replaced = {
            let mut inner = slot
                .inner
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let old = inner.value.replace(value);
            slot.ready.notify_one();
            old
        };
        drop(replaced);
        Ok(())
    }

    fn open(&self) -> Weak<Slot<T>> {
        Weak::clone(&self.slot)
    }
}

impl<T> Drop for LatestSender<T> {
    fn drop(&mut self) {
        if let Some(slot) = self.slot.upgrade() {
            let mut inner = slot
                .inner
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            inner.closed = true;
            slot.ready.notify_all();
        }
    }
}

impl<T> Latest<T> {
    pub fn try_take(&self) -> Option<T> {
        self.slot
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .value
            .take()
    }

    pub fn recv_timeout(&self, timeout: Duration) -> Result<T, RecvTimeoutError> {
        let deadline = Instant::now() + timeout;
        let mut inner = self
            .slot
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        loop {
            if let Some(value) = inner.value.take() {
                return Ok(value);
            }
            if inner.closed {
                return Err(RecvTimeoutError::Disconnected);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(RecvTimeoutError::Timeout);
            }
            let (guard, wait) = self
                .slot
                .ready
                .wait_timeout(inner, left)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            inner = guard;
            if wait.timed_out() && inner.value.is_none() {
                return Err(if inner.closed {
                    RecvTimeoutError::Disconnected
                } else {
                    RecvTimeoutError::Timeout
                });
            }
        }
    }
}

pub struct Live {
    pub rx: Latest<Reading>,
    pub wake: SyncSender<()>,
    pub news: SyncSender<()>,
    pub slow: Option<crate::slow::Slow>,
    pub took: Arc<AtomicU64>,
    pub frames: Arc<Seen>,
}

impl Live {
    pub fn unread(ctx: Context, passed: Passed) -> (Live, Eyes, Receiver<()>) {
        let (wake, woken) = sync_channel::<()>(1);
        let seen_wake = wake.clone();
        let frames = Arc::new(Seen::new(
            SEEN_FOR,
            passed,
            Box::new(move || {
                let _ = seen_wake.try_send(());
            }),
        ));
        let eyes = Eyes {
            wake: wake.clone(),
            frames: Arc::clone(&frames),
            ctx: Some(ctx),
        };
        let (_, rx) = latest::<Reading>();
        let live = Live {
            rx,
            news: wake.clone(),
            wake,
            slow: None,
            took: Arc::new(AtomicU64::new(0)),
            frames,
        };
        (live, eyes, woken)
    }
}

pub fn its_own(path: &Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let own = name.starts_with(".progress")
        || name.starts_with(".board-")
        || path.extension().is_some_and(|e| e == "tmp" || e == "lints");
    own || matches!(
        name,
        "prw-dev.front"
            | "prw-dev.lock"
            | "prw-dev-tray.lock"
            | "prw-dev.ask"
            | "live.log"
            | "trace.log"
    ) || path.extension().is_some_and(|e| e == "live")
        || name.starts_with("suite-")
}

pub fn quiet(path: &Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    path.extension().is_some_and(|e| e == "lock")
        || name.starts_with(".mac-")
        || matches!(
            name,
            ".watchdog-up"
                | ".watchdog-pids"
                | ".watchdog-held"
                | ".gate-ask"
                | "health.json"
                | "health-logins.json"
                | "standing-health.json"
        )
        || path.components().any(|c| {
            c.as_os_str()
                .to_str()
                .is_some_and(|s| s.ends_with(".lock.d"))
        })
}

pub fn wakes(paths: &[PathBuf]) -> bool {
    !paths.iter().all(|p| its_own(p) || quiet(p))
}

pub fn read(tools: &Path, kept: &mut Kept) -> Reading {
    read_from(tools, kept, &MomentEnv::from_process())
}

pub fn read_from(tools: &Path, kept: &mut Kept, env: &MomentEnv) -> Reading {
    guarded(|| {
        let mut read = json!({});
        Moment::now_from(tools, Some(&mut *kept), env).overlay(kept, &mut read);
        let topics = crate::topics::open(tools);
        let digs = crate::loops::digs::Real::at(tools).in_order();
        let settle_flag = crate::settle::flag_modified(tools);
        let mut snap = Snapshot::from_read(&read, topics, digs, settle_flag);
        snap.load_limit = load_limit();
        snap.away = crate::away::Away::here().is_away();
        crate::chart::Chart::fill_snapshot(&mut snap, &jiff::tz::TimeZone::system());
        Arc::new(snap)
    })
}

pub fn load_limit() -> Option<f32> {
    let path = std::env::var_os("PR_WATCH_CONFIG")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".pr-watch/config.json"))
        })?;
    let text = std::fs::read_to_string(path).ok()?;
    let config: serde_json::Value = serde_json::from_str(&text).ok()?;
    let raw = config
        .pointer("/testfix/load")
        .or_else(|| config.get("testfix.load"))
        .and_then(serde_json::Value::as_f64)?;
    let limit = num_traits::ToPrimitive::to_f32(&raw)?;
    (limit > 0.0).then_some(limit)
}

pub fn guarded(read: impl FnOnce() -> Arc<Snapshot>) -> Reading {
    catch_unwind(AssertUnwindSafe(read)).map_err(|e| {
        let why = e
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| e.downcast_ref::<&str>().map(|s| (*s).to_string()))
            .unwrap_or_default();
        Error::Failed(format!("the read broke: {why}"))
    })
}

fn watch_all<W: Watcher + Send + 'static>(mut watcher: W, tools: &Path) -> Box<dyn Watcher + Send> {
    let mut paths = watcher.paths_mut();
    for folder in WATCHED {
        let dir = DevHome::of(tools).join(folder);
        if dir.exists() {
            let _ = paths.add(&dir, RecursiveMode::Recursive);
        }
    }
    let _ = paths.commit();
    Box::new(watcher)
}

#[derive(Clone)]
pub struct Eyes {
    wake: SyncSender<()>,
    frames: Arc<Seen>,
    ctx: Option<Context>,
}

impl Eyes {
    pub fn news(&self) {
        if self.frames.is_seen() {
            let _ = self.wake.try_send(());
        } else if let Some(ctx) = &self.ctx {
            ctx.request_repaint();
        }
    }
}

fn watching(tools: &Path, poll: bool, eyes: Eyes) -> Option<Box<dyn Watcher + Send>> {
    let on_event = move |event: notify::Result<notify::Event>| {
        if FileChange::of(&event).is_some_and(|e| wakes(&e.paths)) {
            eyes.news();
        }
    };
    if poll {
        let cfg = Config::default()
            .with_poll_interval(POLL_EVERY)
            .with_compare_contents(true);
        PollWatcher::new(on_event, cfg)
            .ok()
            .map(|w| watch_all(w, tools))
    } else {
        notify::recommended_watcher(on_event)
            .ok()
            .map(|w| watch_all(w, tools))
    }
}

pub fn start(tools: &Path, ctx: Option<Context>) -> Live {
    crate::quota_beat::QuotaBeat::start(tools);
    run(tools, ctx, false, Pace::LIVE, since_now(), read)
}

pub fn start_with(
    tools: &Path,
    ctx: Option<Context>,
    read: impl Fn(&Path, &mut Kept) -> Reading + Send + 'static,
) -> Live {
    run(tools, ctx, true, Pace::ALWAYS_SEEN, since_now(), read)
}

pub fn start_paced(
    tools: &Path,
    ctx: Option<Context>,
    pace: Pace,
    passed: Passed,
    read: impl Fn(&Path, &mut Kept) -> Reading + Send + 'static,
) -> Live {
    run(tools, ctx, true, pace, passed, read)
}

fn since_now() -> Passed {
    let base = Instant::now();
    Box::new(move || base.elapsed())
}

fn run(
    tools: &Path,
    ctx: Option<Context>,
    poll: bool,
    pace: Pace,
    passed: Passed,
    read: impl Fn(&Path, &mut Kept) -> Reading + Send + 'static,
) -> Live {
    let (wake, woken) = sync_channel::<()>(1);
    let keep = wake.clone();
    let (send, rx) = latest::<Reading>();
    let seen_wake = wake.clone();
    let frames = Arc::new(Seen::new(
        pace.seen_for,
        passed,
        Box::new(move || {
            let _ = seen_wake.try_send(());
        }),
    ));
    let eyes = Eyes {
        wake: wake.clone(),
        frames: Arc::clone(&frames),
        ctx: ctx.clone(),
    };
    let (news, heard) = sync_channel::<()>(1);
    let (told, open) = (eyes.clone(), send.open());
    std::thread::spawn(move || {
        while heard.recv().is_ok() && open.strong_count() > 0 {
            told.news();
        }
    });
    let mut _watcher = watching(tools, poll, eyes.clone());
    let tools = tools.to_path_buf();
    let took = Arc::new(AtomicU64::new(0));
    let timed = Arc::clone(&took);
    std::thread::spawn(move || {
        let mut last: Option<Instant> = None;
        let mut gap = MIN_GAP;
        let mut shown: Option<Reading> = None;
        let mut kept = Kept::default();
        let mut home = DevHome::of(&tools);
        loop {
            if last.is_some() {
                match woken.recv_timeout(pace.net) {
                    Ok(()) => {
                        while woken.recv_timeout(QUIET).is_ok() {}
                        if let Some(at) = last {
                            std::thread::sleep(gap.saturating_sub(at.elapsed()));
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
            if DevHome::of(&tools) != home {
                home = DevHome::of(&tools);
                _watcher = watching(&tools, poll, eyes.clone());
            }
            let began = Instant::now();
            let reading = read(&tools, &mut kept);
            last = Some(Instant::now());
            let spent = began.elapsed();
            gap = MIN_GAP.max(spent * 2);
            let ms = u64::try_from(spent.as_micros().div_ceil(1000)).unwrap_or(u64::MAX);
            timed.store(ms, Ordering::Relaxed);
            if shown.as_ref().is_some_and(|last| same(last, &reading)) {
                continue;
            }
            shown = Some(match &reading {
                Ok(read) => Ok(Arc::clone(read)),
                Err(why) => Err(why.again()),
            });
            if send.put(reading).is_err() {
                return;
            }
            if let Some(ctx) = &ctx {
                ctx.request_repaint();
            }
        }
    });
    Live {
        rx,
        news,
        wake: keep,
        slow: None,
        took,
        frames,
    }
}
