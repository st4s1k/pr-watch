use std::path::PathBuf;

use mockall::predicate::eq;
use prw_core::programs::MockPrograms;
use prw_core::session::{ClientError, Kind};
use prw_core::sessions::MockSessions;
use prw_core::store;

use super::*;

#[test]
fn detached_restart_calls_prw_sessions_restart_with_exact_args() {
    let path = std::env::temp_dir().join(format!("prw-repomove-det-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    let dir = StateDir::new(&path);

    let sessions = MockSessions::new();
    let mut programs = MockPrograms::new();
    programs
        .expect_prw()
        .times(1)
        .with(eq(vec![
            "sessions".to_string(),
            "restart".to_string(),
            "PRJ-1-billing-plan".to_string(),
            "Moved to billing.".to_string(),
        ]))
        .returning(|_| Err(std::io::Error::new(std::io::ErrorKind::NotFound, "no prw")));

    let err = Restart::Detached
        .run(
            &dir,
            &sessions,
            &programs,
            "PRJ-1-billing-plan",
            "Moved to billing.",
        )
        .unwrap_err()
        .to_string();
    assert!(err.contains("the move cannot start: no prw"), "{err}");
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn immediate_restart_closes_and_resumes_the_session_through_its_parts() {
    let path = std::env::temp_dir().join(format!("prw-repomove-now-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    std::env::set_var("CLAUDE_CONFIG_DIR", path.join("claude"));
    let folder = path.join("checkout");
    std::fs::create_dir_all(&folder).unwrap();
    let project_name: String = folder
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let project = path.join("claude/projects").join(project_name);
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(project.join("claude-move-1.jsonl"), "{}\n").unwrap();
    let dir = StateDir::new(&path);
    let mut conn = store::open(&dir.db()).unwrap();
    let record = Record {
        id: "PRJ-1-billing-plan".into(),
        kind: Kind::Plan,
        key: "PRJ-1".into(),
        host: "PRJ-1-billing-plan".into(),
        folder: folder.display().to_string(),
        claude: "claude-move-1".into(),
        ..Record::default()
    };
    Record::claim(&mut conn, &record, false).unwrap();
    drop(conn);

    let mut sessions = MockSessions::new();
    sessions
        .expect_end()
        .times(1)
        .with(eq("PRJ-1-billing-plan"))
        .returning(|_| Ok(()));
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.into())));
    sessions
        .expect_start()
        .times(1)
        .withf(|id, _job, _setup, command| {
            id == "PRJ-1-billing-plan"
                && command.iter().any(|arg| arg == "--resume")
                && command.iter().any(|arg| arg == "claude-move-1")
                && command.iter().any(|arg| arg == "Moved to billing.")
        })
        .returning(|_, _, _, _| Ok(()));
    let mut programs = MockPrograms::new();
    programs
        .expect_find()
        .returning(|name| (name == "claude").then(|| PathBuf::from("/fake/claude")));
    programs
        .expect_docker_prune()
        .returning(|_| Ok(String::new()));
    let skill = dir.session_skills().join("skills/prw-pr-implement");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-implement\n---\n").unwrap();

    Restart::Now
        .run(
            &dir,
            &sessions,
            &programs,
            "PRJ-1-billing-plan",
            "Moved to billing.",
        )
        .unwrap();
    let _ = std::fs::remove_dir_all(path);
}
