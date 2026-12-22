use mockall::predicate::eq;
use prw_core::cli::provider::MockProvider;
use prw_core::notifier::MockNotifier;
use prw_core::PlanError;
use prw_store::store;
use serde_json::Value;

use super::*;

const NOW: i64 = 1_793_793_600;
const SATURDAY_NOON: i64 = 1_794_052_800;
const DAY: i64 = 86_400;

struct World {
    dir: std::path::PathBuf,
    state_dir: StateDir,
    conn: Db,
}

impl World {
    fn new(name: &str, read: bool) -> World {
        std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
        let dir = prw_types::fresh_dir(&format!("prw-hold-{name}"));
        std::env::set_var("CLAUDE_CONFIG_DIR", dir.join("claude"));
        let state_dir = StateDir::new(&dir);
        Settings::put(&state_dir, &["usage", "read"], json!(read)).unwrap();
        let conn = store::open(&state_dir.db()).unwrap();
        World {
            dir,
            state_dir,
            conn,
        }
    }

    fn told_day(&self) -> serde_json::Value {
        TOLD_DAY.get(&self.conn).unwrap()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.dir).ok();
    }
}

fn held() -> Held {
    Held {
        limit: "week budget",
        until: SATURDAY_NOON,
    }
}

fn told(times: usize) -> MockNotifier {
    let mut notifier = MockNotifier::new();
    let notice = Notice {
        message: "PR Watch waits for its week budget until about Sat 12:00".into(),
        ..Notice::default()
    };
    notifier
        .expect_send()
        .with(eq("PR Watch"), eq(notice))
        .times(times)
        .return_const(());
    notifier
}

#[test]
fn a_wait_is_told_once_a_day_with_its_words() {
    let mut w = World::new("once", true);
    let (link, notifier) = (MockProvider::new(), told(1));
    let hold = Hold::new(&w.state_dir, &link, &notifier, &prw_errors::ErrorLog);

    hold.tell(&mut w.conn, &held(), NOW).unwrap();
    hold.tell(&mut w.conn, &held(), NOW + 3600).unwrap();

    assert_eq!(w.told_day(), json!("2026-11-04"));
}

#[test]
fn the_next_day_tells_again() {
    let mut w = World::new("next", true);
    let (link, notifier) = (MockProvider::new(), told(2));
    let hold = Hold::new(&w.state_dir, &link, &notifier, &prw_errors::ErrorLog);

    hold.tell(&mut w.conn, &held(), NOW).unwrap();
    hold.tell(&mut w.conn, &held(), NOW + DAY).unwrap();

    assert_eq!(w.told_day(), json!("2026-11-05"));
}

fn silent_then_told_once(name: &str, setting: &str, before: Value, after: Value) {
    let mut w = World::new(name, true);
    let link = MockProvider::new();
    Settings::put(&w.state_dir, &[setting], before).unwrap();
    let silent = told(0);

    Hold::new(&w.state_dir, &link, &silent, &prw_errors::ErrorLog)
        .tell(&mut w.conn, &held(), NOW)
        .unwrap();

    assert_ne!(w.told_day(), json!("2026-11-04"));

    Settings::put(&w.state_dir, &[setting], after).unwrap();
    let notifier = told(1);
    let hold = Hold::new(&w.state_dir, &link, &notifier, &prw_errors::ErrorLog);
    hold.tell(&mut w.conn, &held(), NOW + 2 * 3600).unwrap();
    hold.tell(&mut w.conn, &held(), NOW + 3 * 3600).unwrap();

    assert_eq!(w.told_day(), json!("2026-11-04"));
}

#[test]
fn with_notifications_off_nothing_is_sent_until_the_switch_is_on_again() {
    silent_then_told_once("off", "notifications", json!(false), json!(true));
}

#[test]
fn a_wait_found_outside_the_working_hours_is_told_once_they_start() {
    let hours = json!({"on": true, "from": "13:00", "to": "17:00"});
    silent_then_told_once("outside", "working_hours", hours.clone(), hours);
}

#[test]
fn with_the_read_off_nothing_waits_and_the_plan_is_not_read() {
    let mut w = World::new("unread", false);
    let (link, notifier) = (MockProvider::new(), MockNotifier::new());

    let answer = Hold::new(&w.state_dir, &link, &notifier, &prw_errors::ErrorLog).check_for(
        &mut w.conn,
        SourceId::Claude,
        "review",
        NOW,
        &[],
    );

    assert_eq!(answer, Ok(None));
}

