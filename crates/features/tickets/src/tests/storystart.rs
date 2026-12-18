use super::*;
use prw_sessions::lane::Direct;
use prw_types::statedir::StateDir;
use std::sync::Arc;

#[test]
fn a_subtask_says_its_place_before_and_after_the_press() {
    assert_eq!(
        turn(1, None, false, None),
        json!({"place": "1st", "text": "Starts first, with the story"})
    );
    assert_eq!(
        turn(2, None, false, Some("S-1")),
        json!({"place": "2nd", "text": "Waits for S-1"})
    );
    assert_eq!(
        turn(2, Some("waits"), true, Some("S-1")),
        json!({"place": "next", "text": "Starts when S-1's PR opens"})
    );
    assert_eq!(
        turn(3, Some("waits"), false, Some("S-2")),
        json!({"place": "3rd", "text": "Waits for S-2"})
    );
    assert_eq!(turn(1, Some("plan"), false, None)["text"], "");
}

mod build_it {
    use super::*;
    use crate::flow::TABLE;
    use crate::step::Step;
    use prw_core::cli::provider::MockProvider;
    use prw_core::notifier::MockNotifier;
    use prw_core::programs::MockPrograms;
    use prw_core::sessions::MockSessions;
    use prw_core::state::table_of;
    use prw_store::chat::Chat;
    use prw_store::door::{self, Call};
    use prw_store::store;

    struct Ready {
        path: std::path::PathBuf,
        dir: StateDir,
        conn: Db,
        reg: Arc<Registry>,
    }

