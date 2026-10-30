// The two slow calls of the board's read, each on a thread of its own: `git fetch` (every 5 min) and
// `run-queue.sh usage` (every minute, or at once when state/gate.json changes). Neither holds a read, a draw or a
// button (DECISIONS "The dev board reads the state in Rust, inside the window"). The usage call's second line and its
// series are kept whole in state/.progress-usage and state/.progress-series, where the read takes them
// (`progress --kept`), and each run asks for a read. After each fetch the clone's main is checked for newer program code
// (restart.rs: Restart to update).
use notify::{RecursiveMode, Watcher};
use crate::restart;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// git fetch runs this often
pub const FETCH_EVERY: Duration = Duration::from_secs(300);
/// The usage call runs this often, or at once when gate.json changes
pub const USAGE_EVERY: Duration = Duration::from_secs(60);
/// A fetch that has not answered in this time is stopped (a stalled network), as the old read did
pub const FETCH_LIMIT: Duration = Duration::from_secs(20);
/// The usage call is stopped after this
pub const USAGE_LIMIT: Duration = Duration::from_secs(60);
/// A burst of gate.json writes runs the usage call once, after it has been quiet this long
const QUIET: Duration = Duration::from_millis(150);

/// The three calls, each a command and its arguments, and the check for newer program code that follows each fetch
pub struct Calls {
    pub fetch: Vec<String>,
    pub usage: Vec<String>,
    pub series: Vec<String>,
    pub newer: fn(&Path) -> bool,
}

impl Calls {
    /// The real ones: fetch in the clone beside the tools folder, `run-queue.sh usage` with and without its series
    pub fn of(tools: &Path) -> Calls {
        let words = |args: &[&str]| args.iter().map(|a| a.to_string()).collect();
        let run_queue = tools.join("run-queue.sh").display().to_string();
        let repo = tools.parent().unwrap_or(tools).display().to_string();
        Calls {
            fetch: words(&["git", "-C", &repo, "fetch", "-q", "--tags"]),
            usage: words(&["bash", &run_queue, "usage"]),
            series: words(&["bash", &run_queue, "usage", "--series"]),
            newer: restart::newer,
        }
    }
}

/// The running calls: they stop when the board is gone (their next wake finds no reader)
pub struct Slow {
    _watcher: Option<notify::RecommendedWatcher>,
}

/// What `call` prints, run in the tools folder and stopped after `limit`; nothing when it fails
fn run(call: &[String], tools: &Path, limit: Duration) -> String {
    let Some((program, args)) = call.split_first() else {
        return String::new();
    };
    let Ok(mut child) = Command::new(program)
        .args(args)
        .current_dir(tools)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return String::new();
    };
    let mut out = child.stdout.take().expect("piped");
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = out.read_to_string(&mut text);
        text
    });
    let end = Instant::now() + limit;
    while child.try_wait().is_ok_and(|done| done.is_none()) {
        if Instant::now() >= end {
            let _ = child.kill();
            let _ = child.wait();
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    reader.join().unwrap_or_default()
}

/// Keeps `text` whole in state/`name` (another process may read it): a temp file, then moved into place
fn keep(tools: &Path, name: &str, text: &str) {
    let state = tools.join("state");
    let temp = state.join(format!("{name}.{}.tmp", std::process::id()));
    if std::fs::write(&temp, text).is_ok() {
        let _ = std::fs::rename(&temp, state.join(name));
    }
}

/// Starts both calls; `wake` is told after each run, for a new read; `newer` is set when main has newer program code
pub fn start(tools: &Path, calls: Calls, wake: Sender<()>, newer: Arc<AtomicBool>) -> Slow {
    let tools = tools.to_path_buf();
    let (gate_tx, gate_rx) = channel::<()>();
    let watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        let gate = |p: &std::path::PathBuf| p.file_name().is_some_and(|n| n == "gate.json");
        if event.is_ok_and(|e| e.paths.iter().any(gate)) {
            let _ = gate_tx.send(());
        }
    })
    .ok()
    .map(|mut w| {
        let _ = w.watch(&tools.join("state"), RecursiveMode::NonRecursive);
        w
    });
    let (fetch_wake, fetch_in) = (wake.clone(), tools.clone());
    std::thread::spawn(move || loop {
        run(&calls.fetch, &fetch_in, FETCH_LIMIT);
        newer.store((calls.newer)(&fetch_in), Ordering::Relaxed);
        if fetch_wake.send(()).is_err() {
            return; // the board is gone
        }
        std::thread::sleep(FETCH_EVERY);
    });
    std::thread::spawn(move || loop {
        let usage = run(&calls.usage, &tools, USAGE_LIMIT);
        let series = run(&calls.series, &tools, USAGE_LIMIT);
        if let Some(line) = usage.trim().lines().nth(1) {
            keep(&tools, ".progress-usage", line);
        }
        if !series.trim().is_empty() {
            keep(&tools, ".progress-series", series.trim());
        }
        if wake.send(()).is_err() {
            return;
        }
        match gate_rx.recv_timeout(USAGE_EVERY) {
            Err(RecvTimeoutError::Disconnected) => std::thread::sleep(USAGE_EVERY), // no watcher: the minute only
            _ => while gate_rx.recv_timeout(QUIET).is_ok() {}, // a gate change: its burst ends, then again
        }
    });
    Slow { _watcher: watcher }
}
