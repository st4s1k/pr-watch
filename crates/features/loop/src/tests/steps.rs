use prw_store::power::{Power, ROW};

use super::*;

#[test]
fn a_check_the_loop_began_runs_for_the_power_until_the_loop_ends_it() {
    let dir = StateDir::new(std::env::temp_dir().join(format!("prw-steps-{}", std::process::id())));
    let began = clock::parse("2026-10-30T08:00:00Z").unwrap();
    Steps::new(&dir).begin(began);
    assert!(Power::of(&dir).checking(began + 60));
    Steps::new(&dir).failed("stopped", began + 30);
    assert!(!Power::of(&dir).checking(began + 60));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_failure_after_the_round_ended_keeps_its_end_and_its_steps() {
    let dir = StateDir::new(
        std::env::temp_dir().join(format!("prw-ended-failed-{}", std::process::id())),
    );
    let began = clock::parse("2026-10-30T08:00:00Z").unwrap();
    Steps::new(&dir).begin(began);
    Steps::new(&dir).failed("stopped", began + 30);
    Steps::new(&dir).failed("a check panicked", began + 500);
    let round = Steps::new(&dir).shown();
    assert_eq!(round["endedAt"], "2026-10-30T08:00:30Z");
    let summaries: Vec<&Value> = round["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| &one["summary"])
        .collect();
    assert_eq!(
        summaries,
        [&json!("stopped"), &json!(""), &json!(""), &json!("")]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_pause_after_the_round_ended_keeps_its_failed_step_and_its_end() {
    let dir = StateDir::new(
        std::env::temp_dir().join(format!("prw-ended-paused-{}", std::process::id())),
    );
    let began = clock::parse("2026-10-30T08:00:00Z").unwrap();
    Steps::new(&dir).begin(began);
    Steps::new(&dir).failed("stopped", began + 30);
    Steps::new(&dir).paused("no network", began + 500);
    let round = Steps::new(&dir).shown();
    assert_eq!(round["endedAt"], "2026-10-30T08:00:30Z");
    assert_eq!(round["steps"][0]["state"], "failed");
    assert_eq!(round["steps"][0]["summary"], "stopped");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_failure_with_no_round_on_file_writes_nothing() {
    let dir =
        StateDir::new(std::env::temp_dir().join(format!("prw-no-round-{}", std::process::id())));
    let began = clock::parse("2026-10-30T08:00:00Z").unwrap();
    Steps::new(&dir).failed("a check panicked", began);
    let conn = store::open(&dir.db()).unwrap();
    assert_eq!(keep::Keep::on(&conn).serve_get(KEY).unwrap(), None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_jira_row_still_running_two_minutes_after_the_check_kept_the_last_read() {
    let row = |ended: &str| json!({"endedAt": ended, "steps": [{"key": "jira", "state": "running", "summary": ""}]});
    let began = clock::parse("2026-10-30T08:00:00Z").unwrap();
    let (mut soon, mut late) = (row("2026-10-30T08:00:00Z"), row("2026-10-30T08:00:00Z"));
    settle(&mut soon, began + JIRA_WAIT - 1);
    settle(&mut late, began + JIRA_WAIT);
    assert_eq!(soon["steps"][0]["state"], "running");
    assert_eq!(late["steps"][0]["state"], "skipped");
    assert_eq!(late["steps"][0]["summary"], "kept the last read");
}

#[test]
fn the_seconds_of_steps_that_follow_each_other_add_up_to_no_more_than_the_whole() {
    let stops = [1_000, 1_190, 2_450, 2_460, 7_999];
    let parts: f64 = stops.windows(2).map(|pair| took(pair[0], pair[1])).sum();
    assert!(parts <= took(stops[0], stops[4]) + 1e-9, "{parts}");
    assert_eq!(took(0, 3_290), 3.2);
}

#[test]
fn act_summary_says_started_for_jobs_and_done_for_inline() {
    let dir = StateDir::new(std::env::temp_dir().join(format!("prw-acts-{}", std::process::id())));
    let summary = |said: &[&str]| {
        Steps::new(&dir).begin(clock::parse("2026-10-30T08:00:00Z").unwrap());
        let lines = said.iter().map(|text| ((*text).into(), false)).collect();
        Steps::new(&dir).progressed(Progress::Act { lines });
        Steps::new(&dir).shown()["steps"][1]["summary"].clone()
    };
    let idle = "Auto-rebase: nothing to move";
    let merged = "Auto-merge: orders #4 merged · squash";
    let rebase = "Auto-rebase: orders #1 started";
    let reviews = "Reviews: api #3, api #5 started · 2 in line";
    assert_eq!(summary(&[idle]), "nothing to do");
    assert_eq!(summary(&[idle, merged]), "1 done");
    assert_eq!(summary(&[rebase, reviews]), "2 started");
    assert_eq!(summary(&[rebase, reviews, merged]), "2 started, 1 done");
    let _ = std::fs::remove_dir_all(&dir);
}

fn read_of(skipped: Option<&str>) -> prw_pr::check::RepoRead {
    prw_pr::check::RepoRead {
        name: "web".into(),
        start: 0,
        end: 0,
        error: None,
        skipped: skipped.map(String::from),
        network: false,
        prs: 0,
        calls: Vec::new(),
    }
}

#[test]
fn a_check_reads_github_then_acts_on_each_pr_then_reads_jira() {
    let dir = StateDir::new(std::env::temp_dir().join(format!("prw-three-{}", std::process::id())));
    let each = |field: &str| -> Vec<String> {
        Steps::new(&dir).shown()["steps"]
            .as_array()
            .unwrap()
            .iter()
            .map(|one| one[field].as_str().unwrap().to_string())
            .collect()
    };
    Steps::new(&dir).begin(clock::parse("2026-10-30T08:00:00Z").unwrap());
    assert_eq!(
        each("name"),
        ["Read GitHub", "Act on each PR", "Read Jira", "Read Slack"]
    );
    assert_eq!(each("state"), ["running", "waiting", "waiting", "waiting"]);
    Steps::new(&dir).progressed(Progress::Read {
        repos: &[read_of(None)],
    });
    assert_eq!(each("state"), ["done", "running", "waiting", "waiting"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn check_round_records_read_slack_step() {
    let dir = StateDir::new(prw_types::fresh_dir("prw-slack-step"));
    let began = clock::parse("2026-10-30T08:00:00Z").unwrap();
    Steps::new(&dir).begin(began);
    let report = Report {
        repos: 0,
        calls: 0,
        names: 0,
        read: Vec::new(),
        unread: Vec::new(),
        seen: std::collections::HashSet::new(),
        failed: Vec::new(),
        slow: Vec::new(),
        stuck: Vec::new(),
        worked: Vec::new(),
        prs: Vec::new(),
        found: Vec::new(),
        before: std::collections::HashMap::new(),
        jira: prw_pr::check::JiraStep::skipped("not set up"),
        slack: prw_pr::check::JiraStep {
            state: "done",
            summary: "2 channels, 3 messages".into(),
            lines: Vec::new(),
            seconds: 0.4,
        },
        main: Vec::new(),
        gone_servers: Vec::new(),
    };
    Steps::new(&dir).finish(&report, &[], began + 5);
    let shown = Steps::new(&dir).shown();
    let slack_step = shown["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["key"] == "slack")
        .expect("slack step");
    assert_eq!(slack_step["name"], "Read Slack");
    assert_eq!(slack_step["state"], "done");
    assert_eq!(slack_step["summary"], "2 channels, 3 messages");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_skipped_repo_does_not_fail_the_read_step() {
    let dir = StateDir::new(std::env::temp_dir().join(format!("prw-skip-{}", std::process::id())));
    Steps::new(&dir).begin(clock::parse("2026-10-30T08:00:00Z").unwrap());
    let read = read_of(Some("gh: HTTP 502"));
    Steps::new(&dir).progressed(Progress::Read { repos: &[read] });
    assert_eq!(Steps::new(&dir).shown()["steps"][0]["state"], "done");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_check_line_gives_the_time_from_start_to_end() {
    let start = 1_000_000;
    let at = |ms: i64| clock::stamp_ms(ms);
    let round = json!({"steps": [
        {"name": "Read GitHub", "startedAt": at(start), "seconds": 3.0},
        {"name": "Act on each PR", "startedAt": at(start + 3_000), "seconds": 3.0},
        {"name": "Read Jira", "startedAt": at(start + 6_000), "seconds": 4.0}
    ]});
    assert_eq!(
        told(&round, "check: 2 repos, 3 PRs, 5 calls", start + 10_000),
        "check: 2 repos, 3 PRs, 5 calls, 10.0 s: Read GitHub 3.0 s, Act on each PR 3.0 s, Read Jira 4.0 s"
    );
}

#[test]
fn told_with_overlapping_steps_prints_round_wall_time() {
    let start = 1_000_000;
    let at = |ms: i64| clock::stamp_ms(ms);
    let round = json!({"steps": [
        {"name": "Read GitHub", "startedAt": at(start), "seconds": 6.0},
        {"name": "Act on each PR", "startedAt": at(start + 6_000), "seconds": 1.0},
        {"name": "Read Jira", "startedAt": at(start), "seconds": 5.0}
    ]});
    assert_eq!(
        told(&round, "check: 1 repos, 1 PRs, 1 calls", start + 7_000),
        "check: 1 repos, 1 PRs, 1 calls, 7.0 s: Read GitHub 6.0 s, Act on each PR 1.0 s, Read Jira 5.0 s"
    );

    let jira_first = json!({"steps": [
        {"name": "Read GitHub", "startedAt": at(start + 1_000), "seconds": 5.0},
        {"name": "Act on each PR", "startedAt": at(start + 6_000), "seconds": 1.0},
        {"name": "Read Jira", "startedAt": at(start), "seconds": 5.0}
    ]});
    assert_eq!(
        told(&jira_first, "check: 1 repos, 1 PRs, 1 calls", start + 7_000),
        "check: 1 repos, 1 PRs, 1 calls, 7.0 s: Read GitHub 5.0 s, Act on each PR 1.0 s, Read Jira 5.0 s"
    );
}

const FIRST: &str = "2026-10-30T08:00:00Z";
const MINUTE: i64 = 60;

struct Entry<'a> {
    row: Option<&'a str>,
    started: &'a str,
    ended: Option<&'a str>,
}

fn row_of_the_next_check(name: &str, config: &str, last: &Entry, waited: i64) -> Option<i64> {
    let dir = StateDir::new(prw_types::fresh_dir(&format!("prw-row-{name}")));
    std::fs::write(dir.config(), config).unwrap();
    let mut entry = json!({"startedAt": last.started, "endedAt": last.ended, "steps": []});
    if let Some(row) = last.row {
        entry[ROW] = json!(row);
    }
    let conn = store::open(&dir.db()).unwrap();
    keep::Keep::on(&conn)
        .serve_put(KEY, &entry.to_string())
        .unwrap();
    let last_seen = clock::parse(last.ended.unwrap_or(last.started)).unwrap();
    Steps::new(&dir).begin(last_seen + waited);
    let row = Power::checks_since(&conn).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    row
}

const ENDED: Entry = Entry {
    row: Some(FIRST),
    started: "2026-10-30T09:59:00Z",
    ended: Some("2026-10-30T10:00:00Z"),
};

#[test]
fn a_check_a_minute_after_the_last_one_keeps_the_start_of_the_row() {
    let row = row_of_the_next_check("soon", "{}", &ENDED, MINUTE);
    assert_eq!(row, clock::parse(FIRST));
}

#[test]
fn a_check_three_hours_after_the_last_one_starts_a_new_row() {
    let row = row_of_the_next_check("gap", "{}", &ENDED, 180 * MINUTE);
    assert_eq!(row, clock::parse("2026-10-30T13:00:00Z"));
}

#[test]
fn a_check_inside_twice_a_long_interval_keeps_the_row() {
    let config = r#"{"check_interval": 1800}"#;
    let row = row_of_the_next_check("half-hour", config, &ENDED, 40 * MINUTE);
    assert_eq!(row, clock::parse(FIRST));
}

#[test]
fn in_manual_a_gap_of_over_30_minutes_ends_the_row() {
    let config = r#"{"check_interval": 0}"#;
    let kept = row_of_the_next_check("manual-in", config, &ENDED, 30 * MINUTE);
    assert_eq!(kept, clock::parse(FIRST));
    let new = row_of_the_next_check("manual-out", config, &ENDED, 31 * MINUTE);
    assert_eq!(new, clock::parse("2026-10-30T10:31:00Z"));
}

#[test]
fn a_check_that_never_ended_counts_with_its_start() {
    let cut_off = Entry {
        ended: None,
        ..ENDED
    };
    let kept = row_of_the_next_check("cut-off-in", "{}", &cut_off, 5 * MINUTE);
    assert_eq!(kept, clock::parse(FIRST));
    let new = row_of_the_next_check("cut-off-out", "{}", &cut_off, 180 * MINUTE);
    assert_eq!(new, clock::parse("2026-10-30T12:59:00Z"));
}

#[test]
fn an_entry_of_an_older_version_starts_the_row_at_its_own_check() {
    let older = Entry { row: None, ..ENDED };
    let row = row_of_the_next_check("older", "{}", &older, MINUTE);
    assert_eq!(row, clock::parse("2026-10-30T09:59:00Z"));
}

#[test]
fn the_first_check_of_all_starts_a_row_and_its_end_keeps_it() {
    let dir = StateDir::new(prw_types::fresh_dir("prw-row-first"));
    let began = clock::parse(FIRST).unwrap();
    Steps::new(&dir).begin(began);
    Steps::new(&dir).failed("stopped", began + 30);
    let conn = store::open(&dir.db()).unwrap();
    assert_eq!(Power::checks_since(&conn).unwrap(), Some(began));
    let _ = std::fs::remove_dir_all(&dir);
}
