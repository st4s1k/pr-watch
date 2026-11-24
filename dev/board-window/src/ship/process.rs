// The processes the shipping starts: the environment a command gets, a command read within a time, a child waited for, the
// temp folder of a part, and the end of a command that cannot go on.
use std::fs;
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// What the runner takes from its environment and a command it runs must not get (twin of `TAKEN` in runner/ts/world.mjs)
const TAKEN: [&str; 19] = [
    "LANE", "BUILDER", "HELD", "WHO", "FIRST", "T", "S", "LOG", "TAG", "DEV", "REPO", "TEST", "W", "FIX", "SHIPPED", "PR_WATCH_REPO", "PR_WATCH_WORK", "PR_WATCH_TOOLS", "PR_WATCH_DEV_HOME",
];

/// A process the shipping starts
pub struct Process;

impl Process {
    /// A command's environment: the runner's own, without what the runner takes from it, and no incremental files, as CI builds do
    /// (twin of `ownEnv` in runner/ts/world.mjs)
    pub(crate) fn own_env(command: &mut Command) {
        for name in TAKEN {
            command.env_remove(name);
        }
        command.env("CARGO_INCREMENTAL", "0");
    }

    /// What that command printed, with nothing to read, when it ended within `limit`: none when it did not (it is killed); an
    /// error when it did not start
    pub(crate) fn output_within(command: &mut Command, limit: Duration) -> std::io::Result<Option<std::process::Output>> {
        let child = command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
        let pid = child.id();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || drop(tx.send(child.wait_with_output())));
        match rx.recv_timeout(limit) {
            Ok(out) => out.map(Some),
            Err(_) => {
                // SAFETY: SIGKILL to the child this function started and still waits for
                unsafe { libc::kill(pid as i32, libc::SIGKILL) };
                Ok(None)
            }
        }
    }

    /// The child's end when it came within `limit`; none: it still runs
    pub(crate) fn ended_within(child: &mut Child, limit: Duration) -> Option<Option<ExitStatus>> {
        let began = Instant::now();
        while began.elapsed() < limit {
            match child.try_wait() {
                Ok(None) => std::thread::sleep(Duration::from_millis(10)),
                ended => return Some(ended.ok().flatten()),
            }
        }
        None
    }

    /// A new folder of this process in the temp folder
    pub(crate) fn temp_dir(name: &str) -> PathBuf {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("{name}.{}.{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        let _ = fs::create_dir_all(&dir);
        dir
    }

    /// This command cannot go on (a file it must write, a part of node that failed): said on its pane, exit 1 with no answer, so the
    /// loop starts the ship again, as it did when node's own ship failed
    pub(super) fn give_up(why: &str) -> ! {
        eprintln!("{why}");
        std::process::exit(1)
    }
}

#[cfg(test)]
#[path = "tests/process.rs"]
mod tests;
