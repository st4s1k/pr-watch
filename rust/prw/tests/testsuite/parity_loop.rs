//! Parity check, part 2 (dev/specs/rust-parity.md): the unsure lines of the loop group, settled by running prw. One
//! small test per behaviour of the old app; a test that fails is ignored and names the item that un-ignores it.
use crate::common;

use std::path::PathBuf;
use std::time::Duration;

use common::ghworld::{answer, node, world_for};
use common::server::Server;
use common::{wait, PRW};
use serde_json::{json, Value};
use testkit::Sandbox;

pub(crate) const INSIDE: &str = "2026-11-02T10:00:00Z";
pub(crate) const CONFIG: &str =
    r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 60}"#;

pub(crate) fn lines(path: PathBuf) -> Vec<String> {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .map(String::from)
        .collect()
}

pub(crate) fn log(s: &Sandbox, name: &str) -> Vec<String> {
    lines(s.state().join("logs").join(format!("{name}.log")))
}

pub(crate) fn serve(s: &Sandbox, extra: &[(&str, &str)]) -> Server {
    let notified = s.home().join("notified.log");
    let mut env = vec![
        ("PRW_NOW", INSIDE),
        ("PRW_ZONE_OFFSET_MINUTES", "0"),
        ("PRW_NOTIFY_LOG", notified.to_str().unwrap()),
    ];
    env.extend_from_slice(extra);
    Server::start(s, &env)
}

pub(crate) fn get(server: &Server, path: &str) -> Value {
    server.api("GET", path, &json!({})).json()
}

pub(crate) fn pause(s: &Sandbox) {
    let down = json!({"answers": [{"args": [], "stderr": "error connecting to api.github.com", "code": 1}]});
    s.world(&down.to_string());
}

/// The fake gh's world of one PR of orders; the list of open PRs answers after `slow_ms`, the PR itself fails with `bad`.
pub(crate) fn world(slow_ms: u64, bad: Option<&str>) -> String {
    let mut list = answer(
        &["api", "repos/acme/orders/pulls?state=open&per_page=100"],
        &[],
        "167\n".into(),
    );
    list["sleep_ms"] = json!(slow_ms);
    let pr = node(167, "me", "ORD-5 Add the thing", json!({}));
    let mut read = answer(
        &["api", "graphql"],
        &["name=orders"],
        world_for(&[(167, pr)]).to_string(),
    );
    if let Some(why) = bad {
        read =
            json!({"args": ["api", "graphql"], "has": ["name=orders"], "stderr": why, "code": 1});
    }
    json!({"answers": [list, read]}).to_string()
}

#[test]
#[ignore = "gap, item rust-parity-pause-rules: Rust shows the pause at once, the old app only once it is a minute old"]
fn a_drop_under_a_minute_shows_no_pause() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    pause(&s);
    let server = serve(&s, &[]);
    assert!(
        wait(|| !s.gh_calls().is_empty()),
        "the first look at GitHub"
    );
    std::thread::sleep(Duration::from_millis(1500));
    let status = get(&server, "/api/status");
    assert!(
        status["watcher"]["paused"].is_null(),
        "shown at once: {}",
        status["watcher"]["paused"]
    );
    assert!(
        !log(&s, "actions")
            .iter()
            .any(|line| line.contains("paused")),
        "{:?}",
        log(&s, "actions")
    );
}

#[test]
fn a_drop_leaves_no_error_record_and_the_stuck_limit_never_counts_it() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    pause(&s);
    let server = serve(
        &s,
        &[("PRW_TIME_SCALE", "120"), ("PRW_CHECK_LIMIT_SECS", "3")],
    );
    assert!(wait(|| log(&s, "actions")
        .iter()
        .any(|line| line.ends_with("paused: can't reach GitHub"))));
    std::thread::sleep(Duration::from_secs(4));
    assert_eq!(
        get(&server, "/api/errors")["summary"],
        json!({"open": 0, "worst": null})
    );
    assert!(
        !log(&s, "actions")
            .iter()
            .any(|line| line.contains("stopped after")),
        "{:?}",
        log(&s, "actions")
    );
    s.world(&world(0, None));
    assert!(wait(|| log(&s, "actions")
        .iter()
        .any(|line| line.ends_with("GitHub answers again"))));
    assert_eq!(
        get(&server, "/api/errors")["summary"],
        json!({"open": 0, "worst": null}),
        "nothing left open"
    );
}

#[test]
#[ignore = "gap, item rust-parity-pause-rules: while paused Health lists a gh cannot sign in login problem, the old app lists none"]
fn no_health_problem_while_paused_for_the_network() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    pause(&s);
    let server = serve(&s, &[("PRW_TIME_SCALE", "120")]);
    assert!(wait(|| log(&s, "actions")
        .iter()
        .any(|line| line.ends_with("paused: can't reach GitHub"))));
    let health = get(&server, "/api/health");
    assert_eq!(health["green"], true, "{health}");
}

