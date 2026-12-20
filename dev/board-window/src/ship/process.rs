use std::ffi::OsStr;
use std::fs;
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const TAKEN: [&str; 22] = [
    "LANE",
    "WORKER",
    "HELD",
    "WHO",
    "FIRST",
    "T",
    "S",
    "LOG",
    "TAG",
    "DEV",
    "REPO",
    "TEST",
    "W",
    "FIX",
    "SHIPPED",
    "PR_WATCH_REPO",
    "PR_WATCH_WORK",
    "PR_WATCH_TOOLS",
    "PR_WATCH_DEV_HOME",
    "QUEUE_BY",
    "LIFTED",
    crate::standing::ENV_FILE,
];

pub struct Process;

pub(crate) enum WaitEnd {
    Running,
    Ended(Option<ExitStatus>),
}

impl Process {
    pub const SLOT_HELD: &'static str = "PRW_CARGO_SLOT_HELD";

    pub fn holds_slot() -> bool {
        std::env::var_os(Self::SLOT_HELD).is_some()
    }

    pub(crate) fn own_env(command: &mut Command) {
        Self::prepare_env(command, |cmd| {
            crate::warmseed::WarmSeed::seed_cmd(cmd);
        });
    }

    pub(crate) fn prepare_env(command: &mut Command, mut aim: impl FnMut(&mut Command)) {
        for name in TAKEN {
            command.env_remove(name);
        }
        command.env(Self::SLOT_HELD, "1");
        command.env("CARGO_INCREMENTAL", "0");
        command.env("PRW_FIRST", "1");
        if command.get_args().next() != Some(OsStr::new("fmt")) {
            aim(command);
        }
    }

    pub(crate) fn output_within(
        command: &mut Command,
        limit: Duration,
    ) -> std::io::Result<Option<std::process::Output>> {
        let child = command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let pid = child.id();
        let (tx, rx) = mpsc::sync_channel(1);
        std::thread::spawn(move || drop(tx.send(child.wait_with_output())));
        if let Ok(out) = rx.recv_timeout(limit) {
            out.map(Some)
        } else {
            unsafe { libc::kill(pid.cast_signed(), libc::SIGKILL) };
            Ok(None)
        }
    }

    pub(crate) fn ended_within(child: &mut Child, limit: Duration) -> WaitEnd {
        let began = Instant::now();
        while began.elapsed() < limit {
            match child.try_wait() {
                Ok(None) => std::thread::sleep(Duration::from_millis(10)),
                ended => return WaitEnd::Ended(ended.ok().flatten()),
            }
        }
        WaitEnd::Running
    }

    pub(crate) fn temp_dir(name: &str) -> PathBuf {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "{name}.{}.{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::create_dir_all(&dir);
        dir
    }

    pub(super) fn give_up(why: &str) -> ! {
        eprintln!("{why}");
        std::process::exit(1)
    }
}

#[cfg(test)]
#[path = "tests/process.rs"]
mod tests;
