use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Mutex;
use std::time::Duration;

use prw_core::notifier::MockNotifier;
use prw_core::spans::Spans;
use prw_core::started::Started;
use prw_pr::check::{JiraStep, Progress, RepoRead, Report};
use prw_types::clock::FixedClock;
use prw_types::failure::{refused, Failure};

use crate::gauge::{Gauge, Meter};

use super::*;

struct Refusing;

impl Check for Refusing {
    fn check(&self, _progress: &mut dyn FnMut(Progress)) -> Result<Report, Failure> {
        Err(refused("no check in this test"))
    }

    fn offline(&self) {}
}

struct FourSteps;

impl Check for FourSteps {
    fn check(&self, progress: &mut dyn FnMut(Progress)) -> Result<Report, Failure> {
        let read = vec![RepoRead {
            name: "orders".into(),
            start: 0,
            end: 0,
            error: None,
            skipped: None,
            network: false,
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
            slow: Vec::new(),
            stuck: Vec::new(),
            worked: Vec::new(),
            prs: Vec::new(),
            found: Vec::new(),
            before: HashMap::new(),
            jira: JiraStep::skipped("not set up"),
            main: Vec::new(),
            gone_servers: Vec::new(),
        })
    }

    fn offline(&self) {}
}

struct Scripted {
    cpu: Mutex<VecDeque<Option<Duration>>>,
    child_cpu: Mutex<VecDeque<Option<Duration>>>,
    footprint: Option<u64>,
}

impl Scripted {
    fn gauge(cpu: &[Option<u64>], footprint: Option<u64>) -> Gauge {
        Self::with_children(cpu, &[], footprint)
    }

    fn with_children(
        cpu: &[Option<u64>],
        child_cpu: &[Option<u64>],
        footprint: Option<u64>,
    ) -> Gauge {
        Gauge::with(Box::new(Scripted {
            cpu: Mutex::new(
                cpu.iter()
                    .map(|secs| secs.map(Duration::from_secs))
                    .collect(),
            ),
            child_cpu: Mutex::new(
                child_cpu
                    .iter()
                    .map(|secs| secs.map(Duration::from_secs))
                    .collect(),
            ),
            footprint,
        }))
    }
}

impl Meter for Scripted {
    fn cpu(&self) -> Option<Duration> {
        self.cpu.lock().unwrap().pop_front().flatten()
    }

    fn child_cpu(&self) -> Option<Duration> {
        self.child_cpu.lock().unwrap().pop_front().flatten()
    }

    fn footprint(&self) -> Option<u64> {
        self.footprint
    }
}

