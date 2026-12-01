use serde_json::Value;

use crate::jira::{Fail, Worklog, Wrote};

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
pub trait JiraRest: Send + Sync {
    fn site(&self) -> String;
    fn me(&self) -> Result<String, Fail>;
    fn get(&self, path: &str) -> Result<Value, Fail>;
    fn text(&self, path: &str, accept: &str) -> Result<String, Fail>;
    fn bytes(&self, path: &str) -> Result<Vec<u8>, Fail>;
    fn search(&self, body: &Value) -> Result<Value, Fail>;
    fn post(&self, path: &str, body: &Value) -> Result<Value, Fail>;
    fn put(&self, path: &str, body: &Value) -> Result<Value, Fail>;
    fn log_work<'a>(&self, key: &str, work: &'a Worklog<'a>) -> Result<Wrote, Fail>;
    fn log_request(&self, key: &str, request: &Value) -> Result<Wrote, Fail>;
}