#[test]
#[ignore = "gap, item rust-parity-stuck-check-ends: Rust stops waiting at the limit but the check and its gh commands go on"]
fn a_stuck_check_ends_the_commands_it_started() {
    let s = Sandbox::new(PRW);
    s.config(r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0}"#);
    s.world(&world(3000, None));
    let server = serve(&s, &[("PRW_CHECK_LIMIT_SECS", "1")]);
    let said = server
        .api("POST", "/api/action", &json!({"action": "run"}))
        .json();
    assert!(
        said["message"].as_str().unwrap().contains("stopped after"),
        "{said}"
    );
    std::thread::sleep(Duration::from_secs(5));
    let read = s
        .gh_calls()
        .iter()
        .filter(|call| call.contains(&"graphql".to_string()))
        .count();
    assert_eq!(
        read,
        0,
        "the check went on after its limit: {:?}",
        s.gh_calls()
    );
}

#[test]
#[ignore = "gap, item rust-parity-errors-panel-reports: Rust notifies once per repo; the old app once per cause"]
fn gh_logged_out_on_two_repos_is_one_notification() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let notify = s.home().join("notified.log");
    for (repo, number) in [("orders", "1"), ("web", "2")] {
        let said =
            format!("{repo} watch failed: gh: HTTP 401: Bad credentials (run gh auth login)");
        let env = [
            ("PRW_NOW", INSIDE),
            ("PRW_NOTIFY_LOG", notify.to_str().unwrap()),
        ];
        let run = s.prw_with(&env, "", &["report", &said, "--pr", repo, number]);
        assert_eq!(run.code, 0, "{}", run.err);
    }
    assert_eq!(lines(notify).len(), 1, "one notification for one cause");
}

#[test]
#[ignore = "gap, item rust-parity-small-state: Rust logs the failing step at every check; the old app once, then again after 30 min"]
fn a_failing_step_is_logged_once_in_half_an_hour() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    s.world(&world(0, Some("HTTP 502: Bad Gateway")));
    let server = serve(&s, &[("PRW_TIME_SCALE", "120")]);
    assert!(wait(|| log(&s, "actions")
        .iter()
        .filter(|line| line.contains(" check: "))
        .count()
        >= 6));
    let failing: Vec<String> = log(&s, "actions")
        .into_iter()
        .filter(|line| line.contains("orders") && line.contains("502"))
        .collect();
    assert_eq!(
        failing.len(),
        1,
        "one line, not one per check, not none: {:?}",
        log(&s, "actions")
    );
    server.stop();
}

/// The open errors as `prw errors --json` gives them.
pub(crate) fn open_errors(s: &Sandbox) -> Vec<Value> {
    let run = s.prw(&["errors", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    run.json()["errors"].as_array().unwrap().clone()
}

pub(crate) fn check_once(s: &Sandbox) {
    let run = s.prw(&["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
}

#[test]
#[ignore = "gap, item rust-parity-errors-panel-reports: an Ask for reviewers that gets no answer leaves only a log line"]
fn ask_for_reviewers_that_gets_no_answer_goes_to_the_errors_panel() {
    use common::ghworld::{mine, open_prs_with};
    let s = Sandbox::new(PRW);
    s.config(r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#);
    let reviewer = json!({"author": {"__typename": "User", "login": "ann"}});
    let search = answer(
        &["api", "graphql"],
        &["is:pr is:merged"],
        json!({"data": {"search": {"nodes": [
        {"author": {"login": "carl"}, "reviews": {"nodes": [reviewer]}}]}}})
        .to_string(),
    );
    let post = json!({"args": ["api", "-X", "POST"], "has": ["requested_reviewers"], "stderr": "HTTP 502: Bad Gateway", "code": 1});
    open_prs_with(
        &s,
        &[mine(
            167,
            ("h167", common::gitworld::BRANCH, "main"),
            "clean",
        )],
        vec![search, post],
    );
    check_once(&s);
    assert!(
        log(&s, "actions")
            .iter()
            .any(|line| line.contains("no reviewer asked")),
        "{:?}",
        log(&s, "actions")
    );
    let errors = open_errors(&s);
    assert_eq!(errors.len(), 1, "the Errors panel is told: {errors:?}");
}

#[test]
#[ignore = "gap, item rust-parity-errors-panel-reports: a rogue session is only a Health line, never an Errors record"]
fn a_rogue_session_is_in_the_errors_panel_at_each_check() {
    use common::ghworld::open_prs;
    let w = common::World::new(CONFIG);
    open_prs(&w.s, &[]);
    assert_eq!(w.s.prw(&["host", "rogue1", "--", "claude"]).code, 0);
    assert!(
        w.s.prw(&["health"]).out.contains("rogue1"),
        "the rogue is real: Health names it"
    );
    check_once(&w.s);
    check_once(&w.s);
    let errors = open_errors(&w.s);
    assert!(
        errors
            .iter()
            .any(|one| one["message"].to_string().to_lowercase().contains("rogue")),
        "{errors:?}"
    );
}

#[test]
#[ignore = "gap, item rust-parity-errors-panel-reports: no Errors record when Claude Code is missing while background reviews are wanted"]
fn claude_missing_while_background_reviews_are_wanted_is_in_the_errors_panel() {
    use common::ghworld::open_prs;
    let s = Sandbox::new(PRW);
    s.config(r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "auto_review": {"on": true}}"#);
    s.remove("claude");
    open_prs(&s, &[]);
    check_once(&s);
    let errors = open_errors(&s);
    assert!(
        errors
            .iter()
            .any(|one| one["message"].to_string().contains("Claude Code")),
        "{errors:?}"
    );
}
