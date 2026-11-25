// The counts in the Runners and Jobs titles (the maintainer, 2026-11-14, mockup section-stats): "N working" and "N paused",
// "N not running" in amber, each only above 0; the Jobs title "N running", "N paused"; a job clock not read counts in unread.
mod common;
use common::{saved, Tools};
use prw_dev::reader::{Kept, Moment};

use prw_dev::jobs::Jobs;
use prw_dev::read::jobs;
use prw_dev::rowstate::{RowState, LANES};
use serde_json::{json, Value};

fn say(facts: Vec<prw_dev::parts::Fact>) -> String {
    facts
        .iter()
        .map(|f| format!("{} {}", f.value, f.what))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The saved read with all five runners running in `state`
fn all_in(state: &str) -> Value {
    let mut r = saved();
    for lane in LANES {
        r["runners"][lane] = json!({"Ok": {"running": true, "state": state, "paused": null, "stopped": null, "bugs_wait": 0, "building": null, "ship": null}});
    }
    r["holds"]["pause"] = Value::Null;
    r["holds"]["lanes"] = json!({});
    r
}

#[test]
fn five_green_rows_read_five_working_and_nothing_more() {
    assert_eq!(say(RowState::counts(&all_in("Running"))), "5 working");
}

#[test]
fn one_paused_and_one_stopped_runner_read_two_working_one_paused_one_not_running() {
    let mut r = all_in("Running");
    r["holds"]["lanes"] = json!({"bugs": {"Ok": ""}});
    r["runners"]["tools"]["Ok"]["running"] = false.into();
    r["runners"]["tools"]["Ok"]["state"] = "Stopped".into();
    r["runners"]["refactor"]["Ok"]["state"] = "Waiting".into(); // grey: not counted
    assert_eq!(
        say(RowState::counts(&r)),
        "2 working 1 paused 1 not running"
    );
}

#[test]
fn jobs_with_one_running_and_one_paused_read_one_running_one_paused() {
    let mut rows = jobs(&saved());
    rows.iter_mut()
        .for_each(|j| (j.running, j.paused) = (false, false));
    assert_eq!(say(Jobs::counts(&rows)), "0 running", "no job running");
    (rows[0].running, rows[1].paused) = (true, true);
    assert_eq!(say(Jobs::counts(&rows)), "1 running 1 paused");
}

#[test]
fn a_job_row_with_a_why_adds_one_line_to_unread() {
    let t = Tools::new("jobs-why-unread");
    t.file("state/queue.log", "");
    t.file("state/groom-check.json", "{ not json");
    let mut made = json!({});
    Moment::now(t.path()).overlay(&mut Kept::default(), &mut made);
    let lines: Vec<&str> = made["unread"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|x| x.as_str())
        .collect();
    assert_eq!(
        lines
            .iter()
            .filter(|l| l.starts_with("Groom: state/groom-check.json does not parse"))
            .count(),
        1,
        "{lines:?}"
    );
}
