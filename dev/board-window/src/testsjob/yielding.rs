// What a run of the tests job needs of the Mac. A cargo run that a ticket session's wait for the Mac stops (the maintainer,
// 2026-10-21: "ticket flow never waits on the dev pipeline; the dev runners yield"): the run's process group gets TERM, then
// KILL after 10 s. The run has its own process group (to stop it whole), so when the job itself ends the run is ended too: it
// never goes on alone, outside the watchdog's view. The seconds this Mac slept are slept.rs. Twin of `runYielding` in
// runner/ts/macworld.mjs, which is gone.
use super::suite::Ran;
use crate::ship::macwait::MacWait;
use crate::ship::process::Process;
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

static RUN: AtomicI32 = AtomicI32::new(0); // the process group of the run that goes, 0 when none does

/// The run that goes: its group is ended and the job's own end is as before when this is dropped, on every way out (a panic in
/// `waits` too: the run never goes on alone)
pub struct Yielding(i32);

impl Yielding {
    /// `command` (a program and its arguments) in `folder` into `log` (afresh; with `append`, added to it). Every `every`, `waits` is
    /// asked, and once it lists a session the run is stopped. The run's status and its log's lines, or the sessions that waited. A
    /// program that did not start is status 127, said in the log
    pub fn run(
        log: &Path,
        folder: &Path,
        command: &[String],
        waits: &mut dyn FnMut() -> Vec<MacWait>,
        every: Duration,
        append: bool,
    ) -> Ran {
        let _ = log.parent().map(fs::create_dir_all);
        let opened = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .append(append)
            .truncate(!append)
            .open(log);
        let Ok((mut out, err)) = opened.and_then(|file| Ok((file.try_clone()?, file))) else {
            return Ran::Done {
                status: 127,
                lines: vec![format!("{}: not written", log.display())],
            };
        };
        let Some((program, args)) = command.split_first() else {
            return Ran::Done {
                status: 127,
                lines: vec![],
            };
        };
        let mut run = Command::new(program);
        run.args(args)
            .current_dir(folder)
            .stdin(Stdio::null())
            .stderr(err)
            .process_group(0);
        Process::own_env(&mut run);
        let spawned = out
            .try_clone()
            .and_then(|stdout| run.stdout(stdout).spawn());
        let Ok(mut child) = spawned else {
            let _ = writeln!(out, "{program}: did not start");
            return Ran::Done {
                status: 127,
                lines: Self::lines_of(log),
            };
        };
        let group = child.id() as i32;
        RUN.store(group, Ordering::SeqCst);
        Self::on_end(Self::dies as extern "C" fn(libc::c_int) as libc::sighandler_t);
        let _going = Yielding(group);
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
                    Self::signal(group, libc::SIGTERM);
                    stopped = Some(Instant::now());
                }
            }
            if stopped.is_some_and(|at| at.elapsed() >= KILL_AFTER) {
                Self::signal(group, libc::SIGKILL);
                stopped = None;
            }
            std::thread::sleep(LOOK.min(every));
        };
        RUN.store(0, Ordering::SeqCst); // it ended by itself: `Yielding` signals nobody
        if yielded.is_empty() {
            Ran::Done {
                status,
                lines: Self::lines_of(log),
            }
        } else {
            Ran::Yielded(yielded)
        }
    }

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

    fn lines_of(log: &Path) -> Vec<String> {
        String::from_utf8_lossy(&fs::read(log).unwrap_or_default())
            .lines()
            .map(String::from)
            .collect()
    }
}

impl Drop for Yielding {
    fn drop(&mut self) {
        if RUN.swap(0, Ordering::SeqCst) == self.0 {
            Self::signal(self.0, libc::SIGTERM);
        }
        Self::on_end(libc::SIG_DFL);
    }
}
