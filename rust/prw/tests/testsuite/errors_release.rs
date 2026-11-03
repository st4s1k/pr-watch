//! Each error record carries the release it last happened on (`prw errors --json`, shape version 2).
use crate::common::PRW;
use testkit::Sandbox;

const QUIET: &str = r#"{"me": "me", "repos": [], "check_interval": 0}"#;

fn report(s: &Sandbox, release: &str) {
    let notified = s.home().join("notified.log");
    let run = s.prw_with(
        &[
            ("PRW_VERSION", release),
            ("PRW_NOW", "2026-11-02T10:00:00Z"),
            ("PRW_NOTIFY_LOG", notified.to_str().unwrap()),
        ],
        "",
        &["report", "The push of orders #167 failed"],
    );
    assert_eq!(run.code, 0, "{}", run.err);
}

#[test]
fn an_error_record_shows_its_release_and_a_repeat_updates_it() {
    let s = Sandbox::new(PRW);
    s.config(QUIET);
    report(&s, "v1.286.0");
    let listed = s.prw(&["errors", "--json"]).json();
    assert_eq!(listed["version"], 2, "{listed}");
    assert_eq!(listed["errors"][0]["version"], "v1.286.0", "{listed}");

    report(&s, "v1.287.0");
    let listed = s.prw(&["errors", "--json"]).json();
    assert_eq!(listed["errors"].as_array().unwrap().len(), 1, "{listed}");
    assert_eq!(listed["errors"][0]["count"], 2);
    assert_eq!(listed["errors"][0]["version"], "v1.287.0", "{listed}");
}
