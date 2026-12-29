use std::path::PathBuf;
use std::sync::Arc;

use mockall::predicate::eq;
use prw_core::git::MockGit;
use prw_core::githost::MockGitHost;
use prw_core::session::ClientError;
use prw_core::sessions::MockSessions;
use prw_core::state::table_of;
use prw_sessions::lane::Direct;
use prw_store::door::{self, Call};
use prw_store::store;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use super::*;
use crate::flow::TABLE;
use crate::madeinchat::MadeInChat;
use crate::runparts::{programs_with_claude, sessions_starting, RunParts};
use crate::step::Step;

mod build_it {
    use prw_store::chat::Chat;

    use super::*;

    struct Ready {
        path: std::path::PathBuf,
        dir: StateDir,
        conn: Db,
        reg: Arc<Registry>,
    }

    impl Ready {
        fn new(name: &str, keys: &[&str]) -> Self {
            let path = prw_types::fresh_dir(&format!("prw-build-it-{name}"));
            let dir = StateDir::new(&path);
            let mut conn = store::open(&dir.db()).unwrap();
            let mut reg = Registry::default();
            reg.add(table_of::<Step>());
            for key in keys {
                for event in ["plan", "written"] {
                    Call {
                        tbl: TABLE,
                        key,
                        event,
                        by: "session:plan",
                        version: None,
                        why: Some(event),
                        job_kind: None,
                    }
                    .send(&mut conn, &reg, 1)
                    .unwrap();
                }
            }
            Self {
                path,
                dir,
                conn,
                reg: Arc::new(reg),
            }
        }

        fn kept(&self, key: &str) -> Option<door::Kept> {
            door::Kept::read(&self.conn, TABLE, key).unwrap()
        }
    }

    impl Drop for Ready {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }

    fn plant_live_plan(
        ready: &mut Ready,
        key: &str,
        sid_str: &str,
        conv: &str,
    ) -> std::path::PathBuf {
        let folder = ready.path.join("checkout");
        std::fs::create_dir_all(&folder).unwrap();
        let project_name: String = folder
            .to_string_lossy()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let project = ready.path.join("claude/projects").join(project_name);
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(project.join(format!("{conv}.jsonl")), "{}\n").unwrap();
        let sid: prw_types::SessionId = sid_str.parse().unwrap();
        let record = prw_sessions::record::Record {
            kind: prw_core::session::Kind::Plan,
            key: prw_sessions::SessionKey::parse(key),
            host: Some(sid.clone()),
            folder: folder.display().to_string(),
            conversation: conv.parse().ok(),
            ..prw_sessions::record::Record::new(sid)
        };
        prw_sessions::record::Record::claim(&mut ready.conn, &record, false).unwrap();
        folder
    }

    fn plant_skill(ready: &Ready) {
        let skill = ready.dir.session_skills().join("skills/prw-pr-implement");
        std::fs::create_dir_all(&skill).unwrap();
        std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-implement\n---\n").unwrap();
    }

    #[test]
    fn failed_build_it_returns_to_plan_ready_and_second_press_builds_from_same_plan() {
        use prw_core::session::{ClientError, Kind, StartError};

        let mut ready = Ready::new("fail-then-ok", &["PRJ-31"]);
        std::env::set_var("HOME", &ready.path);
        std::env::set_var("CLAUDE_CONFIG_DIR", ready.path.join("claude"));
        plant_skill(&ready);
        plant_live_plan(&mut ready, "PRJ-31", "PRJ-31-orders-plan", "claude-plan-31");

        let mut sessions = sessions_starting(1, || Err(StartError::EndedAtOnce("exit 1".into())));
        sessions.expect_end().returning(|_| Ok(()));
        let parts = RunParts {
            sessions,
            programs: programs_with_claude(),
            ..RunParts::new()
        };
        let first = StoryStart {
            run: &parts.run(&ready.dir, None),
            reg: &ready.reg,
            now: 100,
        }
        .build_it_in(&Direct::on(&mut ready.conn), "PRJ-31", None);

        let why = first.unwrap_err().to_string();
        assert!(why.contains("exit 1"), "{why}");
        assert_eq!(ready.kept("PRJ-31").unwrap().state, "plan_ready");
        let chat = Chat::find_open(&ready.conn, &json!({"key": "PRJ-31"})).unwrap();
        let lines = chat
            .map(|c| Chat::messages(&ready.conn, &c.id, 0))
            .unwrap_or_default();
        assert!(
            !lines.iter().any(|m| m["text"] == "Building it."),
            "{lines:?}"
        );
        let last = Ticket::of(&ready.conn, "PRJ-31")
            .last_session(&ready.conn)
            .unwrap()
            .unwrap();
        assert_eq!(last.kind, Kind::Plan);
        assert_eq!(last.id.as_str(), "PRJ-31-orders-plan");

        let mut sessions_ok = MockSessions::new();
        sessions_ok.expect_list().returning(Vec::new);
        sessions_ok.expect_end().returning(|_| Ok(()));
        sessions_ok
            .expect_info()
            .returning(|id| Err(ClientError::NotRunning(id.to_string())));
        sessions_ok
            .expect_start()
            .times(1)
            .withf(|id, _, _, cmd| {
                id.as_str() == "PRJ-31-build"
                    && cmd.iter().any(|arg| arg == "--resume")
                    && cmd.iter().any(|arg| arg == "claude-plan-31")
            })
            .returning(|_, _, _, _| Ok(()));
        let parts_ok = RunParts {
            sessions: sessions_ok,
            programs: programs_with_claude(),
            ..RunParts::new()
        };
        let second = StoryStart {
            run: &parts_ok.run(&ready.dir, None),
            reg: &ready.reg,
            now: 200,
        }
        .build_it_in(&Direct::on(&mut ready.conn), "PRJ-31", None);

        assert!(second.is_ok(), "{second:?}");
        assert_eq!(ready.kept("PRJ-31").unwrap().state, "build");
        let live = Ticket::of(&ready.conn, "PRJ-31")
            .sessions(&ready.conn)
            .unwrap();
        assert_eq!(live.len(), 1, "{live:?}");
        assert_eq!(live[0].kind, Kind::Build);
    }

