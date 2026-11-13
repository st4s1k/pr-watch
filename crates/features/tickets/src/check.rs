//! The Jira read of one check: your tickets and their family, kept, then the Jira moves of each point reached; and
//! the read when the tab opens.
use std::time::Instant;

use prw_core::jira::{Fail, Jira};
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::Registry;
use prw_core::{clock, log};
use prw_errors::Report;
use prw_pr::check::JiraStep;
use prw_sessions::keys::Keys;
use serde_json::Value;

use crate::{
    auto, back, branches, columns, ended, flow, goon, moves, parts, read, remind, strays, testing,
    ticket, triage,
};

const SOURCE: &str = "tickets";

fn failed_read(
    state_dir: &StateDir,
    conn: &mut Connection,
    fail: &Fail,
    now: i64,
    began: Instant,
) -> JiraStep {
    let mut data = read::kept(conn);
    data["failedAt"] = Value::String(clock::stamp(now));
    data["refused"] = Value::Bool(matches!(fail, Fail::Refused(_)));
    read::keep_read(conn, &data);
    let mut error = Report::new(SOURCE, "error", "My tickets' read of Jira failed");
    error.detail = Some(fail.to_string());
    error.fix_hint = Some("It is tried again at the next check.".into());
    prw_errors::report(state_dir, &error);
    JiraStep {
        state: "failed",
        summary: "Jira did not answer".into(),
        lines: vec![(fail.to_string(), true)],
        seconds: began.elapsed().as_secs_f64(),
    }
}

/// The Jira read of one check: your tickets and their family, kept; then the Jira moves of each point reached.
#[allow(clippy::disallowed_methods)] // stray until app-root
pub fn check(state_dir: &StateDir, reg: &Registry, conn: &mut Connection, now: i64) -> JiraStep {
    let began = Instant::now();
    goon::run(state_dir, conn, now);
    let jira = match Jira::open(state_dir) {
        Ok(jira) => jira,
        Err(Fail::NoLogin(why)) => {
            return JiraStep::skipped(if why.starts_with("no Jira site") {
                "not set up"
            } else {
                "no Jira login: run `prw jira login`"
            })
        }
        Err(fail) => return failed_read(state_dir, conn, &fail, now, began),
    };
    let testing = testing::names(state_dir, conn, &jira);
    let data = match read::fetch(&jira, &read::kept(conn), now, &testing) {
        Ok(data) => data,
        Err(fail) => return failed_read(state_dir, conn, &fail, now, began),
    };
    read::keep_read(conn, &data);
    columns::follow(state_dir, conn, &jira, &data, now);
    Keys { state_dir, conn }.renew(&data);
    prw_errors::recovered(state_dir, SOURCE);
    let mut lines = branches::look(state_dir, conn, &data);
    lines.extend(moves::follow(state_dir, conn, &jira, &data, now));
    lines.extend(flow::follow(state_dir, reg, conn, &data, now));
    lines.extend(auto::follow(state_dir, reg, conn, &data, now));
    lines.extend(ended::follow(state_dir, conn, &data, now));
    lines.extend(parts::follow(state_dir, conn, &data));
    lines.extend(back::follow(state_dir, conn, &jira, &data));
    lines.extend(triage::follow(state_dir, conn, &jira, &data, now));
    lines.extend(ticket::finish_late(state_dir, reg, conn, now));
    lines.extend(strays::end(state_dir, conn, &data, now));
    lines.extend(remind::run(state_dir, reg, conn, now));
    let count = data["rows"].as_array().map_or(0, Vec::len);
    log::action(&format!(
        "tickets: {count} tickets read from Jira, {} moves",
        lines.len()
    ));
    JiraStep {
        state: "done",
        summary: format!("{count} tickets"),
        lines: lines.into_iter().map(|line| (line, false)).collect(),
        seconds: began.elapsed().as_secs_f64(),
    }
}

/// The tab opened: Jira is read again when the kept read is older than one minute, the moves left to the next check.
#[allow(clippy::disallowed_methods)] // stray until app-root
pub fn opened(state_dir: &StateDir, conn: &mut Connection, now: i64) {
    let kept = read::kept(conn);
    let young = kept["at"]
        .as_str()
        .and_then(clock::parse)
        .is_some_and(|at| now - at < 60)
        && kept["failedAt"].is_null();
    if young {
        return;
    }
    let began = Instant::now();
    if let Ok(jira) = Jira::open(state_dir) {
        let testing = testing::names(state_dir, conn, &jira);
        match read::fetch(&jira, &read::kept(conn), now, &testing) {
            Ok(data) => read::keep_read(conn, &data),
            Err(fail) => {
                failed_read(state_dir, conn, &fail, now, began);
            }
        }
    }
}
