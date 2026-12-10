use crate::cmds::devhome::DevHome;
use crate::error::Error;
use crate::reader::{Kept, Moment};
use eframe::egui::Context;
use notify::{Config, PollWatcher, RecursiveMode, Watcher};
use serde_json::{json, Value};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const MIN_GAP: Duration = Duration::from_millis(250);
const QUIET: Duration = Duration::from_millis(60);
const EVERY: Duration = Duration::from_secs(30);
const POLL_EVERY: Duration = Duration::from_millis(50);
const WATCHED: [&str; 4] = ["state", "queue", "sessions", "topics"];

pub type Reading = Result<Value, Error>;

fn same(a: &Reading, b: &Reading) -> bool {
    match (a, b) {
        (Ok(x), Ok(y)) => x == y,
        (Err(x), Err(y)) => x.to_string() == y.to_string(),
        _ => false,
    }
}

pub struct Live {
    pub rx: Receiver<Reading>,
    pub wake: Sender<()>,
    pub slow: Option<crate::slow::Slow>,
    pub took: Arc<AtomicU64>,
}

pub fn its_own(path: &Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let own = name.starts_with(".progress")
        || name.starts_with(".board-")
        || path.extension().is_some_and(|e| e == "tmp");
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

pub fn read(tools: &Path, kept: &mut Kept) -> Reading {
    guarded(|| {
        let mut read = json!({});
        Moment::now(tools).overlay(kept, &mut read);
        crate::chart::Chart::fill(&mut read);
        if let Ok(v) = serde_json::to_value(crate::topics::open(tools)) {
            read["topics"] = v;
        }
        if let Ok(v) = serde_json::to_value(crate::loops::digs::Real::at(tools).in_order()) {
            read["digs"] = v;
        }
        read
    })
}

pub fn guarded(read: impl FnOnce() -> Value) -> Reading {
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

fn watching(tools: &Path, poll: bool, wake: Sender<()>) -> Option<Box<dyn Watcher + Send>> {
    let on_event = move |event: notify::Result<notify::Event>| {
        if event.is_ok_and(|e| !e.paths.iter().all(|p| its_own(p))) {
            let _ = wake.send(());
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
    run(tools, ctx, false, read)
}

pub fn start_with(
    tools: &Path,
    ctx: Option<Context>,
    read: impl Fn(&Path, &mut Kept) -> Reading + Send + 'static,
) -> Live {
    run(tools, ctx, true, read)
}

fn run(
    tools: &Path,
    ctx: Option<Context>,
    poll: bool,
    read: impl Fn(&Path, &mut Kept) -> Reading + Send + 'static,
) -> Live {
    let (wake, woken) = channel::<()>();
    let keep = wake.clone();
    let (send, rx) = channel::<Reading>();
    let mut _watcher = watching(tools, poll, wake.clone());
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
                match woken.recv_timeout(EVERY) {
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
                _watcher = watching(&tools, poll, wake.clone());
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
                Ok(read) => Ok(read.clone()),
                Err(why) => Err(why.again()),
            });
            if send.send(reading).is_err() {
                return;
            }
            if let Some(ctx) = &ctx {
                ctx.request_repaint();
            }
        }
    });
    Live {
        rx,
        wake: keep,
        slow: None,
        took,
    }
}