    impl Ready {
        fn new(name: &str, keys: &[&str]) -> Self {
            let path =
                std::env::temp_dir().join(format!("prw-build-it-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).unwrap();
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

        fn plan(&self, key: &str, text: &str) {
            let work = self.dir.ticket_work(&key.parse().unwrap());
            std::fs::create_dir_all(&work).unwrap();
            std::fs::write(work.join("plan.md"), text).unwrap();
        }

        fn kept(&self, key: &str) -> Option<door::Kept> {
            door::Kept::read(&self.conn, TABLE, key).unwrap()
        }

        fn press(&mut self, key: &str) -> Result<String, String> {
            let sessions = MockSessions::new();
            let programs = MockPrograms::new();
            let claude = MockProvider::new();
            let notifier = MockNotifier::new();
            StoryStart {
                run: &crate::ticketrun::TicketRun {
                    state_dir: &self.dir,
                    sessions: &sessions,
                    programs: &programs,
                    claude: &claude,
                    notifier: &notifier,
                    jira: None,
                    git: None,
                    branches: None,
                    reads: None,
                },
                reg: &self.reg,
                now: 2,
            }
            .build_it_in(&Direct::on(&mut self.conn), key, &Value::Null)
            .map_err(|why| why.to_string())
        }
    }

    impl Drop for Ready {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }

    const BUILDING: &str = "PRJ-1: building; no session of PR Watch's is on it to go on";

    #[test]
    fn build_it_off_a_ready_plan_is_refused_and_moves_nothing() {
        let mut ready = Ready::new("off", &["PRJ-1"]);
        assert_eq!(ready.kept("PRJ-1").unwrap().state, "plan_ready");

        assert_eq!(ready.press("PRJ-1"), Ok(BUILDING.into()));
        let built = ready.kept("PRJ-1").unwrap();
        assert_eq!(
            ready.press("PRJ-1"),
            Err("PRJ-1 is Building: Build it takes a plan that is ready".into())
        );
        let after = ready.kept("PRJ-1").unwrap();
        assert_eq!(after.state, "build");
        assert_eq!(after.version, built.version);
        assert!(!after.parked);
        let chat = Chat::find_open(&ready.conn, &json!({"key": "PRJ-1"})).unwrap();
        let lines = Chat::messages(&ready.conn, &chat.id, 0);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(lines[0]["text"], "Building it.");

        assert_eq!(
            ready.press("PRJ-2"),
            Err("PRJ-2 is not started: Build it takes a plan that is ready".into())
        );
        assert!(ready.kept("PRJ-2").is_none());
    }

    #[test]
    fn a_plan_of_only_you_steps_starts_no_build_session() {
        let mut ready = Ready::new("you-only", &["PRJ-1"]);
        ready.plan("PRJ-1", "## Steps\n\n- You: walk staging\n");

        let refused = ready.press("PRJ-1").unwrap_err();

        assert!(refused.contains("no Agent step"), "{refused}");
        assert_eq!(ready.kept("PRJ-1").unwrap().state, "plan_ready");
    }

    #[test]
    fn a_plan_of_only_you_steps_with_criteria_starts_no_build_session() {
        let mut ready = Ready::new("you-only-checked", &["PRJ-1"]);
        ready.plan(
            "PRJ-1",
            "## Steps\n\n- You: walk staging\n\n- [planned] Refunds reach the bank\n",
        );

        let refused = ready.press("PRJ-1").unwrap_err();

        assert!(refused.contains("no Agent step"), "{refused}");
        assert_eq!(ready.kept("PRJ-1").unwrap().state, "plan_ready");
    }

    #[test]
    fn an_old_by_hand_plan_with_criteria_still_builds() {
        let mut ready = Ready::new("by-hand", &["PRJ-1"]);
        ready.plan(
            "PRJ-1",
            "Repo: orders\n- [planned] A cancelled order is refunded\n  Test: cancels_refund\nBy hand: deploy to staging\n",
        );

        assert_eq!(ready.press("PRJ-1"), Ok(BUILDING.into()));
        assert_eq!(ready.kept("PRJ-1").unwrap().state, "build");
    }
}

#[test]
fn stop_on_the_story_ends_the_chain() {
    use crate::flow::TABLE;
    use crate::step::Step;
    use mockall::predicate::eq;
    use prw_core::cli::provider::MockProvider;
    use prw_core::notifier::MockNotifier;
    use prw_core::programs::MockPrograms;
    use prw_core::session::{ClientError, Kind};
    use prw_core::sessions::MockSessions;
    use prw_core::state::table_of;
    use prw_sessions::record::Record;
    use prw_store::door::{self, Call};
    use prw_store::store;

    let path = std::env::temp_dir().join(format!("prw-story-stop-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    let dir = StateDir::new(&path);
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    reg.add(table_of::<Step>());
    Read::keep(
        &mut conn,
        &json!({"rows": [
            {"key": "PRJ-11", "mine": true, "category": "indeterminate", "components": []},
            {"key": "PRJ-12", "mine": true, "subtask": true, "category": "new", "components": [], "parent": {"key": "PRJ-11"}},
            {"key": "PRJ-13", "mine": true, "subtask": true, "category": "new", "components": [], "parent": {"key": "PRJ-11"}}
        ]}),
    );
    Call {
        tbl: TABLE,
        key: "PRJ-12",
        event: "read",
        by: "you",
        version: None,
        why: Some("started"),
        job_kind: None,
    }
    .send(&mut conn, &reg, 1)
    .unwrap();
    let live = Record {
        kind: Kind::Plan,
        key: prw_sessions::SessionKey::parse("PRJ-12"),
        host: Some("PRJ-12-orders-plan".parse().unwrap()),
        ..Record::new("PRJ-12-orders-plan".parse().unwrap())
    };
    Record::claim(&mut conn, &live, false).unwrap();
    Ticket::of(&conn, "PRJ-13").wait(&mut conn, &reg, 1);
    let reg = Arc::new(reg);

    let mut sessions = MockSessions::new();
    let sid: prw_types::SessionId = "PRJ-12-orders-plan".parse().unwrap();
    sessions
        .expect_end()
        .times(1)
        .with(eq(sid))
        .returning(|_| Ok(()));
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    let mut programs = MockPrograms::new();
    programs.expect_find().returning(|_| None);
    programs
        .expect_docker_prune()
        .returning(|_| Ok(String::new()));

    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let said = StoryStart {
        run: &crate::ticketrun::TicketRun {
            state_dir: &dir,
            sessions: &sessions,
            programs: &programs,
            claude: &claude,
            notifier: &notifier,
            jira: None,
            git: None,
            branches: None,
            reads: None,
        },
        reg: &reg,
        now: 2,
    }
    .stop_in(&Direct::on(&mut conn), "PRJ-11", &Value::Null)
    .unwrap();

    assert_eq!(said, "PRJ-11: stopped, 2 subtask(s)");
    assert_eq!(
        door::Kept::read(&conn, TABLE, "PRJ-12")
            .unwrap()
            .unwrap()
            .state,
        "stopped"
    );
    assert!(door::Kept::read(&conn, TABLE, "PRJ-13").unwrap().is_none());
    assert_eq!(
        Record::get(&conn, &"PRJ-12-orders-plan".parse().unwrap())
            .unwrap()
            .unwrap()
            .state,
        "ended"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

mod start_tests {
    use std::path::PathBuf;

    use mockall::predicate::eq;
    use prw_core::cli::provider::MockProvider;
    use prw_core::git::MockGit;
    use prw_core::githost::MockGitHost;
    use prw_core::notifier::MockNotifier;
    use prw_core::programs::MockPrograms;
    use prw_core::session::ClientError;
    use prw_core::sessions::MockSessions;
    use prw_store::door;
    use prw_store::store;

    use super::*;
    use crate::flow::TABLE;

    fn setup(name: &str, rows: &Value) -> (PathBuf, StateDir, Db, Arc<Registry>) {
        let path =
            std::env::temp_dir().join(format!("prw-story-start-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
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
                "tickets": {"auto_full": true}
            })
            .to_string(),
        )
        .unwrap();
        let mut conn = store::open(&dir.db()).unwrap();
        let mut reg = Registry::default();
        crate::register(&mut reg);
        Read::keep(&mut conn, rows);
        (path, dir, conn, Arc::new(reg))
    }

    #[test]
    fn start_on_a_story_starts_its_first_subtask_and_waits_the_second() {
        let rows = json!({
            "rows": [
                {"key": "PRJ-11", "title": "Add the gift flag to orders", "mine": true, "category": "new", "sprint": {"state": "future"}, "components": []},
                {"key": "PRJ-12", "title": "First subtask", "mine": true, "subtask": true, "category": "new", "components": [], "parent": {"key": "PRJ-11"}},
                {"key": "PRJ-13", "title": "Second subtask", "mine": true, "subtask": true, "category": "new", "components": [], "parent": {"key": "PRJ-11"}}
            ]
        });
        let (path, dir, mut conn, reg) = setup("chain", &rows);
        let clone = dir.checkouts().join(".repos").join("orders");
        let worktree = dir.ticket_worktree(&"orders".parse().unwrap(), &"PRJ-12".parse().unwrap());

        let mut git = MockGit::new();
        git.expect_fetch()
            .times(1)
            .with(eq(clone.clone()), eq(Vec::<String>::new()))
            .returning(|_, _| Ok(()));
        git.expect_default_branch().returning(|_| "main".into());
        git.expect_prune_worktrees().return_const(());
        git.expect_add_worktree()
            .times(1)
            .with(eq(clone), eq(worktree), eq("origin/main"))
            .returning(|_, _, _| Ok(()));
        let branches = MockGitHost::new();
        let mut sessions = MockSessions::new();
        sessions
            .expect_start()
            .times(1)
            .withf(|id, _job, _setup, command| {
                id.as_str() == "PRJ-12-orders-plan"
                    && command.iter().any(|arg| arg.contains("PRJ-12"))
            })
            .returning(|_, _, _, _| Ok(()));
        let sid: prw_types::SessionId = "PRJ-12-orders-plan".parse().unwrap();
        sessions
            .expect_end()
            .times(1)
            .with(eq(sid))
            .returning(|_| Ok(()));
        sessions
            .expect_info()
            .returning(|id| Err(ClientError::NotRunning(id.to_string())));
        let mut programs = MockPrograms::new();
        programs
            .expect_find()
            .returning(|name| (name == "claude").then(|| PathBuf::from("/fake/claude")));
        programs
            .expect_docker_prune()
            .returning(|_| Ok(String::new()));
        let claude = MockProvider::new();
        let notifier = MockNotifier::new();
        let press = StoryStart {
            run: &crate::ticketrun::TicketRun {
                state_dir: &dir,
                sessions: &sessions,
                programs: &programs,
                claude: &claude,
                notifier: &notifier,
                jira: None,
                git: Some(&git),
                branches: Some(&branches),
                reads: None,
            },
            reg: &reg,
            now: 100,
        };

        let said = press
            .start_in(&Direct::on(&mut conn), "PRJ-11", &Value::Null, None)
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
        assert!(door::Kept::read(&conn, TABLE, "PRJ-11").unwrap().is_none());

        let data = Read::kept(&conn);
        let refs = read::all(&data);
        let steps = Ticket::with_steps(&conn, &refs);
        let needs = Needs::of(&conn, &refs);
        let mut lines: HashMap<String, Value> = ["PRJ-11", "PRJ-12", "PRJ-13"]
            .into_iter()
            .map(|key| (key.into(), json!({})))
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
        assert_eq!(lines["PRJ-11"]["stop"], json!(true));
        assert_eq!(lines["PRJ-11"]["button"], Value::Null);
        assert_eq!(lines["PRJ-13"]["turn"]["place"], json!("next"));

        press
            .stop_in(&Direct::on(&mut conn), "PRJ-11", &Value::Null)
            .unwrap();
        let steps = Ticket::with_steps(&conn, &refs);
        let mut after: HashMap<String, Value> = ["PRJ-11", "PRJ-12", "PRJ-13"]
            .into_iter()
            .map(|key| (key.into(), json!({})))
            .collect();
        StoryStart::shown(
            &conn,
            &TicketPrs::read(&conn),
            &Children::of(&refs),
            &steps,
            &needs,
            "PRJ-11",
            &mut after,
        );
        assert_eq!(after["PRJ-11"]["stop"], Value::Null);
        assert_eq!(after["PRJ-11"]["button"], Value::Null);

        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn start_on_a_lone_ticket_starts_it_and_records_its_auto_choice() {
        let rows = json!({
            "rows": [{
                "key": "PRJ-21",
                "title": "A story under an epic in orders",
                "mine": true,
                "category": "new",
                "sprint": {"state": "active"},
                "components": [],
                "parent": {"key": "PRJ-20"}
            }]
        });
        let (path, dir, mut conn, reg) = setup("lone", &rows);
        let clone = dir.checkouts().join(".repos").join("orders");
        let worktree = dir.ticket_worktree(&"orders".parse().unwrap(), &"PRJ-21".parse().unwrap());

        let mut git = MockGit::new();
        git.expect_fetch()
            .times(1)
            .with(eq(clone.clone()), eq(Vec::<String>::new()))
            .returning(|_, _| Ok(()));
        git.expect_default_branch().returning(|_| "main".into());
        git.expect_prune_worktrees().return_const(());
        git.expect_add_worktree()
            .times(1)
            .with(eq(clone), eq(worktree), eq("origin/main"))
            .returning(|_, _, _| Ok(()));
        let branches = MockGitHost::new();
        let mut sessions = MockSessions::new();
        sessions
            .expect_start()
            .times(1)
            .withf(|id, _, _, _| id.as_str() == "PRJ-21-orders-plan")
            .returning(|_, _, _, _| Ok(()));
        let mut programs = MockPrograms::new();
        programs
            .expect_find()
            .returning(|name| (name == "claude").then(|| PathBuf::from("/fake/claude")));
        let claude = MockProvider::new();
        let notifier = MockNotifier::new();
        let press = StoryStart {
            run: &crate::ticketrun::TicketRun {
                state_dir: &dir,
                sessions: &sessions,
                programs: &programs,
                claude: &claude,
                notifier: &notifier,
                jira: None,
                git: Some(&git),
                branches: Some(&branches),
                reads: None,
            },
            reg: &reg,
            now: 100,
        };

        press
            .start_in(&Direct::on(&mut conn), "PRJ-21", &Value::Null, Some(false))
            .unwrap();
        assert_eq!(
            door::Kept::read(&conn, TABLE, "PRJ-21")
                .unwrap()
                .unwrap()
                .state,
            "read"
        );
        assert!(!AutoFix { state_dir: &dir }.chosen(&conn, "PRJ-21"));

        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn start_on_a_story_with_no_open_subtask_is_refused() {
        let rows = json!({
            "rows": [
                {"key": "PRJ-11", "title": "Done story", "mine": true, "category": "indeterminate", "components": []},
                {"key": "PRJ-12", "title": "Done sub", "mine": true, "subtask": true, "category": "done", "components": [], "parent": {"key": "PRJ-11"}}
            ]
        });
        let (path, dir, mut conn, reg) = setup("no-open", &rows);
        let sessions = MockSessions::new();
        let programs = MockPrograms::new();
        let claude = MockProvider::new();
        let notifier = MockNotifier::new();
        let press = StoryStart {
            run: &crate::ticketrun::TicketRun {
                state_dir: &dir,
                sessions: &sessions,
                programs: &programs,
                claude: &claude,
                notifier: &notifier,
                jira: None,
                git: None,
                branches: None,
                reads: None,
            },
            reg: &reg,
            now: 100,
        };

        let err = press
            .start_in(&Direct::on(&mut conn), "PRJ-11", &Value::Null, None)
            .unwrap_err();
        assert_eq!(err.to_string(), "PRJ-11: no subtask of yours is open");

        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }
}
