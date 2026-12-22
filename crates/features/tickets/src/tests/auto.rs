use std::sync::Arc;

use mockall::predicate::eq;
use prw_core::githost::MockGitHost;
use prw_core::session::{ClientError, Kind};
use prw_core::sessions::MockSessions;
use prw_core::state::table_of;
use prw_sessions::record::Record;
use prw_store::door::Call;
use prw_store::store;

use super::*;
use crate::flow::TABLE;
use crate::runparts::{programs_with_claude, sessions_starting, RunParts};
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
    let skill = dir.session_skills().join("skills/prw-pr-implement");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-implement\n---\n").unwrap();
    let mut branches = MockGitHost::new();
    branches
        .expect_branches_named()
        .times(1)
        .returning(|_, _| Ok(vec!["feat/PRJ-20".into()]));
    let parts = RunParts {
        sessions,
        programs: programs_with_claude(),
        ..RunParts::new()
    };
    let run = TicketRun {
        branches: Some(&branches),
        ..parts.run(&dir, None)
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

    let auto = Auto { state_dir: &dir };

    let mut sessions_fail = sessions_starting(1, || Err(StartError::EndedAtOnce("exit 1".into())));
    sessions_fail.expect_end().returning(|_| Ok(()));
    let parts_fail = RunParts {
        sessions: sessions_fail,
        programs: programs_with_claude(),
        ..RunParts::new()
    };
    let run_fail = parts_fail.run(&dir, None);

    let first = auto.follow(&reg, &mut conn, &run_fail, &data, morning);
    assert_eq!(first.len(), 1, "{first:?}");
    assert_eq!(Ticket::of(&conn, "PRJ-15").kept_state(), Some("plan_ready"));

    let soon = auto.follow(&reg, &mut conn, &run_fail, &data, morning + 120);
    assert!(soon.is_empty(), "{soon:?}");

    let mut sessions_ok = sessions_starting(1, || Ok(()));
    sessions_ok.expect_end().returning(|_| Ok(()));
    let parts_ok = RunParts {
        sessions: sessions_ok,
        programs: programs_with_claude(),
        ..RunParts::new()
    };
    let run_ok = parts_ok.run(&dir, None);
    let later = auto.follow(&reg, &mut conn, &run_ok, &data, morning + 600);
    assert_eq!(later.len(), 1, "{later:?}");
    assert_eq!(Ticket::of(&conn, "PRJ-15").kept_state(), Some("build"));

    std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

mod plan_by_itself {
    use std::path::PathBuf;

    use prw_core::git::MockGit;
    use prw_core::githost::MockGitHost;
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

    fn follow_starting(
        sessions: MockSessions,
        dir: &StateDir,
        reg: &Registry,
        conn: &mut Db,
        data: &Value,
    ) -> Vec<String> {
        let git = git_for_worktrees();
        let branches = MockGitHost::new();
        let parts = RunParts {
            sessions,
            programs: claude_found(),
            ..RunParts::new()
        };
        let run = TicketRun {
            git: Some(&git),
            branches: Some(&branches),
            ..parts.run(dir, None)
        };
        let now = clock::parse("2026-11-02T09:02:00Z").unwrap();
        Auto { state_dir: dir }.follow(reg, conn, &run, data, now)
    }

    #[test]
    fn a_first_ticket_that_cannot_start_does_not_stop_plan_by_itself_for_the_next() {
        let data = two_free_tickets();
        let (path, dir, mut conn, reg) = setup("first-fails", 2, false, &data);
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

        let lines = follow_starting(sessions, &dir, &reg, &mut conn, &data);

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
        keep::Keep::on(&conn)
            .note_put("plan-refused", "PRJ-40", "it did not start")
            .unwrap();
        let mut sessions = MockSessions::new();
        sessions
            .expect_info()
            .returning(|id| Err(prw_core::session::ClientError::NotRunning(id.to_string())));
        sessions
            .expect_start()
            .times(2)
            .returning(|_, _, _, _| Ok(()));

        follow_starting(sessions, &dir, &reg, &mut conn, &data);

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
        let nowhere = path.join("nowhere");
        std::fs::create_dir_all(&nowhere).unwrap();
        std::env::set_var("PATH", &nowhere);
        std::env::set_var("PRW_PLACES", &nowhere);

        let lines = follow_with_no_session_to_start(&dir, &reg, &mut conn, &data);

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

    #[test]
    fn an_instructions_list_that_cannot_be_read_marks_no_ticket_as_refused() {
        let data = two_free_tickets();
        let (path, dir, mut conn, reg) = setup("cut-list", 2, false, &data);
        let list = dir.join("instructions/list.json");
        std::fs::create_dir_all(list.parent().unwrap()).unwrap();
        std::fs::write(&list, "{").unwrap();

        let lines = follow_with_no_session_to_start(&dir, &reg, &mut conn, &data);

        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(
            lines[0].contains("Could not start: your instructions list cannot be read: "),
            "{lines:?}"
        );
        for key in ["PRJ-40", "PRJ-41"] {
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

    fn made_in_chat(conn: &Db, key: &str) {
        conn.write(|tx| MadeInChat::keep(tx, &key.parse().unwrap()))
            .unwrap();
    }

    #[test]
    fn a_ticket_made_in_a_chat_is_neither_queued_nor_planned_by_itself() {
        let data = two_free_tickets();
        let (path, dir, mut conn, reg) = setup("made-in-chat", 2, false, &data);
        made_in_chat(&conn, "PRJ-40");

        let queued = Auto { state_dir: &dir }.queue(&conn, &TicketPrs::default(), &data);
        let lines = follow_starting(
            sessions_starting(1, || Ok(())),
            &dir,
            &reg,
            &mut conn,
            &data,
        );

        assert_eq!(queued, ["PRJ-41"]);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(Ticket::of(&conn, "PRJ-40").kept_state(), None);
        assert_eq!(Ticket::of(&conn, "PRJ-41").kept_state(), Some("read"));

        std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }

    fn pressed(project: &str, title: &str) -> Value {
        json!({"at": 1_000_000, "fields": {"project": project, "summary": title}, "body": ""})
    }

    fn drafted(conn: &Db, draft: &Value) {
        conn.write(|tx| {
            tx.exec(
                "INSERT INTO drafts (chat, data) VALUES ('c-1', ?1)",
                [draft.to_string()],
            )
        })
        .unwrap();
    }

    fn started_beside_a_draft(
        name: &str,
        draft: &Value,
        starts: usize,
    ) -> (Vec<String>, Vec<&'static str>) {
        let data = two_free_tickets();
        let (path, dir, mut conn, reg) = setup(name, 2, false, &data);
        drafted(&conn, draft);

        let queued = Auto { state_dir: &dir }.queue(&conn, &TicketPrs::default(), &data);
        let sessions = sessions_starting(starts, || Ok(()));
        follow_starting(sessions, &dir, &reg, &mut conn, &data);
        let started = ["PRJ-40", "PRJ-41"]
            .into_iter()
            .filter(|key| Ticket::of(&conn, key).kept_state().is_some())
            .collect();

        std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
        (queued, started)
    }

    #[test]
    fn a_ticket_of_a_create_with_no_answer_is_neither_queued_nor_planned_by_itself() {
        let lost = json!({"mode": "create", "unanswered": [pressed("PRJ", "First one in orders")]});

        let (queued, started) = started_beside_a_draft("lost-press", &lost, 1);

        assert_eq!(queued, ["PRJ-41"]);
        assert_eq!(started, ["PRJ-41"]);
    }

    #[test]
    fn a_ticket_of_a_create_cut_off_by_a_quit_is_neither_queued_nor_planned_by_itself() {
        let cut_off = json!({"mode": "create", "pressing": pressed("PRJ", "First one in orders")});

        let (queued, started) = started_beside_a_draft("cut-off-press", &cut_off, 1);

        assert_eq!(queued, ["PRJ-41"]);
        assert_eq!(started, ["PRJ-41"]);
    }

    #[test]
    fn a_press_of_update_or_for_another_project_holds_no_ticket_back() {
        let title = "First one in orders";
        for (name, draft) in [
            (
                "update-press",
                json!({"mode": "edit", "key": "PRJ-7", "pressing": pressed("PRJ", title)}),
            ),
            (
                "other-project-press",
                json!({"mode": "create", "unanswered": [pressed("OPS", title)]}),
            ),
        ] {
            let (queued, started) = started_beside_a_draft(name, &draft, 2);

            assert_eq!(queued, ["PRJ-40", "PRJ-41"], "{name}");
            assert_eq!(started, ["PRJ-40", "PRJ-41"], "{name}");
        }
    }

    #[test]
    fn nothing_starts_in_a_check_that_cannot_read_a_lost_press() {
        let data = two_free_tickets();
        let (path, dir, mut conn, reg) = setup("unreadable-press", 2, false, &data);
        drafted(
            &conn,
            &json!({"mode": "create", "unanswered": [{"at": "noon"}]}),
        );

        let queued = Auto { state_dir: &dir }.queue(&conn, &TicketPrs::default(), &data);
        let lines = follow_with_no_session_to_start(&dir, &reg, &mut conn, &data);

        assert_eq!(queued, Vec::<String>::new());
        let [line] = lines.as_slice() else {
            panic!("one line, not {lines:?}");
        };
        assert!(
            line.starts_with("the tickets made in a chat cannot be read: none is started in this check (the draft's lost press cannot be read: "),
            "{line}"
        );
        for key in ["PRJ-40", "PRJ-41"] {
            assert_eq!(Ticket::of(&conn, key).kept_state(), None, "{key}");
        }

        std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn a_subtask_made_in_a_chat_is_not_put_behind_its_sibling() {
        let subtask = |key: &str, blocked_by: Value| {
            json!({"key": key, "title": "A part in orders", "mine": true, "subtask": true, "category": "new",
                "sprint": {"state": "active"}, "components": [], "parent": {"key": "PRJ-39"}, "blockedBy": blocked_by})
        };
        let data = json!({"rows": [
            subtask("PRJ-40", json!([{"key": "PRJ-41"}])),
            subtask("PRJ-41", json!([])),
        ]});
        let (path, dir, mut conn, reg) = setup("made-in-chat-sibling", 1, false, &data);
        for event in ["plan", "written"] {
            Call {
                tbl: TABLE,
                key: "PRJ-41",
                event,
                by: "session:PRJ-41-orders-plan",
                version: None,
                why: Some(event),
                job_kind: None,
            }
            .send(&mut conn, &reg, 1_000_000)
            .unwrap();
        }
        made_in_chat(&conn, "PRJ-40");

        let lines = follow_with_no_session_to_start(&dir, &reg, &mut conn, &data);

        assert_eq!(lines, Vec::<String>::new());
        assert_eq!(Ticket::of(&conn, "PRJ-40").kept_state(), None);

        std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn a_database_that_refuses_the_first_ticket_stops_plan_by_itself_and_marks_no_ticket() {
        let data = two_free_tickets();
        let (path, dir, mut conn, reg) = setup("broken-database", 2, false, &data);
        prw_store::testhelp::TestDb::refuse_inserts(&dir.db(), "states", "disk I/O error").unwrap();

        let lines = follow_with_no_session_to_start(&dir, &reg, &mut conn, &data);

        let keep = keep::Keep::on(&conn);
        let notes = ["PRJ-40", "PRJ-41"].map(|key| keep.note_get("plan-refused", key).unwrap());
        assert_eq!(
            (lines, notes),
            (
                vec![
                    "PRJ-40: Plan by itself did not start it: pr-watch.db: disk I/O error"
                        .to_string()
                ],
                [None, None]
            )
        );

        std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }

    fn one_free_ticket() -> Value {
        let mut data = two_free_tickets();
        data["rows"].as_array_mut().unwrap().truncate(1);
        data
    }

    fn follow_with_no_session_to_start(
        dir: &StateDir,
        reg: &Registry,
        conn: &mut Db,
        data: &Value,
    ) -> Vec<String> {
        let git = git_for_worktrees();
        let branches = MockGitHost::new();
        let parts = RunParts {
            programs: claude_found(),
            ..RunParts::new()
        };
        let run = TicketRun {
            git: Some(&git),
            branches: Some(&branches),
            ..parts.run(dir, None)
        };
        let now = clock::parse("2026-11-02T09:02:00Z").unwrap();
        Auto { state_dir: dir }.follow(reg, conn, &run, data, now)
    }

    #[test]
    fn a_fresh_ticket_whose_claim_cannot_be_read_is_not_planned_and_not_queued() {
        let data = one_free_ticket();
        let (path, dir, mut conn, reg) = setup("broken-claim", 2, false, &data);
        let auto = Auto { state_dir: &dir };
        let prs = TicketPrs::default();
        assert_eq!(auto.queue(&conn, &prs, &data), ["PRJ-40"], "free before");
        keep::Keep::on(&conn)
            .note_put(prw_store::claimed::NOTE, "PRJ-40", "not json")
            .unwrap();

        assert_eq!(auto.queue(&conn, &prs, &data), Vec::<String>::new());
        let lines = follow_with_no_session_to_start(&dir, &reg, &mut conn, &data);

        assert_eq!(lines, Vec::<String>::new());
        assert_eq!(Ticket::of(&conn, "PRJ-40").kept_state(), None);

        std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn nothing_starts_or_builds_in_a_check_that_cannot_read_the_claims_or_the_pull_requests() {
        use prw_store::testhelp::TestDb;

        let data = one_free_ticket();
        let (path, dir, mut conn, reg) = setup("unread", 2, false, &data);
        let mut config: Value =
            serde_json::from_str(&std::fs::read_to_string(dir.config()).unwrap()).unwrap();
        config["tickets"]["auto_build"] = json!(true);
        std::fs::write(dir.config(), config.to_string()).unwrap();
        for event in ["plan", "written"] {
            Call {
                tbl: TABLE,
                key: "PRJ-50",
                event,
                by: "session:PRJ-50-orders-plan",
                version: None,
                why: Some(event),
                job_kind: None,
            }
            .send(&mut conn, &reg, 1_000_000)
            .unwrap();
        }

        TestDb::rename_table(&dir.db(), "serve", "serve_gone").unwrap();
        let queued = Auto { state_dir: &dir }.queue(&conn, &TicketPrs::default(), &data);
        let lines = follow_with_no_session_to_start(&dir, &reg, &mut conn, &data);
        TestDb::rename_table(&dir.db(), "serve_gone", "serve").unwrap();

        let unread =
            "the claims cannot be read: none is started in this check (pr-watch.db: no such table: serve)";
        assert_eq!(lines, [unread, unread], "one for Plan, one for Build");
        assert_eq!(queued, Vec::<String>::new());
        assert_eq!(Ticket::of(&conn, "PRJ-40").kept_state(), None);
        assert_eq!(Ticket::of(&conn, "PRJ-50").kept_state(), Some("plan_ready"));

        config["tickets"]["auto_build"] = json!(false);
        std::fs::write(dir.config(), config.to_string()).unwrap();
        TestDb::rename_table(&dir.db(), "pictures", "pictures_gone").unwrap();
        let lines = follow_with_no_session_to_start(&dir, &reg, &mut conn, &data);
        TestDb::rename_table(&dir.db(), "pictures_gone", "pictures").unwrap();

        assert_eq!(
            lines,
            ["the pull requests cannot be read: none is started in this check (pr-watch.db: no such table: pictures)"]
        );
        assert_eq!(Ticket::of(&conn, "PRJ-40").kept_state(), None);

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
