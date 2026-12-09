use std::path::PathBuf;

use mockall::predicate::eq;
use prw_core::programs::MockPrograms;
use prw_core::session::{ClientError, Kind};
use prw_core::sessions::MockSessions;
use prw_store::store;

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
        .with(
            eq(prw_core::session::Tool::TicketWorkflow),
            eq(vec![
                "sessions".to_string(),
                "restart".to_string(),
                "PRJ-1-billing-plan".to_string(),
                "Moved to billing.".to_string(),
            ]),
        )
        .returning(|_, _| Err(std::io::Error::new(std::io::ErrorKind::NotFound, "no prw")));

    let err = Restart::Detached
        .run(
            &dir,
            &sessions,
            &programs,
            None,
            &"PRJ-1-billing-plan".parse().unwrap(),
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
    std::env::set_var("HOME", &path);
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
    let sid: prw_types::SessionId = "PRJ-1-billing-plan".parse().unwrap();
    let record = Record {
        kind: Kind::Plan,
        key: prw_sessions::SessionKey::parse("PRJ-1"),
        host: Some(sid.clone()),
        folder: folder.display().to_string(),
        conversation: "claude-move-1".parse().ok(),
        ..Record::new(sid)
    };
    Record::claim(&mut conn, &record, false).unwrap();
    drop(conn);

    let mut sessions = MockSessions::new();
    let sid: prw_types::SessionId = "PRJ-1-billing-plan".parse().unwrap();
    sessions
        .expect_end()
        .times(1)
        .with(eq(sid))
        .returning(|_| Ok(()));
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    sessions
        .expect_start()
        .times(1)
        .withf(|id, _job, _setup, command| {
            id.as_str() == "PRJ-1-billing-plan"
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
            None,
            &"PRJ-1-billing-plan".parse().unwrap(),
            "Moved to billing.",
        )
        .unwrap();
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn repomove_run_checks_out_the_new_repo_renames_the_session_and_restarts() {
    use prw_core::git::MockGit;
    use prw_core::githost::MockGitHost;
    use serde_json::json;

    let path = std::env::temp_dir().join(format!("prw-repomove-run-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::env::set_var("HOME", &path);
    std::env::set_var("CLAUDE_CONFIG_DIR", path.join("claude"));
    let dir = StateDir::new(&path);
    let clone = dir.checkouts().join(".repos").join("billing");
    std::fs::create_dir_all(clone.join(".git")).unwrap();
    let target = dir.ticket_worktree(&"billing".parse().unwrap(), &"PRJ-1".parse().unwrap());
    std::fs::create_dir_all(&target).unwrap();
    let project_name: String = target
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let project = path.join("claude/projects").join(project_name);
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(project.join("claude-run-1.jsonl"), "{}\n").unwrap();
    let skill = dir.session_skills().join("skills/prw-pr-implement");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-implement\n---\n").unwrap();
    std::fs::write(
        dir.config(),
        json!({
            "repos": [
                {"repo": "acme/orders", "name": "orders"},
                {"repo": "acme/billing", "name": "billing"}
            ]
        })
        .to_string(),
    )
    .unwrap();
    let mut conn = store::open(&dir.db()).unwrap();
    Work {
        repo: "orders".into(),
        folder: path.join("old").display().to_string(),
        branch: String::new(),
    }
    .keep(&mut conn, "PRJ-1")
    .unwrap();
    let sid: prw_types::SessionId = "PRJ-1-orders-plan".parse().unwrap();
    let record = Record {
        kind: Kind::Plan,
        key: prw_sessions::SessionKey::parse("PRJ-1"),
        host: Some(sid.clone()),
        folder: path.join("old").display().to_string(),
        conversation: "claude-run-1".parse().ok(),
        ..Record::new(sid)
    };
    Record::claim(&mut conn, &record, false).unwrap();

    let mut git = MockGit::new();
    git.expect_fetch()
        .times(1)
        .with(eq(clone.clone()), eq(Vec::<String>::new()))
        .returning(|_, _| Ok(()));
    git.expect_default_branch().returning(|_| "main".into());
    git.expect_prune_worktrees().return_const(());
    git.expect_add_worktree()
        .times(1)
        .with(eq(clone), eq(target.clone()), eq("origin/main"))
        .returning(|_, _, _| Ok(()));
    let branches = MockGitHost::new();
    let mut sessions = MockSessions::new();
    sessions.expect_end().times(1).returning(|_| Ok(()));
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    sessions
        .expect_start()
        .times(1)
        .withf(|id, _job, _setup, command| {
            id.as_str() == "PRJ-1-billing-plan"
                && command.iter().any(|arg| arg.contains("Moved to billing"))
        })
        .returning(|_, _, _, _| Ok(()));
    let mut programs = MockPrograms::new();
    programs
        .expect_find()
        .returning(|name| (name == "claude").then(|| PathBuf::from("/fake/claude")));
    programs
        .expect_docker_prune()
        .returning(|_| Ok(String::new()));

    let line = RepoMove {
        state_dir: &dir,
        sessions: &sessions,
        programs: &programs,
        jira: None,
        git: Some(&git),
        branches: Some(&branches),
    }
    .run(&mut conn, "PRJ-1", "billing", &Restart::Now)
    .unwrap();

    assert_eq!(line, "Moved to billing: its session starts there.");
    assert_eq!(Work::of(&conn, "PRJ-1").unwrap().repo, "billing");
    assert_eq!(
        Work::of(&conn, "PRJ-1").unwrap().folder,
        target.display().to_string()
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}
