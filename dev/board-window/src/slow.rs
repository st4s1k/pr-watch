// The two slow calls of the board's read, each on a thread of its own: `git fetch` (every 5 min) and `prw-dev run usage --figures`
// (every minute, or at once when state/gate.json changes; its series is `prw-dev run usage --series`). Antigravity's quota is
// not here: it is read on need (quota_read.rs). None holds a read, a draw or a button (DECISIONS "The dev board reads the state in Rust, inside the window"). The usage
// call's figures and its series are kept whole in state/.progress-usage and state/.progress-series, where the read takes them,
// and each run asks for a read. After
// each fetch (and when state/errors.json changes) `landed::keep` keeps main's fixes of the error records in
// state/.progress-landed.json, and the clone's main is checked for newer program code (restart.rs: Restart to update).
// A fourth thread keeps Antigravity's models and efforts in state/agy-models.json (reader/agy.rs): while its switch is on it
// reads agy when the kept list is stale, at most once a day while all is well.
use crate::cmds::devhome::DevHome;
use crate::error::IoAt;
use crate::reader::agy::{self, AgyCatalog};
use crate::restart;
use crate::session::masters::Masters;
use crate::Error;
use notify::{Config, PollWatcher, RecursiveMode, Watcher};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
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
/// Whether Antigravity's list is stale is looked at this often
pub const CATALOG_LOOK: Duration = Duration::from_secs(10);
/// A burst of gate.json writes runs the usage call once, after it has been quiet this long
const QUIET: Duration = Duration::from_millis(150);
const POLL_EVERY: Duration = Duration::from_millis(50);

/// The calls, each a command and its arguments, the folder the list read runs in (one of no repo), the
/// read of Antigravity's list, and the check for newer program code that follows each fetch
pub struct Calls {
    pub fetch: Vec<String>,
    pub usage: Vec<String>,
    pub series: Vec<String>,
    pub quota_dir: PathBuf,
    /// Antigravity's models and efforts, read from agy in that folder (reader/agy.rs)
    pub catalog: fn(&Path) -> Result<AgyCatalog, Error>,
    pub newer: fn(&Path) -> bool,
}

impl Calls {
    /// The real ones: fetch in the clone beside the tools folder, and the usage figures and the series by the built program
    /// (`prw-dev run usage --figures` and `--series`: no bash, no node)
    pub fn of(tools: &Path) -> Calls {
        let words = |args: &[&str]| args.iter().map(|a| a.to_string()).collect();
        let prw_dev = crate::program::Program::of(tools).display().to_string();
        let repo = tools.parent().unwrap_or(tools).display().to_string();
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default();
        Calls {
            fetch: words(&["git", "-C", &repo, "fetch", "-q", "--tags"]),
            usage: words(&[&prw_dev, "run", "usage", "--figures"]),
            series: words(&[&prw_dev, "run", "usage", "--series"]),
            quota_dir: home,
            catalog: agy::read_live,
            newer: restart::newer,
        }
    }
}

/// The running calls: they stop when the board is gone (their next wake finds no reader)
pub struct Slow {
    _watcher: Option<Box<dyn Watcher + Send>>,
}

/// What `call` prints, run in `dir` and stopped after `limit`; nothing when it fails
fn run(call: &[String], dir: &Path, limit: Duration) -> String {
    ran(call, dir, limit).unwrap_or_default()
}

/// What `call` prints when it succeeds; else why not: "agy: exit 1: <its last line of errors>", or that it did not start
/// or did not answer in time
pub(crate) fn ran(call: &[String], dir: &Path, limit: Duration) -> Result<String, Error> {
    ran_keyed(call, dir, limit, "")
}

/// The same, with `key` (when there is one) in the call's environment as GEMINI_API_KEY
pub(crate) fn ran_keyed(
    call: &[String],
    dir: &Path,
    limit: Duration,
    key: &str,
) -> Result<String, Error> {
    let (program, args) = call
        .split_first()
        .ok_or_else(|| Error::Failed("no command".into()))?;
    let name = Path::new(program)
        .file_name()
        .map_or(program.clone(), |n| n.to_string_lossy().into_owned());
    let mut run = Command::new(program);
    run.args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if !key.is_empty() {
        run.env("GEMINI_API_KEY", key);
    }
    let mut child = run.spawn().at(&name)?;
    let all = |pipe: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut text = String::new();
            if let Some(mut pipe) = pipe {
                let _ = pipe.read_to_string(&mut text);
            }
            text
        })
    };
    let (out, err) = (
        all(child.stdout.take().map(|p| Box::new(p) as _)),
        all(child.stderr.take().map(|p| Box::new(p) as _)),
    );
    let end = Instant::now() + limit;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if Instant::now() >= end => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(_) => break None,
        }
    };
    // a call stopped at its limit is not waited for: a helper it started may hold its pipes open long after
    let Some(status) = status else {
        return Err(Error::Failed(format!(
            "{name}: no answer in {} s",
            limit.as_secs()
        )));
    };
    let (out, err) = (
        out.join().unwrap_or_default(),
        err.join().unwrap_or_default(),
    );
    match status {
        s if s.success() => Ok(out),
        s => {
            let last = err
                .lines()
                .rev()
                .find(|l| !l.trim().is_empty())
                .map_or(String::new(), |l| format!(": {}", l.trim()));
            Err(Error::Failed(format!(
                "{name}: exit {}{last}",
                s.code()
                    .map_or("by a signal".to_string(), |c| c.to_string())
            )))
        }
    }
}

