// What a run of the tests job needs of the Mac. A cargo run that a ticket session's wait for the Mac stops (the maintainer,
// 2026-10-21: "ticket flow never waits on the dev pipeline; the dev runners yield"): the run's process group gets TERM, then
// KILL after 10 s. The run has its own process group (to stop it whole), so when the job itself ends the run is ended too: it
// never goes on alone, outside the watchdog's view. And the seconds this Mac slept, from its two clocks, plus the dark wake the
// watchdog noted (state/.mac-dark; `dark_of` and `dark_now` have a copy in runner/ts/darkwake.ts until the watchdog moves: change
// both or neither). Twin of `runYielding` in runner/ts/macworld.mjs and of `macSlept` in world.mjs, which are gone.
use super::suite::Ran;
use crate::ship::macwait::MacWait;
use crate::ship::world::own_env;
use std::fs;
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{Duration, Instant};

const KILL_AFTER: Duration = Duration::from_secs(10); // what a stopped run has to end before its group is killed
const LOOK: Duration = Duration::from_millis(200);
const ENDS: [libc::c_int; 3] = [libc::SIGHUP, libc::SIGTERM, libc::SIGINT]; // how the job ends: its tmux session killed, the board's Stop
const DRIFT: f64 = 60.0; // a reading up to 1 min lower is the clock's drift, not a new start of the Mac
pub const DARK_FILE: &str = ".mac-dark"; // in state/

static RUN: AtomicI32 = AtomicI32::new(0); // the process group of the run that goes, 0 when none does

/// The job's end: the run's group first, then the job as it would end
extern "C" fn dies(how: libc::c_int) {
    let group = RUN.load(Ordering::SeqCst);
    // SAFETY: kill, signal and raise may be called from a signal handler
    unsafe {
        if group > 0 {
            libc::kill(-group, libc::SIGTERM);
        }
        libc::signal(how, libc::SIG_DFL);
        libc::raise(how);
    }
}

fn on_end(handler: libc::sighandler_t) {
    for how in ENDS {
        // SAFETY: a handler set for this process, `dies` or the default
        unsafe { libc::signal(how, handler) };
    }
}

fn signal(group: i32, how: libc::c_int) {
    // SAFETY: a signal to the group of the child this call started; it may be gone already
    unsafe { libc::kill(-group, how) };
}

/// The run that goes: its group is ended and the job's own end is as before when this is dropped, on every way out (a panic in
/// `waits` too: the run never goes on alone)
struct Going(i32);

impl Drop for Going {
    fn drop(&mut self) {
        if RUN.swap(0, Ordering::SeqCst) == self.0 {
            signal(self.0, libc::SIGTERM);
        }
        on_end(libc::SIG_DFL);
    }
}

fn lines_of(log: &Path) -> Vec<String> {
    String::from_utf8_lossy(&fs::read(log).unwrap_or_default()).lines().map(String::from).collect()
}

/// `command` (a program and its arguments) in `folder` into `log` (afresh; with `append`, added to it). Every `every`, `waits` is
/// asked, and once it lists a session the run is stopped. The run's status and its log's lines, or the sessions that waited. A
/// program that did not start is status 127, said in the log
pub fn run_yielding(log: &Path, folder: &Path, command: &[String], waits: &mut dyn FnMut() -> Vec<MacWait>, every: Duration, append: bool) -> Ran {
    let _ = log.parent().map(fs::create_dir_all);
    let opened = fs::OpenOptions::new().create(true).write(true).append(append).truncate(!append).open(log);
    let Ok((mut out, err)) = opened.and_then(|file| Ok((file.try_clone()?, file))) else {
        return Ran::Done { status: 127, lines: vec![format!("{}: not written", log.display())] };
    };
    let Some((program, args)) = command.split_first() else { return Ran::Done { status: 127, lines: vec![] } };
    let mut run = Command::new(program);
    run.args(args).current_dir(folder).stdin(Stdio::null()).stderr(err).process_group(0);
    own_env(&mut run);
    let spawned = out.try_clone().and_then(|stdout| run.stdout(stdout).spawn());
    let Ok(mut child) = spawned else {
        let _ = writeln!(out, "{program}: did not start");
        return Ran::Done { status: 127, lines: lines_of(log) };
    };
    let group = child.id() as i32;
    RUN.store(group, Ordering::SeqCst);
    on_end(dies as extern "C" fn(libc::c_int) as libc::sighandler_t);
    let _going = Going(group);
    let (mut yielded, mut asked, mut stopped) = (vec![], Instant::now(), None::<Instant>);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.code().unwrap_or(1),
            Ok(None) => {}
            Err(_) => break 1, // it cannot be asked: no wait without end
        }
        if yielded.is_empty() && asked.elapsed() >= every {
            asked = Instant::now();
            yielded = waits();
            if !yielded.is_empty() {
                signal(group, libc::SIGTERM);
                stopped = Some(Instant::now());
            }
        }
        if stopped.is_some_and(|at| at.elapsed() >= KILL_AFTER) {
            signal(group, libc::SIGKILL);
            stopped = None;
        }
        std::thread::sleep(LOOK.min(every));
    };
    RUN.store(0, Ordering::SeqCst); // it ended by itself: `Going` signals nobody
    if yielded.is_empty() { Ran::Done { status, lines: lines_of(log) } } else { Ran::Yielded(yielded) }
}

