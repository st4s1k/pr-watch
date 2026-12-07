use prw_store::store::Connection;
use serde_json::{json, Value};

const TOASTS: i64 = 15 * 60;

pub struct ErrorSlice<'a>(&'a Connection);

impl<'a> ErrorSlice<'a> {
    pub fn of(conn: &'a Connection) -> Self {
        Self(conn)
    }

    pub fn read(&self, now: i64) -> Option<Value> {
        let records = prw_errors::Record::list(self.0, true).ok()?;
        let (open, worst) = prw_errors::Record::summary(&records);
        let notices = prw_errors::Record::notices(&records, now - TOASTS);
        Some(json!({"errors": {"open": open, "worst": worst}, "notices": notices}))
    }
}
