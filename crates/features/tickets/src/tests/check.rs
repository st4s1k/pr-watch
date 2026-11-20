use prw_errors::Record;

use super::*;

#[allow(clippy::disallowed_methods)] // stray until app-root
/// What the Errors list holds after a failed read with `fail`.
fn errors_after(name: &str, fail: Fail) -> usize {
    let path = std::env::temp_dir().join(format!("prw-check-read-{}-{name}", std::process::id()));
    let state_dir = StateDir::new(&path);
    let mut conn = prw_core::store::open(&state_dir.join("pr-watch.db")).unwrap();
    let check = Check {
        state_dir: &state_dir,
        now: 1_000_000,
    };
    let step = check.failed_read(&mut conn, &fail, Instant::now());
    assert_eq!(step.state, "failed");
    Record::list(&conn, false).unwrap().len()
}

fn failed(line: &str) -> Fail {
    Fail::Failed {
        status: None,
        line: line.into(),
    }
}

#[test]
fn an_answer_cut_off_part_way_is_a_pause_not_an_error() {
    let line = "the answer from https://x.atlassian.net was cut off: error decoding response body for url (https://x.atlassian.net/rest/api/3/search/jql)";
    assert_eq!(errors_after("cut", failed(line)), 0);
}

#[test]
fn a_read_jira_turned_away_is_an_error() {
    assert_eq!(errors_after("turned", failed("HTTP 400: bad query")), 1);
}
