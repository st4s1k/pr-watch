// The board's read, kept up to date: `bash <tools>/run-queue.sh progress --peek --json --kept` on a thread (it takes
// the usage that slow.rs leaves and runs neither git fetch nor usage). A watcher on the
// folders the read comes from (state/, queue/, sessions/, inbox/) says "changed"; a change is read once it has been
// quiet for a moment, and never twice within MIN_GAP (the item: at most every 2 s). Every 30 s it reads anyway, for the
// clock's words. A read that fails is told as a failure; the board keeps the last good one.
use eframe::egui::Context;
use crate::reader::{overlay, Kept};
use notify::{RecursiveMode, Watcher};
use serde_json::Value;
use std::path::Path;
use std::process::Command;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

/// Two reads are at least this far apart
pub const MIN_GAP: Duration = Duration::from_secs(2);
/// A burst of changes (a runner writes several files) is read once, after it has been quiet this long
const QUIET: Duration = Duration::from_millis(150);
/// Read even when nothing changed, for the clock's words
const EVERY: Duration = Duration::from_secs(30);
/// The folders the read comes from, in the tools folder
const WATCHED: [&str; 4] = ["state", "queue", "sessions", "inbox"];

/// One read: the board's data, or why it failed
pub type Reading = Result<Value, String>;

/// A running reader: its readings arrive on `rx`; it stops when this is dropped
pub struct Live {
    pub rx: Receiver<Reading>,
    pub wake: Sender<()>,                 // asks for a read; the slow calls (slow.rs) ask with it
    pub slow: Option<crate::slow::Slow>, // the slow calls, once main starts them
    _watcher: Option<notify::RecommendedWatcher>,
}

/// A file the read itself writes (its caches, the window's own kept files ".board-…" and the temp files it moves into place):
/// no change to read for
pub fn its_own(path: &Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    name.starts_with(".progress") || name.starts_with(".board-") || name.ends_with(".tmp") || matches!(name, "board-window.front" | "board-window.lock")
}

/// One read now
pub fn read(tools: &Path, kept: &mut Kept) -> Reading {
    let out = Command::new("bash")
        .arg(tools.join("run-queue.sh"))
        .args(["progress", "--peek", "--json", "--kept"])
        .current_dir(tools)
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        let why = String::from_utf8_lossy(&out.stderr);
        return Err(crate::run::failure_line(&why));
    }
    let mut read: Value = serde_json::from_slice(&out.stdout).map_err(|e| format!("the read is not JSON: {e}"))?;
    overlay(kept, tools, &mut read); // the fields files alone give, made here (reader/)
    Ok(read)
}

/// Starts reading: once now, then at each change and every 30 s. `ctx` is asked to draw again after each reading
pub fn start(tools: &Path, ctx: Option<Context>) -> Live {
    let (wake, woken) = channel::<()>();
    let keep = wake.clone(); // the Live's own, so the reader goes on every 30 s even with no watcher
    let (send, rx) = channel::<Reading>();
    let watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        if event.is_ok_and(|e| !e.paths.iter().all(|p| its_own(p))) {
            let _ = wake.send(());
        }
    })
    .ok()
    .map(|mut w| {
        for folder in WATCHED {
            let _ = w.watch(&tools.join(folder), RecursiveMode::Recursive);
        }
        w
    });
    let tools = tools.to_path_buf();
    std::thread::spawn(move || {
        let mut last: Option<Instant> = None;
        let mut shown: Option<Reading> = None;
        let mut kept = Kept::default();
        loop {
            if last.is_some() {
                match woken.recv_timeout(EVERY) {
                    Ok(()) => {
                        while woken.recv_timeout(QUIET).is_ok() {} // the burst ends
                        if let Some(at) = last {
                            std::thread::sleep(MIN_GAP.saturating_sub(at.elapsed()));
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
            let reading = read(&tools, &mut kept);
            last = Some(Instant::now());
            if shown.as_ref() == Some(&reading) {
                continue; // the same as the last: nothing to draw again
            }
            shown = Some(reading.clone());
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
        _watcher: watcher,
    }
}
