//! Parity check, part 2 (dev/specs/rust-parity.md): more unsure lines of the loop group: the fields of the page.
use crate::common;

use common::server::Server;
use common::PRW;
use serde_json::json;
use testkit::Sandbox;

use super::parity_loop::{check_once, get, serve, world, CONFIG};

#[test]
#[ignore = "gap, item rust-parity-page-fields: the status has no github block (kind, hosts, asOf, triedAt) for the cover"]
fn the_status_gives_the_time_of_the_last_try_of_the_page_s_own_health() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    s.world(&world(0, Some("HTTP 502: Bad Gateway")));
    check_once(&s);
    let server = serve(&s, &[]);
    let github = get(&server, "/api/status")["github"].clone();
    assert!(github["triedAt"].is_string(), "{github}");
}

#[test]
#[ignore = "gap, item rust-parity-page-fields: the question has no costs list (what a review used on this computer)"]
fn raising_the_workers_past_four_asks_first_and_says_what_a_review_cost() {
    let s = Sandbox::new(PRW);
    s.config(r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}], "auto_review": {"on": true, "at_once": {"prs": 4, "mine": 1}}}"#);
    let server = serve(&s, &[]);
    let asked = server
        .api(
            "POST",
            "/api/action",
            &json!({"action": "at-once", "queue": "prs", "n": 5}),
        )
        .json();
    assert_eq!(asked["ok"], false, "{asked}");
    assert!(asked["ask"]["costs"].is_array(), "{asked}");
}

#[test]
#[ignore = "gap, item rust-parity-page-fields: the interval fields are fixed pick lists, the old time field took any number typed"]
fn a_time_field_takes_a_number_typed_in_minutes() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let server = serve(&s, &[]);
    let page = server.page("/settings/checking");
    assert_eq!(page.code, 200);
    let before = page
        .body
        .split("name=\"check_interval\"")
        .next()
        .unwrap_or_default();
    let tag = &before[before.rfind('<').unwrap_or(0)..];
    assert!(tag.starts_with("<input"), "a fixed list, no typing: {tag}");
}

#[test]
#[ignore = "gap, item rust-parity-page-fields: the Rules list has no locked row for a repo own Auto review switch"]
fn the_repo_s_own_rule_is_a_row_of_the_rules_list() {
    let s = Sandbox::new(PRW);
    s.config(r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders", "auto_review": false}]}"#);
    let server = serve(&s, &[]);
    let page = server.page("/settings/repos").body;
    let rules = page
        .split("id=\"rules-box\"")
        .nth(1)
        .and_then(|rest| rest.split("rule-blank").next())
        .unwrap_or_default();
    assert!(
        rules.contains("Auto review"),
        "no built-in row for orders in the rules list"
    );
}

#[test]
fn no_settings_page_has_a_launch_agent_label_field() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let server = serve(&s, &[]);
    for key in [
        "general",
        "github",
        "checking",
        "automation",
        "reviews",
        "usage",
        "mine",
        "tickets",
        "repos",
        "jira",
        "updates",
        "claude",
        "phone",
        "advanced",
    ] {
        let page = server.page(&format!("/settings/{key}"));
        assert!(
            !page.body.contains("data-name=\"label\""),
            "{key} has a label field"
        );
    }
}

#[test]
fn a_health_line_has_its_owner_and_rule_and_an_old_error_its_time() {
    use crate::errors_health::health_world;
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    s.world(&health_world(
        (1, "HTTP 401: Bad credentials"),
        (0, "acme/orders\n"),
    ));
    assert!(s.prw(&["health"]).out.contains("· you · login"));
    s.world(&health_world((0, "me\n"), (0, "acme/orders\n")));
    let at = |now: &str, words: &[&str]| s.prw_with(&[("PRW_NOW", now)], "", words);
    at(
        "2026-11-02T10:00:00Z",
        &["report", "The push failed: no write access"],
    );
    let early = at("2026-11-02T10:30:00Z", &["health"]);
    assert_eq!(
        early.out, "PR Watch: green\n",
        "under an hour old: not yet a problem"
    );
    at(
        "2026-11-02T11:10:00Z",
        &["report", "The push failed: no write access"],
    );
    let late = at("2026-11-02T11:15:00Z", &["health"]);
    assert_eq!(late.code, 1, "not green is exit 1");
    assert!(
        late.out.contains("since 10:00 UTC") && late.out.contains("· app · error"),
        "{}",
        late.out
    );
}

#[test]
#[ignore = "gap, item rust-parity-small-state: a config that does not parse empties the repos of the running app; the old app kept the last good one"]
fn a_config_that_does_not_parse_leaves_the_running_app_on_the_last_good_one() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let server = serve(&s, &[]);
    let repos = |server: &Server| {
        get(server, "/api/status")["repos"]
            .as_array()
            .map_or(0, Vec::len)
    };
    assert_eq!(repos(&server), 1);
    std::fs::write(s.state().join("config.json"), "{").unwrap();
    assert_eq!(
        repos(&server),
        1,
        "still the repo it knew: {}",
        get(&server, "/api/status")
    );
}
