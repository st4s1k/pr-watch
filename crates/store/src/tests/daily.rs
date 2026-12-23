use super::*;
use std::fs::{File, FileTimes};
use std::path::Path;
use std::time::{Duration, SystemTime};

fn job_file(state: &StateDir, id: &str, age_days: u64) {
    let dir = state.join("jobs").join(id);
    std::fs::create_dir_all(&dir).unwrap();
    aged_file(&dir.join("prompt.md"), age_days);
}

fn aged_file(path: &Path, age_days: u64) {
    let file = File::create(path).unwrap();
    let when = SystemTime::now() - Duration::from_secs(age_days * 86_400);
    file.set_times(FileTimes::new().set_modified(when)).unwrap();
}

#[test]
fn the_daily_line_counts_the_job_folders_it_deleted_and_keeps_a_running_session() {
    let state =
        StateDir::new(std::env::temp_dir().join(format!("prw-daily-{}", std::process::id())));
    std::fs::create_dir_all(state.join("")).unwrap();
    job_file(&state, "old", 8);
    job_file(&state, "running", 30);
    let conn = store::open(&state.db()).unwrap();
    conn.write(|tx| {
        tx.exec(
            "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state) VALUES ('running', 'k', 'k', 'p', 'j', 'h', '', 0, 'working')",
            [],
        )
    })
    .unwrap();
    drop(conn);
    let reply = Daily::new(&state).run(&Registry::default()).unwrap();
    assert!(reply.contains("1 job folders deleted"), "{reply}");
    assert!(!state.join("jobs").join("old").exists());
    assert!(state.join("jobs").join("running").exists());
    let _ = std::fs::remove_dir_all(state.join(""));
}

#[test]
fn the_daily_step_keeps_the_pr_links_lines() {
    let state =
        StateDir::new(std::env::temp_dir().join(format!("prw-daily-links-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(state.join(""));
    std::fs::create_dir_all(state.join("")).unwrap();
    let conn = store::open(&state.db()).unwrap();
    conn.write(|tx| {
        tx.exec(
            "INSERT INTO pr_links (pr, ticket, story, sprint) VALUES (?1, ?2, ?3, ?4)",
            ["acme/harbor#214", "KIT-143", "KIT-140", r#"{"id":23}"#],
        )
    })
    .unwrap();
    drop(conn);

    Daily::new(&state).run(&Registry::default()).unwrap();

    let conn = store::open(&state.db()).unwrap();
    let found: (String, String, String) = conn
        .rx()
        .query_row(
            "SELECT ticket, story, sprint FROM pr_links WHERE pr = ?1",
            ["acme/harbor#214"],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(
        found,
        (
            "KIT-143".to_string(),
            "KIT-140".to_string(),
            r#"{"id":23}"#.to_string()
        )
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(state.join(""));
}

#[test]
fn daily_keeps_the_spans_day() {
    let state =
        StateDir::new(std::env::temp_dir().join(format!("prw-daily-spans-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(state.join(""));
    std::fs::create_dir_all(state.log("spans").parent().unwrap()).unwrap();
    std::fs::write(
        state.log("spans"),
        "2026-01-02T10:00:00Z {\"ms\":40.0,\"span\":\"github.call\"}\n",
    )
    .unwrap();
    let conn = store::open(&state.db()).unwrap();
    let none: Value = serde_json::from_str(&Daily::kept_spans(&conn)).unwrap();
    assert_eq!(none["day"], Value::Null);
    drop(conn);

    Daily::new(&state).run(&Registry::default()).unwrap();

    let conn = store::open(&state.db()).unwrap();
    let kept: Value = serde_json::from_str(&Daily::kept_spans(&conn)).unwrap();
    assert_eq!(kept["day"], "2026-01-02");
    assert_eq!(kept["spans"][0]["span"], "github.call");
    assert_eq!(kept["spans"][0]["count"], 1);
    let _ = std::fs::remove_dir_all(state.join(""));
}

#[test]
fn the_daily_step_drops_an_unread_on_demand_clone_and_counts_it() {
    let state = StateDir::new(
        std::env::temp_dir().join(format!("prw-daily-clones-{}", std::process::id())),
    );
    let clones = state.checkouts().join(".repos");
    let (old, fresh, watched) = (
        clones.join("acme__money-lib"),
        clones.join("acme__billing"),
        clones.join("orders"),
    );
    for clone in [&old, &fresh, &watched] {
        std::fs::create_dir_all(clone.join(".git")).unwrap();
    }
    let at = |days: u64| SystemTime::now() - Duration::from_secs(days * 86_400);
    crate::stamps::Stamps::of(&old).touch("ondemand", at(8));
    crate::stamps::Stamps::of(&fresh).touch("ondemand", at(1));

    let reply = Daily::new(&state).run(&Registry::default()).unwrap();
    assert!(reply.contains("1 unread repo clones dropped"), "{reply}");
    assert!(!old.exists() && fresh.exists() && watched.exists());
    let _ = std::fs::remove_dir_all(state.join(""));
}

fn spans_line(day: &str) -> String {
    format!("{day}T10:00:00Z {{\"ms\":40.0,\"span\":\"github.call\"}}\n")
}

fn kept_day(state: &StateDir) -> Value {
    let conn = store::open(&state.db()).unwrap();
    let kept: Value = serde_json::from_str(&Daily::kept_spans(&conn)).unwrap();
    kept["day"].clone()
}

#[test]
fn a_log_that_fails_stops_no_other_step_and_is_named_at_the_end() {
    let state = StateDir::new(prw_types::fresh_dir("prw-daily-log-fails"));
    let bad = state.log("x");
    std::fs::create_dir_all(bad.join("inside")).unwrap();
    std::fs::write(state.log("spans"), spans_line("2026-01-02")).unwrap();
    job_file(&state, "old", 8);
    std::fs::create_dir_all(state.join("sessions")).unwrap();
    let screen = state.join("sessions").join("old.screen");
    aged_file(&screen, 8);

    let failed = Daily::new(&state).run(&Registry::default()).unwrap_err();

    assert!(failed.line.contains(&bad.display().to_string()), "{failed}");
    assert_eq!(kept_day(&state), "2026-01-02");
    assert!(!screen.exists());
    assert!(!state.join("jobs").join("old").exists());
}

#[test]
fn a_late_spans_day_does_not_replace_a_newer_one() {
    let state = StateDir::new(prw_types::fresh_dir("prw-daily-late-spans"));
    std::fs::create_dir_all(state.archive()).unwrap();
    for (day, kept) in [
        ("2026-01-03", "2026-01-03"),
        ("2026-01-02", "2026-01-03"),
        ("2026-01-04", "2026-01-04"),
    ] {
        let part = state.archive().join(format!("spans-{day}.part"));
        std::fs::write(part, spans_line(day)).unwrap();
        Daily::new(&state).run(&Registry::default()).unwrap();
        assert_eq!(kept_day(&state), kept);
    }
}
