//! What a reference-repo sync tells outside refs.json: its failure and its end in the Errors panel, and the lock that
//! lets one sync run at a time.
use std::fs;

use prw_core::statedir::StateDir;
use prw_core::store;
use serde_json::Value;

use crate::refs::STATE;

/// The Errors panel hears of a failed fetch, and of its end: a failure is a warning while the last good fetch can be
/// read, an error when there is none.
pub(crate) fn told(state_dir: &StateDir, record: &Value) {
    let source = source(record["name"].as_str().unwrap_or_default());
    let name = record["name"].as_str().unwrap_or_default();
    let Some(why) = record["error"].as_str() else {
        return prw_errors::recovered(state_dir, &source);
    };
    let reads = !record["sha"].is_null();
    let meanwhile = if reads {
        "Reviews read its last good fetch."
    } else {
        "Reviews cannot read it."
    };
    let mut error = prw_errors::Report::new(
        &source,
        if reads { "warning" } else { "error" },
        &format!("{name}: {why}"),
    );
    error.detail = record["path"].as_str().map(String::from);
    error.repo = Some(name.to_string());
    error.fix_hint = Some(format!(
        "{meanwhile} Check the folder and its access to origin, then ⚙ Settings → Reference repos → Fetch now."
    ));
    error.recovers = true;
    prw_errors::report(state_dir, &error);
}

const SOURCE: &str = "reference repos:";

fn source(name: &str) -> String {
    format!("{SOURCE}{name}")
}

/// A reference repo taken out of the settings fails no more: its record closes.
pub(crate) fn close_removed(state_dir: &StateDir, kept: &[(String, String)]) {
    let Ok(conn) = store::open(&state_dir.db()) else {
        return;
    };
    for record in prw_errors::list(&conn, false).unwrap_or_default() {
        let gone = record.source.starts_with(SOURCE)
            && !kept.iter().any(|(_, name)| source(name) == record.source);
        if gone {
            prw_errors::recovered(state_dir, &record.source);
        }
    }
}

/// The sync's lock, held until it is dropped; none when the lock file cannot be made (the sync goes on without).
pub(crate) fn one_at_a_time(state_dir: &StateDir) -> Option<fs::File> {
    let file = fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(state_dir.join(format!("{STATE}.lock")))
        .ok()?;
    file.lock().ok()?;
    Some(file)
}