    #[test]
    fn missing_skill_and_usage_hold_move_back_but_live_build_stays_build() {
        use prw_core::session::ClientError;
        use prw_sessions::record::Record;
        use prw_types::clock;

        let mut ready = Ready::new("skill-held-live", &["PRJ-32", "PRJ-33", "PRJ-34"]);
        std::fs::write(
            ready.dir.config(),
            r#"{"sessions":{"cli":"claude","usage_fallback":false}}"#,
        )
        .unwrap();
        std::env::set_var("HOME", &ready.path);
        std::env::set_var("CLAUDE_CONFIG_DIR", ready.path.join("claude"));
        std::env::set_var("PRW_RELEASE_DIR", ready.path.join("no-release"));
        plant_live_plan(&mut ready, "PRJ-32", "PRJ-32-orders-plan", "claude-plan-32");

        let mut sessions = MockSessions::new();
        sessions.expect_list().returning(Vec::new);
        sessions.expect_end().returning(|_| Ok(()));
        sessions
            .expect_info()
            .returning(|id| Err(ClientError::NotRunning(id.to_string())));
        let parts = RunParts {
            sessions,
            programs: programs_with_claude(),
            ..RunParts::new()
        };
        let err = StoryStart {
            run: &parts.run(&ready.dir, None),
            reg: &ready.reg,
            now: 100,
        }
        .build_it_in(&Direct::on(&mut ready.conn), "PRJ-32", None);
        assert!(err.is_err());
        assert_eq!(ready.kept("PRJ-32").unwrap().state, "plan_ready");
        assert_eq!(
            Record::get(&ready.conn, &"PRJ-32-orders-plan".parse().unwrap())
                .unwrap()
                .unwrap()
                .state,
            "ended"
        );

        plant_skill(&ready);
        plant_live_plan(&mut ready, "PRJ-33", "PRJ-33-orders-plan", "claude-plan-33");
        prw_store::keep::Keep::on(&ready.conn)
            .note_put("plan-until", "claude", &(clock::now() + 3600).to_string())
            .unwrap();
        let held = StoryStart {
            run: &parts.run(&ready.dir, None),
            reg: &ready.reg,
            now: 100,
        }
        .build_it_in(&Direct::on(&mut ready.conn), "PRJ-33", None);
        assert!(held.is_err());
        assert_eq!(ready.kept("PRJ-33").unwrap().state, "plan_ready");
        assert_eq!(
            Record::get(&ready.conn, &"PRJ-33-orders-plan".parse().unwrap())
                .unwrap()
                .unwrap()
                .state,
            "ended"
        );
        prw_store::keep::Keep::on(&ready.conn)
            .note_del("plan-until", "claude")
            .unwrap();

        plant_live_plan(&mut ready, "PRJ-34", "PRJ-34-orders-plan", "claude-plan-34");
        let db_path = ready.dir.db();
        let mut sessions_race = MockSessions::new();
        sessions_race.expect_list().returning(Vec::new);
        sessions_race.expect_end().returning(|_| Ok(()));
        sessions_race
            .expect_info()
            .returning(|id| Err(ClientError::NotRunning(id.to_string())));
        sessions_race
            .expect_start()
            .times(1)
            .returning(move |_, _, _, _| {
                let db = store::open(&db_path).unwrap();
                db.write(|tx| {
                    tx.exec(
                        "INSERT INTO sessions (id, kind, key, pr, job, host, claude, state, since, began) VALUES ('PRJ-34-orders-build', 'build', 'PRJ-34', '', 'build', 'PRJ-34-orders-build', 'claude-build-34', 'starting', 100, 100)",
                        [],
                    )
                })
                .unwrap();
                Err(prw_core::session::StartError::EndedAtOnce(
                    "concurrent start".into(),
                ))
            });
        let parts_race = RunParts {
            sessions: sessions_race,
            programs: programs_with_claude(),
            ..RunParts::new()
        };
        let kept_build = StoryStart {
            run: &parts_race.run(&ready.dir, None),
            reg: &ready.reg,
            now: 100,
        }
        .build_it_in(&Direct::on(&mut ready.conn), "PRJ-34", None);
        assert!(kept_build.is_err());
        assert_eq!(ready.kept("PRJ-34").unwrap().state, "build");
    }
}

