use std::path::PathBuf;
use std::sync::Arc;

use mockall::predicate::eq;
use prw_core::cli::provider::MockProvider;
use prw_core::githost::MockGitHost;
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::session::{ClientError, Kind};
use prw_core::sessions::MockSessions;
use prw_core::state::table_of;
use prw_sessions::record::Record;
use prw_store::door::Call;
use prw_store::store;

use super::*;
use crate::flow::TABLE;
use crate::step::Step;

#[test]
fn the_ordinals_read_as_people_say_them() {
    let said: Vec<String> = [1, 2, 3, 4, 11, 12, 13, 21, 22, 101, 111]
        .into_iter()
        .map(ordinal)
        .collect();
    assert_eq!(
        said,
        ["1st", "2nd", "3rd", "4th", "11th", "12th", "13th", "21st", "22nd", "101st", "111th"]
    );
}

#[test]
fn follow_wires_working_hours_idle_branch_check_and_build_session() {
    let path = prw_types::fresh_dir("prw-auto-wire");
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    std::env::set_var("HOME", &path);
    std::env::set_var("CLAUDE_CONFIG_DIR", path.join("claude"));
    let dir = StateDir::new(&path);
    std::fs::write(
        dir.config(),
        json!({
            "repos": [{"repo": "acme/orders", "name": "orders"}],
            "working_hours": {"on": true, "from": "08:00", "to": "19:00"},
            "tickets": {"auto_plan": true, "auto_build": true, "at_once": 2}
        })
        .to_string(),
    )
    .unwrap();
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    reg.add(table_of::<Step>());
    for event in ["plan", "written"] {
        Call {
            tbl: TABLE,
            key: "PRJ-10",
            event,
            by: "session:PRJ-10-orders-plan",
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, 1_000_000)
        .unwrap();
    }
    let folder = path.join("checkout");
    std::fs::create_dir_all(&folder).unwrap();
    let project_name: String = folder
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let project = path.join("claude/projects").join(project_name);
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(project.join("claude-plan-10.jsonl"), "{}\n").unwrap();
    let sid: prw_types::SessionId = "PRJ-10-orders-plan".parse().unwrap();
    let record = Record {
        kind: Kind::Plan,
        key: prw_sessions::SessionKey::parse("PRJ-10"),
        host: Some(sid.clone()),
        folder: folder.display().to_string(),
        conversation: "claude-plan-10".parse().ok(),
        ..Record::new(sid)
    };
    Record::claim(&mut conn, &record, false).unwrap();

    let data = json!({
        "rows": [
            {"key": "PRJ-10", "mine": true, "category": "indeterminate"},
            {"key": "PRJ-20", "title": "Orders task", "mine": true, "category": "indeterminate", "sprint": {"state": "active"}, "components": []}
        ]
    });
    let night = clock::parse("2026-11-02T22:00:00Z").unwrap();
    let morning = clock::parse("2026-11-02T09:00:00Z").unwrap();

    let mut sessions = MockSessions::new();
    let sid: prw_types::SessionId = "PRJ-10-orders-plan".parse().unwrap();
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
        .withf(|id, _, _, command| {
            id.as_str() == "PRJ-10-build" && command.iter().any(|arg| arg.contains("Build it"))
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
    let mut branches = MockGitHost::new();
    branches
        .expect_branches_named()
        .times(1)
        .returning(|_, _| Ok(vec!["feat/PRJ-20".into()]));
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let run = TicketRun {
        state_dir: &dir,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        sorting: &crate::runparts::RunParts::sorting(),
        notifier: &notifier,
        jira: None,
        git: None,
        branches: Some(&branches),
        reads: None,
    };
    let auto = Auto { state_dir: &dir };

    assert_eq!(
        auto.follow(&reg, &mut conn, &run, &data, night),
        Vec::<String>::new()
    );
    assert_eq!(Ticket::of(&conn, "PRJ-10").kept_state(), Some("plan_ready"));

    let lines = auto.follow(&reg, &mut conn, &run, &data, morning);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(Ticket::of(&conn, "PRJ-10").kept_state(), Some("build"));
    assert_eq!(Ticket::of(&conn, "PRJ-20").kept_state(), None);

    std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn build_by_itself_waits_ten_minutes_after_a_failed_start_then_builds() {
    use prw_core::session::StartError;

    let path = prw_types::fresh_dir("prw-auto-build-retry");
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    std::env::set_var("HOME", &path);
    std::env::set_var("CLAUDE_CONFIG_DIR", path.join("claude"));
    let dir = StateDir::new(&path);
    std::fs::write(
        dir.config(),
        json!({
            "working_hours": {"on": true, "from": "08:00", "to": "19:00"},
            "tickets": {"auto_build": true}
        })
        .to_string(),
    )
    .unwrap();
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    reg.add(table_of::<Step>());
    for event in ["plan", "written"] {
        Call {
            tbl: TABLE,
            key: "PRJ-15",
            event,
            by: "session:PRJ-15-orders-plan",
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, 1_000_000)
        .unwrap();
    }
    let folder = path.join("checkout");
    std::fs::create_dir_all(&folder).unwrap();
    let project_name: String = folder
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let project = path.join("claude/projects").join(project_name);
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(project.join("claude-plan-15.jsonl"), "{}\n").unwrap();
    let sid: prw_types::SessionId = "PRJ-15-orders-plan".parse().unwrap();
    let record = Record {
        kind: Kind::Plan,
        key: prw_sessions::SessionKey::parse("PRJ-15"),
        host: Some(sid.clone()),
        folder: folder.display().to_string(),
        conversation: "claude-plan-15".parse().ok(),
        ..Record::new(sid)
    };
    Record::claim(&mut conn, &record, false).unwrap();
    let skill = dir.session_skills().join("skills/prw-pr-implement");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-implement\n---\n").unwrap();
    let data = json!({"rows": [{"key": "PRJ-15", "mine": true, "category": "indeterminate"}]});
    let morning = clock::parse("2026-11-02T09:00:00Z").unwrap();

    let mut programs = MockPrograms::new();
    programs
        .expect_find()
        .returning(|name| (name == "claude").then(|| PathBuf::from("/fake/claude")));
    programs
        .expect_docker_prune()
        .returning(|_| Ok(String::new()));
    let (claude, notifier) = (MockProvider::new(), MockNotifier::new());
    let auto = Auto { state_dir: &dir };

    let mut sessions_fail = MockSessions::new();
    sessions_fail.expect_list().returning(Vec::new);
    sessions_fail.expect_end().returning(|_| Ok(()));
    sessions_fail
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    sessions_fail
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Err(StartError::EndedAtOnce("exit 1".into())));
    let run_fail = TicketRun {
        state_dir: &dir,
        sessions: &sessions_fail,
        programs: &programs,
        claude: &claude,
        sorting: &crate::runparts::RunParts::sorting(),
        notifier: &notifier,
        jira: None,
        git: None,
        branches: None,
        reads: None,
    };

    let first = auto.follow(&reg, &mut conn, &run_fail, &data, morning);
    assert_eq!(first.len(), 1, "{first:?}");
    assert_eq!(Ticket::of(&conn, "PRJ-15").kept_state(), Some("plan_ready"));

    let soon = auto.follow(&reg, &mut conn, &run_fail, &data, morning + 120);
    assert!(soon.is_empty(), "{soon:?}");

    let mut sessions_ok = MockSessions::new();
    sessions_ok.expect_list().returning(Vec::new);
    sessions_ok.expect_end().returning(|_| Ok(()));
    sessions_ok
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    sessions_ok
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Ok(()));
    let run_ok = TicketRun {
        state_dir: &dir,
        sessions: &sessions_ok,
        programs: &programs,
        claude: &claude,
        sorting: &crate::runparts::RunParts::sorting(),
        notifier: &notifier,
        jira: None,
        git: None,
        branches: None,
        reads: None,
    };
    let later = auto.follow(&reg, &mut conn, &run_ok, &data, morning + 600);
    assert_eq!(later.len(), 1, "{later:?}");
    assert_eq!(Ticket::of(&conn, "PRJ-15").kept_state(), Some("build"));

    std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

mod plan_by_itself {
    use std::path::PathBuf;

    use prw_core::cli::provider::MockProvider;
    use prw_core::git::MockGit;
    use prw_core::githost::MockGitHost;
    use prw_core::notifier::MockNotifier;
    use prw_core::programs::MockPrograms;
    use prw_core::sessions::MockSessions;
    use prw_store::keep;
    use prw_store::store;
    use serde_json::{json, Value};

    use super::*;
    use crate::read::Read;

    fn setup(
        name: &str,
        at_once: u64,
        hours: bool,
        data: &Value,
    ) -> (PathBuf, StateDir, Db, Registry) {
        let path = prw_types::fresh_dir(&format!("prw-auto-plan-{name}"));
        std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
        std::env::set_var("HOME", &path);
        std::env::set_var("CLAUDE_CONFIG_DIR", path.join("claude"));
        let dir = StateDir::new(&path);
        let skill = dir.session_skills().join("skills/prw-pr-implement");
        std::fs::create_dir_all(&skill).unwrap();
        std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-implement\n---\n").unwrap();
        let clone = dir.checkouts().join(".repos").join("orders");
        std::fs::create_dir_all(clone.join(".git")).unwrap();
        std::fs::write(
            dir.config(),
            json!({
                "me": "me",
                "repos": [{"repo": "acme/orders", "name": "orders"}],
                "working_hours": {"on": hours, "from": "08:00", "to": "19:00"},
                "tickets": {"auto_plan": true, "at_once": at_once}
            })
            .to_string(),
        )
        .unwrap();
        let mut conn = store::open(&dir.db()).unwrap();
        let mut reg = Registry::default();
        crate::register(&mut reg);
        Read::keep(&mut conn, Arc::new(data.clone()));
        (path, dir, conn, reg)
    }

    fn git_for_worktrees() -> MockGit {
        let mut git = MockGit::new();
        git.expect_fetch().returning(|_, _| Ok(()));
        git.expect_default_branch().returning(|_| "main".into());
        git.expect_prune_worktrees().return_const(());
        git.expect_add_worktree().returning(|_, _, _| Ok(()));
        git
    }

    fn two_free_tickets() -> Value {
        json!({
            "rows": [
                {"key": "PRJ-40", "title": "First one in orders", "mine": true, "category": "new", "sprint": {"state": "active"}, "components": []},
                {"key": "PRJ-41", "title": "Second one in orders", "mine": true, "category": "new", "sprint": {"state": "active"}, "components": []}
            ]
        })
    }

    fn claude_found() -> MockPrograms {
        let mut programs = MockPrograms::new();
        programs
            .expect_find()
            .returning(|name| (name == "claude").then(|| PathBuf::from("/fake/claude")));
        programs
    }

    #[test]
    fn a_first_ticket_that_cannot_start_does_not_stop_plan_by_itself_for_the_next() {
        let data = two_free_tickets();
        let (path, dir, mut conn, reg) = setup("first-fails", 2, false, &data);
        let now = clock::parse("2026-11-02T09:02:00Z").unwrap();
        let git = git_for_worktrees();
        let branches = MockGitHost::new();
        let mut sessions = MockSessions::new();
        sessions
            .expect_start()
            .times(1)
            .withf(|id, _, _, _| id.as_str() == "PRJ-40-orders-plan")
            .returning(|_, _, _, _| {
                Err(prw_core::session::StartError::HostSilent(
                    std::time::Duration::from_secs(5),
                ))
            });
        sessions
            .expect_start()
            .times(1)
            .withf(|id, _, _, _| id.as_str() == "PRJ-41-orders-plan")
            .returning(|_, _, _, _| Ok(()));
        let programs = claude_found();
        let claude = MockProvider::new();
        let notifier = MockNotifier::new();
        let run = TicketRun {
            state_dir: &dir,
            sessions: &sessions,
            programs: &programs,
            claude: &claude,
            sorting: &crate::runparts::RunParts::sorting(),
            notifier: &notifier,
            jira: None,
            git: Some(&git),
            branches: Some(&branches),
            reads: None,
        };

        let lines = Auto { state_dir: &dir }.follow(&reg, &mut conn, &run, &data, now);

        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(
            lines[0].starts_with("PRJ-40: Plan by itself did not start it: "),
            "{lines:?}"
        );
        assert!(
            lines[1].starts_with("PRJ-41: Plan by itself: "),
            "{lines:?}"
        );
        assert_eq!(Ticket::of(&conn, "PRJ-40").kept_state(), None);
        assert_eq!(Ticket::of(&conn, "PRJ-41").kept_state(), Some("read"));
        let keep = keep::Keep::on(&conn);
        assert!(keep.note_get("plan-refused", "PRJ-40").unwrap().is_some());
        assert_eq!(keep.note_get("plan-refused", "PRJ-41").unwrap(), None);

        std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn a_ticket_that_starts_at_a_later_check_loses_its_refused_note() {
        let data = two_free_tickets();
        let (path, dir, mut conn, reg) = setup("later-starts", 2, false, &data);
        let now = clock::parse("2026-11-02T09:02:00Z").unwrap();
        keep::Keep::on(&conn)
            .note_put("plan-refused", "PRJ-40", "it did not start")
            .unwrap();
        let git = git_for_worktrees();
        let branches = MockGitHost::new();
        let mut sessions = MockSessions::new();
        sessions
            .expect_info()
            .returning(|id| Err(prw_core::session::ClientError::NotRunning(id.to_string())));
        sessions
            .expect_start()
            .times(2)
            .returning(|_, _, _, _| Ok(()));
        let programs = claude_found();
        let claude = MockProvider::new();
        let notifier = MockNotifier::new();
        let run = TicketRun {
            state_dir: &dir,
            sessions: &sessions,
            programs: &programs,
            claude: &claude,
            sorting: &crate::runparts::RunParts::sorting(),
            notifier: &notifier,
            jira: None,
            git: Some(&git),
            branches: Some(&branches),
            reads: None,
        };

        Auto { state_dir: &dir }.follow(&reg, &mut conn, &run, &data, now);

        assert_eq!(
            keep::Keep::on(&conn)
                .note_get("plan-refused", "PRJ-40")
                .unwrap(),
            None
        );

        std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn a_start_error_of_the_whole_mac_stops_plan_by_itself() {
        let data = two_free_tickets();
        let (path, dir, mut conn, reg) = setup("whole-mac", 2, false, &data);
        let now = clock::parse("2026-11-02T09:02:00Z").unwrap();
        let nowhere = path.join("nowhere");
        std::fs::create_dir_all(&nowhere).unwrap();
        std::env::set_var("PATH", &nowhere);
        std::env::set_var("PRW_PLACES", &nowhere);
        let git = git_for_worktrees();
        let branches = MockGitHost::new();
        let sessions = MockSessions::new();
        let programs = claude_found();
        let claude = MockProvider::new();
        let notifier = MockNotifier::new();
        let run = TicketRun {
            state_dir: &dir,
            sessions: &sessions,
            programs: &programs,
            claude: &claude,
            sorting: &crate::runparts::RunParts::sorting(),
            notifier: &notifier,
            jira: None,
            git: Some(&git),
            branches: Some(&branches),
            reads: None,
        };

        let lines = Auto { state_dir: &dir }.follow(&reg, &mut conn, &run, &data, now);

        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].contains("claude is not installed"), "{lines:?}");
        for key in ["PRJ-40", "PRJ-41"] {
            assert_eq!(Ticket::of(&conn, key).kept_state(), None, "{key}");
            assert_eq!(
                keep::Keep::on(&conn).note_get("plan-refused", key).unwrap(),
                None,
                "{key}"
            );
        }

        std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }
}
#[test]
fn a_test_run_never_has_the_real_home_as_its_home() {
    testkit::RealHome::refuse_as_home();
}

#[test]
fn a_ticket_that_builds_by_itself_says_the_clock_time_it_waits_since() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let since = clock::parse("2026-11-02T07:04:00Z").unwrap();
    assert_eq!(
        builds_by_itself(since),
        "Builds by itself · waiting since 07:04"
    );
    std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
}
