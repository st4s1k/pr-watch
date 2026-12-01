use prw_core::jira::{Fail, Wrote};
use serde_json::Value;

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
pub trait Tracker: Send + Sync {
    fn site(&self) -> String;
    fn myself(&self) -> Result<Value, Fail>;
    fn story(&self, key: &str, fields: &str) -> Result<Value, Fail>;
    fn comments(&self, key: &str) -> Result<Vec<Value>, Fail>;
    fn status_comment(&self, key: &str) -> Result<Option<Value>, Fail>;
    fn comment_by_id(&self, key: &str, id: &str) -> Result<Value, Fail>;
    fn comment(&self, key: &str, payload: &Value) -> Result<Value, Fail>;
    fn edit_comment(&self, key: &str, id: &str, payload: &Value) -> Result<Value, Fail>;
    fn transitions(&self, key: &str) -> Result<Value, Fail>;
    fn move_to(&self, key: &str, id: &str) -> Result<(), Fail>;
    fn people(&self, query: &str) -> Result<Value, Fail>;
    fn work_log(&self, key: &str, request: &Value) -> Result<Wrote, Fail>;
}
