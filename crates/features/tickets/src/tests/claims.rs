use super::*;
use crate::mysession;
use prw_core::session::Kind;
use serde_json::json;

#[test]
fn a_jira_key_is_letters_a_dash_and_digits() {
    assert!(is_key("ABC-5121"));
    assert!(is_key("A1-2"));
    assert!(!is_key("abc-1"));
    assert!(!is_key("ABC-"));
    assert!(!is_key("ABC1"));
    assert!(!is_key("nonsense"));
}

mod list {
    use super::*;
    use prw_sessions::options::{Job, Pass};

    fn name(kind: Kind, ticket: &str) -> String {
        Job {
            kind,
            repo: "orders",
            pr: "",
            ticket,
            folder: None,
            input: "",
            short: false,
            pass: Pass::Full,
        }
        .name()
    }

    fn record(id: &str, state: &str) -> Record {
        Record {
            id: id.into(),
            state: state.into(),
            ..Record::default()
        }
    }

    fn claim(by: Option<&str>, own: Option<&str>) -> Vec<(String, Claim)> {
        let mut note = json!({"at": "2026-11-19T14:02:00Z"});
        if let Some(by) = by {
            note["by"] = json!(by);
        }
        if let Some(why) = own {
            note["own"] = json!(why);
        }
        vec![("ABC-101".to_string(), Claim::read(&note))]
    }

    fn listed(claims: &[(String, Claim)], records: &[Record], running: &[String]) -> String {
        std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
        let said = Claims::list(claims, records, running);
        std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
        said
    }

    #[test]
    fn a_claim_by_a_running_session_says_its_name_time_and_live() {
        let id = name(Kind::Plan, "ABC-101");
        let said = listed(&claim(Some(&id), None), &[record(&id, "running")], &[]);
        assert_eq!(
            said,
            format!("ABC-101  {id}  since Thu 19 Nov 14:02  live\n")
        );
    }

    #[test]
    fn a_claim_by_a_session_of_yours_that_runs_is_live() {
        let said = listed(
            &claim(Some("ABC-101-orders"), None),
            &[],
            &["ABC-101-orders".to_string()],
        );
        assert!(said.ends_with("  live\n"), "{said}");
    }

    #[test]
    fn a_claim_whose_session_ended_says_ended() {
        let id = name(Kind::Plan, "ABC-101");
        let said = listed(&claim(Some(&id), None), &[record(&id, "ended")], &[]);
        assert!(said.ends_with("  ended\n"), "{said}");
    }

    #[test]
    fn a_start_claim_names_the_newest_mine_session_of_its_ticket() {
        let (old, new) = (
            name(Kind::Mine, "ABC-101"),
            name(Kind::Mine, "ABC-101") + "-2",
        );
        let mine = |id: &str, began| Record {
            kind: Kind::Mine,
            key: "ABC-101".into(),
            began,
            ..record(id, "running")
        };
        let by = Some(mysession::BY);
        let said = listed(&claim(by, None), &[mine(&old, 10), mine(&new, 20)], &[]);
        assert!(said.contains(&format!("  {new}  ")), "{said}");
        let said = listed(&claim(by, None), &[], &[]);
        assert!(said.contains("  Start in my session  "), "{said}");
        assert!(said.ends_with("  no session\n"), "{said}");
    }

    #[test]
    fn a_claim_by_a_tool_with_no_session_says_no_session_not_ended() {
        let said = listed(&claim(Some("the board"), None), &[], &[]);
        assert!(said.ends_with("  no session\n"), "{said}");
    }

    #[test]
    fn a_claim_by_a_terminal_says_no_session() {
        let said = listed(&claim(None, None), &[], &[]);
        assert_eq!(
            said,
            "ABC-101  a terminal  since Thu 19 Nov 14:02  no session\n"
        );
    }

    #[test]
    fn a_yielded_claim_says_its_reason() {
        let said = listed(
            &claim(Some("a terminal"), Some("the migration needs a DBA")),
            &[],
            &[],
        );
        assert!(
            said.ends_with("  yielded: the migration needs a DBA\n"),
            "{said}"
        );
        assert!(!said.replace("yielded", "").contains("own"), "{said}");
    }

    #[test]
    fn nothing_claimed_says_every_ticket_is_free() {
        assert_eq!(
            listed(&[], &[], &[]),
            "Nothing is claimed. PR Watch may work on every ticket of yours.\n"
        );
    }
}

