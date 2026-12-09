use super::*;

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
    .errors();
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
    let folder = std::env::temp_dir().join(format!("prw-health-tel-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();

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
