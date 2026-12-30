use std::io::{Read, Write};
use std::process::ExitCode;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use portable_pty::{native_pty_system, CommandBuilder, MasterPty, PtySize};
use prw_core::log::OrLog;
use serde_json::json;
use tokio::io::{split, AsyncWriteExt};
use tokio::sync::mpsc::{channel, Sender};

use super::cursorreply::CursorReply;
use super::endpoint::{Accept, Duplex, Endpoint, Listener};
use super::frame::{Frame, Kind, PROTOCOL};
use super::hoststart::HostStart;
use super::launchd::{self, Handoff, Launchctl, RealLaunchctl};
use super::program::{Asked, Program};
use super::ptycommand::PtyCommand;
use super::termscreen::TermScreen;
use super::HostError;
use prw_core::log;
use prw_core::log::Logs;
use prw_core::session::last::LastScreens;
use prw_core::session::HostEnd;
use prw_types::clock;
use prw_types::sessionid::SessionId;
use prw_types::statedir::StateDir;

const START_SIZE: (u16, u16) = (80, 24);
pub(crate) const EAGAIN_EXIT: u8 = 35;
const KEYS_CAPACITY: usize = 64;
const ENTER_DELAY: Duration = Duration::from_millis(150);
const ACCEPT_PAUSE: Duration = Duration::from_millis(50);
const NOT_TAKING_INPUT: &str = "the session does not take input now";

enum Input {
    Keys(Vec<u8>),
    Message(Vec<u8>),
}

#[derive(Clone)]
struct Meta {
    id: SessionId,
    job: String,
    ticket: String,
    pr: String,
    since: String,
    command: Vec<String>,
}

struct Terminal {
    master: Option<Box<dyn MasterPty + Send>>,
    program: Option<Program>,
    keys: std::sync::mpsc::SyncSender<Input>,
    screen: TermScreen,
    watchers: Vec<(u64, Sender<Frame>)>,
    count: u64,
}

type Shared = Arc<Mutex<Terminal>>;

fn lock(shared: &Shared) -> MutexGuard<'_, Terminal> {
    shared
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Terminal {
    fn resize(&mut self, cols: u16, rows: u16) -> (u16, u16) {
        let was = self.screen.size();
        let size = PtySize {
            rows: rows.max(1),
            cols: cols.max(1),
            pixel_width: 0,
            pixel_height: 0,
        };
        if let Some(master) = &self.master {
            if let Err(why) = master.resize(size) {
                tracing::debug!(%why, cols, rows, "could not resize pty");
            }
        }
        self.screen.set_size(cols, rows);
        was
    }

    fn type_in(&self, input: Input) -> bool {
        self.keys.try_send(input).is_ok()
    }

    fn tell(&mut self, frame: &Frame) {
        tell_each(&mut self.watchers, frame);
    }

    fn end_what_is_left(&mut self) -> Option<Box<dyn MasterPty + Send>> {
        if let Some(program) = self.program.take() {
            program.kill();
        }
        self.master.take()
    }
}

pub struct Host<'a> {
    state: &'a StateDir,
    launchctl: &'a dyn Launchctl,
}

impl<'a> Host<'a> {
    pub fn new(state: &'a StateDir) -> Self {
        Self {
            state,
            launchctl: &RealLaunchctl,
        }
    }

    #[cfg(all(test, unix))]
    #[must_use]
    pub(crate) fn with_launchctl(mut self, launchctl: &'a dyn Launchctl) -> Self {
        self.launchctl = launchctl;
        self
    }

    pub fn version() -> String {
        prw_core::here::Here::running_version(None)
    }

    pub fn enable_child_subreaper() {
        #[cfg(target_os = "linux")]
        {
            let rc = unsafe {
                libc::prctl(
                    libc::PR_SET_CHILD_SUBREAPER,
                    libc::c_ulong::from(1u8),
                    libc::c_ulong::from(0u8),
                    libc::c_ulong::from(0u8),
                    libc::c_ulong::from(0u8),
                )
            };
            if rc != 0 {
                let why = std::io::Error::last_os_error();
                tracing::debug!(%why, "could not set PR_SET_CHILD_SUBREAPER");
            }
        }
    }

