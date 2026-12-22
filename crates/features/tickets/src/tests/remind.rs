use super::*;
use prw_types::statedir::StateDir;

const HOUR: i64 = 3600;

#[test]
fn a_stay_reminds_once_after_its_hours_and_never_when_stale() {
    assert_eq!(due(0, 4 * HOUR - 1, 4, None), None, "not yet");
    assert_eq!(due(0, 4 * HOUR, 4, None), Some(4 * HOUR));
    assert_eq!(due(0, 5 * HOUR + 60, 4, None), Some(5 * HOUR + 60));
    assert_eq!(due(0, 5 * HOUR, 4, Some(0)), None, "this stay was told");
    assert_eq!(
        due(100, 5 * HOUR + 100, 4, Some(0)),
        Some(5 * HOUR),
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
    use prw_pr::picture::Picture;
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

        fn keep_facts(&self, key: &str, mine: bool) {
            let facts = serde_json::to_string(&Picture {
                mine,
                ..Default::default()
            })
            .unwrap();
            keep::Keep::on(&self.conn)
                .put_picture("pr", key, SINCE, &facts)
                .unwrap();
        }

        fn park(&self, tbl: &str, key: &str, at: i64) {
            self.conn
                .write(|tx| {
                    tx.exec(
                        "UPDATE states SET parked = 1, parked_at = ?3 WHERE tbl = ?1 AND key = ?2",
                        prw_store::store::params![tbl, key, at],
                    )
                })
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
            .run(&self.reg, &mut self.conn, &PictureShelf::new(), now)
        }

        fn told(&self) -> usize {
            self.notices.lock().unwrap().len()
        }

        fn message(&self) -> String {
            self.notices.lock().unwrap()[0].message.clone()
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
    fn a_reminder_after_a_long_wait_reads_in_days() {
        for (hours, words) in [(5, "5 h"), (30, "1 d"), (72, "3 d")] {
            let mut world = World::new(&format!("long-{hours}"));
            world.keep("step", "PRJ-2", "over");
            let lines = world.run(SINCE + hours * HOUR);
            assert_eq!(
                lines,
                [format!("step PRJ-2: reminded in over after {words}")]
            );
            let message = world.notices.lock().unwrap()[0].message.clone();
            assert!(message.ends_with(&format!(" for {words}.")), "{message}");
        }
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
        assert_eq!(
            world.message(),
            "fix-orders-167 waits for you · Waits for approval for 4 h."
        );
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

    #[test]
    fn a_pr_or_an_item_reminds_only_when_the_pr_is_yours() {
        let cases = [
            ("pr", "orders#167", "waits_for_approval"),
            ("pr", "orders#167", "checks_running"),
            ("item", "orders#167/t1", "your_call"),
        ];
        for (tbl, key, state) in cases {
            for (mine, reminders) in [(false, 0), (true, 1)] {
                let mut world = World::new(&format!("whose-{state}-{mine}"));
                world.keep(tbl, key, state);
                world.keep_facts("orders#167", mine);
                world.run(SINCE + 5 * HOUR);
                assert_eq!(world.told(), reminders, "{tbl} in {state}, mine: {mine}");
            }
        }
    }

    #[test]
    fn the_notice_names_who_the_row_waits_for() {
        let cases = [
            (
                "pr",
                "orders#7",
                "waits_for_approval",
                "orders#7 waits for teammates · Waits for approval for 5 h.",
            ),
            (
                "pr",
                "orders#7",
                "checks_running",
                "orders#7 waits for GitHub · Checks running for 5 h.",
            ),
            (
                "pr",
                "orders#7",
                "your_call",
                "orders#7 waits for you · Your call for 5 h.",
            ),
            (
                "pr",
                "orders#7",
                "fixing",
                "orders#7 waits for you · Fixing for 5 h.",
            ),
            (
                "step",
                "PRJ-2",
                "plan_ready",
                "PRJ-2 waits for you · Plan ready for 5 h.",
            ),
            (
                "step",
                "PRJ-2",
                "over",
                "PRJ-2 waits for you · Over for 5 h.",
            ),
        ];
        for (tbl, key, state, message) in cases {
            let mut world = World::new(&format!("names-{tbl}-{state}"));
            world.keep(tbl, key, state);
            world.keep_facts("orders#7", true);
            world.run(SINCE + 5 * HOUR);
            assert_eq!(world.message(), message);
        }
    }

    #[test]
    fn a_pr_whose_facts_cannot_be_read_waits_for_the_next_check() {
        let mut world = World::new("unreadable");
        world.keep("pr", "orders#167", "waits_for_approval");
        keep::Keep::on(&world.conn)
            .put_picture("pr", "orders#167", SINCE, "not facts")
            .unwrap();
        world.run(SINCE + 5 * HOUR);
        assert_eq!(world.told(), 0, "nobody knows whose PR it is");
        world.keep_facts("orders#167", true);
        world.run(SINCE + 5 * HOUR + 60);
        assert_eq!(world.told(), 1);
    }

    #[test]
    fn a_parked_step_reminds_once_four_hours_after_it_was_parked() {
        let mut world = World::new("parked-step");
        world.keep("step", "PRJ-2", "test");
        world.park("step", "PRJ-2", SINCE + HOUR);
        world.run(SINCE + 4 * HOUR + 1800);
        assert_eq!(world.told(), 0, "parked for 3 h 30 min");
        world.run(SINCE + 5 * HOUR + 60);
        assert_eq!(world.told(), 1, "parked for 4 h 1 min");
        assert_eq!(world.message(), "PRJ-2 waits for you · Parked for 4 h.");
        world.run(SINCE + 5 * HOUR + 120);
        assert_eq!(world.told(), 1, "one stay reminds once");
        assert!(
            Remind::said(&world.conn, "step", "PRJ-2", SINCE).starts_with("reminded "),
            "the card says it"
        );
    }

    #[test]
    fn a_step_parked_at_no_known_time_counts_from_its_start() {
        let mut world = World::new("parked-no-time");
        world.keep("step", "PRJ-2", "test");
        world.park("step", "PRJ-2", 0);
        world.reminds_at_four_hours_and_not_before();
    }

    #[test]
    fn a_parked_pr_and_a_parked_step_that_is_over_or_unknown_stay_silent() {
        for (tbl, key, state) in [
            ("pr", "orders#167", "waits_for_approval"),
            ("step", "PRJ-2", "done"),
            ("step", "PRJ-2", ""),
        ] {
            let mut world = World::new(&format!("silent-{tbl}-{state}"));
            world.keep(tbl, key, state);
            world.park(tbl, key, SINCE);
            world.run(SINCE + 5 * HOUR);
            assert_eq!(world.told(), 0, "{tbl} in {state:?}");
        }
    }
}