fn clock(id: libc::clockid_t) -> f64 {
    let mut at = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: the clock's time written into `at`, which lives through the call
    unsafe { libc::clock_gettime(id, &mut at) };
    at.tv_sec as f64 + at.tv_nsec as f64 / 1e9
}

/// Whole seconds this Mac's clocks slept since it started: the clock that counts sleep less the one that does not. Linux has no
/// CLOCK_UPTIME_RAW: its CLOCK_BOOTTIME counts sleep and CLOCK_MONOTONIC does not (the Mac's two, the other way). Both count dark
/// wake as awake
pub fn clocks_slept() -> f64 {
    #[cfg(target_os = "macos")]
    let (counts, skips) = (libc::CLOCK_MONOTONIC, libc::CLOCK_UPTIME_RAW);
    #[cfg(not(target_os = "macos"))]
    let (counts, skips) = (libc::CLOCK_BOOTTIME, libc::CLOCK_MONOTONIC);
    (clock(counts) - clock(skips)).trunc().max(0.0)
}

/// The watchdog's note in state/.mac-dark, "<seconds since 1970> <seconds the clocks slept> <seconds of dark wake>": the last
/// two; none when the text is no note
pub fn dark_of(text: &str) -> Option<(f64, f64)> {
    let words: Vec<&str> = text.trim().split(' ').collect();
    let [at, slept, dark] = words[..] else { return None };
    let whole = |word: &str| word.bytes().all(|b| b.is_ascii_digit()).then(|| word.parse::<f64>().ok()).flatten();
    whole(at)?;
    Some((whole(slept)?, whole(dark)?))
}

/// The dark wake noted, when the note is of this start of the Mac (its clocks slept no more than now); else none
pub fn dark_now(note: Option<(f64, f64)>, slept: f64) -> f64 {
    note.filter(|(noted, _)| *noted <= slept + DRIFT).map_or(0.0, |(_, dark)| dark)
}

/// Seconds this Mac has slept since it started: the clocks' sleep plus the dark wake the watchdog noted in `state`
pub fn mac_slept(state: &Path) -> f64 {
    let slept = clocks_slept();
    slept + dark_now(dark_of(&fs::read_to_string(state.join(DARK_FILE)).unwrap_or_default()), slept)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_wake_counts_only_for_this_start_of_the_mac() {
        assert_eq!(dark_of("1760000000 120 300\n"), Some((120.0, 300.0)));
        assert_eq!((dark_of(""), dark_of("1 2"), dark_of("a 2 3"), dark_of("1 2 3 4"), dark_of("1 -2 3")), (None, None, None, None, None));
        assert_eq!(dark_now(Some((120.0, 300.0)), 120.0), 300.0);
        assert_eq!(dark_now(Some((120.0, 300.0)), 61.0), 300.0); // up to 1 min lower: the clock's drift
        assert_eq!(dark_now(Some((120.0, 300.0)), 10.0), 0.0); // the Mac started anew since the note
        assert_eq!(dark_now(None, 10.0), 0.0);
        assert!(clocks_slept() >= 0.0);
    }
}
