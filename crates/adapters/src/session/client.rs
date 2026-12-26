use prw_types::sessionid::SessionId;
use prw_types::statedir::StateDir;
use std::io;
use std::sync::{mpsc, OnceLock};
use std::time::Duration;

use serde_json::Value;
use tokio::io::AsyncWriteExt;
use tokio::runtime::{Builder, Runtime};
use tokio::time::timeout;

use super::endpoint::{Connector, Endpoint};
use super::frame::{Frame, Kind};
use prw_core::session::ClientError;

const LIMIT: Duration = Duration::from_secs(10);
const LIMIT_STAND_IN: &str = "PRW_HOST_LIMIT_MS";

#[cfg(test)]
static BUILT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

pub struct Client<'a> {
    state: &'a StateDir,
    limit: Duration,
}

impl<'a> Client<'a> {
    pub fn new(state: &'a StateDir) -> Self {
        let limit = std::env::var(LIMIT_STAND_IN)
            .ok()
            .and_then(|ms| ms.parse().ok())
            .map_or(LIMIT, Duration::from_millis);
        Self::within(state, limit)
    }

    fn within(state: &'a StateDir, limit: Duration) -> Self {
        Self { state, limit }
    }

    #[cfg(test)]
    fn runtimes_built() -> usize {
        BUILT.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn runtime() -> io::Result<&'static Runtime> {
        static RUNTIME: OnceLock<io::Result<Runtime>> = OnceLock::new();
        RUNTIME
            .get_or_init(|| {
                #[cfg(test)]
                BUILT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                Builder::new_multi_thread()
                    .worker_threads(1)
                    .thread_name("prw-session-ask")
                    .enable_all()
                    .build()
            })
            .as_ref()
            .map_err(|why| io::Error::new(why.kind(), why.to_string()))
    }

    fn ask(&self, id: &SessionId, request: Frame) -> Result<Value, ClientError> {
        let broken = |why| ClientError::Session {
            id: id.to_string(),
            why,
        };
        let (state, asked, limit) = (self.state.clone(), id.clone(), self.limit);
        let (said, heard) = mpsc::sync_channel(1);
        Self::runtime().map_err(broken)?.spawn(async move {
            let answer = Client::within(&state, limit)
                .in_time(&asked, &request)
                .await;
            if said.send(answer).is_err() {
                tracing::debug!(id = %asked, "session client dropped before receiving answer");
            }
        });
        heard.recv().unwrap_or_else(|_| {
            Err(broken(io::Error::other(
                "the ask stopped without an answer",
            )))
        })
    }

    async fn in_time(&self, id: &SessionId, request: &Frame) -> Result<Value, ClientError> {
        timeout(self.limit, self.exchange(id, request))
            .await
            .unwrap_or_else(|_| {
                let silent = format!("no answer in {:?}", self.limit);
                Err(ClientError::Session {
                    id: id.to_string(),
                    why: io::Error::new(io::ErrorKind::TimedOut, silent),
                })
            })
    }

    async fn exchange(&self, id: &SessionId, request: &Frame) -> Result<Value, ClientError> {
        let mut conn = Connector::new(self.state)
            .connect_async(id.as_str())
            .await
            .map_err(|why| match why.kind() {
                io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused => {
                    ClientError::NotRunning(id.to_string())
                }
                _ => ClientError::Session {
                    id: id.to_string(),
                    why,
                },
            })?;
        let broken = |why| ClientError::Session {
            id: id.to_string(),
            why,
        };
        conn.write_all(&Frame::hello().bytes())
            .await
            .map_err(broken)?;
        match Frame::read_async(&mut conn).await.map_err(broken)? {
            Some(hello) if hello.kind == Kind::Hello => {
                if hello.protocol() < request.kind.asked_since() {
                    return Err(ClientError::Older(id.to_string()));
                }
            }
            _ => return Err(ClientError::NotAHost(id.to_string())),
        }
        conn.write_all(&request.bytes()).await.map_err(broken)?;
        let answer = Frame::read_async(&mut conn)
            .await
            .map_err(broken)?
            .ok_or_else(|| ClientError::NoAnswer(id.to_string()))?;
        serde_json::from_slice(&answer.body).map_err(|why| ClientError::BadAnswer {
            id: id.to_string(),
            why,
        })
    }

    pub fn info(&self, id: &SessionId) -> Result<Value, ClientError> {
        self.ask(id, Frame::new(Kind::Info, Vec::new()))
    }

    pub fn screen(&self, id: &SessionId) -> Result<Value, ClientError> {
        self.ask(id, Frame::new(Kind::Screen, Vec::new()))
    }

    pub fn screen_with_history(&self, id: &SessionId, since: &str) -> Result<Value, ClientError> {
        self.ask(id, Frame::new(Kind::Screen, format!("since:{since}")))
    }

    pub fn resize(&self, id: &SessionId, cols: u16, rows: u16) -> Result<(u16, u16), ClientError> {
        let was = self.ask(id, Frame::size(Kind::Resize, cols, rows))?;
        let part = |name: &str| was[name].as_u64().and_then(|n| u16::try_from(n).ok());
        match (part("cols"), part("rows")) {
            (Some(cols), Some(rows)) => Ok((cols, rows)),
            _ => Err(ClientError::NoAnswer(id.to_string())),
        }
    }

    pub fn send(&self, id: &SessionId, text: &str) -> Result<(), ClientError> {
        let answer = self.ask(id, Frame::new(Kind::Send, text))?;
        check_taken(id, &answer)
    }

    pub fn press(&self, id: &SessionId, keys: &[u8]) -> Result<(), ClientError> {
        let answer = self.ask(id, Frame::new(Kind::Press, keys))?;
        check_taken(id, &answer)
    }

    pub fn end(&self, id: &SessionId) -> Result<(), ClientError> {
        self.ask(id, Frame::new(Kind::End, Vec::new())).map(|_| ())
    }

    pub fn list(&self) -> Vec<Value> {
        let mut live = Vec::new();
        for raw in Endpoint::new(self.state).ids() {
            let Ok(id) = raw.parse::<SessionId>() else {
                continue;
            };
            if let Ok(session) = self.info(&id) {
                live.push(session);
            }
        }
        live
    }
}

fn check_taken(id: &SessionId, answer: &Value) -> Result<(), ClientError> {
    if answer
        .get("refused")
        .is_some_and(|value| !value.is_null() && *value != Value::Bool(false))
    {
        return Err(ClientError::NotTakingInput(id.to_string()));
    }
    Ok(())
}

#[cfg(test)]
#[path = "tests/client.rs"]
mod tests;
