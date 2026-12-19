use super::*;
use prw_types::statedir::StateDir;

mod reads {
    use super::*;
    use prw_core::cli::provider::MockProvider;
    use prw_core::notifier::MockNotifier;
    use prw_core::programs::MockPrograms;
    use prw_core::sessions::MockSessions;
    use prw_core::state::table_of;
    use prw_store::door::Call;
    use prw_store::store::Db;
    use serde_json::json;

    fn go(conn: &mut Db, reg: &Registry, key: &str, events: &[&str]) {
        for event in events {
            Call {
                tbl: TABLE,
                key,
                event,
                by: if *event == "build_it" || *event == "claimed" {
                    "you"
                } else {
                    "session:S-build"
                },
                version: None,
                why: Some(event),
                job_kind: None,
            }
            .send(conn, reg, 1_000_000)
            .unwrap();
        }
    }

    fn row(key: &str, mine: bool) -> Value {
        json!({"key": key, "title": "t", "mine": mine, "components": [], "status": "In Progress"})
    }

    fn with_flow<R>(
        state_dir: &StateDir,
        reg: &Registry,
        now: i64,
        f: impl FnOnce(&Flow<'_>) -> R,
    ) -> R {
        let sessions = MockSessions::new();
        let programs = MockPrograms::new();
        let claude = MockProvider::new();
        let notifier = MockNotifier::new();
        let run = crate::ticketrun::TicketRun {
            state_dir,
            sessions: &sessions,
            programs: &programs,
            claude: &claude,
            notifier: &notifier,
            jira: None,
            git: None,
            branches: None,
            reads: None,
        };
        f(&Flow {
            run: &run,
            reg,
            now,
        })
    }

    #[test]
    fn the_check_over_the_reads_of_2026_12_04() {
        let path = std::env::temp_dir().join(format!("prw-flow-reads-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        let state_dir = StateDir::new(path.clone());
        std::fs::write(
            state_dir.config(),
            json!({"me": "me", "repos": [{"repo": "acme/ops", "name": "ops"}]}).to_string(),
        )
        .unwrap();
        let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
        let mut reg = Registry::default();
        reg.add(table_of::<Step>());
        go(
            &mut conn,
            &reg,
            "API-8170",
            &["plan", "written", "build_it", "test"],
        );
        go(&mut conn, &reg, "API-8171", &["plan"]);
        with_flow(&state_dir, &reg, 1_000_000, |flow| {
            let step = |conn: &Db, key: &str| Ticket::of(conn, key).kept_state().map(String::from);
            let read = |conn: &mut Db, mine: bool| {
                let rows = [row("API-8170", mine)];
                let refs: Vec<&Value> = rows.iter().collect();
                flow.pass(conn, &refs, false)
            };
            for mine in [true, false, true] {
                assert_eq!(read(&mut conn, mine), Vec::<String>::new());
                assert_eq!(step(&conn, "API-8170").as_deref(), Some("test"));
            }
            assert_eq!(read(&mut conn, false), Vec::<String>::new());
            let lines = read(&mut conn, false);
            assert_eq!(lines.len(), 1, "{lines:?}");
            assert_eq!(step(&conn, "API-8170").as_deref(), Some("not_yours"));

            let picture = prw_pr::picture::Picture {
                mine: true,
                ticket: "API-8171".parse().ok(),
                ..prw_pr::picture::Picture::default()
            };
            prw_store::keep::Keep::on(&conn)
                .put_picture(
                    prw_pr::engine::PR,
                    "ops#287",
                    1_000_000,
                    &serde_json::to_string(&picture).unwrap(),
                )
                .unwrap();
            let rows = [row("API-8171", true)];
            let refs: Vec<&Value> = rows.iter().collect();
            let lines = flow.pass(&mut conn, &refs, false);
            assert_eq!(step(&conn, "API-8171").as_deref(), Some("pr"), "{lines:?}");
            assert!(
                lines[0].ends_with("a PR of yours is open: #287"),
                "{lines:?}"
            );
        });
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn jira_done_ends_a_ticket_at_every_kind_of_step() {
        let path = std::env::temp_dir().join(format!("prw-flow-done-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        let state_dir = StateDir::new(path.clone());
        let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
        let mut reg = Registry::default();
        reg.add(table_of::<Step>());
        go(
            &mut conn,
            &reg,
            "PRJ-1",
            &["read", "plan", "written", "build_it", "test"],
        );
        go(&mut conn, &reg, "PRJ-2", &["wait"]);
        go(&mut conn, &reg, "PRJ-3", &["plan", "claimed"]);
        go(&mut conn, &reg, "PRJ-4", &["plan"]);
        let refused = Call {
            tbl: TABLE,
            key: "PRJ-4",
            event: "pr_opened",
            by: "session:t",
            version: None,
            why: Some("bad"),
            job_kind: None,
        }
        .send(&mut conn, &reg, 1_000_000);
        assert!(refused.is_err());
        assert!(Ticket::of(&conn, "PRJ-4").is_parked());
        go(
            &mut conn,
            &reg,
            "PRJ-5",
            &["plan", "written", "build_it", "test", "pr_opened", "merged"],
        );
        let merged = prw_pr::picture::Picture {
            mine: true,
            ticket: "PRJ-5".parse().ok(),
            merged: true,
            closed: true,
            ..prw_pr::picture::Picture::default()
        };
        prw_store::keep::Keep::on(&conn)
            .put_picture(
                prw_pr::engine::PR,
                "ops#288",
                1_000_000,
                &serde_json::to_string(&merged).unwrap(),
            )
            .unwrap();
        go(&mut conn, &reg, "PRJ-6", &["plan"]);

        let story = |key: &str, category: &str| json!({"key": key, "title": "A story", "mine": true, "components": [], "category": category, "status": category});
        let rows = [
            story("PRJ-1", read::DONE),
            story("PRJ-2", read::DONE),
            story("PRJ-3", read::DONE),
            story("PRJ-4", read::DONE),
            story("PRJ-5", read::DONE),
            story("PRJ-6", read::PROGRESS),
        ];
        let refs: Vec<&Value> = rows.iter().collect();
        with_flow(&state_dir, &reg, 1_000_010, |flow| {
            flow.pass(&mut conn, &refs, false);
        });

        for key in ["PRJ-1", "PRJ-2", "PRJ-3", "PRJ-4", "PRJ-5"] {
            assert_eq!(Ticket::of(&conn, key).kept_state(), Some("done"), "{key}");
        }
        assert!(
            !Ticket::of(&conn, "PRJ-4").is_parked(),
            "a move clears the mark"
        );
        assert_eq!(
            Ticket::of(&conn, "PRJ-6").kept_state(),
            Some("plan"),
            "Jira is not Done"
        );
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn reopened_ticket_whose_fix_pr_closed_unmerged_goes_to_over_and_merged_goes_to_finishing() {
        let path = std::env::temp_dir().join(format!("prw-flow-reopen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        let state_dir = StateDir::new(path.clone());
        let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
        let mut reg = Registry::default();
        reg.add(table_of::<Step>());

        let setup_ticket = |conn: &mut Db, key: &str, new_pr_key: &str, new_merged: bool| {
            for (event, by, t) in [
                ("plan", "session:p", 100),
                ("written", "session:p", 110),
                ("build_it", "you", 120),
                ("test", "session:b", 130),
                ("pr_opened", "session:b", 140),
                ("merged", "check", 150),
                ("delivered", "session:b", 155),
                ("in_jira", "check", 160),
                ("reopened", "check", 900),
                ("written", "session:p2", 950),
                ("build_it", "you", 960),
                ("test", "session:b2", 970),
                ("pr_opened", "session:b2", 980),
            ] {
                Call {
                    tbl: TABLE,
                    key,
                    event,
                    by,
                    version: None,
                    why: Some(event),
                    job_kind: None,
                }
                .send(conn, &reg, t)
                .unwrap();
            }
            let old_key = format!("orders#{}", if key == "PRJ-4" { 167 } else { 177 });
            let old_pic = prw_pr::picture::Picture {
                mine: true,
                ticket: key.parse().ok(),
                merged: true,
                closed: true,
                ..prw_pr::picture::Picture::default()
            };
            prw_store::keep::Keep::on(conn)
                .put_picture(
                    prw_pr::engine::PR,
                    &old_key,
                    150,
                    &serde_json::to_string(&old_pic).unwrap(),
                )
                .unwrap();
            conn.write(|tx| {
                tx.exec(
                    "INSERT INTO states (tbl, key, state, version, since, by, why) VALUES (?1, ?2, 'merged', 1, ?3, 'check', 'merged')",
                    prw_store::store::params![prw_pr::engine::PR, &old_key, 150],
                )
            })
            .unwrap();
            let new_pic = prw_pr::picture::Picture {
                mine: true,
                ticket: key.parse().ok(),
                merged: new_merged,
                closed: true,
                ..prw_pr::picture::Picture::default()
            };
            let new_state = if new_merged { "merged" } else { "closed" };
            prw_store::keep::Keep::on(conn)
                .put_picture(
                    prw_pr::engine::PR,
                    new_pr_key,
                    1100,
                    &serde_json::to_string(&new_pic).unwrap(),
                )
                .unwrap();
            conn.write(|tx| {
                tx.exec(
                    "INSERT INTO states (tbl, key, state, version, since, by, why) VALUES (?1, ?2, ?3, 1, ?4, 'check', ?3)",
                    prw_store::store::params![prw_pr::engine::PR, new_pr_key, new_state, 1100],
                )
            })
            .unwrap();
        };

        setup_ticket(&mut conn, "PRJ-4", "orders#168", false);
        setup_ticket(&mut conn, "PRJ-5", "orders#178", true);

        let rows = [row("PRJ-4", true), row("PRJ-5", true)];
        let refs: Vec<&Value> = rows.iter().collect();
        with_flow(&state_dir, &reg, 1200, |flow| {
            flow.pass(&mut conn, &refs, false);
        });

        assert_eq!(Ticket::of(&conn, "PRJ-4").kept_state(), Some("over"));
        assert_eq!(Ticket::of(&conn, "PRJ-5").kept_state(), Some("finishing"));
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }
}