mod own_task {
    use super::*;
    use prw_core::store;

    fn kept_as(holder: Holder) -> Connection {
        let conn = store::open(std::path::Path::new(":memory:")).expect("an in-memory db");
        let claim = Claim {
            holder,
            at: "2026-11-19T14:02:00Z".into(),
        };
        keep::Keep::on(&conn)
            .note_put(claimed::NOTE, "ABC-101", &claim.note().to_string())
            .expect("the claim");
        conn
    }

    #[test]
    fn an_own_task_has_no_button_and_a_plain_claim_gives_back() {
        let own = kept_as(Holder::Own {
            by: "ORD-034-orders".into(),
            why: "needs a DBA".into(),
        });
        let row = json!({"key": "ABC-101", "mine": true, "category": "indeterminate"});
        let button = |conn: &Connection| {
            crate::button::Button {
                conn,
                key: "ABC-101",
            }
            .of(
                &StateDir::new("/nowhere"),
                &row,
                Some("not_yours"),
                &[],
                false,
                false,
                false,
            )
        };
        assert_eq!(button(&own), serde_json::Value::Null);
        let plain = kept_as(Holder::Terminal);
        assert_ne!(button(&plain), serde_json::Value::Null);
    }
}

mod siblings {
    use super::*;
    use mockall::predicate::eq;
    use prw_core::door::Call;
    use prw_core::programs::MockPrograms;
    use prw_core::session::ClientError;
    use prw_core::sessions::MockSessions;
    use prw_core::state::table_of;
    use serde_json::json;

    fn go(conn: &mut Connection, reg: &Registry, key: &str, events: &[&str]) {
        for event in events {
            Call {
                tbl: crate::flow::TABLE,
                key,
                event,
                by: match *event {
                    "build_it" => "you",
                    "in_jira" | "merged" => "check",
                    _ => "session:S-build",
                },
                version: None,
                why: Some(event),
                job_kind: None,
            }
            .send(conn, reg, 1_000_000)
            .unwrap();
        }
    }

    fn row(key: &str, parent: Option<&str>) -> serde_json::Value {
        json!({"key": key, "mine": true, "components": [], "parent": {"key": parent}})
    }

