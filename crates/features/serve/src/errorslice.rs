//! The errors slice: the Errors badge and the announcements of the last 15 minutes (the page's toasts).
use prw_core::store::Connection;
use serde_json::{json, Value};

/// How far back the toasts go: a page opened later than that toasts none of them.
const TOASTS: i64 = 15 * 60;

/// The error records of one db.
pub struct ErrorSlice<'a>(&'a Connection);

impl<'a> ErrorSlice<'a> {
    pub fn of(conn: &'a Connection) -> Self {
        Self(conn)
    }

    /// The Errors badge and the recent announcements; None when the records cannot be read.
    pub fn read(&self, now: i64) -> Option<Value> {
        let records = prw_errors::Record::list(self.0, true).ok()?;
        let (open, worst) = prw_errors::Record::summary(&records);
        let notices = prw_errors::Record::notices(&records, now - TOASTS);
        Some(json!({"errors": {"open": open, "worst": worst}, "notices": notices}))
    }
}
