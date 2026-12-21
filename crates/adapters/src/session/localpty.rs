use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::mpsc::{self, SyncSender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use portable_pty::{native_pty_system, Child, ChildKiller, CommandBuilder, MasterPty, PtySize};
use prw_core::processtree::ProcessTree;
use prw_core::session::{env, LocalSize, LocalSnapshot, LocalTerm};
use thiserror::Error;

use super::ptyread::PtyRead;

const WRITER_CAPACITY: usize = 256;
const CLOSE_WAIT: Duration = Duration::from_millis(300);

#[derive(Debug, Error)]
pub enum LocalPtyError {
    #[error("could not open local terminal: {0}")]
    Open(String),
    #[error("could not start `{shell}`: {why}")]
    Spawn { shell: String, why: String },
    #[error("terminal tab {0} is not open")]
    Missing(u64),
    #[error("could not write to terminal: {0}")]
    Write(String),
    #[error("could not resize terminal: {0}")]
    Resize(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalPtySnapshot {
    pub screen: LocalSnapshot,
    pub exited: Option<u32>,
}

struct TabBuffer {
    term: LocalTerm,
    exited: Option<u32>,
}

type ExitSignal = Arc<(Mutex<bool>, Condvar)>;

struct LiveTab {
    master: Box<dyn MasterPty + Send>,
    writer: Option<SyncSender<Vec<u8>>>,
    killer: Box<dyn ChildKiller + Send + Sync>,
    child_pid: Option<u32>,
    tree: Option<ProcessTree>,
    buffer: Arc<Mutex<TabBuffer>>,
    exited_signal: ExitSignal,
}

impl LiveTab {
    fn lock_buffer(buffer: &Arc<Mutex<TabBuffer>>) -> MutexGuard<'_, TabBuffer> {
        buffer
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn has_exited(signal: &ExitSignal) -> bool {
        signal.0.lock().is_ok_and(|done| *done)
    }

    fn stop_process(
        exited_signal: &ExitSignal,
        child_pid: Option<u32>,
        tree: Option<&ProcessTree>,
        killer: &mut dyn ChildKiller,
    ) -> bool {
        if Self::has_exited(exited_signal) {
            return false;
        }
        if let Some(pid) = child_pid {
            kill_pgid_term(pid);
        }
        ProcessTree::terminate(tree);
        let _ = killer.kill();
        if let Some(pid) = child_pid {
            kill_pgid_force(pid);
        }
        true
    }

    fn kill_and_detach(mut self) -> ExitSignal {
        self.writer.take();
        Self::stop_process(
            &self.exited_signal,
            self.child_pid,
            self.tree.as_ref(),
            &mut *self.killer,
        );
        drop(self.master);
        self.exited_signal
    }
}

#[derive(Default)]
struct LocalPtyInner {
    next_id: u64,
    tabs: HashMap<u64, LiveTab>,
}

pub struct LocalPty {
    inner: Mutex<LocalPtyInner>,
}

impl Default for LocalPty {
    fn default() -> Self {
        Self::new()
    }
}

impl LocalPty {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(LocalPtyInner::default()),
        }
    }

    fn lock(&self) -> MutexGuard<'_, LocalPtyInner> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn spawn(
        &self,
        cwd: &Path,
        size: LocalSize,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<u64, LocalPtyError> {
        let cmd = shell_command(cwd);
        self.spawn_command(cmd, size, wake)
    }

    pub fn spawn_command(
        &self,
        cmd: CommandBuilder,
        size: LocalSize,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<u64, LocalPtyError> {
        let size = LocalSize::new(size.cols, size.rows);
        let pair = native_pty_system()
            .openpty(pty_size(size))
            .map_err(|why| LocalPtyError::Open(why.to_string()))?;
        let shell_name = cmd.get_argv().first().map_or_else(
            || "shell".to_string(),
            |arg| arg.to_string_lossy().into_owned(),
        );
        let child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|why| LocalPtyError::Spawn {
                shell: shell_name,
                why: why.to_string(),
            })?;
        drop(pair.slave);
        let child_pid = child.process_id();
        let tree = child_pid.and_then(ProcessTree::attach);
        let killer = child.clone_killer();
        let output = pair
            .master
            .try_clone_reader()
            .map_err(|why| LocalPtyError::Open(why.to_string()))?;
        let writer_io = pair
            .master
            .take_writer()
            .map_err(|why| LocalPtyError::Open(why.to_string()))?;
        let buffer = Arc::new(Mutex::new(TabBuffer {
            term: LocalTerm::new(size),
            exited: None,
        }));
        let exited_signal = Arc::new((Mutex::new(false), Condvar::new()));
        let writer = spawn_writer(writer_io);
        let output: Box<dyn Read + Send> = if cfg!(windows) {
            Box::new(PtyRead::new(output, writer.clone()))
        } else {
            output
        };
        spawn_reader(output, Arc::clone(&buffer), Arc::clone(&wake));
        spawn_waiter(child, Arc::clone(&buffer), wake, Arc::clone(&exited_signal));
        let mut inner = self.lock();
        inner.next_id = inner.next_id.saturating_add(1);
        let id = inner.next_id;
        inner.tabs.insert(
            id,
            LiveTab {
                master: pair.master,
                writer: Some(writer),
                killer,
                child_pid,
                tree,
                buffer,
                exited_signal,
            },
        );
        Ok(id)
    }

    pub fn write(&self, id: u64, bytes: Vec<u8>) -> Result<(), LocalPtyError> {
        let sender = {
            let inner = self.lock();
            let tab = inner.tabs.get(&id).ok_or(LocalPtyError::Missing(id))?;
            tab.writer
                .clone()
                .ok_or_else(|| LocalPtyError::Write("terminal closed".into()))?
        };
        sender
            .try_send(bytes)
            .map_err(|why| LocalPtyError::Write(why.to_string()))
    }

    pub fn resize(&self, id: u64, size: LocalSize) -> Result<(), LocalPtyError> {
        let size = LocalSize::new(size.cols, size.rows);
        let buffer = {
            let inner = self.lock();
            let tab = inner.tabs.get(&id).ok_or(LocalPtyError::Missing(id))?;
            tab.master
                .resize(pty_size(size))
                .map_err(|why| LocalPtyError::Resize(why.to_string()))?;
            Arc::clone(&tab.buffer)
        };
        LiveTab::lock_buffer(&buffer).term.resize(size);
        Ok(())
    }

    pub fn clear(&self, id: u64) -> Result<(), LocalPtyError> {
        let buffer = {
            let inner = self.lock();
            let tab = inner.tabs.get(&id).ok_or(LocalPtyError::Missing(id))?;
            Arc::clone(&tab.buffer)
        };
        LiveTab::lock_buffer(&buffer).term.clear();
        Ok(())
    }

    pub fn snapshot(&self, id: u64) -> Option<LocalPtySnapshot> {
        self.snapshot_since(id, None)
    }

    pub fn snapshot_since(&self, id: u64, since_version: Option<u64>) -> Option<LocalPtySnapshot> {
        let buffer = {
            let inner = self.lock();
            Arc::clone(&inner.tabs.get(&id)?.buffer)
        };
        let mut guard = LiveTab::lock_buffer(&buffer);
        if since_version == Some(guard.term.version()) {
            return None;
        }
        let screen = guard.term.snapshot();
        Some(LocalPtySnapshot {
            screen,
            exited: guard.exited,
        })
    }

    pub fn close(&self, id: u64) {
        let tab = self.lock().tabs.remove(&id);
        if let Some(tab) = tab {
            let _ = tab.kill_and_detach();
        }
    }

    pub fn close_all(&self) {
        let tabs: Vec<LiveTab> = self.lock().tabs.drain().map(|(_, tab)| tab).collect();
        let signals: Vec<ExitSignal> = tabs.into_iter().map(LiveTab::kill_and_detach).collect();
        let deadline = Instant::now() + CLOSE_WAIT;
        for signal in signals {
            wait_until_deadline(&signal, deadline);
        }
    }
}

impl Drop for LocalPty {
    fn drop(&mut self) {
        self.close_all();
    }
}

fn pty_size(size: LocalSize) -> PtySize {
    PtySize {
        rows: size.rows.max(1),
        cols: size.cols.max(1),
        pixel_width: 0,
        pixel_height: 0,
    }
}

fn shell_command(cwd: &Path) -> CommandBuilder {
    let mut cmd = build_shell_command();
    if cwd.is_dir() {
        cmd.cwd(cwd);
    }
    for key in env::MARKS {
        cmd.env_remove(key);
    }
    cmd.env("TERM", "xterm-256color");
    cmd.env("COLORTERM", "truecolor");
    cmd
}

#[cfg(unix)]
fn build_shell_command() -> CommandBuilder {
    let shell = std::env::var("SHELL")
        .ok()
        .filter(|value| !value.is_empty() && Path::new(value).exists())
        .unwrap_or_else(|| "/bin/sh".to_string());
    let mut cmd = CommandBuilder::new(&shell);
    cmd.arg("-l");
    cmd
}

#[cfg(windows)]
fn build_shell_command() -> CommandBuilder {
    if let Ok(pwsh) = which::which("pwsh") {
        let mut cmd = CommandBuilder::new(pwsh);
        cmd.arg("-NoLogo");
        return cmd;
    }
    let comspec = std::env::var("COMSPEC")
        .ok()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "cmd.exe".to_string());
    CommandBuilder::new(comspec)
}

