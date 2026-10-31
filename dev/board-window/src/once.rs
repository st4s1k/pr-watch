// One window at a time. The window holds a lock file in state/ while it runs; the OS lets the lock go when the process
// ends, so a lock left behind by a crash blocks nothing (the maintainer, 2026-10-31, quiz: "Bring it to the front").
// A second start opens nothing and asks the open window to come to the front: it writes the time to
// state/board-window.front, which the open window watches.
use eframe::egui::{Context, ViewportCommand};
use notify::{RecursiveMode, Watcher};
use std::fs::{File, TryLockError};
use std::path::Path;
use std::time::{Duration, Instant};

/// What the second start says
pub const ALREADY: &str = "The devboard is already open: brought it to the front.";

/// A restart's new window waits this long for the old one to close
const WAIT: Duration = Duration::from_secs(30);
const TRY_EVERY: Duration = Duration::from_millis(100);
const FRONT: &str = "board-window.front";

pub enum Start {
    Open(Option<File>), // this one opens: keep the lock file as long as the window runs (none: it could not be made)
    Front,      // one is open: it was asked to come to the front
}

/// Takes the lock, or asks the open window to come forward. `wait`: a restart's new window waits for the old one to
/// close (up to 30 s) before it gives up
pub fn start(tools: &Path, wait: bool) -> Start {
    let state = tools.join("state");
    let _ = std::fs::create_dir_all(&state);
    let Ok(file) = File::create(state.join("board-window.lock")) else {
        return Start::Open(None); // no lock to take: a window beats none
    };
    let began = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Start::Open(Some(file)),
            Err(TryLockError::WouldBlock) if wait && began.elapsed() < WAIT => std::thread::sleep(TRY_EVERY),
            Err(TryLockError::WouldBlock) => {
                ask_front(tools);
                return Start::Front;
            }
            Err(TryLockError::Error(_)) => return Start::Open(Some(file)), // the lock cannot be asked: a window beats none
        }
    }
}

/// Asks the open window to come to the front: the time goes to the file it watches
pub fn ask_front(tools: &Path) {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let _ = std::fs::write(tools.join("state").join(FRONT), now.to_string());
}

/// Brings this window to the front whenever the front file is written
pub fn watch_front(tools: &Path, ctx: Context) {
    let watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        let asked = event.is_ok_and(|e| e.paths.iter().any(|p| p.file_name().is_some_and(|n| n == FRONT)));
        if asked {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
            ctx.request_repaint();
        }
    });
    if let Ok(mut w) = watcher {
        if w.watch(&tools.join("state"), RecursiveMode::NonRecursive).is_ok() {
            Box::leak(Box::new(w)); // it watches as long as the window runs
        }
    }
}