#[test]
fn a_plan_that_cannot_be_read_holds_nothing() {
    let mut w = World::new("nonet", true);
    let mut link = MockProvider::new();
    link.expect_plan().returning(|| Err(PlanError::NoNetwork));
    let notifier = MockNotifier::new();

    let answer = Hold::new(&w.state_dir, &link, &notifier, &prw_errors::ErrorLog).check_for(
        &mut w.conn,
        SourceId::Claude,
        "review",
        NOW,
        &[],
    );

    assert_eq!(answer, Ok(None));
}

#[test]
fn waiting_reads_the_kept_wait_of_a_kind_only_until_it_ends() {
    let w = World::new("waiting-read", true);
    prw_store::keep::Keep::on(&w.conn)
        .note_put(
            crate::held::WAITS,
            "fix",
            &json!({"limit": "week stop", "until": NOW + 600}).to_string(),
        )
        .unwrap();

    assert!(Held::waiting_for(&w.conn, SourceId::Claude, "fix", NOW).is_some());
    assert!(Held::waiting_for(&w.conn, SourceId::Claude, "plan", NOW).is_none());
    assert!(Held::waiting_for(&w.conn, SourceId::Claude, "fix", NOW + 601).is_none());
}

#[test]
fn the_waits_line_names_the_soonest_wait_of_its_source_or_of_all() {
    let mut w = World::new("waits-line", true);
    Held::put_wait(&mut w.conn, SourceId::Claude, "fix", "week stop", NOW + 600).unwrap();
    Held::put_wait(
        &mut w.conn,
        SourceId::AgyGemini,
        "review",
        "pool stop",
        NOW + 300,
    )
    .unwrap();
    let claude = UsageWords::waits("week stop", NOW + 600, NOW);
    let gemini = UsageWords::waits("pool stop", NOW + 300, NOW);

    assert_eq!(
        Held::waits_line(&w.conn, Some(SourceId::Claude), NOW),
        Ok(claude)
    );
    assert_eq!(
        Held::waits_line(&w.conn, Some(SourceId::AgyGemini), NOW),
        Ok(gemini.clone())
    );
    assert_eq!(Held::waits_line(&w.conn, None, NOW), Ok(gemini));
}

mod pace_gate {
    use super::*;
    use crate::agy::{AgyUsage, SourceId};
    use crate::series::Series;
    use prw_core::cli::usagebucket::UsageBucket;
    use prw_core::cli::usagegroup::UsageGroup;
    use prw_core::plan::Plan;
    use prw_store::keep;

    const RESET: i64 = 1_794_182_400;
    const START: i64 = RESET - 7 * DAY;

    fn seed_claude(w: &mut World, week: f64, window: Option<f64>) -> MockProvider {
        keep::Keep::on(&w.conn)
            .note_put("usage-per-point", "week", "100")
            .unwrap();
        keep::Keep::on(&w.conn)
            .note_put("usage-per-point", "window", "100")
            .unwrap();
        let plan = Plan {
            week,
            week_reset: prw_types::clock::stamp(RESET),
            window,
            window_reset: window.map(|_| prw_types::clock::stamp(NOW + 3600)),
            kind: Some("max".into()),
        };
        let mut link = MockProvider::new();
        link.expect_plan().returning(move || Ok(plan.clone()));
        link
    }

    struct FakeAgy(Vec<UsageGroup>);

    impl AgyUsage for FakeAgy {
        fn groups(
            &self,
            _state_dir: &StateDir,
        ) -> Result<Vec<UsageGroup>, prw_core::cli::providererror::ProviderError> {
            Ok(self.0.clone())
        }
    }

