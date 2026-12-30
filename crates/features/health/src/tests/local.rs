use super::*;
use prw_types::fresh_dir;

#[test]
fn an_errors_line_says_since_when_it_came_back() {
    let folder = std::env::temp_dir().join(format!("prw-health-{}", std::process::id()));
    let state_dir = StateDir::new(&folder);
    let now = clock::now();
    let back = now - 2 * clock::DAY;
    let conn = store::open(&state_dir.db()).unwrap();
    conn.write(|tx| tx.exec(
        "INSERT INTO errors (id, key, source, severity, message, reporter, count, first_seen, last_seen, came_back_at) \
         VALUES ('e1', 'k', 'usage', 'warning', 'A read failed', 'prw', 2, ?1, ?2, ?3)",
        [now - 26 * clock::DAY, now, back],
    ))
    .unwrap();
    let found = Local {
        state_dir: &state_dir,
    }
    .errors()
    .unwrap();
    drop(conn);
    fs::remove_dir_all(&folder).unwrap();
    assert_eq!(found[0].since, Some(back));
}

fn round_ended_minutes_ago(name: &str, minutes: i64, config: &str) -> Option<Problem> {
    let folder = std::env::temp_dir().join(format!("prw-health-{name}-{}", std::process::id()));
    let state_dir = StateDir::new(&folder);
    fs::create_dir_all(&folder).unwrap();
    fs::write(state_dir.config(), config).unwrap();
    let conn = store::open(&state_dir.db()).unwrap();
    let ended = clock::stamp(clock::now() - minutes * 60);
    let round = serde_json::json!({"startedAt": ended, "endedAt": ended, "prs": [], "steps": []});
    prw_store::keep::Keep::on(&conn)
        .serve_put(prw_store::power::CHECK, &round.to_string())
        .unwrap();
    let found = Local {
        state_dir: &state_dir,
    }
    .checks_stopped();
    drop(conn);
    fs::remove_dir_all(&folder).unwrap();
    found
}

#[test]
fn a_round_that_ended_40_min_ago_says_the_checks_stopped() {
    let found = round_ended_minutes_ago("stopped", 40, "{}").unwrap();
    assert_eq!(found.id, "check:stopped");
}

