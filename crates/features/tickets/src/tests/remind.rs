use super::*;

const HOUR: i64 = 3600;

#[test]
fn a_stay_reminds_once_after_its_hours_and_never_when_stale() {
    assert_eq!(due(0, 4 * HOUR - 1, 4, None), None, "not yet");
    assert_eq!(due(0, 4 * HOUR, 4, None), Some(4));
    assert_eq!(due(0, 5 * HOUR + 60, 4, None), Some(5), "whole hours");
    assert_eq!(due(0, 5 * HOUR, 4, Some(0)), None, "this stay was told");
    assert_eq!(
        due(100, 5 * HOUR + 100, 4, Some(0)),
        Some(5),
        "a later stay is a new one"
    );
    assert_eq!(
        due(0, 4 * HOUR + STALE + 1, 4, None),
        None,
        "a stay of months stays quiet"
    );
}

mod tables {
    use super::*;
    use prw_core::session::Kind;
    use prw_core::store;
    use prw_sessions::Session;

    const SINCE: i64 = 1_700_000_000;

    /// A state folder with the real tables, and the file the notices go to; the key is put in its state at `SINCE`.
    struct World {
        state_dir: StateDir,
        conn: Connection,
        reg: Registry,
        notices: std::path::PathBuf,
    }

    impl World {
        fn new(name: &str) -> World {
            let dir =
                std::env::temp_dir().join(format!("prw-remind-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            let state_dir = StateDir::new(&dir);
            let conn = store::open(&state_dir.db()).unwrap();
            let mut reg = Registry::default();
            prw_pr::register(&mut reg);
            crate::register(&mut reg);
            prw_sessions::register(&mut reg);
            let notices = dir.join("notices.log");
            std::env::set_var("PRW_NOTIFY_LOG", &notices);
            World {
                state_dir,
                conn,
                reg,
                notices,
            }
        }

        fn keep(&self, tbl: &str, key: &str, state: &str) {
            self.conn
                .execute(
                    "INSERT INTO states (tbl, key, state, version, since, \"by\", why) VALUES (?1, ?2, ?3, 1, ?4, 'app', 'x')",
                    rusqlite::params![tbl, key, state, SINCE],
                )
                .unwrap();
        }

        /// The lines the reminders of the check at `now` made.
        fn run(&mut self, now: i64) -> Vec<String> {
            Remind {
                state_dir: &self.state_dir,
            }
            .run(&self.reg, &mut self.conn, now)
        }

        fn told(&self) -> usize {
            std::fs::read_to_string(&self.notices)
                .unwrap_or_default()
                .lines()
                .count()
        }

        /// The card the one notice opens (`orders/167`), "" when it opens none.
        fn card(&self) -> String {
            let text = std::fs::read_to_string(&self.notices).unwrap();
            let line: Value = serde_json::from_str(text.lines().next().unwrap()).unwrap();
            line["card"].as_str().unwrap().to_string()
        }

        /// Not at 3 h 59 min, once at 4 h 01 min.
        fn reminds_at_four_hours_and_not_before(&mut self) {
            assert!(self.run(SINCE + 4 * HOUR - 60).is_empty(), "3 h 59 min");
            assert_eq!(self.told(), 0);
            assert_eq!(self.run(SINCE + 4 * HOUR + 60).len(), 1, "4 h 01 min");
            assert_eq!(self.told(), 1);
        }
    }

    #[test]
    fn pr_staged_reminds_after_four_hours() {
        let mut world = World::new("pr-staged");
        world.keep("pr", "orders#167", "staged");
        world.reminds_at_four_hours_and_not_before();
    }

    #[test]
    fn item_your_call_reminds_after_four_hours() {
        let mut world = World::new("item-your-call");
        world.keep("item", "orders#167/t1", "your_call");
        world.reminds_at_four_hours_and_not_before();
        assert_eq!(world.card(), "orders/167", "the notice opens its PR's card");
    }

    #[test]
    fn step_over_reminds_after_four_hours() {
        let mut world = World::new("step-over");
        world.keep("step", "PRJ-2", "over");
        world.reminds_at_four_hours_and_not_before();
        assert_eq!(world.card(), "", "a step is no PR's card");
    }

    #[test]
    fn session_waiting_for_approval_reminds_after_four_hours() {
        let mut world = World::new("session-approval");
        let session = Record {
            id: "fix-orders-167".into(),
            kind: Kind::Fix,
            pr: "orders#167".into(),
            host: "fix-orders-167".into(),
            began: SINCE,
            since: SINCE,
            ..Record::default()
        };
        Record::claim(&mut world.conn, &session, false).unwrap();
        Record::set_state(&mut world.conn, "fix-orders-167", Session::WaitsForApproval).unwrap();
        world.reminds_at_four_hours_and_not_before();
        assert_eq!(world.card(), "orders/167", "the notice opens its PR's card");
    }

    /// The seven states that reminded before the table said it: a step in Plan ready, Stopped and Not yours, a question
    /// in Asked, a PR in Waits for GitHub, Your call and Merge refused.
    #[test]
    fn the_states_that_reminded_before_the_table_said_so_still_do() {
        let cases = [
            ("step", "plan_ready"),
            ("step", "stopped"),
            ("step", "not_yours"),
            ("question", "asked"),
            ("pr", "waits_for_github"),
            ("pr", "your_call"),
            ("pr", "merge_refused"),
        ];
        for (tbl, state) in cases {
            let mut world = World::new(&format!("old-{tbl}-{state}"));
            world.keep(tbl, "K-1", state);
            world.reminds_at_four_hours_and_not_before();
        }
    }

    /// The skip for a teammate's PR in Quiet went with the list of waiting states: the state itself never reminds, a
    /// PR of either author. (It passed before, by the skip, for a teammate's.)
    #[test]
    fn a_pr_moved_to_quiet_never_reminds() {
        let mut world = World::new("quiet");
        world.keep("pr", "orders#167", "held");
        assert!(world.run(SINCE + 5 * HOUR).is_empty());
        assert_eq!(world.told(), 0);
    }
}