    #[test]
    fn three_mode_gate_holds_and_releases_with_hysteresis_and_hard_stops() {
        let mut w = World::new("pace-modes", true);
        Settings::put(&w.state_dir, &["notifications"], json!(false)).unwrap();
        let mid = START + 3 * DAY;
        let link = seed_claude(&mut w, 60.0, Some(50.0));
        let notifier = MockNotifier::new();

        Settings::put(&w.state_dir, &["usage", "mode"], json!("whole")).unwrap();
        Settings::put(&w.state_dir, &["usage", "stop_week"], json!(90)).unwrap();
        let whole_ok = Hold::new(&w.state_dir, &link, &notifier, &prw_errors::ErrorLog)
            .check_for(&mut w.conn, SourceId::Claude, "review", mid, &[])
            .unwrap();
        assert_eq!(whole_ok, None);

        Settings::put(&w.state_dir, &["usage", "mode"], json!("workdays")).unwrap();
        Settings::put(&w.state_dir, &["usage", "keep_day"], json!(25)).unwrap();
        let workdays_held = Hold::new(&w.state_dir, &link, &notifier, &prw_errors::ErrorLog)
            .check_for(&mut w.conn, SourceId::Claude, "review", mid, &[])
            .unwrap();
        assert!(
            workdays_held
                .as_ref()
                .is_some_and(|h| h.limit == "workday reserve"),
            "{workdays_held:?}"
        );

        Settings::put(&w.state_dir, &["usage", "mode"], json!("calendar")).unwrap();
        Settings::put(&w.state_dir, &["usage", "points"], json!(10)).unwrap();
        Settings::put(&w.state_dir, &["usage", "pause_start"], json!(2)).unwrap();
        Settings::put(&w.state_dir, &["usage", "corner"], json!(1)).unwrap();
        Settings::put(&w.state_dir, &["usage", "resume"], json!(true)).unwrap();
        Settings::put(&w.state_dir, &["usage", "gap"], json!(10)).unwrap();

        let cal_held = Hold::new(&w.state_dir, &link, &notifier, &prw_errors::ErrorLog)
            .check_for(&mut w.conn, SourceId::Claude, "review", mid, &[])
            .unwrap();
        assert!(
            cal_held.as_ref().is_some_and(|h| h.limit == "pace gate"),
            "{cal_held:?}"
        );

        Settings::put(&w.state_dir, &["usage", "spend"], json!(20)).unwrap();
        Settings::put(&w.state_dir, &["usage", "spend_end"], json!(mid + 3600)).unwrap();
        let spend_lifted = Hold::new(&w.state_dir, &link, &notifier, &prw_errors::ErrorLog)
            .check_for(&mut w.conn, SourceId::Claude, "review", mid, &[])
            .unwrap();
        assert_eq!(spend_lifted, None);

        let mine_never = Hold::new(&w.state_dir, &link, &notifier, &prw_errors::ErrorLog)
            .check_for(&mut w.conn, SourceId::Claude, "mine", mid, &[])
            .unwrap();
        assert_eq!(mine_never, None);

        Settings::put(&w.state_dir, &["usage", "spend"], json!(0)).unwrap();
        Settings::put(&w.state_dir, &["usage", "stop_window"], json!(45)).unwrap();
        let last_hours = RESET - 3600;
        let stop_held = Hold::new(&w.state_dir, &link, &notifier, &prw_errors::ErrorLog)
            .check_for(&mut w.conn, SourceId::Claude, "review", last_hours, &[])
            .unwrap();
        assert!(
            stop_held.as_ref().is_some_and(|h| h.limit == "5 h stop"),
            "{stop_held:?}"
        );
    }

    #[test]
    fn follow_line_and_agy_pool_gate_enforce_across_providers() {
        let mut w = World::new("agy-gate", false);
        Settings::put(&w.state_dir, &["notifications"], json!(false)).unwrap();
        let mid = START + 3 * DAY;
        Series::keep_source(
            &mut w.conn,
            SourceId::AgyClaude,
            START,
            mid - 3600,
            62.0,
            20.0,
        )
        .unwrap();
        Settings::put(&w.state_dir, &["usage", "mode"], json!("calendar")).unwrap();
        Settings::put(&w.state_dir, &["usage", "follow_line"], json!(true)).unwrap();
        Settings::put(&w.state_dir, &["usage", "resume"], json!(true)).unwrap();
        Settings::put(&w.state_dir, &["usage", "gap"], json!(5)).unwrap();

        let agy = FakeAgy(vec![UsageGroup {
            name: "Claude and GPT".into(),
            description: String::new(),
            buckets: vec![
                UsageBucket {
                    id: "c-5h".into(),
                    name: "5-hour".into(),
                    window: "5h".into(),
                    remaining_fraction: 0.80,
                    reset_time: prw_types::clock::stamp(mid + 3600),
                },
                UsageBucket {
                    id: "c-7d".into(),
                    name: "Weekly".into(),
                    window: "7d".into(),
                    remaining_fraction: 0.30,
                    reset_time: prw_types::clock::stamp(RESET),
                },
            ],
        }]);
        let link = MockProvider::new();
        let notifier = MockNotifier::new();
        let held = Hold::new(&w.state_dir, &link, &notifier, &prw_errors::ErrorLog)
            .with_agy(&agy)
            .check_for(&mut w.conn, SourceId::AgyClaude, "review", mid, &[])
            .unwrap();
        assert!(
            held.as_ref().is_some_and(|h| h.limit == "pace gate"),
            "{held:?}"
        );
    }

