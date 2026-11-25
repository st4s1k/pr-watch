//! The host: one process per session. It runs the command in a hidden terminal (portable-pty), keeps the terminal's
//! screen (vt100) and answers on the session's socket: attach and detach, keys, the window's size, a message, the
//! screen, and what the session is. It ends with the command.
use std::io::{Read, Write};
use std::num::NonZeroU16;
use std::process::ExitCode;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use portable_pty::{native_pty_system, ChildKiller, CommandBuilder, MasterPty, PtySize};
use serde_json::json;
use tokio::io::{split, AsyncWriteExt};
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};

use super::endpoint::{Duplex, Listener};
use super::frame::{Frame, Kind, PROTOCOL};
use super::last::LastScreens;
use super::HostError;
use crate::log::Logs;
use crate::statedir::StateDir;
use crate::wire::{split_command, Args};
use crate::{clock, log};

const START_SIZE: (u16, u16) = (80, 24);

/// What the session was started for; shown by `prw sessions`.
#[derive(Clone)]
struct Meta {
    id: String,
    job: String,
    ticket: String,
    pr: String,
    since: String,
    command: Vec<String>,
}

/// The terminal, its screen and the windows that watch it.
struct Terminal {
    master: Box<dyn MasterPty + Send>,
    killer: Box<dyn ChildKiller + Send + Sync>,
    keys: Box<dyn Write + Send>,
    screen: vt100::Parser,
    watchers: Vec<(u64, UnboundedSender<Frame>)>,
    count: u64,
}

type Shared = Arc<Mutex<Terminal>>;

fn lock(shared: &Shared) -> MutexGuard<'_, Terminal> {
    shared
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn nonzero(n: u16) -> NonZeroU16 {
    NonZeroU16::new(n).unwrap_or(NonZeroU16::MIN)
}

impl Terminal {
    /// Sizes the terminal to `cols` x `rows` and gives the size it had.
    fn resize(&mut self, cols: u16, rows: u16) -> (u16, u16) {
        let (was_rows, was_cols) = self.screen.screen().size();
        let size = PtySize {
            rows: rows.max(1),
            cols: cols.max(1),
            pixel_width: 0,
            pixel_height: 0,
        };
        let _ = self.master.resize(size);
        self.screen.set_size(nonzero(rows), nonzero(cols));
        (was_cols.get(), was_rows.get())
    }

    fn type_in(&mut self, bytes: &[u8]) {
        let _ = self.keys.write_all(bytes);
        let _ = self.keys.flush();
    }

    fn tell(&mut self, frame: &Frame) {
        self.watchers
            .retain(|(_, to)| to.send(Frame::new(frame.kind, frame.body.clone())).is_ok());
    }

    /// The screen as lines, without the empty rows below the last one that has text.
    fn lines(&self) -> Vec<String> {
        let (rows, cols) = self.screen.screen().size();
        let mut lines: Vec<String> = self
            .screen
            .screen()
            .rows(0, cols.get())
            .map(|row| row.trim_end().to_string())
            .collect();
        debug_assert!(lines.len() <= usize::from(rows.get()));
        while lines.last().is_some_and(String::is_empty) {
            lines.pop();
        }
        lines
    }
}

/// `pr-watch-session <id> [--state-dir <dir>] [--job ..] [--ticket ..] [--pr ..] -- <command>`
pub fn run(raw: &[String]) -> ExitCode {
    let (head, command) = split_command(raw);
    let parsed = Args::parse(head).and_then(|args| {
        let state_dir = StateDir::find(args.flag("--state-dir")).map_err(crate::wire::usage)?;
        Ok((args, state_dir))
    });
    let Ok((args, state_dir)) = parsed else {
        return ExitCode::from(2);
    };
    Logs::new(&state_dir).init();
    let (Some(id), false) = (args.words().first().copied(), command.is_empty()) else {
        log::action("host: needs an id and a command");
        return ExitCode::from(2);
    };
    let meta = Meta {
        id: id.to_string(),
        job: args.flag("--job").unwrap_or_default().to_string(),
        ticket: args.flag("--ticket").unwrap_or_default().to_string(),
        pr: args.flag("--pr").unwrap_or_default().to_string(),
        since: clock::stamp(clock::now()),
        command: command.to_vec(),
    };
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(why) => {
            log::action(&format!("host {id}: no runtime: {why}"));
            return ExitCode::from(2);
        }
    };
    match runtime.block_on(Host::new(&state_dir).serve(meta)) {
        Ok(code) => ExitCode::from(code),
        Err(why) => {
            log::action(&format!("host {id}: {why}"));
            ExitCode::from(2)
        }
    }
}

/// The host of one session, run for one state folder.
struct Host<'a> {
    state: &'a StateDir,
}

impl<'a> Host<'a> {
    fn new(state: &'a StateDir) -> Self {
        Self { state }
    }

