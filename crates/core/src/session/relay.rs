//! A session's screen for something that is not a terminal, such as the page's: the same attach as `prw attach`, with
//! the output as bytes in a channel and the keys and the window's size sent in.
use crate::statedir::StateDir;

use tokio::io::{split, AsyncWriteExt};
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};

use super::endpoint::Connector;
use super::frame::{Frame, Kind};
use super::ClientError;

/// The way in: keys, the window's size, and the window closing (the program goes on).
pub struct Relay {
    up: UnboundedSender<Frame>,
}

impl Relay {
    /// Attaches to session `id` with a window of `cols` x `rows`: the way in, and the way out, which gives the host's
    /// screen copy first, then the live output, and ends when the session does or the way in closes.
    pub async fn open(
        state_dir: &StateDir,
        id: &str,
        cols: u16,
        rows: u16,
    ) -> Result<(Relay, UnboundedReceiver<Vec<u8>>), ClientError> {
        let mut conn = Connector::new(state_dir)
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
        conn.write_all(&Frame::size(Kind::Attach, cols, rows).bytes())
            .await
            .map_err(broken)?;
        let (mut from, mut to) = split(conn);
        let (up, mut outgoing) = unbounded_channel::<Frame>();
        tokio::spawn(async move {
            while let Some(frame) = outgoing.recv().await {
                if to.write_all(&frame.bytes()).await.is_err() {
                    break;
                }
            }
        });
        let (drawn, out) = unbounded_channel();
        tokio::spawn(async move {
            while let Ok(Some(frame)) = Frame::read_async(&mut from).await {
                match frame.kind {
                    Kind::Replay | Kind::Output => {
                        if drawn.send(frame.body).is_err() {
                            break;
                        }
                    }
                    Kind::Exit => break,
                    _ => {}
                }
            }
        });
        Ok((Relay { up }, out))
    }

    /// False when the session has ended.
    pub fn keys(&self, bytes: Vec<u8>) -> bool {
        self.up.send(Frame::new(Kind::Keys, bytes)).is_ok()
    }

    pub fn resize(&self, cols: u16, rows: u16) {
        let _ = self.up.send(Frame::size(Kind::Resize, cols, rows));
    }

    pub fn close(&self) {
        let _ = self.up.send(Frame::new(Kind::Detach, Vec::new()));
    }
}