    #[test]
    fn peek_for_does_not_write_waits_or_notify_and_waits_isolate_claude_and_agy() {
        let mut w = World::new("peek-isolate", true);
        Settings::put(&w.state_dir, &["usage", "mode"], json!("calendar")).unwrap();
        Settings::put(&w.state_dir, &["usage", "points"], json!(10)).unwrap();
        Settings::put(&w.state_dir, &["usage", "resume"], json!(true)).unwrap();
        Settings::put(&w.state_dir, &["usage", "gap"], json!(5)).unwrap();

        let mid = START + 3 * DAY;
        let agy = FakeAgy(vec![UsageGroup {
            name: "Claude and GPT".into(),
            description: String::new(),
            buckets: vec![UsageBucket {
                id: "c-7d".into(),
                name: "Weekly".into(),
                window: "7d".into(),
                remaining_fraction: 0.25,
                reset_time: prw_types::clock::stamp(RESET),
            }],
        }]);
        let mut link = MockProvider::new();
        link.expect_plan().returning(|| {
            Ok(Plan {
                week: 70.0,
                week_reset: prw_types::clock::stamp(RESET),
                window: Some(20.0),
                window_reset: Some(prw_types::clock::stamp(START + 3 * DAY + 3600)),
                kind: None,
            })
        });
        let mut notifier = MockNotifier::new();
        notifier.expect_send().times(1).return_const(());
        let hold = Hold::new(&w.state_dir, &link, &notifier, &prw_errors::ErrorLog).with_agy(&agy);

        let peeked = hold
            .peek_for_in(
                &DirectDb::on(&mut w.conn),
                SourceId::AgyClaude,
                "review",
                mid,
                &[],
            )
            .unwrap();
        assert!(peeked.is_some());
        assert_eq!(
            Held::waiting_for(&w.conn, SourceId::AgyClaude, "review", mid),
            None
        );
        assert!(!Held::source_week(&w.conn, SourceId::AgyClaude).unwrap());

        let checked = hold
            .check_for(&mut w.conn, SourceId::Claude, "review", mid, &[])
            .unwrap();
        assert!(checked.is_some());
        assert!(Held::waiting_for(&w.conn, SourceId::Claude, "review", mid).is_some());
        assert_eq!(
            Held::waiting_for(&w.conn, SourceId::AgyClaude, "review", mid),
            None
        );
    }

    #[test]
    fn legacy_week_and_window_keys_do_not_silently_hold_passes() {
        let mut w = World::new("no-legacy-caps", true);
        Settings::put(&w.state_dir, &["notifications"], json!(false)).unwrap();
        let mid = START + 3 * DAY;
        let project = w.dir.join("claude").join("projects").join("-work");
        std::fs::create_dir_all(&project).unwrap();
        for (name, dt) in [("s-leg-1", 120), ("s-leg-2", 60)] {
            std::fs::write(
                project.join(format!("{name}.jsonl")),
                format!(
                    "{}\n",
                    json!({
                        "timestamp": prw_types::clock::stamp(mid - dt),
                        "requestId": format!("req-{name}"),
                        "message": {
                            "id": format!("msg-{name}"),
                            "model": "claude-opus-4",
                            "usage": { "input_tokens": 100, "output_tokens": 0 }
                        }
                    })
                ),
            )
            .unwrap();
        }
        let passes = [
            crate::share::Pass {
                kind: "review".into(),
                claude: "s-leg-1".into(),
                cli: prw_core::cli::Cli::Claude,
                folder: String::new(),
                began: mid - 180,
                live: false,
                ended: Some(mid - 120),
            },
            crate::share::Pass {
                kind: "review".into(),
                claude: "s-leg-2".into(),
                cli: prw_core::cli::Cli::Claude,
                folder: String::new(),
                began: mid - 90,
                live: false,
                ended: Some(mid - 60),
            },
        ];
        let link = seed_claude(&mut w, 20.0, Some(20.0));
        let notifier = MockNotifier::new();

        Settings::put(&w.state_dir, &["usage", "week"], json!(5)).unwrap();
        Settings::put(&w.state_dir, &["usage", "window"], json!(5)).unwrap();
        Settings::put(&w.state_dir, &["usage", "mode"], json!("whole")).unwrap();
        Settings::put(&w.state_dir, &["usage", "stop_week"], json!(90)).unwrap();
        Settings::put(&w.state_dir, &["usage", "stop_window"], json!(90)).unwrap();

        let whole = Hold::new(&w.state_dir, &link, &notifier, &prw_errors::ErrorLog)
            .check_for(&mut w.conn, SourceId::Claude, "review", mid, &passes)
            .unwrap();
        assert_eq!(whole, None);

        let link_low = seed_claude(&mut w, 20.0, Some(20.0));
        Settings::put(&w.state_dir, &["usage", "mode"], json!("calendar")).unwrap();
        Settings::put(&w.state_dir, &["usage", "points"], json!(30)).unwrap();
        let cal = Hold::new(&w.state_dir, &link_low, &notifier, &prw_errors::ErrorLog)
            .check_for(&mut w.conn, SourceId::Claude, "review", mid, &passes)
            .unwrap();
        assert_eq!(cal, None);
    }