/// Keeps `text` whole in state/`name` (another process may read it): a temp file, then moved into place
pub(crate) fn keep(tools: &Path, name: &str, text: &str) {
    let state = DevHome::of(tools).join("state");
    let temp = state.join(format!("{name}.{}.tmp", std::process::id()));
    if std::fs::write(&temp, text).is_ok() {
        let _ = std::fs::rename(&temp, state.join(name));
    }
}

/// A commit of only dev commands builds the program with no window restart (restart::rebuild); a failed build is a line
/// in state/prw-dev.log
fn quiet_build(tools: &Path, window_newer: bool, built: &mut Option<String>) {
    let crate_dir = tools.join("board-window");
    if let Some(said) = restart::rebuild(&crate_dir, window_newer, built, || {
        crate::cmds::restart::Relaunch::build(tools)
    }) {
        let log = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(DevHome::of(tools).join("state/prw-dev.log"));
        let _ = log.and_then(|mut f| {
            std::io::Write::write_all(&mut f, format!("quiet build failed: {said}\n").as_bytes())
        });
    }
}

/// Starts the calls; `wake` is told after each run, for a new read; `newer` is set when main has newer program code
pub fn start(tools: &Path, calls: Calls, wake: Sender<()>, newer: Arc<restart::Newer>) -> Slow {
    start_watching(tools, calls, wake, newer, false)
}

pub fn start_polling(
    tools: &Path,
    calls: Calls,
    wake: Sender<()>,
    newer: Arc<restart::Newer>,
) -> Slow {
    start_watching(tools, calls, wake, newer, true)
}

fn start_watching(
    tools: &Path,
    calls: Calls,
    wake: Sender<()>,
    newer: Arc<restart::Newer>,
    poll: bool,
) -> Slow {
    let tools = tools.to_path_buf();
    let (gate_tx, gate_rx) = channel::<()>();
    let (err_tx, err_rx) = channel::<()>();
    let on_event = move |event: notify::Result<notify::Event>| {
        let named = |want: &str| {
            event.as_ref().is_ok_and(|e| {
                e.paths
                    .iter()
                    .any(|p| p.file_name().is_some_and(|n| n == want))
            })
        };
        if named("gate.json") {
            let _ = gate_tx.send(());
        }
        if named("errors.json") {
            let _ = err_tx.send(());
        }
    };
    let watcher: Option<Box<dyn Watcher + Send>> = if poll {
        let cfg = Config::default()
            .with_poll_interval(POLL_EVERY)
            .with_compare_contents(true);
        PollWatcher::new(on_event, cfg)
            .ok()
            .map(|w| Box::new(w) as Box<dyn Watcher + Send>)
    } else {
        notify::recommended_watcher(on_event)
            .ok()
            .map(|w| Box::new(w) as Box<dyn Watcher + Send>)
    };
    let watcher = watcher.map(|mut w| {
        let _ = w.watch(
            &DevHome::of(&tools).join("state"),
            RecursiveMode::NonRecursive,
        );
        w
    });
    let (fetch_wake, fetch_in) = (wake.clone(), tools.clone());
    let (list_wake, list_in, list_dir, catalog) = (
        wake.clone(),
        tools.clone(),
        calls.quota_dir.clone(),
        calls.catalog,
    );
    std::thread::spawn(move || loop {
        // Antigravity's list, only while its switch is on: read when none is kept, the kept one is a day old, or a job's Source was set to Antigravity
        let state = DevHome::of(&list_in).join("state");
        if Masters::of(&state).agy && agy::stale(&state, jiff::Timestamp::now().as_second()) {
            agy::keep_read(
                &list_in,
                catalog(&list_dir),
                jiff::Timestamp::now().as_second(),
            );
            if list_wake.send(()).is_err() {
                return;
            }
        }
        std::thread::sleep(CATALOG_LOOK);
    });
    std::thread::spawn(move || {
        let mut built = None; // the program commit the last quiet build was for (restart::rebuild)
        let mut kept = crate::reader::Kept::default();
        loop {
            run(&calls.fetch, &fetch_in, FETCH_LIMIT);
            crate::reader::landed::keep(&mut kept, &fetch_in);
            let window_newer = (calls.newer)(&fetch_in);
            newer.set(window_newer);
            if fetch_wake.send(()).is_err() {
                return; // the board is gone
            }
            quiet_build(&fetch_in, window_newer, &mut built);
            let end = Instant::now() + FETCH_EVERY;
            loop {
                let left = end.saturating_duration_since(Instant::now());
                match err_rx.recv_timeout(left) {
                    Ok(()) => {
                        while err_rx.recv_timeout(QUIET).is_ok() {}
                        crate::reader::landed::keep(&mut kept, &fetch_in);
                        if fetch_wake.send(()).is_err() {
                            return;
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => {
                        std::thread::sleep(left);
                        break;
                    }
                }
            }
        }
    });
    std::thread::spawn(move || loop {
        let usage = run(&calls.usage, &tools, USAGE_LIMIT);
        let series = run(&calls.series, &tools, USAGE_LIMIT);
        if !usage.trim().is_empty() {
            keep(&tools, ".progress-usage", usage.trim());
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
