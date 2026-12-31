use std::sync::Arc;

use mockall::predicate::eq;
use prw_core::session::{ClientError, Kind};
use prw_core::sessions::MockSessions;
use prw_core::state::table_of;
use prw_sessions::record::Record;
use prw_store::door::Call;
use prw_store::store;
use prw_types::clock;

use super::*;
use crate::flow::TABLE;
use crate::runparts::{branches_named, programs_with_claude, sessions_starting, RunParts};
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
    let branches = branches_named(1, &["feat/PRJ-20"]);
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

mod build_by_itself {
    use std::path::PathBuf;

    use prw_core::programs::MockPrograms;
    use prw_core::session::StartError;
    use prw_store::claimed;
    use prw_types::claim::{Claim, Holder};

    use super::*;
    use crate::stage::Stage;

    const KEY: &str = "PRJ-15";

    #[derive(Debug, PartialEq, Eq)]
    struct RowLine {
        text: String,
        amber: String,
    }

    impl RowLine {
        fn plain(text: &str) -> RowLine {
            RowLine {
                text: text.into(),
                amber: String::new(),
            }
        }

        fn late(text: &str, amber: &str) -> RowLine {
            RowLine {
                text: text.into(),
                amber: amber.into(),
            }
        }
    }

    struct World {
        path: PathBuf,
        dir: StateDir,
        conn: Db,
        reg: Registry,
        data: Value,
    }

    impl World {
        fn plan_ready(name: &str) -> World {
            let path = prw_types::fresh_dir(&format!("prw-auto-build-{name}"));
            std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
            std::env::set_var("HOME", &path);
            std::env::set_var("CLAUDE_CONFIG_DIR", path.join("claude"));
            let dir = StateDir::new(&path);
            let skill = dir.session_skills().join("skills/prw-pr-implement");
            std::fs::create_dir_all(&skill).unwrap();
            std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-implement\n---\n").unwrap();
            let mut reg = Registry::default();
            reg.add(table_of::<Step>());
            let mut world = World {
                conn: store::open(&dir.db()).unwrap(),
                reg,
                data: json!({"rows": [{"key": KEY, "mine": true, "category": "indeterminate"}]}),
                path,
                dir,
            };
            world.switch_build(true);
            for event in ["plan", "written"] {
                world.step(event, "session:PRJ-15-orders-plan", 1_000_000);
            }
            world.keep_plan_session();
            world
        }

        fn keep_plan_session(&mut self) {
            let folder = self.path.join("checkout");
            std::fs::create_dir_all(&folder).unwrap();
            let project_name: String = folder
                .to_string_lossy()
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                .collect();
            let project = self.path.join("claude/projects").join(project_name);
            std::fs::create_dir_all(&project).unwrap();
            std::fs::write(project.join("claude-plan-15.jsonl"), "{}\n").unwrap();
            let sid: prw_types::SessionId = "PRJ-15-orders-plan".parse().unwrap();
            let record = Record {
                kind: Kind::Plan,
                key: prw_sessions::SessionKey::parse(KEY),
                host: Some(sid.clone()),
                folder: folder.display().to_string(),
                conversation: "claude-plan-15".parse().ok(),
                ..Record::new(sid)
            };
            Record::claim(&mut self.conn, &record, false).unwrap();
        }

        fn switch_build(&self, on: bool) {
            let config = json!({
                "working_hours": {"on": true, "from": "08:00", "to": "19:00"},
                "tickets": {"auto_build": on}
            });
            std::fs::write(self.dir.config(), config.to_string()).unwrap();
        }

        fn step(&mut self, event: &str, by: &str, at: i64) {
            Call {
                tbl: TABLE,
                key: KEY,
                event,
                by,
                version: None,
                why: Some(event),
                job_kind: None,
            }
            .send(&mut self.conn, &self.reg, at)
            .unwrap();
        }

        fn at(clock_time: &str) -> i64 {
            Self::on("2026-11-02", clock_time)
        }

        fn on(day: &str, clock_time: &str) -> i64 {
            let stamp = format!("{day}T{clock_time}:00Z");
            clock::fix(&stamp);
            prw_types::uncounted::reset();
            clock::parse(&stamp).unwrap()
        }

