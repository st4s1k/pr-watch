// One window at a time. The window holds a lock file in state/ while it runs; the OS lets the lock go when the process
// ends, so a lock left behind by a crash blocks nothing (the maintainer, 2026-10-31, quiz: "Bring it to the front").
// A second start opens nothing and asks the open window to come to the front: it writes the time to
// state/prw-dev.front, which the open window watches.
use crate::cmds::devhome::DevHome;
use eframe::egui::{Context, ViewportCommand};
use notify::{RecursiveMode, Watcher};
use std::fs::{File, TryLockError};
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

/// What the second start says
pub const ALREADY: &str = "The devboard is already open: brought it to the front.";

/// A restart's new window waits this long for the old one to close, then stops it and gives it GRACE
const WAIT: Duration = Duration::from_secs(30);
const GRACE: Duration = Duration::from_secs(5);
const TRY_EVERY: Duration = Duration::from_millis(100);
const FRONT: &str = "prw-dev.front";
/// The menu bar icon asks the window for the Stop now question: "stop-now" is written here (the window removes it)
pub const ASK: &str = "prw-dev.ask";

pub enum Start {
    Open(Option<File>), // this one opens: keep the lock file as long as the window runs (none: it could not be made)
    Front,              // one is open: it was asked to come to the front
}

/// Stops the old window at `pid` when it is still a `prw-dev` process
pub fn stop(pid: u32) {
    let is_own = Command::new("ps")
        .args(["-o", "comm=", "-p", &pid.to_string()])
        .output()
        .is_ok_and(|o| {
            String::from_utf8_lossy(&o.stdout)
                .trim()
                .ends_with("prw-dev")
        });
    if is_own {
        unsafe {
            libc::kill(pid as libc::pid_t, libc::SIGTERM);
        }
    }
}

fn try_until(file: &File, limit: Option<Duration>) -> bool {
    let began = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) | Err(TryLockError::Error(_)) => return true, // if the lock cannot be asked, a window beats none
            Err(TryLockError::WouldBlock) if limit.is_some_and(|w| began.elapsed() < w) => {
                std::thread::sleep(TRY_EVERY)
            }
            Err(TryLockError::WouldBlock) => return false,
        }
    }
}

/// Takes the lock, or asks the open window to come forward. `wait`: a restart's new window waits for the old one to
/// close (up to 30 s), then stops it before giving up
pub fn start(tools: &Path, wait: bool) -> Start {
    start_with(tools, wait.then_some(WAIT), stop)
}

pub fn start_with(tools: &Path, wait: Option<Duration>, mut stop: impl FnMut(u32)) -> Start {
    let state = DevHome::of(&tools).join("state");
    let _ = std::fs::create_dir_all(&state);
    let Ok(file) = File::create(state.join("prw-dev.lock")) else {
        return Start::Open(None); // no lock to take: a window beats none
    };
    if try_until(&file, wait) {
        return Start::Open(Some(file));
    }
    if wait.is_some() {
        let old = std::fs::read_to_string(state.join("prw-dev.pid"))
            .ok()
            .and_then(|s| s.trim().parse::<u32>().ok())
            .filter(|&p| p > 0 && p != std::process::id());
        if let Some(pid) = old {
            stop(pid);
            if try_until(&file, Some(GRACE)) {
                return Start::Open(Some(file));
            }
        }
    }
    ask_front(tools);
    Start::Front
}

/// Asks the open window to come to the front: the time goes to the file it watches
pub fn ask_front(tools: &Path) {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let _ = std::fs::write(
        DevHome::of(&tools).join("state").join(FRONT),
        now.to_string(),
    );
}

/// Asks the window for the Stop now question; it comes up when the window reads the file
pub fn ask_stop_now(tools: &Path) {
    let _ = std::fs::write(DevHome::of(&tools).join("state").join(ASK), "stop-now");
}

/// Removes the ask file
pub fn clear_ask(tools: &Path) {
    let _ = std::fs::remove_file(DevHome::of(&tools).join("state").join(ASK));
}

/// True when the ask file is fresh (under 30 s); an old one, left behind, is removed and not answered
pub fn fresh_ask(tools: &Path) -> bool {
    let file = DevHome::of(&tools).join("state").join(ASK);
    let fresh = std::fs::metadata(&file)
        .and_then(|m| m.modified())
        .is_ok_and(|t| t.elapsed().is_ok_and(|e| e < Duration::from_secs(30)));
    if !fresh {
        clear_ask(tools);
    }
    fresh
}

/// Brings this window to the front whenever the front file is written; the ask file also puts the Stop now question up. The
/// watch follows state/ when the local files move (Start after a Stop)
pub fn watch_front(tools: &Path, ctx: Context) {
    let tools = tools.to_path_buf();
    std::thread::spawn(move || {
        let (mut home, mut _watch) = (DevHome::of(&tools), front_watcher(&tools, ctx.clone()));
        loop {
            std::thread::sleep(Duration::from_secs(5));
            if DevHome::of(&tools) != home {
                home = DevHome::of(&tools);
                _watch = front_watcher(&tools, ctx.clone());
            }
        }
    });
}

fn front_watcher(tools: &Path, ctx: Context) -> Option<notify::RecommendedWatcher> {
    let mut w = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        let named = |e: &notify::Event, word: &str| {
            e.paths
                .iter()
                .any(|p| p.file_name().is_some_and(|n| n == word))
        };
        let ask = event
            .as_ref()
            .is_ok_and(|e| named(e, ASK) && e.paths.iter().any(|p| p.exists()));
        if ask {
            crate::confirm::want_stop_now(&ctx);
        }
        let asked = ask || event.is_ok_and(|e| named(&e, FRONT));
        if asked {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
            ctx.request_repaint();
        }
    })
    .ok()?;
    w.watch(
        &DevHome::of(tools).join("state"),
        RecursiveMode::NonRecursive,
    )
    .ok()?;
    Some(w)
}
