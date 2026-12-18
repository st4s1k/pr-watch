use super::*;
use serde_json::Value;
use std::fs::{File, FileTimes};
use std::time::{Duration, SystemTime};

fn job_file(state: &StateDir, id: &str, age_days: u64) {
    let dir = state.join("jobs").join(id);
    std::fs::create_dir_all(&dir).unwrap();
    let file = File::create(dir.join("prompt.md")).unwrap();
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
