use serde_json::Value;

use crate::session::start::{Job, Setup};
use crate::session::{ClientError, StartError};

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
pub trait Sessions: Send + Sync {
    fn start<'a>(
        &self,
        id: &str,
        job: &'a Job<'a>,
        setup: &Setup,
        command: &[String],
    ) -> Result<(), StartError>;
    fn send(&self, id: &str, text: &str) -> Result<(), ClientError>;
    fn press(&self, id: &str, keys: &[u8]) -> Result<(), ClientError>;
    fn screen(&self, id: &str) -> Result<Value, ClientError>;
    fn screen_since(&self, id: &str, since: &str) -> Result<Value, ClientError>;
    fn info(&self, id: &str) -> Result<Value, ClientError>;
    fn end(&self, id: &str) -> Result<(), ClientError>;
    fn list(&self) -> Vec<Value>;
}
