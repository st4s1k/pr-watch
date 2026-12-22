use std::fs::{self, File};
use std::os::unix::process::ExitStatusExt;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

const LOOK: Duration = Duration::from_millis(200);
const GRACE: Duration = Duration::from_secs(10);

static RUNS: AtomicU32 = AtomicU32::new(0);

pub struct Ended {
    pub status: i32,
    pub timed_out: bool,
    pub stopped: bool,
    pub log: String,
}

impl Ended {
    pub fn last_line(&self) -> &str {
        self.log
            .lines()
            .map(str::trim)
            .rfind(|l| !l.is_empty())
            .unwrap_or("no word")
    }
}

pub fn bounded(cmd: &mut Command, limit: Duration) -> Ended {
    cmd.stdin(Stdio::null());
    run(cmd, limit, &|| false, &mut |child| {
        unsafe { libc::kill(child.id().cast_signed(), libc::SIGTERM) };
    })
}

pub fn run(
    cmd: &mut Command,
    limit: Duration,
    stop: &dyn Fn() -> bool,
    end: &mut dyn FnMut(&mut Child),
) -> Ended {
    let path = std::env::temp_dir().join(format!(
        "prw-limited-{}-{}.log",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::SeqCst)
    ));
    let mut ended = Ended {
        status: 1,
        timed_out: false,
        stopped: false,
        log: String::new(),
    };
    let spawned =
        File::create(&path).and_then(|out| cmd.stdout(out.try_clone()?).stderr(out).spawn());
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

fn wait(
    child: &mut Child,
    limit: Duration,
    stop: &dyn Fn() -> bool,
    end: &mut dyn FnMut(&mut Child),
    ended: &mut Ended,
) -> i32 {
    let started = Instant::now();
    let mut asked: Option<Instant> = None;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                return status
                    .code()
                    .unwrap_or_else(|| -status.signal().unwrap_or(1))
            }
            Ok(None) => {}
            Err(_) => return 1,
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
                let _ = child.kill();
            }
            Some(_) => {}
        }
        std::thread::sleep(LOOK);
    }
}

#[cfg(test)]
#[path = "tests/limited.rs"]
mod tests;
