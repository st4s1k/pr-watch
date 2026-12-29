use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::mpsc::{self, SyncSender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use prw_types::clock;
use prw_types::failure::{usage, Failure};
use prw_types::statedir::StateDir;

use crate::store::{create_private_dir, set_private_file_mode};

pub const RESTART_WAIT: Duration = Duration::from_secs(30);
const POLL: Duration = Duration::from_millis(50);

pub struct AppLock {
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
        let thread = std::thread::Builder::new()
            .name("prw-applock".into())
            .spawn(move || Self::hold(&path, pid, wait, &ready_tx, &stop_rx))
            .map_err(|why| usage(format!("app lock thread failed: {why}")))?;
        let acquired = match ready_rx.recv() {
            Ok(Ok(acquired)) => acquired,
            Ok(Err(why)) => {
                Self::join_thread(thread);
                return Err(why);
            }
            Err(_) => {
                Self::join_thread(thread);
                return Err(usage("app lock thread stopped unexpectedly"));
            }
        };
        if !acquired {
            drop(stop_tx);
            Self::join_thread(thread);
            return Ok(None);
        }
        Ok(Some(AppLock {
            since,
            stop: Some(stop_tx),
            thread: Some(thread),
        }))
    }

    pub fn is_running(state_dir: &StateDir) -> Result<bool, Failure> {
        let path = state_dir.app_lock();
        let file = match OpenOptions::new().read(true).write(true).open(&path) {
            Ok(file) => file,
            Err(why) if why.kind() == ErrorKind::NotFound => return Ok(false),
            Err(why) => return Err(Self::open_failed(&why)),
        };
        let mut lock = fd_lock::RwLock::new(file);
        let tried = lock.try_write();
        match tried {
            Ok(_) => Ok(false),
            Err(why) if why.kind() == ErrorKind::WouldBlock => Ok(true),
            Err(why) => Err(Self::lock_failed(&why)),
        }
    }

    pub fn since(&self) -> i64 {
        self.since
    }

    fn open_failed(why: &std::io::Error) -> Failure {
        usage(format!("app lock open failed: {why}"))
    }

    fn lock_failed(why: &std::io::Error) -> Failure {
        usage(format!("app lock failed: {why}"))
    }

    fn open_lock_file(path: &Path) -> Result<File, Failure> {
        let mut options = OpenOptions::new();
        options.create(true).read(true).write(true).truncate(false);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let file = options.open(path).map_err(|why| Self::open_failed(&why))?;
        set_private_file_mode(path)
            .map_err(|why| usage(format!("app lock permissions failed: {why}")))?;
        Ok(file)
    }

    fn join_thread(thread: JoinHandle<()>) {
        if thread.join().is_err() {
            tracing::warn!("app lock thread panicked");
        }
    }

    fn notify_ready(ready: &SyncSender<Result<bool, Failure>>, outcome: Result<bool, Failure>) {
        if ready.send(outcome).is_err() {
            tracing::debug!("app lock caller stopped waiting before lock thread replied");
        }
    }

    fn write_pid(file: &mut File, pid: u32) {
        let wrote = file
            .set_len(0)
            .and_then(|()| file.seek(SeekFrom::Start(0)))
            .and_then(|_| writeln!(file, "{pid}"))
            .and_then(|()| file.flush());
        if let Err(why) = wrote {
            tracing::warn!(%why, "could not write pid to app lock file");
        }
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
                Self::notify_ready(ready, Err(why));
                return;
            }
        };
        let mut lock = fd_lock::RwLock::new(file);
        let began = Instant::now();
        loop {
            match lock.try_write() {
                Ok(mut guard) => {
                    Self::write_pid(&mut guard, pid);
                    Self::notify_ready(ready, Ok(true));
                    if stop.recv().is_ok() {
                        tracing::debug!("app lock stop signal received");
                    }
                    drop(guard);
                    return;
                }
                Err(why) if why.kind() == ErrorKind::WouldBlock => {
                    if wait.is_none_or(|limit| began.elapsed() >= limit) {
                        Self::notify_ready(ready, Ok(false));
                        return;
                    }
                    std::thread::sleep(POLL);
                }
                Err(why) => {
                    Self::notify_ready(ready, Err(Self::lock_failed(&why)));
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
            Self::join_thread(thread);
        }
    }
}

#[cfg(test)]
#[path = "tests/applock.rs"]
mod tests;
