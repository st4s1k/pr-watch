use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, SyncSender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use prw_types::clock;
use prw_types::failure::{usage, Failure};
use prw_types::statedir::StateDir;

use crate::store::{create_private_dir, set_private_file_mode};

const RESTART_WAIT: Duration = Duration::from_secs(30);
const POLL: Duration = Duration::from_millis(50);

pub struct AppLock {
    path: PathBuf,
    pid: u32,
    since: i64,
    stop: Option<SyncSender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl AppLock {
    pub fn acquire(state_dir: &StateDir, restarted: bool) -> Result<Option<AppLock>, Failure> {
        Self::acquire_with_wait(state_dir, restarted.then_some(RESTART_WAIT))
    }

    pub fn acquire_with_wait(
        state_dir: &StateDir,
        wait: Option<Duration>,
    ) -> Result<Option<AppLock>, Failure> {
        let since = clock::now();
        create_private_dir(&state_dir.join("")).map_err(|why| usage(why.to_string()))?;
        let path = state_dir.app_lock();
        let pid = std::process::id();
        let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<bool, Failure>>(1);
        let (stop_tx, stop_rx) = mpsc::sync_channel::<()>(1);
        let lock_path = path.clone();
        let thread = std::thread::Builder::new()
            .name("prw-applock".into())
            .spawn(move || Self::hold(&lock_path, pid, wait, &ready_tx, &stop_rx))
            .map_err(|why| usage(format!("app lock thread failed: {why}")))?;
        let acquired = match ready_rx.recv() {
            Ok(Ok(acquired)) => acquired,
            Ok(Err(why)) => {
                let _ = thread.join();
                return Err(why);
            }
            Err(_) => {
                let _ = thread.join();
                return Err(usage("app lock thread stopped unexpectedly"));
            }
        };
        if !acquired {
            drop(stop_tx);
            let _ = thread.join();
            return Ok(None);
        }
        Ok(Some(AppLock {
            path,
            pid,
            since,
            stop: Some(stop_tx),
            thread: Some(thread),
        }))
    }

    pub fn is_running(state_dir: &StateDir) -> bool {
        let path = state_dir.app_lock();
        let file = match OpenOptions::new().read(true).write(true).open(&path) {
            Ok(file) => file,
            Err(why) if why.kind() == ErrorKind::NotFound => return false,
            Err(_) => return false,
        };
        let mut lock = fd_lock::RwLock::new(file);
        let running = matches!(lock.try_write(), Err(why) if why.kind() == ErrorKind::WouldBlock);
        running
    }

    pub fn pid(state_dir: &StateDir) -> Option<u32> {
        let raw = fs::read_to_string(state_dir.app_lock()).ok()?;
        raw.trim().parse().ok()
    }

    pub fn holder_pid(&self) -> u32 {
        self.pid
    }

    pub fn since(&self) -> i64 {
        self.since
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn open_lock_file(path: &Path) -> Result<File, Failure> {
        let mut options = OpenOptions::new();
        options.create(true).read(true).write(true).truncate(false);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let file = options
            .open(path)
            .map_err(|why| usage(format!("app lock open failed: {why}")))?;
        set_private_file_mode(path)
            .map_err(|why| usage(format!("app lock permissions failed: {why}")))?;
        Ok(file)
    }

    fn hold(
        path: &Path,
        pid: u32,
        wait: Option<Duration>,
        ready: &mpsc::SyncSender<Result<bool, Failure>>,
        stop: &mpsc::Receiver<()>,
    ) {
        let file = match Self::open_lock_file(path) {
            Ok(file) => file,
            Err(why) => {
                let _ = ready.send(Err(why));
                return;
            }
        };
        let mut lock = fd_lock::RwLock::new(file);
        let began = Instant::now();
        loop {
            match lock.try_write() {
                Ok(mut guard) => {
                    let _ = guard.set_len(0);
                    let _ = guard.seek(SeekFrom::Start(0));
                    let _ = writeln!(&mut *guard, "{pid}");
                    let _ = guard.flush();
                    let _ = ready.send(Ok(true));
                    let _ = stop.recv();
                    drop(guard);
                    return;
                }
                Err(why) if why.kind() == ErrorKind::WouldBlock => {
                    let Some(limit) = wait else {
                        let _ = ready.send(Ok(false));
                        return;
                    };
                    if began.elapsed() >= limit {
                        let _ = ready.send(Err(usage(
                            "another PR Watch app holds this state folder and did not stop",
                        )));
                        return;
                    }
                    std::thread::sleep(POLL);
                }
                Err(why) => {
                    let _ = ready.send(Err(usage(format!("app lock failed: {why}"))));
                    return;
                }
            }
        }
    }
}

impl Drop for AppLock {
    fn drop(&mut self) {
        drop(self.stop.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
#[path = "tests/applock.rs"]
mod tests;
