// A command run under a time limit, for the checks a build runs (sonarcheck.rs, linuxtest.rs) and the finder pass's clippy
// (refactorfind.rs): what it says goes to one temp file, it is looked at every 200 ms, and at the limit or at the caller's
// stop it is ended the caller's way.
use std::fs::{self, File};
use std::os::unix::process::ExitStatusExt;
use std::process::{Child, Command};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

const LOOK: Duration = Duration::from_millis(200);
const GRACE: Duration = Duration::from_secs(10); // a child that outlives its end by this long is killed

static RUNS: AtomicU32 = AtomicU32::new(0); // one log file per run of this process

/// How a command ended. `status`: its exit status, minus the signal's number when a signal ended it, 1 when it never started
/// (`log` then says why). `log`: all it said, stdout and stderr as one text
pub struct Ended {
    pub status: i32,
    pub timed_out: bool,
    pub stopped: bool,
    pub log: String,
}

/// Runs `cmd` until it ends. Past `limit`, or once `stop()` is true, `end` is called on it (a signal, a `docker rm`) and it
/// is waited for. The caller sets its stdin
pub fn run(cmd: &mut Command, limit: Duration, stop: &dyn Fn() -> bool, end: &mut dyn FnMut(&mut Child)) -> Ended {
    let path = std::env::temp_dir().join(format!("prw-limited-{}-{}.log", std::process::id(), RUNS.fetch_add(1, Ordering::SeqCst)));
    let mut ended = Ended { status: 1, timed_out: false, stopped: false, log: String::new() };
    let spawned = File::create(&path).and_then(|out| cmd.stdout(out.try_clone()?).stderr(out).spawn());
    match spawned {
        Ok(mut child) => {
            ended.status = wait(&mut child, limit, stop, end, &mut ended);
            ended.log = String::from_utf8_lossy(&fs::read(&path).unwrap_or_default()).to_string();
        }
        Err(e) => ended.log = e.to_string(),
    }
    let _ = fs::remove_file(&path);
    ended
}

/// Waits for the child, ending it at the limit or the stop: its status
fn wait(child: &mut Child, limit: Duration, stop: &dyn Fn() -> bool, end: &mut dyn FnMut(&mut Child), ended: &mut Ended) -> i32 {
    let started = Instant::now();
    let mut asked: Option<Instant> = None; // when `end` was called
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.code().unwrap_or_else(|| -status.signal().unwrap_or(1)),
            Ok(None) => {}
            Err(_) => return 1, // it cannot be asked: no wait without end
        }
        match asked {
            None => {
                let stopped = stop();
                if stopped || started.elapsed() >= limit {
                    (ended.stopped, ended.timed_out) = (stopped, !stopped);
                    end(child);
                    asked = Some(Instant::now());
                }
            }
            Some(at) if at.elapsed() >= GRACE => {
                let _ = child.kill(); // the end did not end it
            }
            Some(_) => {}
        }
        std::thread::sleep(LOOK);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Stdio;

    fn sh(script: &str) -> Command {
        let mut cmd = Command::new("/bin/sh");
        cmd.args(["-c", script]).stdin(Stdio::null());
        cmd
    }

    fn kill(child: &mut Child) {
        let _ = child.kill();
    }

    #[test]
    fn a_command_that_ends_gives_its_status_and_all_it_said() {
        let ended = run(&mut sh("echo out; echo err >&2; exit 7"), Duration::from_secs(30), &|| false, &mut kill);
        assert_eq!((ended.status, ended.timed_out, ended.stopped, ended.log.as_str()), (7, false, false, "out\nerr\n"));
        let none = run(&mut Command::new("/no/such/program"), Duration::from_secs(30), &|| false, &mut kill);
        assert_eq!((none.status, none.log.is_empty()), (1, false)); // it never started: the log says why
    }

    #[test]
    fn past_its_limit_or_at_a_stop_it_is_ended_the_caller_s_way() {
        let mut ends = 0;
        let slow = run(&mut sh("exec sleep 30"), Duration::from_millis(100), &|| false, &mut |child| {
            ends += 1;
            kill(child);
        });
        assert_eq!((slow.status, slow.timed_out, slow.stopped, ends), (-libc::SIGKILL, true, false, 1)); // minus the signal's number
        let stopped = run(&mut sh("exec sleep 30"), Duration::from_secs(30), &|| true, &mut kill);
        assert_eq!((stopped.timed_out, stopped.stopped), (false, true));
    }
}