#[test]
fn hourly_checks_that_stopped_say_the_limit_in_hours() {
    let found = round_ended_minutes_ago("hourly", 150, r#"{"check_interval": 3600}"#).unwrap();
    assert_eq!(
        found.text,
        "the checks stopped: the last one ended over 2 h ago"
    );
}

#[test]
fn manual_checks_never_say_stopped() {
    assert!(round_ended_minutes_ago("manual", 40, r#"{"check_interval": 0}"#).is_none());
}

fn after_hours_config(extra: &str) -> String {
    let away = (clock::local_minutes(clock::now()) + 120) % 1440;
    let to = (away + 1) % 1440;
    format!(
        r#"{{"working_hours": {{"on": true, "from": "{:02}:{:02}", "to": "{:02}:{:02}"}}{extra}}}"#,
        away / 60,
        away % 60,
        to / 60,
        to % 60
    )
}

#[test]
fn a_round_inside_the_hourly_after_hours_wait_is_not_stopped() {
    let config = after_hours_config("");
    assert!(round_ended_minutes_ago("after", 40, &config).is_none());
}

#[test]
fn after_hours_checks_that_are_manual_never_say_stopped() {
    let config = after_hours_config(r#", "after_hours_interval": 0"#);
    assert!(round_ended_minutes_ago("after-manual", 400, &config).is_none());
}

#[test]
fn a_round_past_two_after_hours_waits_says_stopped() {
    let config = after_hours_config("");
    assert!(round_ended_minutes_ago("after-late", 150, &config).is_some());
}

#[test]
fn background_problem_names_antigravity_and_its_sign_in_hint() {
    let problem = Local::background_problem(Cli::Agy, "agy is not logged in");
    assert_eq!(problem.id, "background:agy");
    assert_eq!(
        problem.text,
        "Antigravity cannot be used: agy is not logged in"
    );
    assert_eq!(
        problem.fix.as_deref(),
        Some("Run agy acp --login in a terminal.")
    );
}

#[test]
fn agy_telemetry_is_red_unless_settings_json_turns_it_off() {
    let folder = fresh_dir("prw-health-tel");

    let missing = Local::agy_telemetry_problem(Some(&folder)).expect("missing file is red");
    assert_eq!(missing.id, "telemetry");

    fs::write(
        folder.join("settings.json"),
        r#"{"telemetryEnabled": true}"#,
    )
    .unwrap();
    assert!(Local::agy_telemetry_problem(Some(&folder)).is_some());

    fs::write(
        folder.join("settings.json"),
        r#"{"telemetryEnabled": false}"#,
    )
    .unwrap();
    assert!(Local::agy_telemetry_problem(Some(&folder)).is_none());

    let _ = fs::remove_dir_all(&folder);
}

fn hosts(ids: &[&str]) -> prw_core::sessions::MockSessions {
    let list: Vec<serde_json::Value> = ids.iter().map(|id| serde_json::json!({"id": id})).collect();
    let mut sessions = prw_core::sessions::MockSessions::new();
    sessions.expect_list().returning(move || list.clone());
    sessions
}

fn login_host(
    answer: impl Fn(&str) -> Result<Option<prw_types::gitlogin::GitLogin>, prw_core::process::Failed>
        + Send
        + Sync
        + 'static,
) -> prw_core::githost::MockGitHost {
    let mut account = prw_core::githost::MockGitHost::new();
    account.expect_quick_login().returning(answer);
    account
}

fn checked(state_dir: &StateDir) -> crate::health::Health {
    let account = login_host(|_| Ok("me".parse().ok()));
    let sessions = hosts(&[]);
    crate::health::Health::check(
        state_dir,
        &prw_store::registry::Registry::default(),
        Ok(&account),
        &sessions,
        |_| None,
    )
}

#[test]
fn a_running_session_with_no_record_is_a_problem_by_its_name() {
    let state_dir = StateDir::new(fresh_dir("prw-health-rogue"));
    let sessions = hosts(&["stray-1"]);

    let problems = Local {
        state_dir: &state_dir,
    }
    .sessions(&sessions)
    .unwrap();

    let ids: Vec<&str> = problems.iter().map(|one| one.id.as_str()).collect();
    assert_eq!(ids, ["session:stray-1"]);
}

#[test]
fn health_checks_list_one_background_row_per_used_cli() {
    let folder = std::env::temp_dir().join(format!("prw-health-bg-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    let empty_bin = folder.join("empty-bin");
    fs::create_dir_all(&empty_bin).unwrap();
    let state_path = folder.join("state");
    fs::create_dir_all(&state_path).unwrap();
    let state_dir = StateDir::new(state_path);
    fs::write(state_dir.config(), r#"{"sessions": {"cli": "agy"}}"#).unwrap();

    let prev_path = std::env::var_os("PATH");
    let prev_places = std::env::var_os("PRW_PLACES");
    let prev_claude = std::env::var_os("CLAUDE_CONFIG_DIR");
    std::env::set_var("PATH", &empty_bin);
    std::env::set_var("PRW_PLACES", &empty_bin);
    std::env::set_var("CLAUDE_CONFIG_DIR", folder.join("claude"));
    Providers::clear_cache();

    let json = checked(&state_dir).json();

    match prev_path {
        Some(v) => std::env::set_var("PATH", v),
        None => std::env::remove_var("PATH"),
    }
    match prev_places {
        Some(v) => std::env::set_var("PRW_PLACES", v),
        None => std::env::remove_var("PRW_PLACES"),
    }
    match prev_claude {
        Some(v) => std::env::set_var("CLAUDE_CONFIG_DIR", v),
        None => std::env::remove_var("CLAUDE_CONFIG_DIR"),
    }
    Providers::clear_cache();
    let _ = fs::remove_dir_all(&folder);

    let bg: Vec<&serde_json::Value> = json["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["id"].as_str().unwrap_or("").starts_with("background"))
        .collect();
    assert_eq!(bg.len(), 1, "{bg:?}");
    assert_eq!(bg[0]["id"], "background:agy");
    assert_eq!(bg[0]["name"], "Background reviews (Antigravity)");
    assert_eq!(bg[0]["level"], "red");
}

#[cfg(unix)]
fn check_with_fake_claude(
    name: &str,
    config: &str,
    claude_out: &str,
    now: i64,
) -> serde_json::Value {
    use std::os::unix::fs::PermissionsExt;

    let folder = std::env::temp_dir().join(format!("prw-health-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    let bin = folder.join("bin");
    let state_path = folder.join("state");
    fs::create_dir_all(&bin).unwrap();
    fs::create_dir_all(&state_path).unwrap();
    let fake_claude = bin.join("claude");
    fs::write(&fake_claude, format!("#!/bin/sh\necho '{claude_out}'\n")).unwrap();
    fs::set_permissions(&fake_claude, fs::Permissions::from_mode(0o755)).unwrap();
    if config.contains("agy") {
        let fake_agy = bin.join("agy");
        fs::write(&fake_agy, "#!/bin/sh\necho 'model-a'\n").unwrap();
        fs::set_permissions(&fake_agy, fs::Permissions::from_mode(0o755)).unwrap();
    }

    let state_dir = StateDir::new(&state_path);
    fs::write(state_dir.config(), config).unwrap();

    std::env::set_var("PATH", &bin);
    std::env::set_var("PRW_PLACES", &bin);
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    prw_types::clock::fix(&prw_types::clock::stamp(now));
    Providers::clear_cache();

    let json = checked(&state_dir).json();

    Providers::clear_cache();
    let _ = fs::remove_dir_all(&folder);
    json
}

#[cfg(unix)]
#[test]
fn claude_login_expiring_within_seven_days_shows_amber_health_row() {
    let end = 1_798_064_014;
    let day = 86_400;
    let out =
        r#"{"loggedIn":true,"email":"lena@acme.test","loginExpiresAt":"2026-12-23T22:13:34.371Z"}"#;

    let amber = check_with_fake_claude("amber", "{}", out, end - 7 * day);
    let row = amber["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == "background")
        .unwrap();
    assert_eq!(row["level"], "amber");
    assert_eq!(
        row["text"],
        "Claude Code's sign-in ends between 20 Dec and 23 Dec"
    );
    assert_eq!(row["fix"], "Run claude auth login in a terminal.");
    assert_eq!(row["signIn"], "claude");
    assert_eq!(row["command"], "claude auth login");
    assert_eq!(amber["green"], true);
    assert_eq!(amber["problems"], serde_json::json!([]));

    let green = check_with_fake_claude("green", "{}", out, end - 8 * day);
    let row = green["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == "background")
        .unwrap();
    assert_eq!(row["level"], "green");
    assert_eq!(row["text"], "ok");

    let renewed_out =
        r#"{"loggedIn":true,"email":"lena@acme.test","loginExpiresAt":"2027-01-22T22:13:34.371Z"}"#;
    let renewed = check_with_fake_claude("renewed", "{}", renewed_out, end - 7 * day);
    let row = renewed["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == "background")
        .unwrap();
    assert_eq!(row["level"], "green");

    let out_logged_out = r#"{"loggedIn":false}"#;
    let red = check_with_fake_claude("red", "{}", out_logged_out, end - 7 * day);
    let row = red["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == "background")
        .unwrap();
    assert_eq!(row["level"], "red");
    assert_eq!(red["green"], false);

    let past = check_with_fake_claude("past", "{}", out, end + 60);
    let row = past["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == "background")
        .unwrap();
    assert_eq!(row["level"], "green");

    let agy = check_with_fake_claude("agy", r#"{"sessions":{"cli":"agy"}}"#, out, end - 7 * day);
    let row = agy["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == "background:agy")
        .unwrap();
    assert_eq!(row["level"], "green");
}

#[cfg(unix)]
#[test]
fn a_sign_in_check_with_no_answer_is_an_amber_row_that_is_never_a_problem() {
    let now = 1_797_500_000;
    let silent = check_with_fake_claude("no-answer", "{}", "", now);
    let row = silent["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == "background")
        .unwrap();
    assert_eq!(row["level"], "amber");
    assert_eq!(row["name"], "Background reviews (Claude Code)");
    assert_eq!(
        row["text"],
        "no answer since 09:33: Claude Code gave no readable answer"
    );
    assert_eq!(
        row["fix"],
        "PR Watch looks again at its next check. Check again looks now."
    );
    assert_eq!(row["signIn"], "");
    assert_eq!(row["command"], "");
    assert_eq!(silent["green"], true);
    assert_eq!(silent["problems"], serde_json::json!([]));
}

fn write_round(state_dir: &StateDir, ended: i64) {
    let conn = store::open(&state_dir.db()).unwrap();
    let stamp = clock::stamp(ended);
    let round = serde_json::json!({"startedAt": stamp, "endedAt": stamp, "prs": [], "steps": []});
    prw_store::keep::Keep::on(&conn)
        .serve_put(prw_store::power::CHECK, &round.to_string())
        .unwrap();
}

#[test]
fn kept_answer_ends_with_the_next_check_and_respects_state_dir_and_interval() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    let base = std::env::temp_dir().join(format!("prw-health-kept-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let dir_a = StateDir::new(base.join("a"));
    let dir_b = StateDir::new(base.join("b"));
    fs::create_dir_all(base.join("a")).unwrap();
    fs::create_dir_all(base.join("b")).unwrap();
    let cfg = r#"{"me": "me", "check_interval": 300, "auto_review": {"on": false}}"#;
    fs::write(dir_a.config(), cfg).unwrap();
    fs::write(dir_b.config(), cfg).unwrap();

    let t0 = 1_797_500_000;
    write_round(&dir_a, t0);
    write_round(&dir_b, t0);
    clock::fix(&clock::stamp(t0 + 10));
    crate::health::Health::clear_cache();

    let calls = Arc::new(AtomicUsize::new(0));
    let signed = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let make_account = || {
        let calls = Arc::clone(&calls);
        let signed = Arc::clone(&signed);
        login_host(move |_| {
            calls.fetch_add(1, Ordering::SeqCst);
            if signed.load(Ordering::SeqCst) {
                Ok("me".parse().ok())
            } else {
                Ok(None)
            }
        })
    };
    let sessions = hosts(&[]);
    let reg = prw_store::registry::Registry::default();

    let first = crate::health::Health::answer_typed(
        &dir_a,
        &reg,
        Ok(&make_account()),
        &sessions,
        |_| None,
        false,
    );
    assert!(!first.green);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    let first_at = first.health.at.clone();

    signed.store(true, Ordering::SeqCst);
    clock::fix(&clock::stamp(t0 + 20));
    let same_round = crate::health::Health::answer_typed(
        &dir_a,
        &reg,
        Ok(&make_account()),
        &sessions,
        |_| None,
        false,
    );
    assert!(!same_round.green);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(same_round.health.at, first_at);
    assert_eq!(same_round.health.when, clock::when(t0 + 10, t0 + 20));

    write_round(&dir_a, t0 + 60);
    clock::fix(&clock::stamp(t0 + 70));
    let next_round = crate::health::Health::answer_typed(
        &dir_a,
        &reg,
        Ok(&make_account()),
        &sessions,
        |_| None,
        false,
    );
    assert!(next_round.green);
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert_eq!(next_round.health.at, clock::stamp(t0 + 70));
    assert_eq!(next_round.health.changed, None);

    let other_dir = crate::health::Health::answer_typed(
        &dir_b,
        &reg,
        Ok(&make_account()),
        &sessions,
        |_| None,
        false,
    );
    assert!(other_dir.green);
    assert_eq!(calls.load(Ordering::SeqCst), 3);

    write_round(&dir_a, t0 + 60);
    clock::fix(&clock::stamp(t0 + 70));
    let _ = crate::health::Health::answer_typed(
        &dir_a,
        &reg,
        Ok(&make_account()),
        &sessions,
        |_| None,
        false,
    );
    assert_eq!(calls.load(Ordering::SeqCst), 4);

    clock::fix(&clock::stamp(t0 + 60 + 40 * 60));
    prw_types::uncounted::reset();
    let past_interval = crate::health::Health::answer_typed(
        &dir_a,
        &reg,
        Ok(&make_account()),
        &sessions,
        |_| None,
        false,
    );
    assert_eq!(calls.load(Ordering::SeqCst), 5);
    assert!(past_interval
        .problems
        .iter()
        .any(|p| p.id == "check:stopped"));

    crate::health::Health::clear_cache();
    let _ = fs::remove_dir_all(&base);
}

fn write_running_round(state_dir: &StateDir, started: i64, last_ended: i64) {
    let conn = store::open(&state_dir.db()).unwrap();
    let round = serde_json::json!({
        "startedAt": clock::stamp(started),
        "endedAt": serde_json::Value::Null,
        "prs": [],
        "steps": [{"key": "github", "name": "Read GitHub", "state": "running", "seconds": 0.0, "summary": "", "lines": []}],
        "last": {
            "startedAt": clock::stamp(last_ended),
            "endedAt": clock::stamp(last_ended),
            "prs": [],
            "steps": [],
        },
    });
    prw_store::keep::Keep::on(&conn)
        .serve_put(prw_store::power::CHECK, &round.to_string())
        .unwrap();
}

#[test]
fn answer_typed_waits_for_a_running_check_round_and_gives_headroom_past_one_interval() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    let base = fresh_dir("prw-health-running-round");
    let state_dir = StateDir::new(base.join("state"));
    fs::create_dir_all(&state_dir).unwrap();
    fs::write(
        state_dir.config(),
        r#"{"me": "me", "check_interval": 60, "auto_review": {"on": false}}"#,
    )
    .unwrap();

    let t0 = 1_797_500_000;
    write_round(&state_dir, t0);
    clock::fix(&clock::stamp(t0 + 4));
    crate::health::Health::clear_cache();

    let calls = Arc::new(AtomicUsize::new(0));
    let make_account = || {
        let calls = Arc::clone(&calls);
        login_host(move |_| {
            calls.fetch_add(1, Ordering::SeqCst);
            Ok("me".parse().ok())
        })
    };
    let sessions = hosts(&[]);
    let reg = prw_store::registry::Registry::default();

    let first = crate::health::Health::answer_typed(
        &state_dir,
        &reg,
        Ok(&make_account()),
        &sessions,
        |_| None,
        false,
    );
    assert!(first.green);
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    clock::fix(&clock::stamp(t0 + 65));
    let _ = crate::health::Health::answer_typed(
        &state_dir,
        &reg,
        Ok(&make_account()),
        &sessions,
        |_| None,
        false,
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    write_running_round(&state_dir, t0 + 60, t0);
    clock::fix(&clock::stamp(t0 + 180));
    let _ = crate::health::Health::answer_typed(
        &state_dir,
        &reg,
        Ok(&make_account()),
        &sessions,
        |_| None,
        false,
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    write_round(&state_dir, t0 + 190);
    clock::fix(&clock::stamp(t0 + 195));
    let _ = crate::health::Health::answer_typed(
        &state_dir,
        &reg,
        Ok(&make_account()),
        &sessions,
        |_| None,
        false,
    );
    assert_eq!(calls.load(Ordering::SeqCst), 2);

    write_running_round(&state_dir, t0 + 250, t0 + 190);
    clock::fix(&clock::stamp(t0 + 250 + 40 * 60));
    prw_types::uncounted::reset();
    let stalled = crate::health::Health::answer_typed(
        &state_dir,
        &reg,
        Ok(&make_account()),
        &sessions,
        |_| None,
        false,
    );
    assert_eq!(calls.load(Ordering::SeqCst), 3);
    assert!(stalled.problems.iter().any(|p| p.id == "check:stopped"));

    crate::health::Health::clear_cache();
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn answer_typed_coalesces_concurrent_checks() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Barrier};
    use std::time::Duration;

    let base = fresh_dir("prw-health-concurrent");
    let state_dir = StateDir::new(base.join("state"));
    fs::create_dir_all(&state_dir).unwrap();
    fs::write(
        state_dir.config(),
        r#"{"me": "me", "check_interval": 60, "auto_review": {"on": false}}"#,
    )
    .unwrap();

    let t0 = clock::now();
    write_round(&state_dir, t0);
    crate::health::Health::clear_cache();

    let calls = Arc::new(AtomicUsize::new(0));
    let start = Arc::new(Barrier::new(2));
    let reg = prw_store::registry::Registry::default();

    std::thread::scope(|scope| {
        for _ in 0..2 {
            let calls = Arc::clone(&calls);
            let start = Arc::clone(&start);
            let state_dir = &state_dir;
            let reg = &reg;
            scope.spawn(move || {
                let account = login_host(move |_| {
                    calls.fetch_add(1, Ordering::SeqCst);
                    std::thread::sleep(Duration::from_millis(60));
                    Ok("me".parse().ok())
                });
                let sessions = hosts(&[]);
                start.wait();
                let report = crate::health::Health::answer_typed(
                    state_dir,
                    reg,
                    Ok(&account),
                    &sessions,
                    |_| None,
                    false,
                );
                assert!(report.green);
            });
        }
    });

    assert_eq!(calls.load(Ordering::SeqCst), 1);

    crate::health::Health::clear_cache();
    let _ = fs::remove_dir_all(&base);
}

const LATE_BEGAN: i64 = 1_797_500_000;

struct LateRow {
    tbl: &'static str,
    key: &'static str,
    state: &'static str,
    parked_at: Option<i64>,
}

fn late_after(name: &str, hours: i64, rows: &[LateRow]) -> Vec<Problem> {
    use prw_core::session::Kind;
    use prw_core::table::{Limit, Mover, Owner, Row, StateDef, TableDef, Who};

    let base = fresh_dir(&format!("prw-health-{name}"));
    let state_dir = StateDir::new(&base);
    fs::write(
        state_dir.config(),
        r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#,
    )
    .unwrap();
    clock::fix(&clock::stamp(LATE_BEGAN + hours * 3600));

    let conn = store::open(&state_dir.db()).unwrap();
    conn.write(|tx| {
        for row in rows {
            tx.exec(
                "INSERT INTO states (tbl, key, state, version, since, \"by\", why, parked, parked_at) \
                 VALUES (?1, ?2, ?3, 1, ?4, 'app', '', ?5, ?6)",
                prw_store::store::params![
                    row.tbl,
                    row.key,
                    row.state,
                    LATE_BEGAN,
                    i64::from(row.parked_at.is_some()),
                    row.parked_at.unwrap_or(0)
                ],
            )?;
        }
        Ok::<_, prw_store::store::SqlError>(())
    })
    .unwrap();

    let you: &[Who] = &[Who::You];
    let step_table = TableDef {
        name: "step",
        states: vec![
            StateDef::waits(
                "build",
                "Building",
                Mover::check(Owner::App, "built", Limit::reread(60, "reread")),
            ),
            StateDef::waits(
                "plan_ready",
                "Plan ready",
                Mover::you("build it", Limit::Remind),
            ),
            StateDef::waits(
                "local",
                "Local work",
                Mover::session(Kind::Local, Limit::reread(60, "late"), "done"),
            ),
            StateDef::waits(
                "pr",
                "PR open",
                Mover::check(Owner::App, "merged", Limit::Wait("its PRs decide")),
            ),
            StateDef::over("done", "Done"),
        ],
        rows: vec![Row {
            from: Some("build"),
            event: "stop",
            to: "done",
            by: you,
            drawn: true,
        }],
        ..TableDef::default()
    };
    let mut registry = prw_store::registry::Registry::default();
    registry.add(prw_pr::pr::table());
    registry.add(step_table);
    let found = crate::health::Health::late(&state_dir, &registry).unwrap();
    drop(conn);
    let _ = fs::remove_dir_all(&base);
    found
}

#[test]
fn late_reads_states_past_24h_skips_end_states_and_unwatched_repos() {
    let row = |tbl, key, state| LateRow {
        tbl,
        key,
        state,
        parked_at: None,
    };
    let found = late_after(
        "late",
        26,
        &[
            row("pr", "orders#182", "behind_main"),
            row("step", "PRJ-1", "build"),
            row("pr", "orders#183", "merged"),
            row("pr", "gone#99", "behind_main"),
        ],
    );
    let ids: Vec<&str> = found.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["late:pr:orders#182", "late:step:PRJ-1"]);
    for problem in &found {
        assert!(problem.detail.contains("1 d, limit "), "{}", problem.detail);
    }
}

#[test]
fn a_parked_step_is_your_wait_and_listed_only_past_24_hours() {
    let parked = |parked_at| {
        [LateRow {
            tbl: "step",
            key: "PRJ-1",
            state: "build",
            parked_at: Some(parked_at),
        }]
    };
    let at = LATE_BEGAN + 61 * 60;
    assert!(late_after("parked-15h", 15, &parked(at)).is_empty());
    assert!(late_after("parked-25h", 25, &parked(at)).is_empty());

    let found = late_after("parked-27h", 27, &parked(at));
    assert_eq!(found.len(), 1);
    let problem = &found[0];
    assert_eq!(problem.id, "late:step:PRJ-1");
    assert_eq!(problem.since, Some(at));
    let line = problem.line();
    assert!(line.contains("in Building, parked"), "{line}");
    assert!(line.contains("owner you"), "{line}");
    assert!(!line.contains("limit"), "{line}");
    assert!(!line.contains("session"), "{line}");
    assert_eq!(
        problem.fix.as_deref(),
        Some("It is parked and waits for you. Open the ticket: Stop clears the park, then Resume goes on from its plan.")
    );

    assert!(late_after("parked-old-23h", 23, &parked(0)).is_empty());
    let old = late_after("parked-old-25h", 25, &parked(0));
    assert_eq!(old.len(), 1);
    assert_eq!(old[0].since, Some(LATE_BEGAN));
}

#[test]
fn a_parked_step_without_stop_names_the_way_out_it_has() {
    let fix = |state: &'static str| {
        let row = LateRow {
            tbl: "step",
            key: "PRJ-1",
            state,
            parked_at: Some(LATE_BEGAN),
        };
        late_after(&format!("parked-{state}"), 27, &[row])[0]
            .fix
            .clone()
            .unwrap()
    };
    assert_eq!(
        fix("local"),
        "It is parked and waits for you. Do the part by hand, then close the ticket in Jira."
    );
    assert_eq!(
        fix("pr"),
        "It is parked. It goes on by itself at its next move: a PR that opens or ends, a subtask that is done, or Done in Jira."
    );
    assert_eq!(
        fix("plan_ready"),
        "It is parked and waits for you. Open the ticket: its card says what to do."
    );
}

#[test]
fn a_parked_step_at_its_end_is_not_listed() {
    let done = LateRow {
        tbl: "step",
        key: "PRJ-1",
        state: "done",
        parked_at: Some(LATE_BEGAN),
    };
    assert!(late_after("parked-done", 48, &[done]).is_empty());
}

#[test]
fn a_parked_pr_is_listed_at_its_limit_as_before() {
    let pr = LateRow {
        tbl: "pr",
        key: "orders#182",
        state: "behind_main",
        parked_at: Some(LATE_BEGAN + 61 * 60),
    };
    let found = late_after("parked-pr", 2, &[pr]);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].id, "late:pr:orders#182");
    assert_eq!(found[0].since, Some(LATE_BEGAN));
    let line = found[0].line();
    assert!(line.contains(", limit 25 min, owner "), "{line}");
    assert!(line.contains(", parked "), "{line}");
}

#[test]
fn sleep_does_not_count_for_stopped_checks_waits_or_missed() {
    use prw_core::table::{Expect, Limit, Mover, Owner, Row, StateDef, TableDef, Who};
    use prw_types::uncounted;

    let base = fresh_dir("prw-health-sleep");
    let state_dir = StateDir::new(&base);
    fs::write(state_dir.config(), "{}").unwrap();

    let t0 = 1_797_500_000;
    let now = t0 + 40 * 60;
    write_round(&state_dir, t0);

    let conn = store::open(&state_dir.db()).unwrap();
    conn.write(|tx| {
        tx.exec(
            "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, waits, waits_on, line_at) \
             VALUES ('s1', 'review', 'orders#1', 'orders#1', '', '', '', ?1, 'running', 'reply', 'pr watch', ?1)",
            [t0],
        )?;
        tx.exec(
            "INSERT INTO moves (tbl, key, event, frm, \"to\", \"by\", at, why, version, refused) \
             VALUES ('a', 'k1', 'go', 'a0', 'a1', 'app', ?1, '', 1, 0)",
            [t0],
        )?;
        tx.exec(
            "INSERT INTO states (tbl, key, state, version, since, \"by\", why) \
             VALUES ('b', 'k1', 'b0', 1, ?1, 'app', '')",
            [t0],
        )?;
        Ok::<_, prw_store::store::SqlError>(())
    })
    .unwrap();

    let table_a = TableDef {
        name: "a",
        states: vec![
            StateDef::waits("a0", "Start", Mover::check(Owner::App, "go", Limit::Remind)),
            StateDef::over("a1", "Done"),
        ],
        rows: Vec::new(),
        expects: vec![(
            "a1",
            Expect {
                table: "b",
                states: &["b1"],
                minutes: 20,
            },
        )],
        truth: Vec::new(),
    };
    let table_b = TableDef {
        name: "b",
        states: vec![
            StateDef::waits("b0", "Wait", Mover::check(Owner::App, "go", Limit::Remind)),
            StateDef::over("b1", "Moved"),
        ],
        rows: vec![Row {
            from: Some("b0"),
            event: "go",
            by: &[Who::App],
            to: "b1",
            drawn: true,
        }],
        expects: Vec::new(),
        truth: Vec::new(),
    };
    let mut registry = prw_store::registry::Registry::default();
    registry.add(table_a);
    registry.add(table_b);

    clock::fix(&clock::stamp(now));
    uncounted::reset();
    let here = Local {
        state_dir: &state_dir,
    };
    let missed = crate::missed::Missed {
        state_dir: &state_dir,
        registry: &registry,
    };
    assert!(here.checks_stopped().is_some());
    assert!(!here.waits().unwrap().is_empty());
    assert!(!missed.missed().unwrap().is_empty());

    uncounted::paused(true, t0);
    uncounted::paused(false, now);
    let stopped_after_sleep = here.checks_stopped();
    let waits_after_sleep = here.waits().unwrap();
    let missed_after_sleep = missed.missed().unwrap();
    uncounted::reset();
    drop(conn);
    let _ = fs::remove_dir_all(&base);

    assert!(stopped_after_sleep.is_none());
    assert!(waits_after_sleep.is_empty());
    assert!(missed_after_sleep.is_empty());
}

#[cfg(unix)]
#[test]
fn background_reviews_off_hides_signed_out_row() {
    let now = 1_797_500_000;
    let logged_out = r#"{"loggedIn":false}"#;
    let off = check_with_fake_claude(
        "bg-off",
        r#"{"auto_review": {"on": true, "background": false}}"#,
        logged_out,
        now,
    );
    let off_rows: Vec<&serde_json::Value> = off["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["id"].as_str().unwrap_or("").starts_with("background"))
        .collect();
    assert!(off_rows.is_empty(), "{off_rows:?}");
    assert_eq!(off["green"], true);

    let on = check_with_fake_claude(
        "bg-on",
        r#"{"auto_review": {"on": true, "background": true}}"#,
        logged_out,
        now,
    );
    let on_row = on["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == "background")
        .unwrap();
    assert_eq!(on_row["level"], "red");
    assert_eq!(on["green"], false);
}

#[cfg(unix)]
#[test]
fn a_rule_that_starts_reviews_shows_the_signed_out_row_with_automatic_review_off() {
    let checked = |name: &str, level: &str| {
        let config = serde_json::json!({
            "auto_review": {"on": false},
            "rules": [{"author": "lena", "review_level": level}],
        });
        let now = 1_797_500_000;
        check_with_fake_claude(name, &config.to_string(), r#"{"loggedIn":false}"#, now)
    };
    let row = |health: &serde_json::Value| {
        let rows = health["checks"].as_array().unwrap();
        rows.iter().find(|row| row["id"] == "background").cloned()
    };

    let starts = checked("rule-full", "full");
    assert_eq!(row(&starts).unwrap()["level"], "red");
    assert_eq!(starts["problems"][0]["id"], "background", "{starts}");

    let asks = checked("rule-ask", "ask");
    assert_eq!(row(&asks), None);
    assert_eq!(asks["green"], true);
}

fn check_with_db(name: &str, harm: impl FnOnce(&StateDir)) -> crate::health::Health {
    let folder = fresh_dir(&format!("prw-health-db-{name}"));
    let state_dir = StateDir::new(&folder);
    fs::write(
        state_dir.config(),
        r#"{"me": "me", "repos": [], "auto_review": {"on": false}}"#,
    )
    .unwrap();
    harm(&state_dir);
    let health = checked(&state_dir);
    let _ = fs::remove_dir_all(&folder);
    health
}

fn database_problems(health: &crate::health::Health) -> Vec<&Problem> {
    health
        .problems
        .iter()
        .filter(|p| p.rule() == "database")
        .collect()
}

fn a_folder_where_the_database_should_be(state_dir: &StateDir) {
    fs::create_dir_all(state_dir.db()).unwrap();
}

#[test]
fn a_database_that_cannot_be_opened_is_one_red_database_line() {
    let health = check_with_db("unopened", a_folder_where_the_database_should_be);

    let found: Vec<&Problem> = health
        .problems
        .iter()
        .filter(|p| p.id == "database")
        .collect();
    assert_eq!(found.len(), 1, "{:?}", health.text());
    let words = "The database could not be read: ";
    assert!(found[0].text.starts_with(words), "{}", found[0].text);
    assert_ne!(found[0].text[words.len()..].trim(), "");
    assert!(!health.green());

    let checks: Vec<_> = health
        .typed()
        .health
        .checks
        .into_iter()
        .filter(|check| check.id == "database")
        .collect();
    assert_eq!(checks.len(), 1);
    assert_eq!(checks[0].level, "red");
    assert_eq!(checks[0].name, "Database");

    let text = health.text();
    let lines: Vec<&str> = text.lines().filter(|l| l.starts_with(words)).collect();
    assert_eq!(lines.len(), 1, "{text}");
    assert!(lines[0].ends_with(" · app · database"), "{text}");
}

#[test]
fn every_read_failing_still_shows_one_database_line() {
    let health = check_with_db("once", a_folder_where_the_database_should_be);

    assert_eq!(database_problems(&health).len(), 1, "{}", health.text());
}

#[test]
fn a_database_whose_read_fails_is_one_red_database_line() {
    let health = check_with_db("unread", |state_dir| {
        drop(store::open(&state_dir.db()).unwrap());
        prw_store::testhelp::TestDb::rename_table(&state_dir.db(), "states", "states_gone")
            .unwrap();
    });

    let found = database_problems(&health);
    assert_eq!(found.len(), 1, "{}", health.text());
    assert_eq!(found[0].id, "database");
    assert!(!health.green());
}

#[test]
fn a_healthy_empty_database_has_no_database_line() {
    let health = check_with_db("healthy", |state_dir| {
        store::open(&state_dir.db()).unwrap();
    });

    assert!(database_problems(&health).is_empty(), "{}", health.text());
}

#[test]
fn a_pr_waiting_for_the_plans_reset_has_no_health_problem() {
    let base = fresh_dir("plan-wait-health");
    let state_dir = StateDir::new(base.join("state"));
    fs::create_dir_all(&state_dir).unwrap();
    fs::write(
        state_dir.config(),
        serde_json::json!({
            "repos": {"orders": {"repo": "acme/orders", "host": "github.com"}}
        })
        .to_string(),
    )
    .unwrap();
    let t0 = clock::parse("2025-11-02T10:00:00Z").unwrap();
    let now = t0 + 3 * 3600;
    let conn = store::open(&state_dir.db()).unwrap();
    conn.write(|tx| {
        tx.exec(
            "INSERT INTO states (tbl, key, state, version, since, \"by\", why) \
             VALUES ('pr', 'orders#171', 'check_failing', 1, ?1, 'app', '')",
            [t0],
        )?;
        Ok::<_, prw_store::store::SqlError>(())
    })
    .unwrap();
    prw_pr::planwait::PlanWait::keep(
        &conn,
        "orders#171",
        t0 + 60,
        prw_core::cli::reset::Reset::Named(t0 + 4 * 3600),
    )
    .unwrap();

    let mut registry = prw_store::registry::Registry::default();
    prw_pr::register(&mut registry);
    clock::fix(&clock::stamp(now));
    uncounted::reset();
    let problems = crate::health::Health::late(&state_dir, &registry).unwrap();
    drop(conn);
    let _ = fs::remove_dir_all(&base);

    assert!(problems.is_empty());
}

#[test]
fn answer_typed_reports_changed_checks_on_fresh_runs_and_clears_on_cache_or_repeat() {
    let base = fresh_dir("prw-health-changed");
    let state_dir = StateDir::new(base.join("state"));
    fs::create_dir_all(&state_dir).unwrap();
    fs::write(
        state_dir.config(),
        r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0, "auto_review": {"on": false}}"#,
    )
    .unwrap();

    let t0 = 1_797_500_000;
    clock::fix(&clock::stamp(t0));
    crate::health::Health::clear_cache();

    let mut green_host = login_host(|_| Ok("me".parse().ok()));
    green_host.expect_quick_repo().returning(|_, _| Ok(()));
    let red_host = login_host(|_| Ok(None));
    let sessions = hosts(&[]);
    let reg = prw_store::registry::Registry::default();

    let first = crate::health::Health::answer_typed(
        &state_dir,
        &reg,
        Ok(&green_host),
        &sessions,
        |_| None,
        true,
    );
    assert!(first.green);
    assert!(first.health.changed.is_none());

    clock::fix(&clock::stamp(t0 + 10));
    let second = crate::health::Health::answer_typed(
        &state_dir,
        &reg,
        Ok(&red_host),
        &sessions,
        |_| None,
        true,
    );
    assert!(!second.green);
    let moved = second.health.changed.as_ref().expect("changed populated");
    let names: Vec<&str> = moved.iter().map(|check| check.name.as_str()).collect();
    assert_eq!(names, ["GitHub login on github.com", "Repo orders"]);
    assert_eq!(moved[0].id, "login:github.com");

    clock::fix(&clock::stamp(t0 + 20));
    let cached = crate::health::Health::answer_typed(
        &state_dir,
        &reg,
        Ok(&red_host),
        &sessions,
        |_| None,
        false,
    );
    assert!(cached.health.changed.is_none());
    assert_eq!(cached.health.at, second.health.at);

    clock::fix(&clock::stamp(t0 + 30));
    let same = crate::health::Health::answer_typed(
        &state_dir,
        &reg,
        Ok(&red_host),
        &sessions,
        |_| None,
        true,
    );
    assert_eq!(same.health.changed, Some(Vec::new()));

    crate::health::Health::clear_cache();
    let _ = fs::remove_dir_all(&base);
}