        fn check_with(
            &mut self,
            now: i64,
            mut sessions: MockSessions,
            programs: MockPrograms,
        ) -> Vec<String> {
            sessions.expect_end().returning(|_| Ok(()));
            let parts = RunParts {
                sessions,
                programs,
                ..RunParts::new()
            };
            let run = parts.run(&self.dir, None);
            Auto {
                state_dir: &self.dir,
            }
            .follow(&self.reg, &mut self.conn, &run, &self.data, now)
        }

        fn check_that_fails(&mut self, clock_time: &str) -> Vec<String> {
            self.check_failing_with(clock_time, || Err(StartError::EndedAtOnce("exit 1".into())))
        }

        fn check_failing_with(
            &mut self,
            clock_time: &str,
            answer: fn() -> Result<(), StartError>,
        ) -> Vec<String> {
            self.check_with(
                Self::at(clock_time),
                sessions_starting(0..=1, answer),
                programs_with_claude(),
            )
        }

        fn check_that_starts(&mut self, clock_time: &str) -> Vec<String> {
            self.check_with(
                Self::at(clock_time),
                sessions_starting(1, || Ok(())),
                programs_with_claude(),
            )
        }

        fn late_at_nine_twelve(name: &str) -> World {
            let mut world = Self::plan_ready(name);
            for clock_time in ["09:00", "09:10", "09:12"] {
                world.check_that_fails(clock_time);
            }
            assert_eq!(world.open_errors().len(), 1);
            world
        }

        fn row(&self, clock_time: &str) -> RowLine {
            Self::at(clock_time);
            let by_itself = Auto {
                state_dir: &self.dir,
            }
            .switch("auto_build");
            let line = Stage {
                conn: &self.conn,
                key: KEY,
                prs: &TicketPrs::default(),
            }
            .of(&self.dir, None, None, by_itself, None)
            .unwrap();
            RowLine {
                text: line["text"].as_str().unwrap().into(),
                amber: line["reminded"].as_str().unwrap().into(),
            }
        }

        fn notes(&self) -> usize {
            keep::Keep::on(&self.conn)
                .notes("build-waits")
                .unwrap()
                .len()
        }

        fn open_errors(&self) -> Vec<prw_errors::Record> {
            prw_errors::Record::list(&self.conn, false).unwrap()
        }

        fn all_errors(&self) -> Vec<prw_errors::Record> {
            prw_errors::Record::list(&self.conn, true).unwrap()
        }

        fn is_at(&self, state: &str) -> bool {
            Ticket::of(&self.conn, KEY).kept_state() == Some(state)
        }
    }

    impl Drop for World {
        fn drop(&mut self) {
            std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }

    #[test]
    fn a_failed_start_waits_ten_minutes_then_builds() {
        let mut world = World::plan_ready("retry");
        let first = world.check_that_fails("09:00");
        assert_eq!(first.len(), 1, "{first:?}");
        assert!(world.is_at("plan_ready"));

        let soon = world.check_that_fails("09:02");
        assert!(soon.is_empty(), "{soon:?}");

        let later = world.check_that_starts("09:10");
        assert_eq!(later.len(), 1, "{later:?}");
        assert!(world.is_at("build"));
    }

    #[test]
    fn a_plan_whose_ended_session_cannot_be_read_goes_to_build_and_offers_resume() {
        let mut world = World::plan_ready("lost");
        world.data["rows"][0]["title"] = json!("Fix it");
        crate::read::Read::keep(&mut world.conn, Arc::new(world.data.clone()));
        let sid = "PRJ-15-orders-plan";
        Record::set_state(
            &mut world.conn,
            &sid.parse().unwrap(),
            prw_sessions::Session::Ended,
        )
        .unwrap();
        crate::runparts::damage_session(&world.conn, sid);

        let lines = world.check_with(
            World::at("09:00"),
            sessions_starting(0, || Ok(())),
            programs_with_claude(),
        );

        assert!(!lines[0].contains("could not be read"), "{lines:?}");
        assert!(world.is_at("build"));
        assert_eq!(world.notes(), 0);
        let ended = crate::ended::Ended {
            state_dir: &world.dir,
        };
        let line = ended.line(&world.conn, &TicketPrs::default(), KEY);
        assert_eq!(line.unwrap()["text"], "Its session ended");
    }

    #[test]
    fn a_build_that_starts_at_its_first_check_leaves_no_note_and_no_error() {
        let mut world = World::plan_ready("at-once");
        world.check_that_starts("09:00");
        assert!(world.is_at("build"));
        assert_eq!(world.notes(), 0);
        assert!(world.all_errors().is_empty());
    }

