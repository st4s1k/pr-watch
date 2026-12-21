use super::*;
use prw_types::statedir::StateDir;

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
    use prw_sessions::Session;
    use prw_store::store;
    use std::sync::{Arc, Mutex};

    const SINCE: i64 = 1_700_000_000;

    struct World {
        state_dir: StateDir,
        conn: Db,
        reg: Registry,
        notifier: prw_core::notifier::MockNotifier,
        notices: Arc<Mutex<Vec<Notice>>>,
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
            let notices = Arc::new(Mutex::new(Vec::new()));
            let kept = Arc::clone(&notices);
            let mut notifier = prw_core::notifier::MockNotifier::new();
            notifier
                .expect_send()
                .returning(move |_, notice| kept.lock().unwrap().push(notice.clone()));
            World {
                state_dir,
                conn,
                reg,
                notifier,
                notices,
            }
        }

        fn keep(&self, tbl: &str, key: &str, state: &str) {
            self.conn
                .write(|tx| tx.exec(
                    "INSERT INTO states (tbl, key, state, version, since, \"by\", why) VALUES (?1, ?2, ?3, 1, ?4, 'app', 'x')",
                    prw_store::store::params![tbl, key, state, SINCE],
                ))
                .unwrap();
        }

        fn run(&mut self, now: i64) -> Vec<String> {
            let parts = crate::runparts::RunParts::new();
            Remind {
                run: &crate::ticketrun::TicketRun {
                    notifier: &self.notifier,
                    ..parts.run(&self.state_dir, None)
                },
            }
            .run(&self.reg, &mut self.conn, now)
        }

        fn told(&self) -> usize {
            self.notices.lock().unwrap().len()
        }

        fn card(&self) -> String {
            self.notices.lock().unwrap()[0].card.clone()
        }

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
            kind: Kind::Fix,
            pr: "orders#167".into(),
            host: Some("fix-orders-167".parse().unwrap()),
            began: SINCE,
            since: SINCE,
            ..Record::new("fix-orders-167".parse().unwrap())
        };
        Record::claim(&mut world.conn, &session, false).unwrap();
        Record::set_state(&mut world.conn, &session.id, Session::WaitsForApproval).unwrap();
        world.reminds_at_four_hours_and_not_before();
        assert_eq!(world.card(), "orders/167", "the notice opens its PR's card");
    }

    #[test]
    fn the_states_that_reminded_before_the_table_said_so_still_do() {
        let cases = [
            ("step", "plan_ready"),
            ("step", "stopped"),
            ("step", "not_yours"),
            ("question", "asked"),
            ("pr", "waits_for_approval"),
            ("pr", "your_call"),
            ("pr", "merge_refused"),
        ];
        for (tbl, state) in cases {
            let mut world = World::new(&format!("old-{tbl}-{state}"));
            world.keep(tbl, "K-1", state);
            world.reminds_at_four_hours_and_not_before();
        }
    }

    #[test]
    fn a_reminded_stay_says_the_clock_time_it_was_reminded() {
        std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
        let mut world = World::new("said");
        world.keep("step", "PRJ-2", "over");
        let at = clock::parse("2023-11-15T03:07:20Z").unwrap();
        assert_eq!(world.run(at).len(), 1);
        assert_eq!(
            Remind::said(&world.conn, "step", "PRJ-2", SINCE),
            "reminded 03:07"
        );
        std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
    }

    #[test]
    fn a_pr_moved_to_quiet_never_reminds() {
        let mut world = World::new("quiet");
        world.keep("pr", "orders#167", "held");
        assert_eq!(world.run(SINCE + 5 * HOUR), Vec::<String>::new());
        assert_eq!(world.told(), 0);
    }
}
