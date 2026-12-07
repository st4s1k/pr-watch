use serde_json::Value;

use crate::session::start::{Job, Setup};
use crate::session::{ClientError, StartError};
use prw_types::sessionid::SessionId;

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
}
