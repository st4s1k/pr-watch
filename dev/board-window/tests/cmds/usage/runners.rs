use prw_dev::cmds::usage::logs::Row;
use prw_dev::cmds::usage::runners::Runners;
use std::collections::HashSet;

const ROOT: &str = "/h/.claude/projects";

fn row(folder: &str, file: &str) -> Row {
    Row {
        at: 0,
        units: 1.0,
        path: format!("{ROOT}/{folder}/{file}.jsonl"),
    }
}

fn counts(folder: &str, file: &str) -> bool {
    let runners = Runners {
        root: ROOT.to_string(),
        ids: HashSet::from(["run1".to_string()]),
    };
    let rows = [row(folder, file)];
    runners.split(&rows).1.len() == 1
}

#[test]
fn a_review_folder_named_repo_number_review_counts() {
    assert!(counts("-Users-x--pr-watch-jobs-ops-198-review", "s1"));
}

#[test]
fn a_review_folder_with_a_run_number_counts() {
    assert!(counts("-Users-x--pr-watch-jobs-ops-198-review-2", "s1"));
}

#[test]
fn the_old_review_folder_name_counts() {
    assert!(counts("-Users-x--pr-watch-jobs-review-ops-198", "s1"));
}

#[test]
fn a_checkouts_folder_counts() {
    assert!(counts("-Users-x-tickets--pr-watch-checkouts--a-1", "s1"));
}

#[test]
fn a_runner_session_does_not_count() {
    assert!(!counts("-Users-x--pr-watch-jobs-ops-198-review", "run1"));
}

#[test]
fn a_jobs_folder_that_is_no_review_does_not_count() {
    assert!(!counts("-Users-x--pr-watch-jobs-ops-198-other", "s1"));
}