    #[test]
    fn start_for_agy_or_claude_with_own_folder_lists_no_folders_and_missing_logs_list_once() {
        use prw_core::cli::log::SessionLog;

        let mut w = World::new("folder-budget", true);
        Settings::put(&w.state_dir, &["notifications"], json!(false)).unwrap();
        let mid = START + 3 * DAY;
        let repo = w.dir.join("work-repo");
        std::fs::create_dir_all(&repo).unwrap();
        let slug = prw_core::cli::claude::Claude::slug(&repo);
        let project = w.dir.join("claude").join("projects").join(&slug);
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(
            project.join("own-1.jsonl"),
            format!(
                "{}\n",
                json!({
                    "timestamp": prw_types::clock::stamp(mid - 60),
                    "requestId": "req-own-1",
                    "message": {
                        "id": "msg-own-1",
                        "model": "claude-opus-4",
                        "usage": { "output_tokens": 10 }
                    }
                })
            ),
        )
        .unwrap();

        let own_pass = crate::share::Pass {
            kind: "review".into(),
            claude: "own-1".into(),
            cli: prw_core::cli::Cli::Claude,
            folder: repo.to_string_lossy().into_owned(),
            began: mid - 120,
            live: false,
            ended: Some(mid - 60),
        };
        let agy = FakeAgy(vec![UsageGroup {
            name: "Claude and GPT".into(),
            description: String::new(),
            buckets: vec![UsageBucket {
                id: "c-7d".into(),
                name: "Weekly".into(),
                window: "7d".into(),
                remaining_fraction: 0.80,
                reset_time: prw_types::clock::stamp(RESET),
            }],
        }]);
        let link = seed_claude(&mut w, 20.0, Some(20.0));
        keep::Keep::on(&w.conn)
            .note_put(
                "usage-plan",
                "last",
                &json!({
                    "week": 20.0,
                    "week_reset": RESET,
                    "window": 20.0,
                    "window_reset": mid + 3600,
                    "kind": "max",
                    "at": mid - 60
                })
                .to_string(),
            )
            .unwrap();
        let notifier = told(0);
        let hold = Hold::new(&w.state_dir, &link, &notifier, &prw_errors::ErrorLog).with_agy(&agy);

        let before_agy = SessionLog::folders_listed();
        let _ = hold
            .check_for(
                &mut w.conn,
                SourceId::AgyClaude,
                "review",
                mid,
                std::slice::from_ref(&own_pass),
            )
            .unwrap();
        assert_eq!(SessionLog::folders_listed() - before_agy, 0);

        let before_claude = SessionLog::folders_listed();
        let _ = hold
            .check_for(
                &mut w.conn,
                SourceId::Claude,
                "review",
                mid,
                std::slice::from_ref(&own_pass),
            )
            .unwrap();
        assert_eq!(SessionLog::folders_listed() - before_claude, 0);

        let missing: Vec<crate::share::Pass> = (0..20)
            .map(|i| crate::share::Pass {
                kind: "review".into(),
                claude: format!("missing-{i}"),
                cli: prw_core::cli::Cli::Claude,
                folder: repo.to_string_lossy().into_owned(),
                began: mid - 120,
                live: false,
                ended: Some(mid - 60),
            })
            .collect();
        let before_missing = SessionLog::folders_listed();
        let _ = hold
            .check_for(&mut w.conn, SourceId::Claude, "review", mid, &missing)
            .unwrap();
        assert!(SessionLog::folders_listed() - before_missing <= 1);
    }
}
