//! One notification for errors with one cause: gh logged out fails every repo's steps at once, and one notification says it.
use prw_core::store::Connection;
use rusqlite::params;

use crate::records::Record;
use crate::rules;

/// True when another error with the same cause, severity and announcement was announced just before: gh logged out
/// fails every repo's steps at once, and one notification says it. The record keeps its announcement (the page's toast).
pub(crate) fn shared_notice(conn: &Connection, record: &Record) -> bool {
    let Some(at) = record.notice_at else {
        return false;
    };
    let cause = rules::cause(&record.message);
    let Ok(mut found) = conn.prepare(
        "SELECT message FROM errors WHERE id != ?1 AND severity = ?2 AND notice = ?3 \
         AND notice_at BETWEEN ?4 AND ?5",
    ) else {
        return false;
    };
    found
        .query_map(
            params![
                record.id,
                record.severity,
                record.notice,
                at - rules::SAME_CAUSE,
                at + rules::SAME_CAUSE
            ],
            |row| row.get::<_, String>(0),
        )
        .is_ok_and(|rows| {
            rows.flatten()
                .any(|message| rules::cause(&message) == cause)
        })
}