    async fn serve(&self, meta: Meta) -> Result<u8, HostError> {
        let pair = native_pty_system()
            .openpty(PtySize {
                rows: START_SIZE.1,
                cols: START_SIZE.0,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|why| HostError::NoPty(why.to_string()))?;
        let mut command = CommandBuilder::new(&meta.command[0]);
        command.args(&meta.command[1..]);
        if let Ok(folder) = std::env::current_dir() {
            command.cwd(folder);
        }
        command.env("TERM", "xterm-256color");
        let mut child = pair
            .slave
            .spawn_command(command)
            .map_err(|why| HostError::CannotRun {
                command: meta.command[0].clone(),
                why: why.to_string(),
            })?;
        drop(pair.slave);
        let mut output = pair
            .master
            .try_clone_reader()
            .map_err(|why| HostError::NoReader(why.to_string()))?;
        let terminal: Shared = Arc::new(Mutex::new(Terminal {
            keys: pair
                .master
                .take_writer()
                .map_err(|why| HostError::NoWriter(why.to_string()))?,
            master: pair.master,
            killer: child.clone_killer(),
            screen: vt100::Parser::new(nonzero(START_SIZE.1), nonzero(START_SIZE.0), 0),
            watchers: Vec::new(),
            count: 0,
        }));
        let mut listener = Listener::bind(self.state, &meta.id).map_err(|why| HostError::Io {
            step: "the session socket is not made",
            why,
        })?;

        let (ended, mut ends) = unbounded_channel::<()>();
        let drawn = terminal.clone();
        std::thread::spawn(move || {
            let mut chunk = [0u8; 8192];
            while let Ok(n) = output.read(&mut chunk) {
                if n == 0 {
                    break;
                }
                let mut terminal = lock(&drawn);
                terminal.screen.process(&chunk[..n]);
                terminal.tell(&Frame::new(Kind::Output, &chunk[..n]));
            }
            let _ = ended.send(());
        });

        loop {
            tokio::select! {
                _ = ends.recv() => break,
                Ok(conn) = listener.accept() => {
                    tokio::spawn(serve(conn, terminal.clone(), meta.clone()));
                }
            }
        }
        let status = child.wait().ok();
        let code = status.as_ref().map_or(1, |status| status.exit_code());
        let how = status.map_or_else(
            || "its end could not be read".to_string(),
            |s| s.to_string(),
        );
        LastScreens::new(self.state).keep(&meta.id, &screen(&terminal), &how, clock::now());
        lock(&terminal).tell(&Frame::new(Kind::Exit, code.to_string()));
        tokio::time::sleep(Duration::from_millis(200)).await;
        listener.close();
        Ok(u8::try_from(code).unwrap_or(1))
    }
}

/// One connection: the hello, then requests until it closes; an attach keeps it for the live output.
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
            Kind::Screen => reply(&screen(&terminal)),
            Kind::Send => {
                message(&terminal, &request.body).await;
                reply(&json!({"sent": true}))
            }
            Kind::Press => {
                lock(&terminal).type_in(&request.body);
                reply(&json!({"pressed": true}))
            }
            Kind::End => {
                let _ = lock(&terminal).killer.kill();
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
                    attach(conn, &terminal, cols, rows).await;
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

fn screen(terminal: &Shared) -> serde_json::Value {
    let terminal = lock(terminal);
    let (rows, cols) = terminal.screen.screen().size();
    json!({
        "cols": cols.get(), "rows": rows.get(), "lines": terminal.lines(),
        "ansi": terminal.screen.screen().contents_formatted(),
    })
}

/// A message typed in as a line: pasted when the program asks for pastes, then Enter.
async fn message(terminal: &Shared, text: &[u8]) {
    {
        let mut terminal = lock(terminal);
        if terminal.screen.screen().bracketed_paste() {
            terminal.type_in(&[b"\x1b[200~", text, b"\x1b[201~"].concat());
        } else {
            terminal.type_in(text);
        }
    }
    tokio::time::sleep(Duration::from_millis(150)).await;
    lock(terminal).type_in(b"\r");
}

/// A window attaches: it gets the screen copy, then the live output, and its keys and sizes reach the terminal.
async fn attach(conn: Box<dyn Duplex>, terminal: &Shared, cols: u16, rows: u16) {
    let (mut from, mut to) = split(conn);
    let (live, mut frames) = unbounded_channel::<Frame>();
    let id = {
        let mut terminal = lock(terminal);
        terminal.resize(cols, rows);
        let _ = live.send(Frame::new(
            Kind::Replay,
            terminal.screen.screen().state_formatted(),
        ));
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
    });
    while let Ok(Some(frame)) = Frame::read_async(&mut from).await {
        match frame.kind {
            Kind::Keys => lock(terminal).type_in(&frame.body),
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
