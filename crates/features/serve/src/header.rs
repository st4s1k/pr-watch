//! The header's parts of /api/status: the watcher and its chip, Auto review's switch with its limits and hours,
//! Auto-rebase, the Errors and Sessions badges, the toasts of new errors, the look and What's new. A part that cannot
//! be read is left out, never shown as nothing: the page keeps what it had.
use prw_core::clock;
use prw_core::config::Settings;
use prw_core::store::Connection;
use prw_loop::Timing;
use prw_settings::{fields, headerview};
use serde_json::{json, Value};

use crate::app::Shared;
use crate::errorslice::ErrorSlice;
use crate::routes::look;

pub fn add(shared: &Shared, conn: &Connection, answer: &mut Value) {
    let (state_dir, now) = (&shared.state_dir, clock::now());
    let (timing, minutes) = (Timing::read(state_dir), clock::local_minutes(now));
    let rules = fields::page();
    let mut watcher = shared.watcher.status();
    watcher["intervalRules"] =
        json!({"check": rules["check_interval"], "after": rules["after_hours_interval"]});
    answer["health"] = prw_loop::health(&watcher);
    answer["watcher"] = watcher;
    let today = prw_reviews::Day::started(conn, now).unwrap_or(0);
    answer["autoReview"] = headerview::auto_review(state_dir, today, minutes, timing.after_hours());
    answer["background"] = prw_reviews::View::background(conn, state_dir);
    let mut running: Vec<String> = prw_sessions::page::solving(conn)
        .map(|solving| solving.into_keys().collect())
        .unwrap_or_default();
    running.sort();
    answer["autoRebase"] =
        json!({"on": Settings::of(state_dir).auto_rebase(), "running": running, "summary": null});
    if let Some(errors) = ErrorSlice::of(conn).read(now) {
        answer["errors"] = errors["errors"].clone();
        answer["notices"] = errors["notices"].clone();
    }
    if let Ok(badge) = prw_sessions::view::badge(state_dir, conn) {
        answer["sessions"] = badge;
    }
    let ui = look(shared);
    answer["whatsNewSeen"] = ui["whatsNewSeen"].clone();
    answer["ui"] = ui;
}