    #[test]
    fn a_second_failed_try_does_not_start_the_shown_wait_again() {
        let mut world = World::plan_ready("since");
        let since_nine = RowLine::plain("Builds by itself · waiting since 09:00");
        assert_eq!(world.check_that_fails("09:00").len(), 1);
        assert_eq!(world.row("09:00"), since_nine);
        assert_eq!(world.check_that_fails("09:10").len(), 1);
        assert_eq!(world.row("09:10"), since_nine);
        assert!(world.all_errors().is_empty());
    }

    #[test]
    fn a_wait_past_ten_minutes_is_amber_and_one_error_says_why_until_the_build_starts() {
        let mut world = World::late_at_nine_twelve("late");
        assert_eq!(
            world.row("09:12"),
            RowLine::late("Builds by itself", "waiting 12 min, longer than usual")
        );
        let late = &world.open_errors()[0];
        assert_eq!(late.severity, "warning");
        assert!(
            late.message
                .starts_with("PRJ-15: Build by itself waits 12 min, longer than usual: "),
            "{}",
            late.message
        );
        assert!(late.message.contains("exit 1"), "{}", late.message);
        assert_eq!(
            late.fix_hint.as_deref(),
            Some("To build it yourself, turn Build by itself off: its row shows Build it again.")
        );

        for clock_time in ["09:14", "09:16", "09:18"] {
            world.check_that_fails(clock_time);
        }
        let still = world.open_errors();
        assert_eq!((still.len(), still[0].count), (1, 1));

        world.check_failing_with("09:20", || Err(StartError::HostMissing("the host".into())));
        let other = world.open_errors();
        assert_eq!(other.len(), 1);
        assert!(other[0].message.contains("the host is not next to prw"));

        world.check_that_starts("09:30");
        assert!(world.is_at("build"));
        assert_eq!(world.notes(), 0);
        assert!(world.open_errors().is_empty());
    }

    #[test]
    fn a_wait_ends_with_the_working_hours_and_counts_anew_in_the_morning() {
        let mut world = World::plan_ready("night");
        world.check_that_fails("18:55");
        assert_eq!(world.notes(), 1);
        world.check_that_fails("19:30");
        assert_eq!(world.notes(), 0);
        assert!(world.all_errors().is_empty());

        let morning = World::on("2026-11-03", "08:00");
        let fails = sessions_starting(1, || Err(StartError::EndedAtOnce("exit 1".into())));
        world.check_with(morning, fails, programs_with_claude());
        assert_eq!(world.notes(), 1);
        assert!(world.all_errors().is_empty());
        assert_eq!(
            world.row("08:00"),
            RowLine::plain("Builds by itself · waiting since 08:00")
        );
    }

    #[test]
    fn a_late_wait_is_settled_when_the_working_hours_end() {
        let mut world = World::late_at_nine_twelve("late-night");
        world.check_that_fails("19:30");
        assert_eq!(world.notes(), 0);
        assert!(world.open_errors().is_empty());
    }

    #[test]
    fn the_switch_turned_off_ends_the_wait() {
        let mut world = World::late_at_nine_twelve("switch");
        world.switch_build(false);
        world.check_that_fails("09:14");
        assert_eq!(world.notes(), 0);
        assert!(world.open_errors().is_empty());
        assert_eq!(world.row("09:14"), RowLine::plain("Plan ready · yours"));
    }

    #[test]
    fn a_ticket_you_claim_ends_the_wait() {
        let mut world = World::late_at_nine_twelve("claimed");
        let claim = Claim {
            holder: Holder::Terminal,
            at: "2026-11-02T09:13:00Z".into(),
        };
        keep::Keep::on(&world.conn)
            .note_put(claimed::NOTE, KEY, &claim.note().to_string())
            .unwrap();
        world.check_that_fails("09:14");
        assert_eq!(world.notes(), 0);
        assert!(world.open_errors().is_empty());
        assert_eq!(world.row("09:14"), RowLine::plain("Plan ready · yours"));
    }

    #[test]
    fn a_ticket_that_left_the_list_ends_the_wait() {
        let mut world = World::late_at_nine_twelve("gone");
        world.data = json!({"rows": []});
        world.check_that_fails("09:14");
        assert_eq!(world.notes(), 0);
        assert!(world.open_errors().is_empty());
    }