    fn world() -> (std::path::PathBuf, StateDir, Connection, Registry) {
        let path = std::env::temp_dir().join(format!("prw-claims-sib-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        let mut conn = prw_core::store::open(std::path::Path::new(":memory:")).unwrap();
        let mut reg = Registry::default();
        reg.add(table_of::<crate::step::Step>());
        Read::keep(
            &mut conn,
            &json!({"rows": [row("API-5742", None), row("API-6162", Some("API-5742")), row("API-6205", Some("API-5742"))]}),
        );
        go(
            &mut conn,
            &reg,
            "API-6162",
            &["plan", "written", "build_it"],
        );
        go(
            &mut conn,
            &reg,
            "API-6205",
            &["plan", "written", "build_it", "test"],
        );
        (path.clone(), StateDir::new(path), conn, reg)
    }

    #[test]
    fn a_claim_on_one_subtask_leaves_its_sibling_at_its_step() {
        let (path, state_dir, mut conn, reg) = world();
        let sessions = MockSessions::new();
        let programs = MockPrograms::new();
        Claims {
            state_dir: &state_dir,
            sessions: &sessions,
            programs: &programs,
        }
        .claim(&reg, &mut conn, "API-6162", Holder::Terminal, 1_000_000)
        .unwrap();
        assert_eq!(Ticket::of(&conn, "API-6205").kept_state(), Some("test"));
        assert!(Claims::held(&conn, "API-6205").is_none());
        assert_eq!(
            Ticket::of(&conn, "API-6162").kept_state(),
            Some("not_yours")
        );
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn a_claim_on_the_story_moves_its_own_subtasks() {
        let (path, state_dir, mut conn, reg) = world();
        let sessions = MockSessions::new();
        let programs = MockPrograms::new();
        Claims {
            state_dir: &state_dir,
            sessions: &sessions,
            programs: &programs,
        }
        .claim(&reg, &mut conn, "API-5742", Holder::Terminal, 1_000_000)
        .unwrap();
        for key in ["API-6162", "API-6205"] {
            assert_eq!(
                Ticket::of(&conn, key).kept_state(),
                Some("not_yours"),
                "{key}"
            );
        }
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn a_claim_on_a_story_moves_its_build_subtask_and_leaves_its_done_subtask_as_it_is() {
        let path = std::env::temp_dir().join(format!("prw-claims-done-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        let state_dir = StateDir::new(&path);
        let mut conn = prw_core::store::open(&state_dir.db()).unwrap();
        let mut reg = Registry::default();
        reg.add(table_of::<crate::step::Step>());
        Read::keep(
            &mut conn,
            &json!({"rows": [row("PRJ-1", None), row("PRJ-2", Some("PRJ-1")), row("PRJ-3", Some("PRJ-1"))]}),
        );
        go(
            &mut conn,
            &reg,
            "PRJ-2",
            &[
                "plan",
                "written",
                "build_it",
                "test",
                "pr_opened",
                "merged",
                "delivered",
                "in_jira",
            ],
        );
        go(&mut conn, &reg, "PRJ-3", &["plan", "written", "build_it"]);
        let live = Record {
            id: "PRJ-3-build".into(),
            kind: Kind::Build,
            key: "PRJ-3".into(),
            host: "PRJ-3-build".into(),
            ..Record::default()
        };
        Record::claim(&mut conn, &live, false).unwrap();
        let done_before = prw_core::door::Kept::read(&conn, crate::flow::TABLE, "PRJ-2")
            .unwrap()
            .unwrap();
        assert_eq!(done_before.state, "done");

        let mut sessions = MockSessions::new();
        sessions
            .expect_end()
            .times(1)
            .with(eq("PRJ-3-build"))
            .returning(|_| Ok(()));
        sessions
            .expect_info()
            .returning(|id| Err(ClientError::NotRunning(id.into())));
        let mut programs = MockPrograms::new();
        programs.expect_find().returning(|_| None);
        programs
            .expect_docker_prune()
            .returning(|_| Ok(String::new()));

        Claims {
            state_dir: &state_dir,
            sessions: &sessions,
            programs: &programs,
        }
        .claim(&reg, &mut conn, "PRJ-1", Holder::Terminal, 1_000_000)
        .unwrap();

        assert_eq!(Ticket::of(&conn, "PRJ-3").kept_state(), Some("not_yours"));
        assert_eq!(
            Record::get(&conn, "PRJ-3-build").unwrap().unwrap().state,
            "ended"
        );
        let done_after = prw_core::door::Kept::read(&conn, crate::flow::TABLE, "PRJ-2")
            .unwrap()
            .unwrap();
        assert_eq!(done_after.state, done_before.state);
        assert_eq!(done_after.version, done_before.version);
        assert!(!done_after.parked);
        let refused: i64 = conn
            .query_row("SELECT count(*) FROM moves WHERE refused = 1", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(refused, 0);
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn a_claim_moves_a_card_out_of_fixing_when_its_fix_session_is_gone() {
        let path = std::env::temp_dir().join(format!("prw-claims-fix-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        let state_dir = StateDir::new(&path);
        let mut conn = prw_core::store::open(&state_dir.db()).unwrap();
        let mut reg = Registry::default();
        reg.add(table_of::<crate::step::Step>());
        reg.add(prw_pr::pr::table());
        let picture = prw_pr::picture::Picture {
            mine: true,
            ticket: "ORD-5".into(),
            ..prw_pr::picture::Picture::default()
        };
        keep::Keep::on(&conn)
            .put_picture(
                prw_pr::engine::PR,
                "orders#167",
                1_000_000,
                &serde_json::to_string(&picture).unwrap(),
            )
            .unwrap();
        conn.execute(
            "INSERT INTO states (tbl, key, state, version, since, by, why, owner_job) VALUES (?1, ?2, 'fixing', 1, 1000000, 'app', 'finding', 'fix-1')",
            rusqlite::params![prw_pr::engine::PR, "orders#167"],
        )
        .unwrap();

        let sessions = MockSessions::new();
        let programs = MockPrograms::new();
        Claims {
            state_dir: &state_dir,
            sessions: &sessions,
            programs: &programs,
        }
        .claim(&reg, &mut conn, "ORD-5", Holder::Terminal, 1_000_010)
        .unwrap();

        let kept = prw_core::door::Kept::read(&conn, prw_pr::engine::PR, "orders#167")
            .unwrap()
            .unwrap();
        assert_eq!(kept.state, "your_call");
        assert!(kept.why.contains("you claimed ORD-5"), "{}", kept.why);
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }
}
