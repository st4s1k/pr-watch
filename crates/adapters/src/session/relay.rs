use prw_types::statedir::StateDir;

use tokio::io::{split, AsyncWriteExt};
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};

use super::endpoint::Connector;
use super::frame::{Frame, Kind};
use prw_core::session::{Attached, ClientError};

pub struct Relay {
    up: UnboundedSender<Frame>,
}

impl Relay {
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

impl Attached for Relay {
    fn keys(&self, bytes: Vec<u8>) -> bool {
        Relay::keys(self, bytes)
    }

    fn resize(&self, cols: u16, rows: u16) {
        Relay::resize(self, cols, rows);
    }

    fn close(&self) {
        Relay::close(self);
    }
}
