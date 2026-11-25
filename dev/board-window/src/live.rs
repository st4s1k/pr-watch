// The board's read, kept up to date: the window makes it itself, on a thread, from the files (reader/); no node and no command
// (the read in Rust, part 15). It takes the usage that slow.rs leaves and runs neither git fetch nor usage call. A watcher on
// the folders the read comes from (state/, queue/, sessions/) says "changed"; a change is read once it has been
// quiet for a moment, and never twice within MIN_GAP, nor within twice the time a read took (a changed file shows in 0.5 s).
// Every 30 s it reads anyway, for the clock's words. A read that breaks is told as a failure; the board keeps the last good one.
use crate::cmds::devhome::DevHome;
use crate::error::Error;
use crate::reader::{Kept, Moment};
use eframe::egui::Context;
use notify::{Config, PollWatcher, RecursiveMode, Watcher};
use serde_json::{json, Value};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

/// Two reads are at least this far apart
pub const MIN_GAP: Duration = Duration::from_millis(250);
/// A burst of changes (a runner writes several files) is read once, after it has been quiet this long
const QUIET: Duration = Duration::from_millis(60);
/// Read even when nothing changed, for the clock's words
const EVERY: Duration = Duration::from_secs(30);
const POLL_EVERY: Duration = Duration::from_millis(50);
/// The folders the read comes from, in the tools folder
const WATCHED: [&str; 3] = ["state", "queue", "sessions"];

/// One read: the board's data, or why it failed
pub type Reading = Result<Value, Error>;

/// Two readings say the same: the same data, or a failure in the same words
fn same(a: &Reading, b: &Reading) -> bool {
    match (a, b) {
        (Ok(x), Ok(y)) => x == y,
        (Err(x), Err(y)) => x.to_string() == y.to_string(),
        _ => false,
    }
}

/// A running reader: its readings arrive on `rx`; it stops when this is dropped
pub struct Live {
    pub rx: Receiver<Reading>,
    pub wake: Sender<()>, // asks for a read; the slow calls (slow.rs) ask with it
    pub slow: Option<crate::slow::Slow>, // the slow calls, once main starts them
}

/// A file whose change brings no read: the ones the read itself writes (its caches, the window's own kept files ".board-…" and
/// the temp files it moves into place), and the ones a running session writes at every step (live.log, <answer>.live, the
/// tests job's suite-<sha7>.log): a build or a suite would otherwise keep the window reading all the while; the 30 s read
/// shows their news
pub fn its_own(path: &Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let own =
        name.starts_with(".progress") || name.starts_with(".board-") || name.ends_with(".tmp");
    own || matches!(
        name,
        "prw-dev.front" | "prw-dev.lock" | "prw-dev-tray.lock" | "prw-dev.ask" | "live.log"
    ) || name.ends_with(".live")
        || name.starts_with("suite-")
}

/// One read now: the board's data made from the files, here
pub fn read(tools: &Path, kept: &mut Kept) -> Reading {
    guarded(|| {
        let mut read = json!({});
        Moment::now(tools).overlay(kept, &mut read);
        read
    })
}

/// A read that panics is a failed read, said as one, not a thread that stops and a window that never changes again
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

/// A watcher on the folders now, which calls `wake` on a change of one of them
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

/// Starts reading: once now, then at each change and every 30 s. `ctx` is asked to draw again after each reading
pub fn start(tools: &Path, ctx: Option<Context>) -> Live {
    run(tools, ctx, false, read)
}

/// The same with the read given: a test's counts its runs or fails on demand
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
    let mut _watcher = watching(tools, poll, wake.clone()); // the thread keeps it, and makes it again once the files moved
    let tools = tools.to_path_buf();
    std::thread::spawn(move || {
        let mut last: Option<Instant> = None;
        let mut gap = MIN_GAP; // never less than twice what a read took: the window does not read all the time
        let mut shown: Option<Reading> = None;
        let mut kept = Kept::default();
        let mut home = DevHome::of(&tools);
        loop {
            if last.is_some() {
                match woken.recv_timeout(EVERY) {
                    Ok(()) => {
                        while woken.recv_timeout(QUIET).is_ok() {} // the burst ends
                        if let Some(at) = last {
                            std::thread::sleep(gap.saturating_sub(at.elapsed()));
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
            if DevHome::of(&tools) != home {
                home = DevHome::of(&tools); // the files moved (Start after a Stop): watch the new folders
                _watcher = watching(&tools, poll, wake.clone());
            }
            let began = Instant::now();
            let reading = read(&tools, &mut kept);
            last = Some(Instant::now());
            gap = MIN_GAP.max(began.elapsed() * 2);
            if shown.as_ref().is_some_and(|last| same(last, &reading)) {
                continue; // the same as the last: nothing to draw again
            }
            shown = Some(match &reading {
                Ok(read) => Ok(read.clone()),
                Err(why) => Err(why.again()),
            });
            if send.send(reading).is_err() {
                return; // the board is gone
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
    }
}