fn spawn_writer(mut writer: Box<dyn Write + Send>) -> SyncSender<Vec<u8>> {
    let (tx, rx) = mpsc::sync_channel::<Vec<u8>>(WRITER_CAPACITY);
    std::thread::spawn(move || {
        for bytes in rx {
            if writer
                .write_all(&bytes)
                .and_then(|()| writer.flush())
                .is_err()
            {
                break;
            }
        }
    });
    tx
}

fn spawn_reader(
    mut output: Box<dyn Read + Send>,
    buffer: Arc<Mutex<TabBuffer>>,
    wake: Arc<dyn Fn() + Send + Sync>,
) {
    std::thread::spawn(move || {
        let mut chunk = [0u8; 8192];
        while let Ok(n) = output.read(&mut chunk) {
            if n == 0 {
                break;
            }
            LiveTab::lock_buffer(&buffer).term.process(&chunk[..n]);
            wake();
        }
    });
}

fn spawn_waiter(
    mut child: Box<dyn Child + Send + Sync>,
    buffer: Arc<Mutex<TabBuffer>>,
    wake: Arc<dyn Fn() + Send + Sync>,
    exited_signal: ExitSignal,
) {
    std::thread::spawn(move || {
        let code = child.wait().ok().map_or(1, |status| status.exit_code());
        let (done, condvar) = &*exited_signal;
        if let Ok(mut guard) = done.lock() {
            *guard = true;
            condvar.notify_all();
        }
        {
            let mut guard = LiveTab::lock_buffer(&buffer);
            guard.exited = Some(code);
            guard.term.bump_version();
        }
        wake();
    });
}

fn wait_until_deadline(signal: &ExitSignal, deadline: Instant) {
    let (done, condvar) = &**signal;
    let Ok(mut guard) = done.lock() else {
        return;
    };
    while !*guard {
        let Some(left) = deadline.checked_duration_since(Instant::now()) else {
            break;
        };
        let (next, timeout) = match condvar.wait_timeout(guard, left) {
            Ok(pair) => pair,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard = next;
        if timeout.timed_out() {
            break;
        }
    }
}

#[cfg(unix)]
fn kill_pgid_term(pid: u32) {
    if let Ok(pgid) = i32::try_from(pid) {
        if pgid > 0 {
            unsafe {
                libc::kill(-pgid, libc::SIGTERM);
            }
        }
    }
}

#[cfg(not(unix))]
fn kill_pgid_term(_pid: u32) {}

#[cfg(unix)]
fn kill_pgid_force(pid: u32) {
    if let Ok(pgid) = i32::try_from(pid) {
        if pgid > 0 {
            unsafe {
                libc::kill(-pgid, libc::SIGKILL);
            }
        }
    }
}

#[cfg(not(unix))]
fn kill_pgid_force(_pid: u32) {}

#[cfg(test)]
#[path = "tests/localpty.rs"]
mod tests;
