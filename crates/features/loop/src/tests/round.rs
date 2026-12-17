use prw_core::notifier::MockNotifier;
use prw_core::spans::Spans;
use prw_pr::check::{Progress, Report};
use prw_types::clock::FixedClock;
use prw_types::failure::{refused, Failure};

use super::*;

struct Refusing;

impl Check for Refusing {
    fn check(&self, _progress: &mut dyn FnMut(Progress)) -> Result<Report, Failure> {
        Err(refused("no check in this test"))
    }

    fn offline(&self) {}
}

#[test]
fn a_check_round_writes_one_span() {
    let dir = std::env::temp_dir().join(format!("prw-round-span-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);
    let (outcome, lines) = Spans::caught(&state_dir, || {
        Outcome::run(
            &state_dir,
            &Refusing,
            &FixedClock(1_800_000_000),
            &MockNotifier::new(),
            None,
            false,
        )
    });
    assert!(!outcome.ok);
    let rounds: Vec<_> = lines
        .iter()
        .filter(|line| line["span"] == "check.round")
        .collect();
    assert_eq!(rounds.len(), 1, "{lines:?}");
    assert_eq!(rounds[0]["ok"], false);
}

#[test]
fn check_step_spans_cover_four_steps_in_order() {
    use prw_pr::check::{JiraStep, RepoRead};
    use std::collections::{HashMap, HashSet};

    struct FourSteps;

    impl Check for FourSteps {
        fn check(&self, progress: &mut dyn FnMut(Progress)) -> Result<Report, Failure> {
            let read = vec![RepoRead {
                name: "orders".into(),
                start: 0,
                end: 0,
                error: None,
                skipped: None,
                prs: 0,
                calls: Vec::new(),
            }];
            progress(Progress::Read { repos: &read });
            progress(Progress::Cards { cards: 0 });
            progress(Progress::Act { lines: Vec::new() });
            Ok(Report {
                repos: 1,
                calls: 0,
                names: 0,
                read,
                unread: Vec::new(),
                seen: HashSet::new(),
                failed: Vec::new(),
                stuck: Vec::new(),
                worked: Vec::new(),
                prs: Vec::new(),
                found: Vec::new(),
                before: HashMap::new(),
                jira: JiraStep::skipped("not set up"),
                main: Vec::new(),
            })
        }

        fn offline(&self) {}
    }

    let dir = std::env::temp_dir().join(format!("prw-round-steps-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);
    let (outcome, lines) = Spans::caught(&state_dir, || {
        Outcome::run(
            &state_dir,
            &FourSteps,
            &FixedClock(1_800_000_000),
            &MockNotifier::new(),
            None,
            false,
        )
    });
    let _ = std::fs::remove_dir_all(&dir);

    assert!(outcome.ok);
    let steps: Vec<_> = lines
        .iter()
        .filter(|line| line["span"] == "check.step")
        .collect();
    let names: Vec<&str> = steps
        .iter()
        .filter_map(|line| line["step"].as_str())
        .collect();
    assert_eq!(names, ["github", "cards", "act", "jira"]);
    let round_ms = lines
        .iter()
        .find(|line| line["span"] == "check.round")
        .and_then(|line| line["ms"].as_f64())
        .unwrap();
    for step in steps {
        let step_ms = step["ms"].as_f64().unwrap();
        assert!(step_ms <= round_ms + 0.1, "{step_ms} > {round_ms}");
    }
}

#[test]
fn offline_check_triggers_rate_limit_probe_and_pauses() {
    use prw_core::githost::MockGitHost;
    use prw_pr::check::{JiraStep, RepoRead};
    use std::collections::{HashMap, HashSet};
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct OfflineSkipped(AtomicUsize);

    impl Check for OfflineSkipped {
        fn check(&self, _progress: &mut dyn FnMut(Progress)) -> Result<Report, Failure> {
            Ok(Report {
                repos: 1,
                calls: 0,
                names: 0,
                read: vec![RepoRead {
                    name: "orders".into(),
                    start: 0,
                    end: 0,
                    error: None,
                    skipped: Some("dial tcp: no such host".into()),
                    prs: 0,
                    calls: Vec::new(),
                }],
                unread: Vec::new(),
                seen: HashSet::new(),
                failed: Vec::new(),
                stuck: Vec::new(),
                worked: Vec::new(),
                prs: Vec::new(),
                found: Vec::new(),
                before: HashMap::new(),
                jira: JiraStep::skipped(""),
                main: Vec::new(),
            })
        }

        fn offline(&self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    let dir = std::env::temp_dir().join(format!("prw-round-offline-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("config.json"),
        r#"{"github_host": "github.com", "repos": [{"repo": "acme/orders"}]}"#,
    )
    .unwrap();
    let state_dir = StateDir::new(&dir);
    let checker = OfflineSkipped(AtomicUsize::new(0));
    let mut account = MockGitHost::new();
    account
        .expect_unreachable()
        .times(1)
        .returning(|host| host == "github.com");

    let outcome = Outcome::run(
        &state_dir,
        &checker,
        &FixedClock(1_800_000_000),
        &MockNotifier::new(),
        Some(&account),
        false,
    );
    assert_eq!(outcome.paused, Some(Place::GitHub));
    assert!(!outcome.ok);
    assert_eq!(checker.0.load(Ordering::SeqCst), 1);
    let shown = Steps::new(&state_dir).shown();
    assert!(shown["endedAt"].is_string());
    let steps = shown["steps"].as_array().unwrap();
    assert!(!steps.iter().any(|one| one["state"] == "running"));
    assert!(!steps.iter().any(|one| one["state"] == "failed"));
    assert!(steps
        .iter()
        .any(|one| one["state"] == "skipped" && one["summary"] == Place::GitHub.text()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn offline_err_closes_steps_and_pauses() {
    use prw_core::githost::MockGitHost;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct OfflineErr(AtomicUsize);

    impl Check for OfflineErr {
        fn check(&self, _progress: &mut dyn FnMut(Progress)) -> Result<Report, Failure> {
            Err(refused("dial tcp: no such host"))
        }

        fn offline(&self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    let dir = std::env::temp_dir().join(format!("prw-round-offline-err-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("config.json"),
        r#"{"github_host": "github.com", "repos": [{"repo": "acme/orders"}]}"#,
    )
    .unwrap();
    let state_dir = StateDir::new(&dir);
    let checker = OfflineErr(AtomicUsize::new(0));
    let mut account = MockGitHost::new();
    account
        .expect_unreachable()
        .times(1)
        .returning(|host| host == "github.com");

    let outcome = Outcome::run(
        &state_dir,
        &checker,
        &FixedClock(1_800_000_000),
        &MockNotifier::new(),
        Some(&account),
        false,
    );
    assert_eq!(outcome.paused, Some(Place::GitHub));
    assert!(!outcome.ok);
    assert_eq!(checker.0.load(Ordering::SeqCst), 1);
    let shown = Steps::new(&state_dir).shown();
    assert!(shown["endedAt"].is_string());
    let steps = shown["steps"].as_array().unwrap();
    assert!(!steps.iter().any(|one| one["state"] == "running"));
    assert!(!steps.iter().any(|one| one["state"] == "failed"));
    assert!(steps
        .iter()
        .any(|one| one["state"] == "skipped" && one["summary"] == Place::GitHub.text()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn lost_answer_triggers_rate_limit_probe_and_pauses() {
    use prw_core::githost::MockGitHost;
    use prw_pr::check::{JiraStep, RepoRead};
    use std::collections::{HashMap, HashSet};
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct LostAnswer(AtomicUsize);

    impl Check for LostAnswer {
        fn check(&self, progress: &mut dyn FnMut(Progress)) -> Result<Report, Failure> {
            let read = vec![RepoRead {
                name: "orders".into(),
                start: 0,
                end: 0,
                error: Some("no answer from github.com: connection closed".into()),
                skipped: None,
                prs: 0,
                calls: Vec::new(),
            }];
            progress(Progress::Read { repos: &read });
            Ok(Report {
                repos: 1,
                calls: 0,
                names: 0,
                read,
                unread: Vec::new(),
                seen: HashSet::new(),
                failed: vec![(
                    "orders".into(),
                    "no answer from github.com: connection closed".into(),
                )],
                stuck: Vec::new(),
                worked: Vec::new(),
                prs: Vec::new(),
                found: Vec::new(),
                before: HashMap::new(),
                jira: JiraStep::skipped(""),
                main: Vec::new(),
            })
        }

        fn offline(&self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    let dir = std::env::temp_dir().join(format!("prw-round-lost-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("config.json"),
        r#"{"github_host": "github.com", "repos": [{"repo": "acme/orders"}]}"#,
    )
    .unwrap();
    let state_dir = StateDir::new(&dir);
    let checker = LostAnswer(AtomicUsize::new(0));
    let mut account = MockGitHost::new();
    account
        .expect_unreachable()
        .times(1)
        .returning(|host| host == "github.com");

    let outcome = Outcome::run(
        &state_dir,
        &checker,
        &FixedClock(1_800_000_000),
        &MockNotifier::new(),
        Some(&account),
        false,
    );
    assert_eq!(outcome.paused, Some(Place::GitHub));
    assert!(!outcome.ok);
    assert_eq!(checker.0.load(Ordering::SeqCst), 1);
    let shown = Steps::new(&state_dir).shown();
    assert!(shown["endedAt"].is_string());
    let steps = shown["steps"].as_array().unwrap();
    assert!(!steps.iter().any(|one| one["state"] == "running"));
    assert!(!steps.iter().any(|one| one["state"] == "failed"));
    assert!(steps
        .iter()
        .any(|one| one["state"] == "skipped" && one["summary"] == Place::GitHub.text()));
    let _ = std::fs::remove_dir_all(&dir);
}