fn setup(name: &str, rows: &Value) -> (PathBuf, StateDir, Db, Arc<Registry>) {
    let path = prw_types::fresh_dir(&format!("prw-story-start-{name}"));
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
        json!({"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "tickets": {"auto_full": true}}).to_string(),
    )
    .unwrap();
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    crate::register(&mut reg);
    reg.add(table_of::<Step>());
    Read::keep(&mut conn, Arc::new(rows.clone()));
    (path, dir, conn, Arc::new(reg))
}

fn git_making(clone: Option<&std::path::Path>, worktrees: usize) -> MockGit {
    let mut git = MockGit::new();
    if let Some(clone) = clone {
        git.expect_fetch()
            .times(worktrees)
            .with(eq(clone.to_path_buf()), eq(Vec::<String>::new()))
            .returning(|_, _| Ok(()));
        git.expect_default_branch().returning(|_| "main".into());
        git.expect_prune_worktrees().return_const(());
        git.expect_add_worktree()
            .times(worktrees)
            .returning(|_, at, _| {
                std::fs::create_dir_all(at.join(".git")).unwrap();
                Ok(())
            });
    }
    git
}

fn with_run<R>(
    dir: &StateDir,
    clone: Option<&PathBuf>,
    worktrees: usize,
    starts: usize,
    ends: usize,
    on_start: impl Fn() + Send + Sync + 'static,
    run: impl FnOnce(&TicketRun<'_>) -> R,
) -> R {
    let git = git_making(clone.map(PathBuf::as_path), worktrees);
    let mut branches = MockGitHost::new();
    branches
        .expect_branches_named()
        .returning(|_, _| Ok(Vec::new()));
    let mut sessions = MockSessions::new();
    sessions
        .expect_start()
        .times(starts)
        .returning(move |_, _, _, _| {
            on_start();
            Ok(())
        });
    sessions.expect_end().times(ends).returning(|_| Ok(()));
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    let parts = RunParts {
        sessions,
        programs: programs_with_claude(),
        ..RunParts::new()
    };
    let ticket_run = TicketRun {
        git: clone.map(|_| &git as &dyn prw_core::git::Git),
        branches: Some(&branches),
        ..parts.run(dir, None)
    };
    run(&ticket_run)
}

fn with_start<R>(
    dir: &StateDir,
    reg: &Arc<Registry>,
    clone: Option<&PathBuf>,
    starts: usize,
    ends: usize,
    run: impl FnOnce(&StoryStart<'_>) -> R,
) -> R {
    with_run(
        dir,
        clone,
        1,
        starts,
        ends,
        || {},
        |ticket_run| {
            let press = StoryStart {
                run: ticket_run,
                reg,
                now: 100,
            };
            run(&press)
        },
    )
}

#[test]
fn start_stop_and_shown_wire_subtask_chain_and_lone_auto_choice() {
    let rows = json!({"rows": [
        {"key": "PRJ-11", "title": "Story in orders", "mine": true, "category": "new", "sprint": {"state": "future"}, "components": []},
        {"key": "PRJ-12", "title": "First", "mine": true, "subtask": true, "category": "new", "components": [], "parent": {"key": "PRJ-11"}},
        {"key": "PRJ-13", "title": "Second", "mine": true, "subtask": true, "category": "new", "components": [], "parent": {"key": "PRJ-11"}},
    ]});
    let (path, dir, mut conn, reg) = setup("chain", &rows);
    let clone = dir.checkouts().join(".repos").join("orders");

    with_start(&dir, &reg, Some(&clone), 1, 1, |press| {
        let said = press
            .start_in(&Direct::on(&mut conn), "PRJ-11", None, Some(false))
            .unwrap();
        assert!(said.contains("PRJ-12"), "{said}");
        assert_eq!(
            door::Kept::read(&conn, TABLE, "PRJ-12")
                .unwrap()
                .unwrap()
                .state,
            "read"
        );
        assert_eq!(
            door::Kept::read(&conn, TABLE, "PRJ-13")
                .unwrap()
                .unwrap()
                .state,
            "waits"
        );
        assert!(!AutoFix { state_dir: &dir }.chosen(&conn, "PRJ-12").unwrap());

        let data = Read::kept(&conn);
        let refs = read::all(&data);
        let steps = Ticket::with_steps(&conn, &refs);
        let needs = Needs::of(&conn, &refs);
        let mut lines: HashMap<String, TicketRow> = ["PRJ-11", "PRJ-12", "PRJ-13"]
            .into_iter()
            .map(|key| (key.into(), TicketRow::default()))
            .collect();
        StoryStart::shown(
            &conn,
            &TicketPrs::read(&conn),
            &Children::of(&refs),
            &steps,
            &needs,
            "PRJ-11",
            &mut lines,
        );
        assert!(lines["PRJ-11"].stop);
        assert_eq!(
            lines["PRJ-13"].turn.as_ref().unwrap()["place"],
            json!("next")
        );

        let stopped = press
            .stop_in(&Direct::on(&mut conn), "PRJ-11", None)
            .unwrap();
        assert_eq!(stopped, "PRJ-11: stopped, 2 subtask(s)");
    });
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn stop_on_a_story_stops_the_others_and_names_the_subtask_whose_session_cannot_be_read() {
    let subtask = |key: &str| json!({"key": key, "title": key, "mine": true, "subtask": true, "category": "indeterminate", "components": [], "parent": {"key": "PRJ-11"}});
    let rows = json!({"rows": [
        {"key": "PRJ-11", "title": "Story in orders", "mine": true, "category": "indeterminate", "components": []},
        subtask("PRJ-12"), subtask("PRJ-13"), subtask("PRJ-14"),
    ]});
    let (path, dir, mut conn, reg) = setup("stop-unread", &rows);
    let session_of = |key: &str| format!("{key}-orders-plan");
    for key in ["PRJ-12", "PRJ-13", "PRJ-14"] {
        Call {
            tbl: TABLE,
            key,
            event: "read",
            by: "you",
            version: None,
            why: Some("read"),
            job_kind: None,
        }
        .send(&mut conn, &reg, 1)
        .unwrap();
        let sid: prw_types::SessionId = session_of(key).parse().unwrap();
        let record = prw_sessions::record::Record {
            kind: prw_core::session::Kind::Plan,
            key: prw_sessions::SessionKey::parse(key),
            host: Some(sid.clone()),
            ..prw_sessions::record::Record::new(sid)
        };
        prw_sessions::record::Record::claim(&mut conn, &record, false).unwrap();
    }
    conn.write(|tx| {
        tx.exec(
            "UPDATE sessions SET kind = 'unread' WHERE id = ?1",
            [session_of("PRJ-13")],
        )
    })
    .unwrap();

    let stopped = with_start(&dir, &reg, None, 0, 2, |press| {
        press.stop_in(&Direct::on(&mut conn), "PRJ-11", None)
    });

    let state_of = |key: &str| {
        let session: String = conn
            .read(|rx| {
                rx.query_row(
                    "SELECT state FROM sessions WHERE id = ?1",
                    [session_of(key)],
                    |row| row.get(0),
                )
            })
            .unwrap();
        (Ticket::of(&conn, key).step(), session)
    };
    assert_eq!(state_of("PRJ-12"), (Some(Step::Stopped), "ended".into()));
    assert_eq!(state_of("PRJ-13"), (Some(Step::Read), "starting".into()));
    assert_eq!(state_of("PRJ-14"), (Some(Step::Stopped), "ended".into()));
    let said = stopped.unwrap_err().to_string();
    assert!(
        said.starts_with("PRJ-11: 2 stopped. Not stopped: PRJ-13, session PRJ-13-orders-plan could not be read: "),
        "{said}"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_start_by_hand_plans_a_ticket_made_in_a_chat() {
    let rows = json!({"rows": [
        {"key": "PRJ-40", "title": "One in orders", "mine": true, "category": "new", "sprint": {"state": "active"}, "components": []},
    ]});
    let (path, dir, mut conn, reg) = setup("made-in-chat", &rows);
    let clone = dir.checkouts().join(".repos").join("orders");
    conn.write(|tx| MadeInChat::keep(tx, &"PRJ-40".parse().unwrap()))
        .unwrap();

    with_start(&dir, &reg, Some(&clone), 1, 0, |press| {
        press
            .start_in(&Direct::on(&mut conn), "PRJ-40", None, None)
            .unwrap();
    });

    assert_eq!(
        door::Kept::read(&conn, TABLE, "PRJ-40")
            .unwrap()
            .unwrap()
            .state,
        "read"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

struct SweptBeforeTheStep<'a> {
    lane: Direct<'a>,
    folder: PathBuf,
}

impl Lane for SweptBeforeTheStep<'_> {
    fn read<T>(&self, job: impl FnOnce(&Db) -> T) -> Result<T, prw_sessions::Error> {
        self.lane.read(job)
    }

    fn write<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Db) -> T + Send + 'static,
    ) -> Result<T, prw_sessions::Error> {
        let own = self.folder.clone();
        self.lane.write(move |conn| {
            if Ticket::of(conn, "PRJ-40").step().is_none() {
                std::fs::remove_dir_all(own).unwrap();
            }
            job(conn)
        })
    }
}

#[test]
fn a_start_whose_checkout_a_check_removes_makes_it_again_before_its_session() {
    let rows = json!({"rows": [
        {"key": "PRJ-40", "title": "One in orders", "mine": true, "category": "new", "sprint": {"state": "active"}, "components": []},
    ]});
    let (path, dir, mut conn, reg) = setup("swept-start", &rows);
    let clone = dir.checkouts().join(".repos").join("orders");
    let folder = dir.ticket_worktree(&"orders".parse().unwrap(), &"PRJ-40".parse().unwrap());
    let worked_in = folder.join(".git");

    let said = with_run(
        &dir,
        Some(&clone),
        2,
        1,
        0,
        move || assert!(worked_in.exists(), "the session starts in an empty folder"),
        |ticket_run| {
            ticket_run
                .start_by_in(
                    &reg,
                    &SweptBeforeTheStep {
                        lane: Direct::on(&mut conn),
                        folder: folder.clone(),
                    },
                    "PRJ-40",
                    None,
                    Who::You,
                    100,
                )
                .unwrap()
        },
    );

    assert!(said.contains("started"), "{said}");
    assert_eq!(
        crate::work::Work::of(&conn, "PRJ-40").unwrap().folder,
        folder.display().to_string()
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn build_it_wires_ready_and_refused_states() {
    let (path, dir, mut conn, reg) = setup("build-it", &json!({"rows": []}));
    for event in ["plan", "written"] {
        Call {
            tbl: TABLE,
            key: "PRJ-1",
            event,
            by: "session:plan",
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, 1)
        .unwrap();
    }
    let work = dir.ticket_work(&"PRJ-2".parse().unwrap());
    std::fs::create_dir_all(&work).unwrap();
    std::fs::write(work.join("plan.md"), "## Steps\n\n- You: walk staging\n").unwrap();
    for event in ["plan", "written"] {
        Call {
            tbl: TABLE,
            key: "PRJ-2",
            event,
            by: "session:plan",
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, 1)
        .unwrap();
    }

    with_start(&dir, &reg, None, 0, 0, |press| {
        assert!(press
            .build_it_in(&Direct::on(&mut conn), "PRJ-1", None)
            .is_ok());
        assert_eq!(
            door::Kept::read(&conn, TABLE, "PRJ-1")
                .unwrap()
                .unwrap()
                .state,
            "build"
        );
        assert!(press
            .build_it_in(&Direct::on(&mut conn), "PRJ-1", None)
            .is_err());
        let refused = press
            .build_it_in(&Direct::on(&mut conn), "PRJ-2", None)
            .unwrap_err();
        assert!(refused.to_string().contains("no Agent step"), "{refused}");
        assert_eq!(
            door::Kept::read(&conn, TABLE, "PRJ-2")
                .unwrap()
                .unwrap()
                .state,
            "plan_ready"
        );
    });
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn shown_never_adds_start_button_when_story_row_is_missing() {
    let rows = json!({"rows": [
        {"key": "PRJ-12", "title": "First", "mine": true, "subtask": true, "category": "new", "components": [], "parent": {"key": "PRJ-11"}},
    ]});
    let (path, _dir, conn, _reg) = setup("missing-story-row", &rows);
    let data = Read::kept(&conn);
    let refs = read::all(&data);
    let steps = Ticket::with_steps(&conn, &refs);
    let needs = Needs::of(&conn, &refs);
    let mut lines: HashMap<String, TicketRow> = [("PRJ-11".into(), TicketRow::default())]
        .into_iter()
        .collect();
    StoryStart::shown(
        &conn,
        &TicketPrs::read(&conn),
        &Children::of(&refs),
        &steps,
        &needs,
        "PRJ-11",
        &mut lines,
    );
    assert!(lines["PRJ-11"].button.is_none());
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

fn story_button(name: &str, subtasks: &[(&str, &str)]) -> Option<(String, String, Option<bool>)> {
    let sub = |(key, category): &(&str, &str)| json!({"key": key, "title": key, "mine": true, "subtask": true, "category": category, "components": [], "parent": {"key": "PRJ-11"}});
    let mut list = vec![
        json!({"key": "PRJ-11", "title": "Story in orders", "mine": true, "category": "new", "components": []}),
    ];
    list.extend(subtasks.iter().map(sub));
    let (path, _dir, conn, _reg) = setup(name, &json!({"rows": list}));
    let data = Read::kept(&conn);
    let refs = read::all(&data);
    let steps = Ticket::with_steps(&conn, &refs);
    let needs = Needs::of(&conn, &refs);
    let mut lines: HashMap<String, TicketRow> = [("PRJ-11".into(), TicketRow::default())]
        .into_iter()
        .collect();
    StoryStart::shown(
        &conn,
        &TicketPrs::read(&conn),
        &Children::of(&refs),
        &steps,
        &needs,
        "PRJ-11",
        &mut lines,
    );
    let button = lines.remove("PRJ-11").and_then(|line| line.button);
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
    button.map(|button| (button.label, button.title, button.primary))
}

#[test]
fn shown_demotes_and_names_target_once_story_has_started_or_done_work() {
    assert_eq!(
        story_button("fresh", &[("PRJ-12", "new"), ("PRJ-13", "new")]),
        Some((
            "Start".into(),
            "Starts PRJ-12 and queues 1 more".into(),
            Some(true)
        ))
    );
    assert_eq!(
        story_button("after-done", &[("PRJ-12", "done"), ("PRJ-13", "new")]),
        Some(("Start PRJ-13".into(), "Starts PRJ-13".into(), Some(false)))
    );
}

#[test]
fn jira_blocked_subtask_suppresses_story_start_and_refuses_start_in() {
    let rows = json!({"rows": [
        {"key": "PRJ-11", "title": "Story in orders", "mine": true, "category": "new", "components": []},
        {"key": "PRJ-12", "title": "First", "mine": true, "subtask": true, "category": "done", "components": [], "parent": {"key": "PRJ-11"}},
        {"key": "PRJ-13", "title": "Second", "mine": true, "subtask": true, "category": "new", "components": [], "parent": {"key": "PRJ-11"},
         "blockedBy": [{"key": "PRJ-99", "word": "is blocked by", "status": "To Do"}]},
    ]});
    let (path, dir, mut conn, reg) = setup("jira-blocked", &rows);
    let data = Read::kept(&conn);
    let refs = read::all(&data);
    let steps = Ticket::with_steps(&conn, &refs);
    let needs = Needs::of(&conn, &refs);
    let mut lines: HashMap<String, TicketRow> = [("PRJ-11".into(), TicketRow::default())]
        .into_iter()
        .collect();
    StoryStart::shown(
        &conn,
        &TicketPrs::read(&conn),
        &Children::of(&refs),
        &steps,
        &needs,
        "PRJ-11",
        &mut lines,
    );
    assert!(lines["PRJ-11"].button.is_none());

    let refused = with_start(&dir, &reg, None, 0, 0, |press| {
        press.start_in(&Direct::on(&mut conn), "PRJ-11", None, Some(false))
    })
    .unwrap_err();
    assert!(
        refused.to_string().contains("no subtask of yours is open"),
        "{refused}"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn sibling_blocked_subtask_stays_in_turns_tooltip_and_waits_queue() {
    let rows = json!({"rows": [
        {"key": "PRJ-11", "title": "Story in orders", "mine": true, "category": "new", "components": []},
        {"key": "PRJ-12", "title": "First", "mine": true, "subtask": true, "category": "new", "components": [], "parent": {"key": "PRJ-11"}},
        {"key": "PRJ-13", "title": "Second", "mine": true, "subtask": true, "category": "new", "components": [], "parent": {"key": "PRJ-11"},
         "blockedBy": [{"key": "PRJ-12", "word": "is blocked by", "status": "To Do"}]},
    ]});
    let (path, dir, mut conn, reg) = setup("sibling-blocked", &rows);
    let clone = dir.checkouts().join(".repos").join("orders");
    let data = Read::kept(&conn);
    let refs = read::all(&data);
    let steps = Ticket::with_steps(&conn, &refs);
    let needs = Needs::of(&conn, &refs);
    let mut lines: HashMap<String, TicketRow> = ["PRJ-11", "PRJ-12", "PRJ-13"]
        .into_iter()
        .map(|key| (key.into(), TicketRow::default()))
        .collect();
    StoryStart::shown(
        &conn,
        &TicketPrs::read(&conn),
        &Children::of(&refs),
        &steps,
        &needs,
        "PRJ-11",
        &mut lines,
    );
    let button = lines["PRJ-11"].button.as_ref().expect("story has Start");
    assert_eq!(button.label, "Start");
    assert_eq!(button.title, "Starts PRJ-12 and queues 1 more");
    assert_eq!(button.primary, Some(true));
    assert_eq!(
        lines["PRJ-13"].turn.as_ref().expect("sibling has turn"),
        &json!({"place": "2nd", "text": "Waits for PRJ-12"})
    );

    with_start(&dir, &reg, Some(&clone), 1, 0, |press| {
        let said = press
            .start_in(&Direct::on(&mut conn), "PRJ-11", None, Some(false))
            .unwrap();
        assert!(said.contains("PRJ-12"), "{said}");
    });
    assert_eq!(
        door::Kept::read(&conn, TABLE, "PRJ-13")
            .unwrap()
            .unwrap()
            .state,
        "waits"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);

    let blocked_chain = json!({"rows": [
        {"key": "PRJ-21", "title": "Story in orders", "mine": true, "category": "new", "components": []},
        {"key": "PRJ-22", "title": "First", "mine": true, "subtask": true, "category": "new", "components": [], "parent": {"key": "PRJ-21"},
         "blockedBy": [{"key": "PRJ-99", "word": "is blocked by", "status": "To Do"}]},
        {"key": "PRJ-23", "title": "Second", "mine": true, "subtask": true, "category": "new", "components": [], "parent": {"key": "PRJ-21"},
         "blockedBy": [{"key": "PRJ-22", "word": "is blocked by", "status": "To Do"}]},
    ]});
    let (path, dir, mut conn, reg) = setup("sibling-blocked-transitively", &blocked_chain);
    let data = Read::kept(&conn);
    let refs = read::all(&data);
    let steps = Ticket::with_steps(&conn, &refs);
    let needs = Needs::of(&conn, &refs);
    let mut lines: HashMap<String, TicketRow> = ["PRJ-21", "PRJ-22", "PRJ-23"]
        .into_iter()
        .map(|key| (key.into(), TicketRow::default()))
        .collect();
    StoryStart::shown(
        &conn,
        &TicketPrs::read(&conn),
        &Children::of(&refs),
        &steps,
        &needs,
        "PRJ-21",
        &mut lines,
    );
    assert!(lines["PRJ-21"].button.is_none());
    assert!(lines["PRJ-23"].turn.is_none());
    let refused = with_start(&dir, &reg, None, 0, 0, |press| {
        press.start_in(&Direct::on(&mut conn), "PRJ-21", None, Some(false))
    })
    .unwrap_err();
    assert!(
        refused.to_string().contains("no subtask of yours is open"),
        "{refused}"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn jira_blocked_stopped_subtask_is_not_resumed_and_blocked_not_yours_does_not_hide_sibling_start() {
    let rows = json!({"rows": [
        {"key": "PRJ-11", "title": "Story in orders", "mine": true, "category": "new", "components": []},
        {"key": "PRJ-12", "title": "First", "mine": true, "subtask": true, "category": "indeterminate", "components": [], "parent": {"key": "PRJ-11"},
         "blockedBy": [{"key": "PRJ-99", "word": "is blocked by", "status": "To Do"}]},
    ]});
    let (path, dir, mut conn, reg) = setup("blocked-stopped", &rows);
    for event in ["read", "stop"] {
        Call {
            tbl: TABLE,
            key: "PRJ-12",
            event,
            by: "you",
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, 1)
        .unwrap();
    }
    let refused = with_start(&dir, &reg, None, 0, 0, |press| {
        press.start_in(&Direct::on(&mut conn), "PRJ-11", None, Some(false))
    })
    .unwrap_err();
    assert!(
        refused.to_string().contains("no subtask of yours is open"),
        "{refused}"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);

    let rows = json!({"rows": [
        {"key": "PRJ-11", "title": "Story in orders", "mine": true, "category": "new", "components": []},
        {"key": "PRJ-12", "title": "First", "mine": true, "subtask": true, "category": "indeterminate", "components": [], "parent": {"key": "PRJ-11"},
         "blockedBy": [{"key": "PRJ-99", "word": "is blocked by", "status": "To Do"}]},
        {"key": "PRJ-13", "title": "Second", "mine": true, "subtask": true, "category": "new", "components": [], "parent": {"key": "PRJ-11"}},
    ]});
    let (path, _dir, mut conn, reg) = setup("blocked-not-yours", &rows);
    for event in ["read", "claimed"] {
        Call {
            tbl: TABLE,
            key: "PRJ-12",
            event,
            by: "you",
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, 1)
        .unwrap();
    }
    let data = Read::kept(&conn);
    let refs = read::all(&data);
    let steps = Ticket::with_steps(&conn, &refs);
    let needs = Needs::of(&conn, &refs);
    let mut lines: HashMap<String, TicketRow> = ["PRJ-11", "PRJ-12", "PRJ-13"]
        .into_iter()
        .map(|key| (key.into(), TicketRow::default()))
        .collect();
    StoryStart::shown(
        &conn,
        &TicketPrs::read(&conn),
        &Children::of(&refs),
        &steps,
        &needs,
        "PRJ-11",
        &mut lines,
    );
    let button = lines["PRJ-11"]
        .button
        .as_ref()
        .expect("unblocked sibling can start");
    assert_eq!(button.label, "Start PRJ-13");
    assert_eq!(button.title, "Starts PRJ-13");
    assert_eq!(button.primary, Some(false));
    assert!(lines["PRJ-12"].turn.is_none());
    assert_eq!(
        lines["PRJ-13"].turn.as_ref().expect("sibling has turn")["place"],
        json!("1st")
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn story_start_skips_jira_blocked_status_and_flagged_subtasks() {
    let rows = json!({"rows": [
        {"key": "PRJ-41", "title": "Story in orders", "mine": true, "status": "To Do", "category": "new", "components": []},
        {"key": "PRJ-42", "title": "Blocked status", "mine": true, "subtask": true, "status": "Blocked", "category": "new", "flagged": false, "components": [], "parent": {"key": "PRJ-41"}},
        {"key": "PRJ-43", "title": "Red flagged", "mine": true, "subtask": true, "status": "To Do", "category": "new", "flagged": true, "components": [], "parent": {"key": "PRJ-41"}},
        {"key": "PRJ-44", "title": "Ready", "mine": true, "subtask": true, "status": "To Do", "category": "new", "flagged": false, "components": [], "parent": {"key": "PRJ-41"}},
    ]});
    let (path, _dir, conn, _reg) = setup("blocked-and-flagged", &rows);
    let data = Read::kept(&conn);
    let refs = read::all(&data);
    let steps = Ticket::with_steps(&conn, &refs);
    let needs = Needs::of(&conn, &refs);
    let mut lines: HashMap<String, TicketRow> = ["PRJ-41", "PRJ-42", "PRJ-43", "PRJ-44"]
        .into_iter()
        .map(|key| (key.into(), TicketRow::default()))
        .collect();
    StoryStart::shown(
        &conn,
        &TicketPrs::read(&conn),
        &Children::of(&refs),
        &steps,
        &needs,
        "PRJ-41",
        &mut lines,
    );
    let button = lines["PRJ-41"]
        .button
        .as_ref()
        .expect("open sibling can start");
    assert_eq!(button.label, "Start");
    assert_eq!(button.title, "Starts PRJ-44");
    assert!(lines["PRJ-42"].turn.is_none());
    assert!(lines["PRJ-43"].turn.is_none());
    assert_eq!(
        lines["PRJ-44"]
            .turn
            .as_ref()
            .expect("open sibling has turn")["place"],
        json!("1st")
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);

    let all_held = json!({"rows": [
        {"key": "PRJ-51", "title": "Story in orders", "mine": true, "status": "To Do", "category": "new", "components": []},
        {"key": "PRJ-52", "title": "Blocked status", "mine": true, "subtask": true, "status": "blocked", "category": "new", "components": [], "parent": {"key": "PRJ-51"}},
        {"key": "PRJ-53", "title": "Red flagged", "mine": true, "subtask": true, "status": "To Do", "category": "new", "flagged": true, "components": [], "parent": {"key": "PRJ-51"}},
        {"key": "PRJ-54", "title": "Waits on flagged", "mine": true, "subtask": true, "status": "To Do", "category": "new", "components": [], "parent": {"key": "PRJ-51"},
         "blockedBy": [{"key": "PRJ-53", "word": "is blocked by", "status": "To Do"}]},
    ]});
    let (path, dir, mut conn, reg) = setup("all-held-in-jira", &all_held);
    let refused = with_start(&dir, &reg, None, 0, 0, |press| {
        press.start_in(&Direct::on(&mut conn), "PRJ-51", None, Some(false))
    })
    .unwrap_err();
    assert!(
        refused.to_string().contains("no subtask of yours is open"),
        "{refused}"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn stale_blocked_subtask_starts_alone_when_started_directly() {
    let rows = json!({"rows": [
        {"key": "PRJ-61", "title": "Story in orders", "mine": true, "status": "In Progress", "category": "indeterminate", "components": []},
        {"key": "PRJ-62", "title": "Stale blocked in orders", "mine": true, "subtask": true, "status": "Blocked", "category": "indeterminate", "components": [], "parent": {"key": "PRJ-61"}},
    ]});
    let (path, dir, mut conn, reg) = setup("stale-blocked-subtask", &rows);
    let clone = dir.checkouts().join(".repos").join("orders");

    with_start(&dir, &reg, Some(&clone), 1, 0, |press| {
        let said = press
            .start_in(&Direct::on(&mut conn), "PRJ-62", None, Some(false))
            .unwrap();
        assert!(said.contains("PRJ-62"), "{said}");
    });
    assert_eq!(
        door::Kept::read(&conn, TABLE, "PRJ-62")
            .unwrap()
            .unwrap()
            .state,
        "read"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}
