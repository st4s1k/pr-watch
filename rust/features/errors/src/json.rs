//! A record as the page and the words say it (camelCase, stamps as text).
use prw_core::clock;
use serde_json::{json, Value};

use crate::records::{Occurrence, Record};

fn stamp(at: Option<i64>) -> Value {
    at.map_or(Value::Null, |at| json!(clock::stamp(at)))
}

/// One record as plain text: Copy details on the page.
pub fn text(record: &Record) -> String {
    let times = if record.count == 1 {
        "once".to_string()
    } else {
        format!("{} times", record.count)
    };
    let mut lines = vec![
        format!(
            "[{}] {}: {}",
            record.severity, record.source, record.message
        ),
        format!(
            "{times}, first seen {}, last seen {}{}{}",
            clock::stamp(record.first_seen),
            clock::stamp(record.last_seen),
            record.recovered_at.map_or(String::new(), |at| format!(
                ", recovered {}",
                clock::stamp(at)
            )),
            record.acknowledged_at.map_or(String::new(), |at| format!(
                ", acknowledged {}",
                clock::stamp(at)
            )),
        ),
        format!("Reported by {}", record.reporter),
    ];
    if let Some(hint) = &record.fix_hint {
        lines.push(format!("Fix: {hint}"));
    }
    if let Some(link) = &record.link {
        lines.push(format!("Link: {link}"));
    }
    if let Some(detail) = &record.detail {
        lines.push(format!("Detail:\n{detail}"));
    }
    lines.join("\n")
}

pub fn record(record: &Record) -> Value {
    json!({
        "id": record.id, "source": record.source, "severity": record.severity, "message": record.message,
        "detail": record.detail, "fixHint": record.fix_hint, "link": record.link, "repo": record.repo,
        "pr": record.pr, "reporter": record.reporter, "count": record.count,
        "firstSeen": clock::stamp(record.first_seen), "lastSeen": clock::stamp(record.last_seen),
        "recoveredAt": stamp(record.recovered_at), "acknowledged": record.acknowledged(),
        "acknowledgedAt": stamp(record.acknowledged_at), "back": record.back, "notice": record.notice,
        "noticeAt": stamp(record.notice_at), "failingSince": stamp(record.failing_since), "version": record.version, "text": text(record),
    })
}

pub fn occurrence(one: &Occurrence) -> Value {
    json!({
        "n": one.n, "at": clock::stamp(one.at), "id": one.id, "source": one.source, "severity": one.severity,
        "repo": one.repo, "message": one.message, "detail": one.detail,
    })
}

/// The announcements made after `since`, oldest first: the page's toasts (`notices`), in the notification's words.
pub fn notices(records: &[Record], since: i64) -> Vec<Value> {
    let mut found: Vec<&Record> = records
        .iter()
        .filter(|record| record.notice.is_some() && record.notice_at.is_some_and(|at| at > since))
        .collect();
    found.sort_by_key(|record| record.notice_at);
    found
        .into_iter()
        .map(|record| {
            let (text, _) = record.notice_words();
            json!({"id": record.id, "notice": record.notice, "at": stamp(record.notice_at), "severity": record.severity, "text": text})
        })
        .collect()
}