    pub fn run(&self, start: &HostStart) -> ExitCode {
        let (Some(raw_id), false) = (start.id, start.command.is_empty()) else {
            eprintln!("pr-watch-session: needs an id and a command");
            return ExitCode::from(2);
        };
        let Ok(id) = raw_id.parse::<SessionId>() else {
            eprintln!("pr-watch-session: {raw_id} is not a session id");
            return ExitCode::from(2);
        };
        Logs::new(self.state).init();
        let label = id.clone();
        let meta = Meta {
            id,
            job: start.job.to_string(),
            ticket: start.ticket.to_string(),
            pr: start.pr.to_string(),
            since: clock::stamp(clock::now()),
            command: start.command.to_vec(),
        };
        let runtime = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(runtime) => runtime,
            Err(why) => {
                log::action(&format!("host {label}: no runtime: {why}"));
                return ExitCode::from(2);
            }
        };
        let handoff = Handoff::take(
            std::env::var_os(launchd::ENV_FILE),
            std::env::var_os(launchd::LABEL),
        );
        std::env::remove_var(launchd::ENV_FILE);
        std::env::remove_var(launchd::LABEL);
        match runtime.block_on(self.serve(meta, &handoff.carried)) {
            Ok(code) => {
                handoff.leave(self.launchctl);
                ExitCode::from(code)
            }
            Err(HostError::ResourceBusy(why)) => {
                log::action(&format!("host {label}: {why}"));
                ExitCode::from(EAGAIN_EXIT)
            }
            Err(why) => {
                log::action(&format!("host {label}: {why}"));
                ExitCode::from(2)
            }
        }
    }

    fn command(meta: &Meta, carried: &[(String, String)]) -> CommandBuilder {
        PtyCommand::build(&meta.command[0], &meta.command[1..], carried, true)
    }

    async fn serve(&self, meta: Meta, carried: &[(String, String)]) -> Result<u8, HostError> {
        let pair = native_pty_system()
            .openpty(PtySize {
                rows: START_SIZE.1,
                cols: START_SIZE.0,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|why| {
                let text = why.to_string();
                if is_eagain_text(&text) {
                    HostError::ResourceBusy(text)
                } else {
                    HostError::NoPty(text)
                }
            })?;
        let command = Self::command(&meta, carried);
        let child = pair.slave.spawn_command(command).map_err(|why| {
            let text = why.to_string();
            if is_eagain_text(&text) {
                HostError::ResourceBusy(text)
            } else {
                HostError::CannotRun {
                    command: meta.command[0].clone(),
                    why: text,
                }
            }
        })?;
        let child_pid = child.process_id();
        let program = Program::of(&*child);
        drop(pair.slave);
        let output = pair
            .master
            .try_clone_reader()
            .map_err(|why| HostError::NoReader(why.to_string()))?;
        let writer = pair
            .master
            .take_writer()
            .map_err(|why| HostError::NoWriter(why.to_string()))?;
        let keys = spawn_writer(writer);
        let keys_for_reader = keys.clone();
        let terminal: Shared = Arc::new(Mutex::new(Terminal {
            keys,
            master: Some(pair.master),
            program: Some(program),
            screen: TermScreen::new(START_SIZE.0, START_SIZE.1),
            watchers: Vec::new(),
            count: 0,
        }));
        let mut listener =
            Listener::bind(self.state, meta.id.as_str()).map_err(|why| HostError::Io {
                step: "the session socket is not made",
                why,
            })?;
        self.write_meta(meta.id.as_str(), child_pid);

        let (ended, mut ends) = channel::<()>(1);
        Self::spawn_reader(
            output,
            Arc::clone(&terminal),
            keys_for_reader,
            ended.clone(),
        );
        let status = Self::spawn_waiter(child, Arc::clone(&terminal), ended);
        accept_all(&mut listener, &mut ends, &terminal, &meta).await;
        let status = status.await.ok().flatten();
        let code = status
            .as_ref()
            .map_or(1, portable_pty::ExitStatus::exit_code);
        let how = status.map_or_else(
            || "its end could not be read".to_string(),
            |s| s.to_string(),
        );
        LastScreens::new(self.state).keep(
            &meta.id,
            &screen(&terminal, Some("")),
            &how,
            clock::now(),
        );
        let has_watchers = {
            let mut terminal = lock(&terminal);
            terminal.tell(&Frame::new(Kind::Exit, code.to_string()));
            !terminal.watchers.is_empty()
        };
        self.remove_meta(meta.id.as_str());
        if has_watchers {
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        listener.close();
        Ok(u8::try_from(code).unwrap_or(1))
    }

    fn spawn_reader(
        mut output: Box<dyn Read + Send>,
        drawn: Shared,
        keys: std::sync::mpsc::SyncSender<Input>,
        ended: Sender<()>,
    ) {
        std::thread::spawn(move || {
            let mut chunk = [0u8; 8192];
            let mut cursor = CursorReply::new();
            while let Ok(n) = output.read(&mut chunk) {
                if n == 0 {
                    break;
                }
                if cfg!(windows) {
                    for _ in 0..cursor.feed(&chunk[..n]) {
                        if let Err(why) =
                            keys.try_send(Input::Keys(super::cursorreply::ANSWER.to_vec()))
                        {
                            tracing::debug!(%why, "could not send cursor reply");
                        }
                    }
                }
                let mut terminal = lock(&drawn);
                terminal.screen.process(&chunk[..n]);
                terminal.tell(&Frame::new(Kind::Output, &chunk[..n]));
            }
            if let Err(why) = ended.blocking_send(()) {
                tracing::debug!(%why, "host reader end signal not sent");
            }
        });
    }

    fn spawn_waiter(
        mut child: Box<dyn portable_pty::Child + Send + Sync>,
        terminal: Shared,
        ended: Sender<()>,
    ) -> tokio::sync::oneshot::Receiver<Option<portable_pty::ExitStatus>> {
        let (status_tx, status_rx) = tokio::sync::oneshot::channel();
        std::thread::spawn(move || {
            Program::wait_for_end(&mut *child);
            let master = lock(&terminal).end_what_is_left();
            drop(master);
            let status = child.wait().ok();
            if status_tx.send(status).is_err() {
                tracing::debug!("host exit status receiver already dropped");
            }
            std::thread::sleep(HostEnd::OUTPUT_DRAIN);
            if let Err(why) = ended.try_send(()) {
                tracing::debug!(%why, "host waiter end signal not sent");
            }
        });
        status_rx
    }

    fn meta_path(&self, id: &str) -> std::path::PathBuf {
        Endpoint::new(self.state).meta(id)
    }

    fn write_meta(&self, id: &str, child_pid: Option<u32>) {
        let path = self.meta_path(id);
        let host_pid = std::process::id();
        let pid = child_pid.unwrap_or(host_pid);
        let body = json!({"name": id, "pid": pid, "host_pid": host_pid}).to_string();
        if let Some(folder) = path.parent() {
            prw_core::safefile::SafeFile::create_private_dir(folder).or_log("session meta");
        }
        prw_core::safefile::SafeFile::write_private(&path, body.as_bytes()).or_log("session meta");
    }

    fn remove_meta(&self, id: &str) {
        Endpoint::remove_if_present(&self.meta_path(id));
    }
}

async fn serve(mut conn: Box<dyn Duplex>, terminal: Shared, meta: Meta) {
    if !matches!(
        Frame::read_async(&mut conn).await,
        Ok(Some(Frame {
            kind: Kind::Hello,
            ..
        }))
    ) {
        return;
    }
    if conn.write_all(&Frame::hello().bytes()).await.is_err() {
        return;
    }
    while let Ok(Some(request)) = Frame::read_async(&mut conn).await {
        let answer = match request.kind {
            Kind::Info => reply(&info(&terminal, &meta)),
            Kind::Screen => reply(&screen(&terminal, asked_since(&request.body))),
            Kind::Send => {
                if message(&terminal, &request.body) {
                    reply(&json!({"sent": true}))
                } else {
                    reply(&json!({"sent": false, "refused": NOT_TAKING_INPUT}))
                }
            }
            Kind::Press => {
                if lock(&terminal).type_in(Input::Keys(request.body)) {
                    reply(&json!({"pressed": true}))
                } else {
                    reply(&json!({"pressed": false, "refused": NOT_TAKING_INPUT}))
                }
            }
            Kind::End => {
                end_program(&terminal, &meta.id);
                reply(&json!({"ended": true}))
            }
            Kind::Resize => match request.window() {
                Some((cols, rows)) => {
                    let (was_cols, was_rows) = lock(&terminal).resize(cols, rows);
                    reply(&json!({"cols": was_cols, "rows": was_rows}))
                }
                None => continue,
            },
            Kind::Attach => {
                if let Some((cols, rows)) = request.window() {
                    attach(conn, &terminal, &meta.id, cols, rows).await;
                }
                return;
            }
            _ => continue,
        };
        if conn.write_all(&answer.bytes()).await.is_err() {
            return;
        }
    }
}

fn end_program(terminal: &Shared, id: &SessionId) {
    let asked = lock(terminal).program.as_mut().map(Program::ask_to_stop);
    if asked != Some(Asked::Now) {
        return;
    }
    let (terminal, id) = (Arc::clone(terminal), id.clone());
    tokio::spawn(async move {
        tokio::time::sleep(HostEnd::STOP_GRACE).await;
        if let Some(program) = &lock(&terminal).program {
            program.kill();
            log::action(&format!(
                "host {id}: its program did not stop in {:?}, so it was killed",
                HostEnd::STOP_GRACE
            ));
        }
    });
}

fn reply(body: &serde_json::Value) -> Frame {
    Frame::new(Kind::Reply, body.to_string())
}

fn info(terminal: &Shared, meta: &Meta) -> serde_json::Value {
    json!({
        "id": meta.id, "job": meta.job, "ticket": meta.ticket, "pr": meta.pr, "since": meta.since,
        "attached": !lock(terminal).watchers.is_empty(), "pid": std::process::id(),
        "protocol": PROTOCOL, "command": meta.command,
    })
}

fn asked_since(body: &[u8]) -> Option<&str> {
    std::str::from_utf8(body).ok()?.strip_prefix("since:")
}

fn screen(terminal: &Shared, since: Option<&str>) -> serde_json::Value {
    lock(terminal).screen.answer(since)
}

fn plain_text(text: &[u8]) -> String {
    String::from_utf8_lossy(text)
        .chars()
        .filter(|&c| matches!(c, '\n' | '\t') || !c.is_control())
        .collect()
}

fn message(terminal: &Shared, text: &[u8]) -> bool {
    let paste = lock(terminal).screen.bracketed_paste();
    let clean = plain_text(text);
    let bytes = if paste {
        [b"\x1b[200~", clean.as_bytes(), b"\x1b[201~"].concat()
    } else {
        clean.into_bytes()
    };
    lock(terminal).type_in(Input::Message(bytes))
}

async fn attach(
    conn: Box<dyn Duplex>,
    terminal: &Shared,
    session_id: &SessionId,
    cols: u16,
    rows: u16,
) {
    let (mut from, mut to) = split(conn);
    let (live, mut frames) = channel::<Frame>(256);
    let id = {
        let mut terminal = lock(terminal);
        terminal.resize(cols, rows);
        if let Err(why) = live.try_send(Frame::new(Kind::Replay, terminal.screen.replay())) {
            tracing::debug!(%why, "could not enqueue replay frame");
        }
        terminal.count += 1;
        let id = terminal.count;
        terminal.watchers.push((id, live));
        id
    };
    let writing = tokio::spawn(async move {
        while let Some(frame) = frames.recv().await {
            if to.write_all(&frame.bytes()).await.is_err() {
                break;
            }
        }
        if let Err(why) = to.shutdown().await {
            tracing::debug!(%why, "watcher stream shutdown failed");
        }
    });
    let mut full = false;
    while let Ok(Some(frame)) = Frame::read_async(&mut from).await {
        match frame.kind {
            Kind::Keys => {
                if lock(terminal).type_in(Input::Keys(frame.body)) {
                    full = false;
                } else if !full {
                    full = true;
                    log::action(&format!(
                        "host {session_id}: dropped keys, {NOT_TAKING_INPUT}"
                    ));
                }
            }
            Kind::Resize => {
                if let Some((cols, rows)) = frame.window() {
                    lock(terminal).resize(cols, rows);
                }
            }
            Kind::Detach => break,
            _ => {}
        }
    }
    lock(terminal)
        .watchers
        .retain(|(watcher, _)| *watcher != id);
    writing.abort();
}

fn spawn_writer(mut writer: Box<dyn Write + Send>) -> std::sync::mpsc::SyncSender<Input> {
    let (keys, typed) = std::sync::mpsc::sync_channel::<Input>(KEYS_CAPACITY);
    std::thread::spawn(move || {
        for input in typed {
            let wrote = match input {
                Input::Keys(bytes) => writer.write_all(&bytes).and_then(|()| writer.flush()),
                Input::Message(bytes) => writer
                    .write_all(&bytes)
                    .and_then(|()| writer.flush())
                    .and_then(|()| {
                        std::thread::sleep(ENTER_DELAY);
                        writer.write_all(b"\r").and_then(|()| writer.flush())
                    }),
            };
            if wrote.is_err() {
                break;
            }
        }
    });
    keys
}

async fn accept_all(
    listener: &mut impl Accept,
    ends: &mut tokio::sync::mpsc::Receiver<()>,
    terminal: &Shared,
    meta: &Meta,
) {
    loop {
        tokio::select! {
            _ = ends.recv() => break,
            accepted = listener.accept() => match accepted {
                Ok(conn) => {
                    tokio::spawn(serve(conn, Arc::clone(terminal), meta.clone()));
                }
                Err(why) => {
                    log::action(&format!("host {}: accept failed: {why}", meta.id));
                    tokio::select! {
                        _ = ends.recv() => break,
                        () = tokio::time::sleep(ACCEPT_PAUSE) => {}
                    }
                }
            }
        }
    }
}

fn tell_each(watchers: &mut Vec<(u64, Sender<Frame>)>, frame: &Frame) {
    watchers.retain(|(_, to)| {
        to.try_send(Frame::new(frame.kind, frame.body.clone()))
            .is_ok()
    });
}

fn is_eagain_text(text: &str) -> bool {
    text.contains("os error 35")
        || text.contains("os error 11")
        || text.contains("Resource temporarily unavailable")
}

#[cfg(test)]
#[path = "tests/host.rs"]
mod tests;