    #[test]
    fn a_plan_written_again_between_two_checks_starts_the_count_again() {
        let mut world = World::late_at_nine_twelve("replanned");
        for (event, clock_time) in [("changes", "09:13"), ("written", "09:15")] {
            world.step(event, "session:PRJ-15-orders-plan", World::at(clock_time));
        }
        world.check_that_fails("09:16");
        assert_eq!(
            world.row("09:16"),
            RowLine::plain("Builds by itself · waiting since 09:16")
        );
        assert!(world.open_errors().is_empty());
    }

    #[test]
    fn build_start_gate_hold_enters_waiting_for_gate_and_resumes() {
        use prw_core::plan::Plan;
        use prw_types::clock;

        let mut world = World::plan_ready("build-gate");
        let now = clock::parse("2026-11-02T09:00:00Z").unwrap();
        let reopen = now + 3600;
        std::env::set_var("PRW_NOW", clock::stamp(now));
        std::fs::write(
            world.dir.config(),
            json!({
                "working_hours": {"on": true, "from": "08:00", "to": "19:00"},
                "sessions": {"cli": "claude", "usage_fallback": false},
                "usage": {"read": true, "stop_window": 90},
                "tickets": {"auto_build": true}
            })
            .to_string(),
        )
        .unwrap();

        let closed_plan = move || {
            Ok(Plan {
                week: 95.0,
                week_reset: clock::stamp(reopen),
                window: Some(95.0),
                window_reset: Some(clock::stamp(reopen)),
                kind: None,
            })
        };
        let mut closed = RunParts::with_sessions(|s| {
            s.expect_list().returning(Vec::new);
            s.expect_info()
                .returning(|id| Err(ClientError::NotRunning(id.to_string())));
            s.expect_end().returning(|_| Ok(()));
        });
        closed.programs = programs_with_claude();
        closed.claude.expect_plan().returning(closed_plan);
        closed.notifier.expect_send().returning(|_, _| ());
        let run = closed.run(&world.dir, None);
        let lines = Auto {
            state_dir: &world.dir,
        }
        .follow(&world.reg, &mut world.conn, &run, &world.data, now);
        assert!(
            lines.iter().any(|line| line.contains("Waiting for gate")),
            "{lines:?}"
        );
        assert_eq!(
            Ticket::of(&world.conn, KEY).step(),
            Some(Step::WaitingForGate)
        );
        let gate = Ticket::of(&world.conn, KEY)
            .gate(&world.conn)
            .unwrap()
            .expect("build ticket-gate kept");
        assert_eq!(gate.resume_to, "build");
        assert_eq!(gate.until, reopen);
        assert_eq!(world.notes(), 0);
        assert!(world.open_errors().is_empty());

        let later = now + 600;
        std::env::set_var("PRW_NOW", clock::stamp(later));
        let mut open = RunParts {
            sessions: sessions_starting(1, || Ok(())),
            programs: programs_with_claude(),
            ..RunParts::new()
        };
        open.claude.expect_plan().returning(move || {
            Ok(Plan {
                week: 10.0,
                week_reset: clock::stamp(reopen),
                window: Some(10.0),
                window_reset: Some(clock::stamp(reopen)),
                kind: None,
            })
        });
        let open_run = open.run(&world.dir, None);
        let resumed = Auto {
            state_dir: &world.dir,
        }
        .follow(&world.reg, &mut world.conn, &open_run, &world.data, later);
        assert!(
            resumed
                .iter()
                .any(|line| line.contains("usage gate reopened")),
            "{resumed:?}"
        );
        assert_eq!(Ticket::of(&world.conn, KEY).step(), Some(Step::Build));
        assert_eq!(
            Ticket::of(&world.conn, KEY).gate(&world.conn).unwrap(),
            None
        );
        std::env::remove_var("PRW_NOW");
    }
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
        git.expect_add_worktree().returning(|_, at, _| {
            std::fs::create_dir_all(at.join(".git")).unwrap();
            Ok(())
        });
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

    fn drafted(conn: &Db, data: &str) {
        conn.write(|tx| tx.exec("INSERT INTO drafts (chat, data) VALUES ('c-1', ?1)", [data]))
            .unwrap();
    }

    fn started_beside_a_draft(
        name: &str,
        draft: &Value,
        starts: usize,
    ) -> (Vec<String>, Vec<&'static str>) {
        let data = two_free_tickets();
        let (path, dir, mut conn, reg) = setup(name, 2, false, &data);
        drafted(&conn, &draft.to_string());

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
            &json!({"mode": "create", "unanswered": [{"at": "noon"}]}).to_string(),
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
        follow_at("2026-11-02T09:02:00Z", dir, reg, conn, data)
    }

