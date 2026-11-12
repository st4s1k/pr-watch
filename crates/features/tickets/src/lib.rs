//! My tickets: the state tables of a ticket's step and its question, the check's Jira read, Jira moves and the tab's
//! answer.
#![deny(clippy::wildcard_enum_match_arm)]
mod answer;
pub mod asks;
mod auto;
mod autofix;
mod back;
mod branches;
mod button;
mod card;
mod changes;
mod claims;
mod cleanup;
mod codenames;
mod columns;
mod comments;
mod decisions;
mod dialog;
mod draft;
mod drafts;
mod ended;
pub mod event;
mod finish;
mod firstpr;
mod flow;
pub use flow::TABLE as STEP_TABLE;
mod forreview;
mod goon;
mod instructions;
mod late;
mod left;
mod longanswer;
mod mine;
mod mirror;
mod moves;
mod mysession;
mod order;
mod others;
mod parts;
mod path;
mod pick;
mod pickcode;
mod plan;
mod points;
mod prs;
mod prstand;
pub mod question;
mod questioncopy;
mod read;
mod remind;
mod repomove;
mod round;
mod say;
mod stage;
mod startfiles;
mod statuses;
mod statusfolds;
mod stay;
mod step;
mod storyline;
mod storymap;
mod storystart;
mod storywork;
mod strays;
mod testing;
pub mod ticket;
mod triage;
mod unsent;
mod view;
mod waiting;
mod who;
mod words;
mod work;

use std::path::Path;
use std::time::Instant;

use prw_core::check::Place;
use prw_core::jira::{Fail, Jira};
use prw_core::store::Connection;
use prw_core::table::Registry;
use prw_core::{clock, log};
use prw_errors::Report;
use prw_sessions::keys::Keys;
use serde_json::Value;

pub use answer::send as send_answer;
pub use autofix::flip as fully_automatic;
pub use button::stopped;
pub use changes::{add as add_instruction, edit as edit_instruction, remove as remove_instruction};
pub use claims::{claim, held, own, unclaim};
pub use comments::listed as comments;
pub use decisions::ask_architect;
pub use dialog::choose as choose_in_window;
pub use draft::read as draft;
pub use firstpr::{open as open_first_pr, Given as FirstPr};
pub use forreview::start_lines as review_start_lines;
pub use instructions::listed as instructions;
pub use left::{keep_sprint, stop as left};
pub use mine::choose as choose_mine;
pub use moves::answer as move_answer;
pub use mysession::start as start_mine;
pub use others::card;
pub use others::{answer as answer_question, decision};
pub use repomove::{move_repo, Restart};
pub use round::{lines as round_lines, press as press_round, One as Asked};
pub use statuses::shown as jira_moves;
pub use storymap::of as story_map;
pub use storystart::{start, stop};
use ticket::Ticket;
pub use ticket::STALE;
pub use view::{answer, groups_of};
pub use words::{
    ask, asked as open_question, decided, question, step as say_step, ticket_needed,
    ticket_needed_done, unask,
};
pub use work::resume;

/// Build it: one move by you with the page's version, then the plan session's conversation goes on as the build.
pub fn build_it(
    state_dir: &Path,
    reg: &Registry,
    conn: &mut Connection,
    key: &str,
    version: &Value,
    now: i64,
) -> Result<String, String> {
    let (ok, line) =
        Ticket::of(conn, key).press((conn, reg), event::StepEvent::BuildIt, version, now);
    if !ok {
        return Err(line);
    }
    if let (Some(base), Some(here)) = (
        firstpr::base_named(state_dir, key),
        work::work_of(conn, key),
    ) {
        here.on_base(&base, key);
    }
    work::build_session(state_dir, conn, key)
}

pub fn register(registry: &mut Registry) {
    registry.add(step::table());
    registry.add(question::table());
    registry.add_step(Place::Before, storyline::write);
}

/// The check's Jira read, its last step: how it went, for the check's steps.
pub struct Step {
    /// `done`, `failed` or `skipped`.
    pub state: &'static str,
    pub summary: String,
    /// What it did, one line each, and whether it is amber.
    pub lines: Vec<(String, bool)>,
    pub seconds: f64,
}

impl Step {
    fn skipped(summary: &str) -> Step {
        Step {
            state: "skipped",
            summary: summary.into(),
            lines: Vec::new(),
            seconds: 0.0,
        }
    }
}

const SOURCE: &str = "tickets";

fn failed_read(
    state_dir: &Path,
    conn: &mut Connection,
    fail: &Fail,
    now: i64,
    began: Instant,
) -> Step {
    let mut data = read::kept(conn);
    data["failedAt"] = Value::String(clock::stamp(now));
    data["refused"] = Value::Bool(matches!(fail, Fail::Refused(_)));
    read::keep_read(conn, &data);
    let mut error = Report::new(SOURCE, "error", "My tickets' read of Jira failed");
    error.detail = Some(fail.to_string());
    error.fix_hint = Some("It is tried again at the next check.".into());
    prw_errors::report(state_dir, &error);
    Step {
        state: "failed",
        summary: "Jira did not answer".into(),
        lines: vec![(fail.to_string(), true)],
        seconds: began.elapsed().as_secs_f64(),
    }
}

/// The Jira read of one check: your tickets and their family, kept; then the Jira moves of each point reached.
#[allow(clippy::disallowed_methods)] // stray until app-root
pub fn check(state_dir: &Path, reg: &Registry, conn: &mut Connection, now: i64) -> Step {
    let began = Instant::now();
    goon::run(state_dir, conn, now);
    let jira = match Jira::open(state_dir) {
        Ok(jira) => jira,
        Err(Fail::NoLogin(why)) => {
            return Step::skipped(if why.starts_with("no Jira site") {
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
    lines.extend(late::run(state_dir, reg, conn, now));
    lines.extend(strays::end(state_dir, conn, &data, now));
    lines.extend(remind::run(state_dir, reg, conn, now));
    let count = data["rows"].as_array().map_or(0, Vec::len);
    log::action(&format!(
        "tickets: {count} tickets read from Jira, {} moves",
        lines.len()
    ));
    Step {
        state: "done",
        summary: format!("{count} tickets"),
        lines: lines.into_iter().map(|line| (line, false)).collect(),
        seconds: began.elapsed().as_secs_f64(),
    }
}

/// The tab opened: Jira is read again when the kept read is older than one minute, the moves left to the next check.
#[allow(clippy::disallowed_methods)] // stray until app-root
pub fn opened(state_dir: &Path, conn: &mut Connection, now: i64) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tables_are_whole() {
        let mut registry = Registry::default();
        register(&mut registry);
        assert_eq!(registry.names(), ["step", "question"]);
        for table in registry.tables() {
            table.check().unwrap();
        }
    }
}
