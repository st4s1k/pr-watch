use crate::common::Tools;
use prw_dev::queue::pairs::Pairs;
use prw_dev::testsjob::item::Item;
use prw_dev::watchdog::alerts::{
    AlertState, AlertsWorld, ExistingAlertItem, FetchResult, GithubAlerts, Queued, RealAlerts,
    BACKOFF, CODE_SCANNING, DEPENDABOT, EVERY, SECRET_SCANNING,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

struct FakeAlerts {
    now: i64,
    state: String,
    responses: BTreeMap<String, FetchResult>,
    existing: Vec<ExistingAlertItem>,
    fetches: Vec<String>,
    added: Vec<(String, Item)>,
    said: Vec<String>,
}

impl FakeAlerts {
    fn new(now: i64) -> Self {
        let mut responses = BTreeMap::new();
        responses.insert(
            GithubAlerts::endpoint_path(CODE_SCANNING),
            FetchResult::Ok(vec![]),
        );
        responses.insert(
            GithubAlerts::endpoint_path(DEPENDABOT),
            FetchResult::Ok(vec![]),
        );
        responses.insert(
            GithubAlerts::endpoint_path(SECRET_SCANNING),
            FetchResult::Ok(vec![]),
        );
        Self {
            now,
            state: String::new(),
            responses,
            existing: vec![],
            fetches: vec![],
            added: vec![],
            said: vec![],
        }
    }

    fn set_response(&mut self, kind: &str, result: FetchResult) {
        self.responses
            .insert(GithubAlerts::endpoint_path(kind), result);
    }

    fn parsed_state(&self) -> AlertState {
        AlertState::of(&self.state)
    }
}

impl AlertsWorld for FakeAlerts {
    fn now(&mut self) -> i64 {
        self.now
    }

    fn read_state(&mut self) -> String {
        self.state.clone()
    }

    fn write_state(&mut self, text: &str) {
        self.state = text.to_string();
    }

    fn fetch(&mut self, path: &str) -> FetchResult {
        self.fetches.push(path.to_string());
        self.responses
            .get(path)
            .cloned()
            .unwrap_or_else(|| FetchResult::Ok(vec![]))
    }

    fn existing_items(&mut self) -> Vec<ExistingAlertItem> {
        self.existing.clone()
    }

    fn add(&mut self, item: &Item, lane: &str) -> Queued {
        self.added.push((lane.to_string(), item.clone()));
        Queued {
            ok: true,
            said: format!("queued in {lane}"),
        }
    }

    fn say(&mut self, line: &str) {
        self.said.push(line.to_string());
    }
}

fn code_alert(number: u64, rule_id: &str, severity: &str, sec: &str, path: &str) -> Value {
    json!({
        "number": number,
        "html_url": format!("https://github.com/st4s1k/pr-watch/security/code-scanning/{number}"),
        "rule": {
            "id": rule_id,
            "severity": severity,
            "security_severity_level": sec,
            "description": "Workflow lacks explicit permissions"
        },
        "most_recent_instance": {
            "location": {
                "path": path,
                "start_line": 12
            }
        }
    })
}

fn dependabot_alert(
    number: u64,
    package: &str,
    manifest: &str,
    ghsa: &str,
    severity: &str,
    fixed: Option<&str>,
) -> Value {
    json!({
        "number": number,
        "html_url": format!("https://github.com/st4s1k/pr-watch/security/dependabot/{number}"),
        "dependency": {
            "package": { "name": package },
            "manifest_path": manifest
        },
        "security_advisory": {
            "ghsa_id": ghsa,
            "summary": format!("{package} issue"),
            "severity": severity
        },
        "security_vulnerability": {
            "severity": severity,
            "first_patched_version": fixed.map(|id| json!({ "identifier": id }))
        }
    })
}

fn secret_alert(number: u64, display: &str) -> Value {
    json!({
        "number": number,
        "html_url": format!("https://github.com/st4s1k/pr-watch/security/secret-scanning/{number}"),
        "secret_type": "github_personal_access_token",
        "secret_type_display_name": display
    })
}

#[test]
fn codeql_groups_by_rule_and_top_level_path() {
    let mut w = FakeAlerts::new(10_000);
    w.set_response(
        CODE_SCANNING,
        FetchResult::Ok(vec![
            code_alert(
                1,
                "actions/missing-workflow-permissions",
                "warning",
                "medium",
                ".github/workflows/linux-check.yml",
            ),
            code_alert(
                2,
                "actions/missing-workflow-permissions",
                "warning",
                "medium",
                ".github/workflows/rust.yml",
            ),
            code_alert(
                3,
                "actions/missing-workflow-permissions",
                "warning",
                "medium",
                "dev/board-window/src/github.rs",
            ),
        ]),
    );

    GithubAlerts::poll(&mut w);

    assert_eq!(w.added.len(), 2);
    assert_eq!(w.added[0].0, "tools");
    assert!(w.added[0].1.title.contains("(2 alerts)"));
    assert!(w.added[0].1.text.contains("*(S · bug)*"));
    assert!(w.added[0]
        .1
        .text
        .contains("#1 (.github/workflows/linux-check.yml:12"));
    assert!(w.added[0]
        .1
        .text
        .contains("#2 (.github/workflows/rust.yml:12"));
    assert_eq!(w.added[1].0, "tools");
    assert!(w.added[1].1.title.contains("in dev."));
}

#[test]
fn routing_sends_workflow_and_dev_to_tools_and_moderate_app_to_bugs() {
    let mut w = FakeAlerts::new(10_000);
    w.set_response(
        CODE_SCANNING,
        FetchResult::Ok(vec![
            code_alert(
                10,
                "rust/path-injection",
                "error",
                "high",
                "crates/core/src/fs.rs",
            ),
            code_alert(
                11,
                "rust/minor-note",
                "note",
                "low",
                "crates/core/src/fs.rs",
            ),
            code_alert(
                12,
                "actions/unpinned-tag",
                "warning",
                "",
                ".github/workflows/release.yml",
            ),
        ]),
    );
    w.set_response(
        DEPENDABOT,
        FetchResult::Ok(vec![
            dependabot_alert(
                20,
                "ring",
                "Cargo.lock",
                "GHSA-1111-2222-3333",
                "moderate",
                Some("0.17.12"),
            ),
            dependabot_alert(
                21,
                "small-dep",
                "Cargo.lock",
                "GHSA-0000-0000-0001",
                "low",
                Some("1.0.1"),
            ),
            dependabot_alert(
                22,
                "vite",
                "dev/settle-mod/package-lock.json",
                "GHSA-4444-5555-6666",
                "high",
                None,
            ),
        ]),
    );

    GithubAlerts::poll(&mut w);

    let lanes: Vec<(&str, &str)> = w
        .added
        .iter()
        .map(|(lane, item)| (lane.as_str(), item.title.as_str()))
        .collect();
    assert_eq!(lanes.len(), 4);
    assert!(lanes
        .iter()
        .any(|(l, t)| *l == "tools" && t.contains("actions/unpinned-tag")));
    assert!(lanes
        .iter()
        .any(|(l, t)| *l == "bugs" && t.contains("rust/path-injection")));
    assert!(lanes
        .iter()
        .any(|(l, t)| *l == "bugs" && t.contains("ring")));
    assert!(lanes
        .iter()
        .any(|(l, t)| *l == "tools" && t.contains("vite")));
    assert!(!lanes.iter().any(|(_, t)| t.contains("small-dep")));
    assert!(!lanes.iter().any(|(_, t)| t.contains("minor-note")));
}

#[test]
fn dedupe_skips_seen_state_and_existing_open_and_parked_items() {
    let mut w = FakeAlerts::new(10_000);
    w.existing.push(ExistingAlertItem {
        title: "GitHub Dependabot: ring has a high vulnerability (GHSA-1111-2222-3333).".into(),
        body: "Alert key: dependabot:GHSA-1111-2222-3333:ring:Cargo.lock".into(),
    });
    w.set_response(
        DEPENDABOT,
        FetchResult::Ok(vec![
            dependabot_alert(
                20,
                "ring",
                "Cargo.lock",
                "GHSA-1111-2222-3333",
                "high",
                Some("0.17.12"),
            ),
            dependabot_alert(
                21,
                "reqwest",
                "Cargo.lock",
                "GHSA-9999-8888-7777",
                "high",
                Some("0.12.9"),
            ),
        ]),
    );

    GithubAlerts::poll(&mut w);
    assert_eq!(w.added.len(), 1);
    assert!(w.added[0].1.title.contains("reqwest"));

    w.now += EVERY - 1;
    GithubAlerts::poll(&mut w);
    assert_eq!(w.fetches.len(), 3);

    w.now += 1;
    GithubAlerts::poll(&mut w);
    assert_eq!(w.fetches.len(), 6);
    assert_eq!(w.added.len(), 1);
}

#[test]
fn secret_scanning_records_notice_only_and_never_queues_auto_edit() {
    let mut w = FakeAlerts::new(10_000);
    w.set_response(
        SECRET_SCANNING,
        FetchResult::Ok(vec![secret_alert(7, "GitHub Personal Access Token")]),
    );

    GithubAlerts::poll(&mut w);

    assert_eq!(w.added, []);
    let state = w.parsed_state();
    assert_eq!(state.notices.len(), 1);
    assert_eq!(state.notices[0].key, "gh-secret:7");
    assert!(state.notices[0].words.contains("#7"));
    assert_eq!(
        state.notices[0].url.as_deref(),
        Some("https://github.com/st4s1k/pr-watch/security/secret-scanning/7")
    );
    assert!(state.notices[0].urgent);

    w.now += EVERY;
    GithubAlerts::poll(&mut w);
    assert_eq!(w.added, []);
    assert_eq!(w.parsed_state().notices.len(), 1);
    assert_eq!(w.said.len(), 1);
}

#[test]
fn forbidden_and_not_found_log_and_notify_once_and_back_off() {
    let mut w = FakeAlerts::new(10_000);
    w.set_response(CODE_SCANNING, FetchResult::Denied(403));
    w.set_response(SECRET_SCANNING, FetchResult::Denied(404));
    w.set_response(
        DEPENDABOT,
        FetchResult::Ok(vec![dependabot_alert(
            5,
            "openssl",
            "Cargo.lock",
            "GHSA-aaaa-bbbb-cccc",
            "critical",
            Some("0.10.70"),
        )]),
    );

    GithubAlerts::poll(&mut w);

    assert_eq!(w.added.len(), 1);
    let state = w.parsed_state();
    assert_eq!(state.notices.len(), 2);
    assert!(state
        .notices
        .iter()
        .any(|n| n.key == "gh-alerts-blocked:code-scanning:403"));
    assert!(state
        .notices
        .iter()
        .any(|n| n.key == "gh-alerts-blocked:secret-scanning:404"));
    assert_eq!(w.said.iter().filter(|l| l.contains("HTTP 403")).count(), 1);
    assert_eq!(w.said.iter().filter(|l| l.contains("HTTP 404")).count(), 1);

    w.fetches.clear();
    w.now += EVERY;
    GithubAlerts::poll(&mut w);
    assert_eq!(w.fetches, vec![GithubAlerts::endpoint_path(DEPENDABOT)]);
    assert_eq!(w.said.iter().filter(|l| l.contains("HTTP 403")).count(), 1);

    w.fetches.clear();
    w.now += BACKOFF;
    GithubAlerts::poll(&mut w);
    assert_eq!(w.fetches.len(), 3);
    assert_eq!(w.said.iter().filter(|l| l.contains("HTTP 403")).count(), 1);
    assert_eq!(w.parsed_state().notices.len(), 2);

    w.set_response(CODE_SCANNING, FetchResult::Ok(vec![]));
    w.now += BACKOFF;
    GithubAlerts::poll(&mut w);
    let recovered = w.parsed_state();
    assert!(!recovered.blocked.contains_key(CODE_SCANNING));
    assert!(!recovered
        .notices
        .iter()
        .any(|n| n.key.starts_with("gh-alerts-blocked:code-scanning:")));
}

fn log_injection(number: u64, path: &str) -> Value {
    code_alert(number, "rust/log-injection", "error", "high", path)
}

#[test]
fn a_new_alert_after_a_fix_of_the_same_rule_and_folder_is_queued() {
    let mut w = FakeAlerts::new(10_000);
    w.set_response(
        CODE_SCANNING,
        FetchResult::Ok(vec![log_injection(1, "crates/a.rs")]),
    );
    GithubAlerts::poll(&mut w);
    assert_eq!(w.added.len(), 1);

    w.now += EVERY;
    w.set_response(
        CODE_SCANNING,
        FetchResult::Ok(vec![
            log_injection(1, "crates/a.rs"),
            log_injection(2, "crates/b.rs"),
        ]),
    );
    GithubAlerts::poll(&mut w);

    assert_eq!(w.added.len(), 2);
    assert_eq!(w.added[1].0, "bugs");
    assert!(w.added[1].1.text.contains("#2 (crates/b.rs:12"));
}

#[test]
fn a_fixed_alert_github_still_lists_is_not_queued_twice() {
    let mut w = FakeAlerts::new(10_000);
    w.set_response(
        CODE_SCANNING,
        FetchResult::Ok(vec![log_injection(1, "crates/a.rs")]),
    );
    GithubAlerts::poll(&mut w);
    w.now += EVERY;
    GithubAlerts::poll(&mut w);

    assert_eq!(w.added.len(), 1);
    assert!(w
        .parsed_state()
        .seen
        .contains("code-scanning:rust/log-injection:crates#1"));
}

#[test]
fn an_open_item_of_the_group_holds_a_new_alert_until_it_is_done() {
    let mut w = FakeAlerts::new(10_000);
    w.existing.push(ExistingAlertItem {
        title: "GitHub CodeQL: rust/log-injection in crates.".into(),
        body: "Alert key: code-scanning:rust/log-injection:crates".into(),
    });
    w.set_response(
        CODE_SCANNING,
        FetchResult::Ok(vec![log_injection(2, "crates/b.rs")]),
    );
    GithubAlerts::poll(&mut w);

    assert_eq!(w.added.len(), 0);
    assert!(!w
        .parsed_state()
        .seen
        .contains("code-scanning:rust/log-injection:crates#2"));

    w.existing.clear();
    w.now += EVERY;
    GithubAlerts::poll(&mut w);

    assert_eq!(w.added.len(), 1);
    assert!(w.added[0].1.text.contains("#2 (crates/b.rs:12"));
}

#[test]
fn a_group_key_of_an_older_state_marks_its_open_alerts_seen() {
    let mut w = FakeAlerts::new(10_000);
    w.state = AlertState {
        seen: ["code-scanning:rust/log-injection:crates".to_string()].into(),
        ..AlertState::default()
    }
    .to_json();
    w.set_response(
        CODE_SCANNING,
        FetchResult::Ok(vec![log_injection(1, "crates/a.rs")]),
    );
    GithubAlerts::poll(&mut w);

    assert_eq!(w.added.len(), 0);
    let seen = w.parsed_state().seen;
    assert!(seen.contains("code-scanning:rust/log-injection:crates#1"));
    assert!(!seen.contains("code-scanning:rust/log-injection:crates"));

    w.now += EVERY;
    w.set_response(
        CODE_SCANNING,
        FetchResult::Ok(vec![
            log_injection(1, "crates/a.rs"),
            log_injection(3, "crates/c.rs"),
        ]),
    );
    GithubAlerts::poll(&mut w);

    assert_eq!(w.added.len(), 1);
    assert!(w.added[0].1.text.contains("#3 (crates/c.rs:12"));
}

#[test]
fn a_group_key_of_an_older_state_with_no_open_alert_is_dropped() {
    let mut w = FakeAlerts::new(10_000);
    w.state = AlertState {
        seen: [
            "code-scanning:rust/log-injection:crates".to_string(),
            "dependabot:GHSA-1111-2222-3333:ring:Cargo.lock".to_string(),
        ]
        .into(),
        ..AlertState::default()
    }
    .to_json();
    GithubAlerts::poll(&mut w);

    let seen = w.parsed_state().seen;
    assert!(!seen.contains("code-scanning:rust/log-injection:crates"));
    assert!(seen.contains("dependabot:GHSA-1111-2222-3333:ring:Cargo.lock"));

    w.now += EVERY;
    w.set_response(
        CODE_SCANNING,
        FetchResult::Ok(vec![log_injection(4, "crates/d.rs")]),
    );
    GithubAlerts::poll(&mut w);

    assert_eq!(w.added.len(), 1);
}

#[test]
fn the_items_that_hold_an_alert_are_the_open_and_parked_ones() {
    let t = Tools::new("alerts-open-parked");
    t.item("tools", "oak", json!({"title": "The oak alert."}));
    t.item("parked/tools", "elm", json!({"title": "The elm alert."}));
    t.item("done/tools", "ash", json!({"title": "The ash alert."}));

    let items = RealAlerts::items_in(&Pairs::at(t.path().join("queue")));

    let titles: Vec<&str> = items.iter().map(|i| i.title.as_str()).collect();
    assert_eq!(titles, ["The oak alert.", "The elm alert."]);
}