    fn follow_at(
        at: &str,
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
        let now = clock::parse(at).unwrap();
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

    fn open_errors(conn: &Db) -> Vec<prw_errors::Record> {
        prw_errors::Record::list(conn, false).unwrap()
    }

    fn undraft(conn: &Db) {
        conn.write(|tx| tx.exec("DELETE FROM drafts", [])).unwrap();
    }

    #[test]
    fn one_error_names_the_damaged_draft_that_stops_plan_by_itself_until_a_check_reads_again() {
        let data = two_free_tickets();
        let (path, dir, mut conn, reg) = setup("damaged-draft", 2, false, &data);
        drafted(&conn, "{broken");

        for _ in 0..2 {
            follow_with_no_session_to_start(&dir, &reg, &mut conn, &data);
        }

        let errors = open_errors(&conn);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].severity, "warning");
        assert_eq!(
            errors[0].message,
            "Plan by itself cannot start a ticket: the tickets made in a chat cannot be read"
        );
        let detail = errors[0].detail.as_deref().unwrap();
        assert!(detail.contains("the draft is not JSON: "), "{detail}");
        let fix = errors[0].fix_hint.as_deref().unwrap();
        assert!(fix.contains("ticket-workflow"), "{fix}");
        assert!(fix.ends_with(" ticket-draft c-1 discard"), "{fix}");

        undraft(&conn);
        let sessions = sessions_starting(2, || Ok(()));
        let lines = follow_starting(sessions, &dir, &reg, &mut conn, &data);

        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(open_errors(&conn).is_empty());