fn run_rounds(
    count: usize,
    checker: &dyn Check,
    gauge: &Gauge,
) -> Vec<serde_json::Map<String, serde_json::Value>> {
    let dir = std::env::temp_dir().join(format!("prw-round-gauge-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);
    let ((), lines) = Spans::caught(&state_dir, || {
        for _ in 0..count {
            Outcome::run(
                &state_dir,
                checker,
                &FixedClock(1_800_000_000),
                &MockNotifier::new(),
                None,
                false,
                gauge,
            );
        }
    });
    let _ = std::fs::remove_dir_all(&dir);
    lines
        .into_iter()
        .filter(|line| line["span"] == "check.round")
        .collect()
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
            &Gauge::own(),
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
            &Gauge::own(),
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
                    network: true,
                    prs: 0,
                    calls: Vec::new(),
                }],
                unread: Vec::new(),
                seen: HashSet::new(),
                failed: Vec::new(),
                slow: Vec::new(),
                stuck: Vec::new(),
                worked: Vec::new(),
                prs: Vec::new(),
                found: Vec::new(),
                before: HashMap::new(),
                jira: JiraStep::skipped(""),
                main: Vec::new(),
                gone_servers: vec!["github.com".into()],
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
    let mut account = MockGitHost::default();
    account.expect_unreachable().times(0);

    let outcome = Outcome::run(
        &state_dir,
        &checker,
        &FixedClock(1_800_000_000),
        &MockNotifier::default(),
        Some(&account),
        false,
        &Gauge::own(),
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
            Err(refused("dial tcp: no such host").as_network())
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
        &Gauge::own(),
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
                network: true,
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
                slow: Vec::new(),
                stuck: Vec::new(),
                worked: Vec::new(),
                prs: Vec::new(),
                found: Vec::new(),
                before: HashMap::new(),
                jira: JiraStep::skipped(""),
                main: Vec::new(),
                gone_servers: vec!["github.com".into()],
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
    let mut account = MockGitHost::default();
    account.expect_unreachable().times(0);

    let outcome = Outcome::run(
        &state_dir,
        &checker,
        &FixedClock(1_800_000_000),
        &MockNotifier::default(),
        Some(&account),
        false,
        &Gauge::own(),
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
fn a_failed_round_writes_its_cpu_and_memory_and_the_second_its_rest() {
    let gauge = Scripted::gauge(
        &[Some(1), Some(3), Some(5), Some(6)],
        Some(100 * 1024 * 1024),
    );
    let rounds = run_rounds(2, &Refusing, &gauge);
    assert_eq!(rounds.len(), 2);
    assert_eq!(rounds[0]["cpu_ms"], 2000.0);
    assert_eq!(rounds[0]["mem_mb"], 100.0);
    for field in ["rest_ms", "rest_cpu_ms"] {
        assert!(!rounds[0].contains_key(field), "{field}: {:?}", rounds[0]);
    }
    assert_eq!(rounds[1]["cpu_ms"], 1000.0);
    assert_eq!(rounds[1]["mem_mb"], 100.0);
    assert_eq!(rounds[1]["rest_cpu_ms"], 2000.0);
    assert!(rounds[1]["rest_ms"].as_f64().unwrap() >= 0.0);
}

#[test]
fn a_good_round_writes_the_same_numbers() {
    let gauge = Scripted::gauge(
        &[Some(1), Some(2), Some(2), Some(4)],
        Some(50 * 1024 * 1024),
    );
    let rounds = run_rounds(2, &FourSteps, &gauge);
    assert_eq!(rounds[0]["cpu_ms"], 1000.0);
    assert!(!rounds[0].contains_key("rest_ms"));
    assert_eq!(rounds[1]["cpu_ms"], 2000.0);
    assert_eq!(rounds[1]["rest_cpu_ms"], 0.0);
    assert_eq!(rounds[1]["mem_mb"], 50.0);
}

#[test]
fn a_reading_the_system_does_not_give_is_no_field_and_not_a_zero() {
    let gauge = Scripted::gauge(&[], None);
    let rounds = run_rounds(2, &Refusing, &gauge);
    for round in &rounds {
        for field in [
            "cpu_ms",
            "child_cpu_ms",
            "mem_mb",
            "rest_cpu_ms",
            "rest_child_cpu_ms",
        ] {
            assert!(!round.contains_key(field), "{field}: {round:?}");
        }
    }
    assert!(!rounds[0].contains_key("rest_ms"));
    assert!(rounds[1].contains_key("rest_ms"));
}

#[test]
fn a_round_writes_child_cpu_and_rest_child_cpu() {
    let gauge = Scripted::with_children(
        &[Some(1), Some(2), Some(2), Some(3)],
        &[Some(10), Some(14), Some(17), Some(19)],
        None,
    );
    let rounds = run_rounds(2, &Refusing, &gauge);
    assert_eq!(rounds[0]["child_cpu_ms"], 4000.0);
    assert!(!rounds[0].contains_key("rest_child_cpu_ms"));
    assert_eq!(rounds[1]["child_cpu_ms"], 2000.0);
    assert_eq!(rounds[1]["rest_child_cpu_ms"], 3000.0);
}

#[cfg(unix)]
#[test]
#[allow(clippy::disallowed_methods)]
fn a_round_records_child_cpu_of_a_program_it_runs_without_raising_own_cpu() {
    struct RunsChild;

    impl Check for RunsChild {
        fn check(&self, _progress: &mut dyn FnMut(Progress)) -> Result<Report, Failure> {
            let status = std::process::Command::new("awk")
                .arg("BEGIN { for (i = 0; i < 3000000; i++) s += i }")
                .status()
                .unwrap();
            assert!(status.success());
            Err(refused("done"))
        }

        fn offline(&self) {}
    }

    let rounds = run_rounds(1, &RunsChild, &Gauge::own());
    let round = &rounds[0];
    let child_ms = round["child_cpu_ms"].as_f64().unwrap();
    let own_ms = round["cpu_ms"].as_f64().unwrap();
    assert!(child_ms >= 50.0, "child_cpu_ms={child_ms}, round={round:?}");
    assert!(own_ms < 50.0, "cpu_ms={own_ms}, round={round:?}");
}

fn first_then_second() -> String {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static READS: AtomicUsize = AtomicUsize::new(0);
    if READS.fetch_add(1, Ordering::SeqCst) == 0 {
        "v1.442.1".into()
    } else {
        "v1.442.2".into()
    }
}

#[test]
fn a_round_carries_the_version_that_was_running_at_the_start() {
    Started::keep(first_then_second);
    let rounds = run_rounds(2, &Refusing, &Scripted::gauge(&[], None));
    Started::keep(first_then_second);
    assert_eq!(rounds[0]["v"], "v1.442.1");
    assert_eq!(rounds[1]["v"], "v1.442.1");
}

#[cfg(unix)]
fn setup_login_ends_env(
    name: &str,
    config: &str,
    claude_out: &str,
) -> (std::path::PathBuf, StateDir) {
    use std::os::unix::fs::PermissionsExt;

    let dir = std::env::temp_dir().join(format!("prw-loop-login-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let bin = dir.join("bin");
    let state_path = dir.join("state");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&state_path).unwrap();
    let fake_claude = bin.join("claude");
    std::fs::write(&fake_claude, format!("#!/bin/sh\necho '{claude_out}'\n")).unwrap();
    std::fs::set_permissions(&fake_claude, std::fs::Permissions::from_mode(0o755)).unwrap();

    let state_dir = StateDir::new(&state_path);
    std::fs::write(state_dir.config(), config).unwrap();
    std::env::set_var("PATH", &bin);
    std::env::set_var("PRW_PLACES", &bin);
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    prw_core::cli::providers::Providers::clear_cache();
    (dir, state_dir)
}

#[cfg(unix)]
#[test]
fn login_ends_notice_tells_once_per_day_in_working_hours() {
    let end = 1_798_064_014;
    let day = 86_400;
    let out =
        r#"{"loggedIn":true,"email":"lena@acme.test","loginExpiresAt":"2026-12-23T22:13:34.371Z"}"#;
    let (dir, state_dir) = setup_login_ends_env("daily", "{}", out);

    let sent = std::sync::Arc::new(Mutex::new(Vec::<String>::new()));
    let sent_clone = std::sync::Arc::clone(&sent);
    let mut notifier = MockNotifier::new();
    notifier.expect_send().returning(move |_, notice| {
        sent_clone.lock().unwrap().push(notice.message.clone());
    });

    let now = end - 2 * day;
    Outcome::run(
        &state_dir,
        &FourSteps,
        &FixedClock(now),
        &notifier,
        None,
        false,
        &Scripted::gauge(&[], None),
    );
    Outcome::run(
        &state_dir,
        &FourSteps,
        &FixedClock(now + 3600),
        &notifier,
        None,
        false,
        &Scripted::gauge(&[], None),
    );
    Outcome::run(
        &state_dir,
        &FourSteps,
        &FixedClock(now + day),
        &notifier,
        None,
        false,
        &Scripted::gauge(&[], None),
    );

    let messages = sent.lock().unwrap().clone();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(messages.len(), 2, "{messages:?}");
    assert_eq!(
        messages[0],
        "Claude Code's sign-in ends between 20 Dec and 23 Dec. Run claude auth login before then."
    );
}

#[cfg(unix)]
#[test]
fn login_ends_notice_respects_notifications_off_and_working_hours_and_window() {
    let end = 1_798_064_014;
    let day = 86_400;
    let out =
        r#"{"loggedIn":true,"email":"lena@acme.test","loginExpiresAt":"2026-12-23T22:13:34.371Z"}"#;

    let (dir_off, state_off) =
        setup_login_ends_env("off", r#"{"notifications":{"on":false}}"#, out);
    let mut notifier = MockNotifier::new();
    notifier.expect_send().times(0);
    Outcome::run(
        &state_off,
        &FourSteps,
        &FixedClock(end - 2 * day),
        &notifier,
        None,
        false,
        &Scripted::gauge(&[], None),
    );
    let conn = prw_store::store::open(&state_off.db()).unwrap();
    assert!(prw_store::keep::Keep::on(&conn)
        .note_get("login-ends-told", "claude")
        .unwrap()
        .is_none());
    let _ = std::fs::remove_dir_all(&dir_off);

    let (dir_hrs, state_hrs) = setup_login_ends_env(
        "hrs",
        r#"{"working_hours":{"on":true,"from":"09:00","to":"17:00"}}"#,
        out,
    );
    let sent = std::sync::Arc::new(Mutex::new(Vec::<String>::new()));
    let sent_clone = std::sync::Arc::clone(&sent);
    let mut notifier = MockNotifier::new();
    notifier.expect_send().returning(move |_, notice| {
        sent_clone.lock().unwrap().push(notice.message.clone());
    });
    let night = 1_797_897_600;
    let morning = 1_797_933_600;
    Outcome::run(
        &state_hrs,
        &FourSteps,
        &FixedClock(night),
        &notifier,
        None,
        false,
        &Scripted::gauge(&[], None),
    );
    assert!(sent.lock().unwrap().is_empty());
    let conn = prw_store::store::open(&state_hrs.db()).unwrap();
    assert!(prw_store::keep::Keep::on(&conn)
        .note_get("login-ends-told", "claude")
        .unwrap()
        .is_none());
    Outcome::run(
        &state_hrs,
        &FourSteps,
        &FixedClock(morning),
        &notifier,
        None,
        false,
        &Scripted::gauge(&[], None),
    );
    assert_eq!(sent.lock().unwrap().len(), 1);
    let _ = std::fs::remove_dir_all(&dir_hrs);

    let (dir_far, state_far) = setup_login_ends_env("far", "{}", out);
    let mut notifier = MockNotifier::new();
    notifier.expect_send().times(0);
    Outcome::run(
        &state_far,
        &FourSteps,
        &FixedClock(end - 8 * day),
        &notifier,
        None,
        false,
        &Scripted::gauge(&[], None),
    );
    let _ = std::fs::remove_dir_all(&dir_far);

    let (dir_none, state_none) = setup_login_ends_env("none", "{}", r#"{"loggedIn":true}"#);
    let mut notifier = MockNotifier::new();
    notifier.expect_send().times(0);
    Outcome::run(
        &state_none,
        &FourSteps,
        &FixedClock(end - 2 * day),
        &notifier,
        None,
        false,
        &Scripted::gauge(&[], None),
    );
    let _ = std::fs::remove_dir_all(&dir_none);
}

#[test]
fn round_pauses_only_on_network_flag_not_error_words() {
    use prw_core::githost::MockGitHost;
    use prw_pr::check::{JiraStep, RepoRead};
    use std::collections::{HashMap, HashSet};

    struct OneRead {
        why: &'static str,
        network: bool,
    }

    impl Check for OneRead {
        fn check(&self, _progress: &mut dyn FnMut(Progress)) -> Result<Report, Failure> {
            Ok(Report {
                repos: 1,
                calls: 0,
                names: 0,
                read: vec![RepoRead {
                    name: "orders".into(),
                    start: 0,
                    end: 0,
                    error: Some(self.why.into()),
                    skipped: None,
                    network: self.network,
                    prs: 0,
                    calls: Vec::new(),
                }],
                unread: Vec::new(),
                seen: HashSet::new(),
                failed: vec![("orders".into(), self.why.into())],
                slow: Vec::new(),
                stuck: Vec::new(),
                worked: Vec::new(),
                prs: Vec::new(),
                found: Vec::new(),
                before: HashMap::new(),
                jira: JiraStep::skipped(""),
                main: Vec::new(),
                gone_servers: if self.network {
                    vec!["github.com".into()]
                } else {
                    Vec::new()
                },
            })
        }

        fn offline(&self) {}
    }

    let dir = std::env::temp_dir().join(format!("prw-round-table-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("config.json"),
        r#"{"github_host": "github.com", "repos": [{"repo": "acme/orders"}]}"#,
    )
    .unwrap();
    let state_dir = StateDir::new(&dir);

    let cases = [
        ("timeout", "GitHub did not answer in time", true, true),
        ("refused", "connection refused", true, true),
        ("reset", "connection reset", true, true),
        ("dns", "no such host", true, true),
        ("tls", "tls handshake failure", true, true),
        ("proxy", "could not resolve proxy", true, true),
        ("http401", "HTTP 401", false, false),
        ("http403", "HTTP 403", false, false),
        ("http404", "HTTP 404", false, false),
        ("http429", "HTTP 429", false, false),
        ("http502", "HTTP 502", false, false),
        ("rate_limit", "API rate limit exceeded", false, false),
        ("own_limit", "reading orders took over 4 min", false, false),
        (
            "stopped",
            "GitHub was stopped: its check ran past its limit",
            false,
            false,
        ),
        ("http404_timed_out", "timed out (HTTP 404)", false, false),
    ];
    for (name, why, network, expected_paused) in cases {
        let mut account = MockGitHost::new();
        account.expect_unreachable().returning(|_| true);
        let outcome = Outcome::run(
            &state_dir,
            &OneRead { why, network },
            &FixedClock(1_800_000_000),
            &MockNotifier::new(),
            Some(&account),
            false,
            &Gauge::own(),
        );
        assert_eq!(outcome.paused.is_some(), expected_paused, "{name}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn each_check_looks_again_at_a_program_that_gave_no_answer_and_only_then() {
    use std::os::unix::fs::PermissionsExt;

    let dir = std::env::temp_dir().join(format!("prw-loop-misses-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let bin = dir.join("bin");
    let state_path = dir.join("state");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&state_path).unwrap();
    let count = dir.join("count");
    let claude = bin.join("claude");
    std::fs::write(
        &claude,
        format!("#!/bin/sh\necho x >> '{}'\nexit 1\n", count.display()),
    )
    .unwrap();
    std::fs::set_permissions(&claude, std::fs::Permissions::from_mode(0o755)).unwrap();
    let state_dir = StateDir::new(&state_path);
    std::fs::write(state_dir.config(), "{}").unwrap();
    std::env::set_var("PATH", &bin);
    std::env::set_var("PRW_PLACES", &bin);
    std::env::set_var("PRW_CLAUDE_URL", "http://127.0.0.1:1/");
    prw_core::cli::providers::Providers::clear_cache();
    let runs = || std::fs::read_to_string(&count).map_or(0, |text| text.lines().count());

    let round = || {
        Outcome::run(
            &state_dir,
            &FourSteps,
            &FixedClock(1_798_000_000),
            &MockNotifier::new(),
            None,
            false,
            &Scripted::gauge(&[], None),
        )
    };
    round();
    let after_first = runs();
    round();
    let after_second = runs();
    prw_core::cli::providers::Providers::clear_cache();
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(after_first, 1);
    assert_eq!(after_second, 2);
}

#[test]
fn one_gone_server_of_two_runs_told_notifies_healthy_and_writes_no_errors_for_gone() {
    use prw_core::githost::MockGitHost;
    use prw_pr::engine::Answer;
    use prw_pr::picture::Picture;

    struct PartialGone;

    impl Check for PartialGone {
        fn check(&self, _progress: &mut dyn FnMut(Progress)) -> Result<Report, Failure> {
            let old = Picture {
                key: "orders#1".into(),
                mine: true,
                author: "me".into(),
                title: "Fix bug".into(),
                approvals: 0,
                head: Some("abc1234".parse().unwrap()),
                ..Picture::default()
            };
            let pic = Picture {
                approvals: 1,
                ..old.clone()
            };
            let mut answer = Answer::new("orders#1", "InReview");
            answer.moved = true;
            let mut before = HashMap::new();
            before.insert("orders#1".into(), old);
            Ok(Report {
                repos: 2,
                calls: 1,
                names: 0,
                read: vec![
                    RepoRead {
                        name: "orders".into(),
                        start: 0,
                        end: 1,
                        error: None,
                        skipped: None,
                        network: false,
                        prs: 1,
                        calls: Vec::new(),
                    },
                    RepoRead {
                        name: "tools".into(),
                        start: 0,
                        end: 1,
                        error: None,
                        skipped: Some("could not reach git.corp.test".into()),
                        network: true,
                        prs: 0,
                        calls: Vec::new(),
                    },
                ],
                unread: Vec::new(),
                seen: ["orders".to_string()].into(),
                failed: Vec::new(),
                slow: Vec::new(),
                stuck: Vec::new(),
                worked: Vec::new(),
                prs: vec![(answer, String::new())],
                found: vec![pic],
                before,
                jira: JiraStep::skipped("not set up"),
                main: Vec::new(),
                gone_servers: vec!["git.corp.test".into()],
            })
        }

        fn offline(&self) {}
    }

    let dir = std::env::temp_dir().join(format!("prw-round-partial-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("config.json"),
        r#"{"github_host": "github.com", "repos": [
            {"repo": "acme/orders", "name": "orders"},
            {"repo": "corp/tools", "name": "tools", "host": "git.corp.test"}
        ]}"#,
    )
    .unwrap();
    let state_dir = StateDir::new(&dir);
    let sent = std::sync::Arc::new(Mutex::new(Vec::<String>::new()));
    let sent_ref = std::sync::Arc::clone(&sent);
    let mut notifier = MockNotifier::default();
    notifier.expect_send().returning(move |_, notice| {
        sent_ref.lock().unwrap().push(notice.message.clone());
    });
    let mut account = MockGitHost::default();
    account.expect_unreachable().times(0);

    let (outcome, actions) = prw_core::log::captured(|| {
        Outcome::run(
            &state_dir,
            &PartialGone,
            &FixedClock(1_800_000_000),
            &notifier,
            Some(&account),
            false,
            &Gauge::own(),
        )
    });

    assert_eq!(outcome.paused, None);
    assert!(outcome.ok);
    assert!(
        actions.iter().any(|line| line.starts_with("check:")),
        "{actions:?}"
    );
    assert!(!sent.lock().unwrap().is_empty());
    let shown = Steps::new(&state_dir).shown();
    assert!(shown["endedAt"].is_string());
    let conn = prw_store::store::open(&state_dir.db()).unwrap();
    let records = prw_errors::Record::list(&conn, false).unwrap();
    assert!(records.is_empty(), "{records:?}");

    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn all_servers_gone_pauses_even_when_repo_text_says_took_over_8_s() {
    use prw_core::githost::MockGitHost;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct AllGoneSlowText(AtomicUsize);

    impl Check for AllGoneSlowText {
        fn check(&self, _progress: &mut dyn FnMut(Progress)) -> Result<Report, Failure> {
            Ok(Report {
                repos: 2,
                calls: 0,
                names: 0,
                read: vec![
                    RepoRead {
                        name: "orders".into(),
                        start: 0,
                        end: 8000,
                        error: None,
                        skipped: Some("reading orders took over 8 s".into()),
                        network: false,
                        prs: 0,
                        calls: Vec::new(),
                    },
                    RepoRead {
                        name: "tools".into(),
                        start: 0,
                        end: 8000,
                        error: None,
                        skipped: Some("reading tools took over 8 s".into()),
                        network: false,
                        prs: 0,
                        calls: Vec::new(),
                    },
                ],
                unread: Vec::new(),
                seen: HashSet::new(),
                failed: Vec::new(),
                slow: Vec::new(),
                stuck: Vec::new(),
                worked: Vec::new(),
                prs: Vec::new(),
                found: Vec::new(),
                before: HashMap::new(),
                jira: JiraStep::skipped(""),
                main: Vec::new(),
                gone_servers: vec!["git.corp.test".into(), "github.com".into()],
            })
        }

        fn offline(&self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    let dir = std::env::temp_dir().join(format!("prw-round-all-slow-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("config.json"),
        r#"{"github_host": "github.com", "repos": [
            {"repo": "acme/orders", "name": "orders"},
            {"repo": "corp/tools", "name": "tools", "host": "git.corp.test"}
        ]}"#,
    )
    .unwrap();
    let state_dir = StateDir::new(&dir);
    let checker = AllGoneSlowText(AtomicUsize::new(0));
    let mut account = MockGitHost::default();
    account.expect_unreachable().times(0);

    let outcome = Outcome::run(
        &state_dir,
        &checker,
        &FixedClock(1_800_000_000),
        &MockNotifier::default(),
        Some(&account),
        false,
        &Gauge::own(),
    );
    assert_eq!(outcome.paused, Some(Place::GitHub));
    assert!(!outcome.ok);
    assert_eq!(checker.0.load(Ordering::SeqCst), 1);

    let _ = std::fs::remove_dir_all(&dir);
}
