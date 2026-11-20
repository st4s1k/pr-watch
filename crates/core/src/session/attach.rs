//! `prw attach`: your terminal in raw mode shows the session. Keys, output and the window's size are relayed; on
//! attach the host's screen copy comes first, so the screen shows at once. Ctrl-] or closing the window detaches
//! and the program goes on.
use crate::statedir::StateDir;
use std::io::{Read, Write};
use std::time::Duration;

use crossterm::terminal::{disable_raw_mode, enable_raw_mode, size};
use tokio::io::{split, AsyncWriteExt};
use tokio::sync::mpsc::unbounded_channel;

use super::endpoint::Connector;
use super::frame::{Frame, Kind};
use super::{AttachError, ClientError};

/// Ctrl-]: detach, as telnet's escape does.
const DETACH_KEY: u8 = 0x1d;

/// Puts the terminal back when attach ends, however it ends.
struct Raw;

impl Raw {
    fn on() -> Result<Raw, AttachError> {
        enable_raw_mode().map_err(|_| AttachError::NoTerminal)?;
        Ok(Raw)
    }
}

impl Drop for Raw {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
    }
}

/// Your terminal attached to the sessions of one state folder.
pub struct Attach<'a> {
    state: &'a StateDir,
}

impl<'a> Attach<'a> {
    pub fn new(state: &'a StateDir) -> Self {
        Self { state }
    }

    /// Shows session `id` until you detach or its program ends. Gives the program's exit code when it ended.
    pub fn run(&self, id: &str) -> Result<Option<i32>, AttachError> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|why| AttachError::Io {
                step: "the screen watcher did not start",
                why,
            })?;
        let result = runtime.block_on(self.watch(id));
        runtime.shutdown_background();
        result
    }

    async fn watch(&self, id: &str) -> Result<Option<i32>, AttachError> {
        let mut conn = Connector::new(self.state)
            .connect_async(id)
            .await
            .map_err(|_| ClientError::NotRunning(id.to_string()))?;
        let broken = |why| ClientError::Session {
            id: id.to_string(),
            why,
        };
        conn.write_all(&Frame::hello().bytes())
            .await
            .map_err(broken)?;
        let _host = Frame::read_async(&mut conn).await.map_err(broken)?;
        let (cols, rows) = size().map_err(|_| AttachError::NoTerminal)?;
        let raw = Raw::on()?;
        conn.write_all(&Frame::size(Kind::Attach, cols, rows).bytes())
            .await
            .map_err(broken)?;
        let (mut from, mut to) = split(conn);

        // Everything for the host goes through one writer: keys from stdin, and the window's size when it changes.
        let (up, mut outgoing) = unbounded_channel::<Frame>();
        let writing = tokio::spawn(async move {
            while let Some(frame) = outgoing.recv().await {
                if to.write_all(&frame.bytes()).await.is_err() {
                    break;
                }
            }
        });
        let keys = up.clone();
        std::thread::spawn(move || {
            let mut chunk = [0u8; 1024];
            let mut stdin = std::io::stdin().lock();
            while let Ok(n) = stdin.read(&mut chunk) {
                let typed = &chunk[..n];
                let detach = typed.contains(&DETACH_KEY);
                let before = typed.split(|key| *key == DETACH_KEY).next().unwrap_or(&[]);
                if !before.is_empty() && keys.send(Frame::new(Kind::Keys, before)).is_err() {
                    break;
                }
                if n == 0 || detach {
                    let _ = keys.send(Frame::new(Kind::Detach, Vec::new()));
                    break;
                }
            }
        });
        let sizes = tokio::spawn(async move {
            let mut last = (cols, rows);
            loop {
                tokio::time::sleep(Duration::from_millis(200)).await;
                match size() {
                    Ok(now) if now != last => {
                        last = now;
                        if up.send(Frame::size(Kind::Resize, now.0, now.1)).is_err() {
                            break;
                        }
                    }
                    _ => {}
                }
            }
        });

        let mut code = None;
        let mut stdout = std::io::stdout();
        while let Ok(Some(frame)) = Frame::read_async(&mut from).await {
            match frame.kind {
                Kind::Replay | Kind::Output => {
                    let _ = stdout.write_all(&frame.body);
                    let _ = stdout.flush();
                }
                Kind::Exit => {
                    code = String::from_utf8_lossy(&frame.body).parse().ok();
                    break;
                }
                _ => {}
            }
        }
        sizes.abort();
        writing.abort();
        drop(raw);
        println!();
        Ok(code)
    }
}