        std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn a_check_outside_the_working_hours_reads_no_draft_and_leaves_the_error_as_it_is() {
        const NIGHT: &str = "2026-11-02T22:00:00Z";
        let data = two_free_tickets();
        let (path, dir, mut conn, reg) = setup("damaged-at-night", 2, true, &data);
        drafted(&conn, "{broken");

        follow_at(NIGHT, &dir, &reg, &mut conn, &data);
        assert!(open_errors(&conn).is_empty());
        follow_with_no_session_to_start(&dir, &reg, &mut conn, &data);
        assert_eq!(open_errors(&conn).len(), 1);
        follow_at(NIGHT, &dir, &reg, &mut conn, &data);
        assert_eq!(open_errors(&conn).len(), 1);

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
        let errors = open_errors(&conn);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(
            errors[0].message,
            "Plan by itself and Build by itself cannot start a ticket: the claims cannot be read"
        );
        assert_eq!(
            errors[0].fix_hint.as_deref(),
            Some("PR Watch tries again at the next check.")
        );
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

    #[test]
    fn gate_hold_enters_waiting_for_gate_pauses_clock_and_resumes_or_exits() {
        use prw_core::plan::Plan;
        use prw_core::table::Who;
        use prw_pr::late::Late;
        use prw_types::clock;

        let path = prw_types::fresh_dir("prw-auto-gate-hold");
        std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
        std::env::set_var("HOME", &path);
        std::env::set_var("CLAUDE_CONFIG_DIR", path.join("claude"));
        let dir = StateDir::new(&path);
        let now = clock::parse("2026-11-02T09:00:00Z").unwrap();
        let reopen = now + 3600;
        std::env::set_var("PRW_NOW", clock::stamp(now));
        std::fs::write(
            dir.config(),
            json!({
                "repos": [],
                "working_hours": {"on": false},
                "sessions": {"cli": "claude", "usage_fallback": false},
                "usage": {"read": true, "stop_window": 90},
                "tickets": {"auto_plan": true, "auto_build": true, "at_once": 1}
            })
            .to_string(),
        )
        .unwrap();
        let skill = dir.session_skills().join("skills/prw-pr-implement");
        std::fs::create_dir_all(&skill).unwrap();
        std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-implement\n---\n").unwrap();
        let mut conn = store::open(&dir.db()).unwrap();
        let mut reg = Registry::default();
        crate::step::register(&mut reg);

        let data = json!({
            "rows": [
                {"key": "PRJ-70", "title": "Orders task", "mine": true, "category": "new", "sprint": {"state": "active"}, "components": []},
                {"key": "PRJ-71", "title": "Orders build", "mine": true, "category": "indeterminate", "sprint": {"state": "active"}, "components": []},
                {"key": "PRJ-72", "title": "Orders exit", "mine": true, "category": "new", "sprint": {"state": "active"}, "components": []}
            ]
        });
        crate::read::Read::keep(&mut conn, Arc::new(data.clone()));

        let closed_plan = move || {
            Ok(Plan {
                week: 95.0,
                week_reset: clock::stamp(reopen),
                window: Some(95.0),
                window_reset: Some(clock::stamp(reopen)),
                kind: None,
            })
        };
        let mut parts = RunParts {
            programs: programs_with_claude(),
            ..RunParts::new()
        };
        parts.claude.expect_plan().returning(closed_plan);
        parts.notifier.expect_send().returning(|_, _| ());
        let run = parts.run(&dir, None);

        let lines = Auto { state_dir: &dir }.follow(&reg, &mut conn, &run, &data, now);
        assert!(
            lines.iter().any(|line| line.contains("Waiting for gate")),
            "{lines:?}"
        );
        let ticket = Ticket::of(&conn, "PRJ-70");
        assert_eq!(ticket.step(), Some(Step::WaitingForGate));
        let gate = ticket.gate(&conn).unwrap().expect("ticket-gate kept");
        assert_eq!(gate.resume_to, "read");
        assert_eq!(gate.limit, "5 h stop");
        assert_eq!(gate.until, reopen);
        assert!(open_errors(&conn).is_empty());

        let def = *reg.table(TABLE).unwrap().state("waiting_for_gate").unwrap();
        let late = Late::of(&conn, false)
            .state(TABLE, "PRJ-70", now, def, &Settings::of(&dir), now + 86_400)
            .unwrap();
        assert!(late.is_none(), "stuck clock pauses in WaitingForGate");

        let later = now + 600;
        std::env::set_var("PRW_NOW", clock::stamp(later));
        let mut open_parts = RunParts {
            sessions: sessions_starting(1, || Ok(())),
            programs: programs_with_claude(),
            ..RunParts::new()
        };
        open_parts.claude.expect_plan().returning(move || {
            Ok(Plan {
                week: 10.0,
                week_reset: clock::stamp(reopen),
                window: Some(10.0),
                window_reset: Some(clock::stamp(reopen)),
                kind: None,
            })
        });
        let open_run = open_parts.run(&dir, None);
        let resumed = Auto { state_dir: &dir }.follow(&reg, &mut conn, &open_run, &data, later);
        assert!(
            resumed
                .iter()
                .any(|line| line.contains("usage gate reopened")),
            "{resumed:?}"
        );
        assert_eq!(Ticket::of(&conn, "PRJ-70").step(), Some(Step::Read));
        assert_eq!(Ticket::of(&conn, "PRJ-70").gate(&conn).unwrap(), None);

        Record::set_state(
            &mut conn,
            &"PRJ-70-plan".parse().unwrap(),
            prw_sessions::Session::Ended,
        )
        .unwrap();
        let after_closed = later + 600;
        std::env::set_var("PRW_NOW", clock::stamp(after_closed));
        let mut manual_parts = RunParts {
            sessions: sessions_starting(1, || Ok(())),
            programs: programs_with_claude(),
            ..RunParts::new()
        };
        manual_parts.claude.expect_plan().returning(closed_plan);
        manual_parts.notifier.expect_send().returning(|_, _| ());
        let branches = branches_named(.., &[]);
        let mut manual_run = manual_parts.run(&dir, None);
        manual_run.branches = Some(&branches);
        Ticket::of(&conn, "PRJ-72")
            .move_as(
                &mut conn,
                &reg,
                crate::event::StepEvent::Read,
                Who::App,
                None,
                after_closed,
            )
            .unwrap();
        Ticket::of(&conn, "PRJ-72")
            .hold_for_gate(
                &mut conn,
                &reg,
                Step::Read,
                &prw_sessions::Held {
                    limit: "5 h stop",
                    until: reopen,
                },
                after_closed,
            )
            .unwrap();
        assert_eq!(
            Ticket::of(&conn, "PRJ-72").step(),
            Some(Step::WaitingForGate)
        );
        manual_run
            .start_by(&reg, &mut conn, "PRJ-72", None, Who::You, after_closed + 10)
            .unwrap();
        assert_eq!(Ticket::of(&conn, "PRJ-72").step(), Some(Step::Read));
        assert_eq!(Ticket::of(&conn, "PRJ-72").gate(&conn).unwrap(), None);

        Ticket::of(&conn, "PRJ-71")
            .move_as(
                &mut conn,
                &reg,
                crate::event::StepEvent::Read,
                Who::App,
                None,
                after_closed,
            )
            .unwrap();
        Ticket::of(&conn, "PRJ-71")
            .hold_for_gate(
                &mut conn,
                &reg,
                Step::Build,
                &prw_sessions::Held {
                    limit: "week stop",
                    until: reopen,
                },
                after_closed,
            )
            .unwrap();
        Ticket::of(&conn, "PRJ-71")
            .advance(
                &mut conn,
                &reg,
                crate::event::StepEvent::AllMerged,
                "Jira says Done",
                Who::Check,
                after_closed + 20,
            )
            .unwrap();
        assert_eq!(Ticket::of(&conn, "PRJ-71").step(), Some(Step::Done));
        assert_eq!(Ticket::of(&conn, "PRJ-71").gate(&conn).unwrap(), None);

        std::env::remove_var("PRW_NOW");
        std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn resume_gated_restores_waiting_for_gate_on_non_gate_start_failure() {
        use prw_core::plan::Plan;
        use prw_core::table::Who;
        use prw_types::clock;

        let path = prw_types::fresh_dir("prw-auto-gate-restore");
        std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
        std::env::set_var("HOME", &path);
        std::env::set_var("CLAUDE_CONFIG_DIR", path.join("claude"));
        let dir = StateDir::new(&path);
        let now = clock::parse("2026-11-02T09:00:00Z").unwrap();
        let reopen = now + 3600;
        std::env::set_var("PRW_NOW", clock::stamp(now));
        std::fs::write(
            dir.config(),
            json!({
                "repos": [],
                "working_hours": {"on": false},
                "sessions": {"cli": "claude", "usage_fallback": false},
                "usage": {"read": true, "stop_window": 90},
                "tickets": {"auto_plan": true, "auto_build": false, "at_once": 1}
            })
            .to_string(),
        )
        .unwrap();
        let skill = dir.session_skills().join("skills/prw-pr-implement");
        std::fs::create_dir_all(&skill).unwrap();
        std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-implement\n---\n").unwrap();
        let mut conn = store::open(&dir.db()).unwrap();
        let mut reg = Registry::default();
        crate::step::register(&mut reg);

        let data = json!({
            "rows": [
                {"key": "PRJ-80", "title": "Orders task", "mine": true, "category": "new", "sprint": {"state": "active"}, "components": []}
            ]
        });
        crate::read::Read::keep(&mut conn, Arc::new(data.clone()));
        Ticket::of(&conn, "PRJ-80")
            .move_as(
                &mut conn,
                &reg,
                crate::event::StepEvent::Read,
                Who::App,
                None,
                now,
            )
            .unwrap();
        Ticket::of(&conn, "PRJ-80")
            .hold_for_gate(
                &mut conn,
                &reg,
                Step::Read,
                &prw_sessions::Held {
                    limit: "5 h stop",
                    until: reopen,
                },
                now,
            )
            .unwrap();

        let mut parts = RunParts {
            sessions: sessions_starting(1, || {
                Err(prw_core::session::StartError::HostSilent(
                    std::time::Duration::from_secs(5),
                ))
            }),
            programs: programs_with_claude(),
            ..RunParts::new()
        };
        parts.claude.expect_plan().returning(move || {
            Ok(Plan {
                week: 10.0,
                week_reset: clock::stamp(reopen),
                window: Some(10.0),
                window_reset: Some(clock::stamp(reopen)),
                kind: None,
            })
        });
        let run = parts.run(&dir, None);

        let lines = Auto { state_dir: &dir }.follow(&reg, &mut conn, &run, &data, now + 60);
        assert!(
            lines
                .iter()
                .any(|line| line.contains("session did not start")),
            "{lines:?}"
        );
        assert_eq!(
            Ticket::of(&conn, "PRJ-80").step(),
            Some(Step::WaitingForGate),
            "non-gate launch failure restores WaitingForGate"
        );
        let gate = Ticket::of(&conn, "PRJ-80")
            .gate(&conn)
            .unwrap()
            .expect("ticket-gate preserved for next retry");
        assert_eq!(gate.resume_to, "read");
        assert_eq!(gate.until, reopen);

        std::env::remove_var("PRW_NOW");
        std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }
}
#[test]
fn auto_queue_and_follow_skip_jira_blocked_status_and_flagged_tickets() {
    let path = prw_types::fresh_dir("prw-auto-jira-held");
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    std::env::set_var("HOME", &path);
    std::env::set_var("CLAUDE_CONFIG_DIR", path.join("claude"));
    let dir = StateDir::new(&path);
    std::fs::write(
        dir.config(),
        json!({
            "repos": [{"repo": "acme/orders", "name": "orders"}],
            "working_hours": {"on": false},
            "tickets": {"auto_plan": true, "auto_build": false, "at_once": 4}
        })
        .to_string(),
    )
    .unwrap();
    let mut conn = store::open(&dir.db()).unwrap();
    let mut reg = Registry::default();
    reg.add(table_of::<Step>());

    let data = json!({
        "rows": [
            {
                "key": "PRJ-31",
                "title": "Blocked in Jira",
                "mine": true,
                "status": "Blocked",
                "category": "new",
                "flagged": false,
                "sprint": {"state": "active"},
                "components": []
            },
            {
                "key": "PRJ-32",
                "title": "Flagged in Jira",
                "mine": true,
                "status": "To Do",
                "category": "new",
                "flagged": true,
                "sprint": {"state": "active"},
                "components": []
            },
            {
                "key": "PRJ-33",
                "title": "Open task",
                "mine": true,
                "status": "To Do",
                "category": "new",
                "flagged": false,
                "sprint": {"state": "active"},
                "components": []
            }
        ]
    });

    let auto = Auto { state_dir: &dir };
    let prs = TicketPrs::read(&conn);
    assert_eq!(auto.queue(&conn, &prs, &data), vec!["PRJ-33"]);

    let held_only = json!({
        "rows": [data["rows"][0].clone(), data["rows"][1].clone()]
    });
    let parts = RunParts::new();
    let run = parts.run(&dir, None);
    let now = clock::parse("2026-11-02T09:00:00Z").unwrap();
    assert_eq!(
        auto.follow(&reg, &mut conn, &run, &held_only, now),
        Vec::<String>::new()
    );
    assert_eq!(Ticket::of(&conn, "PRJ-31").kept_state(), None);
    assert_eq!(Ticket::of(&conn, "PRJ-32").kept_state(), None);

    std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_test_run_never_has_the_real_home_as_its_home() {
    testkit::RealHome::refuse_as_home();
}

mod released {
    use super::*;

    fn cleared_blocked_row() -> Value {
        json!({"rows": [{
            "key": "PRJ-1", "title": "Orders", "status": "Blocked", "category": "new",
            "mine": true, "flagged": true, "sprint": {"state": "active"},
            "blockedBy": [],
            "blockerLinks": [{"key": "PRJ-9", "status": "Done", "done": true}],
        }]})
    }

    fn auto_in(name: &str, plan_on: bool) -> (StateDir, Db) {
        let path = prw_types::fresh_dir(name);
        let dir = StateDir::new(&path);
        std::fs::write(
            dir.config(),
            json!({"tickets": {"auto_plan": plan_on}}).to_string(),
        )
        .unwrap();
        let conn = store::open(&dir.db()).unwrap();
        (dir, conn)
    }

    #[test]
    fn plan_by_itself_releases_a_ticket_whose_blockers_are_done() {
        let (dir, conn) = auto_in("prw-auto-released-on", true);
        let data = cleared_blocked_row();
        let auto = Auto { state_dir: &dir };
        let released = auto.released(&data, &TicketPrs::default());
        assert!(released.contains("PRJ-1"));
        assert_eq!(auto.queue(&conn, &TicketPrs::default(), &data), ["PRJ-1"]);
    }

    #[test]
    fn plan_by_itself_off_releases_nothing_and_queues_nothing() {
        let (dir, conn) = auto_in("prw-auto-released-off", false);
        let data = cleared_blocked_row();
        let auto = Auto { state_dir: &dir };
        assert_eq!(
            auto.released(&data, &TicketPrs::default()),
            HashSet::<String>::new()
        );
        assert_eq!(
            auto.queue(&conn, &TicketPrs::default(), &data),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_ticket_with_an_open_blocker_is_not_released() {
        let (dir, _conn) = auto_in("prw-auto-released-open", true);
        let mut data = cleared_blocked_row();
        data["rows"][0]["blockerLinks"][0]["done"] = json!(false);
        data["rows"][0]["blockerLinks"][0]["status"] = json!("In Progress");
        let auto = Auto { state_dir: &dir };
        assert_eq!(
            auto.released(&data, &TicketPrs::default()),
            HashSet::<String>::new()
        );
    }
}
