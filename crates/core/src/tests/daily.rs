use super::*;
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
    conn.execute(
        "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state) VALUES ('running', 'k', 'k', 'p', 'j', 'h', 'c', 0, 'working')",
        [],
    )
    .unwrap();
    drop(conn);
    let reply = Daily::new(&state).run(&Registry::default()).unwrap();
    assert!(reply.contains("1 job folders deleted"), "{reply}");
    assert!(!state.join("jobs").join("old").exists());
    assert!(state.join("jobs").join("running").exists());
    let _ = std::fs::remove_dir_all(state.join(""));
}
