use std::future::Future;
use std::pin::Pin;

use serde_json::Value;
use tokio::sync::mpsc::Receiver;

use crate::session::start::{Job, Setup};
use crate::session::{Attached, ClientError, Life, StartError};
use prw_types::sessionid::SessionId;

pub type Attaching = Pin<
    Box<dyn Future<Output = Result<(Box<dyn Attached>, Receiver<Vec<u8>>), ClientError>> + Send>,
>;

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
pub trait Sessions: Send + Sync {
    fn start<'a>(
        &self,
        id: &SessionId,
        job: &'a Job<'a>,
        setup: &Setup,
        command: &[String],
    ) -> Result<(), StartError>;
    fn send(&self, id: &SessionId, text: &str) -> Result<(), ClientError>;
    fn press(&self, id: &SessionId, keys: &[u8]) -> Result<(), ClientError>;
    fn screen(&self, id: &SessionId) -> Result<Value, ClientError>;
    fn screen_since(&self, id: &SessionId, since: &str) -> Result<Value, ClientError>;
    fn info(&self, id: &SessionId) -> Result<Value, ClientError>;
    fn end(&self, id: &SessionId) -> Result<(), ClientError>;
    fn list(&self) -> Vec<Value>;
    fn resize(&self, id: &SessionId, cols: u16, rows: u16) -> Result<(u16, u16), ClientError>;
    fn attach(&self, id: &str, cols: u16, rows: u16) -> Attaching;
}

impl dyn Sessions + '_ {
    pub fn life(&self, id: &SessionId) -> Life {
        Life::of(&self.info(id))
    }
}
