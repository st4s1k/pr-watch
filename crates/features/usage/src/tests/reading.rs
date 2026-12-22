use super::*;

fn last() -> Reading {
    Reading {
        week: 30.0,
        week_reset: 1_000_000,
        window: Some(10.0),
        window_reset: Some(100_000),
        kind: None,
        at: 90_000,
        estimated: false,
        waiting: None,
    }
}

#[test]
fn an_estimate_grows_a_period_by_the_units_since_over_the_units_a_percent_costs() {
    let found = last().estimate(95_000, [Some(100.0), Some(100.0)], |since| {
        assert_eq!(since, 90_000);
        500.0
    });
    assert!(found.estimated);
    assert_eq!((found.week, found.window), (35.0, Some(15.0)));
    let capped = last().estimate(95_000, [Some(1.0), None], |_| 1000.0);
    assert_eq!((capped.week, capped.window), (100.0, Some(10.0)));
}

#[test]
fn a_period_that_reset_since_starts_again_from_nothing() {
    let found = last().estimate(100_500, [Some(100.0), Some(100.0)], |since| {
        if since == 100_000 {
            200.0
        } else {
            9_999.0
        }
    });
    assert_eq!((found.window, found.window_reset), (Some(2.0), None));
    assert_eq!(found.week, 100.0);
    let week_over = last().estimate(1_000_500, [Some(100.0), None], |since| {
        assert_eq!(since, 1_000_000);
        300.0
    });
    assert_eq!(week_over.week, 3.0);
    assert_eq!(week_over.week_reset, 1_000_000 + 7 * 86_400);
}

#[test]
fn a_plan_with_no_window_grows_only_its_week() {
    let ultra = Reading {
        window: None,
        window_reset: None,
        kind: Some("ultra".into()),
        ..last()
    };
    let found = ultra.estimate(95_000, [Some(100.0), Some(100.0)], |_| 500.0);
    assert_eq!(
        (found.week, found.window, found.window_reset),
        (35.0, None, None)
    );
}

mod waiting {
    use prw_core::cli::provider::MockProvider;
    use prw_store::store;

    use super::*;

    const START: i64 = 1_796_205_600;

    fn link(times: usize, answer: fn() -> PlanError) -> MockProvider {
        let mut link = MockProvider::new();
        link.expect_plan()
            .times(times)
            .returning(move || Err(answer()));
        link
    }

    fn asked_to_wait() -> PlanError {
        PlanError::Limited {
            until: Some(START + 1200),
        }
    }

    fn world(name: &str, reading_age: Option<i64>) -> (Db, StateDir) {
        let dir = prw_types::fresh_dir(&format!("prw-usage-{name}"));
        let state_dir = StateDir::new(&dir);
        Settings::put(&state_dir, &["usage", "read"], json!(true)).unwrap();
        let mut conn = store::open(&state_dir.db()).unwrap();
        if let Some(age) = reading_age {
            Reading {
                at: START - age,
                ..last()
            }
            .keep(&mut conn)
            .unwrap();
        }
        (conn, state_dir)
    }

    fn reports(conn: &Db) -> Vec<String> {
        prw_errors::Record::list(conn, true)
            .unwrap()
            .into_iter()
            .map(|record| record.message)
            .collect()
    }

    fn at(conn: &mut Db, state_dir: &StateDir, link: &MockProvider, now: i64) -> Current {
        Current::now(
            conn,
            state_dir,
            link,
            now,
            &Passes::of_since(&[], i64::MIN),
            &prw_errors::ErrorLog,
        )
        .unwrap()
    }

    #[test]
    fn no_call_is_made_before_the_time_the_server_asked_for() {
        let link = link(2, asked_to_wait);
        let (mut conn, state_dir) = world("before", Some(14 * 60));
        at(&mut conn, &state_dir, &link, START);
        at(&mut conn, &state_dir, &link, START + 301);
        let Current::Read(found) = at(&mut conn, &state_dir, &link, START + 1201) else {
            panic!("an estimate shows while waiting");
        };
        assert!(found.estimated && found.waiting.is_some());
    }

    #[test]
    fn a_429_with_a_reading_is_a_wait_and_sends_no_report() {
        let link = link(1, asked_to_wait);
        let (mut conn, state_dir) = world("quiet", Some(90 * 60));
        let Current::Read(found) = at(&mut conn, &state_dir, &link, START) else {
            panic!("an estimate shows while waiting");
        };
        assert_eq!(
            found.waiting,
            Some(Wait {
                until: START + 1200,
                asked: true
            })
        );
        assert_eq!(reports(&conn).len(), 0);
    }

    #[test]
    fn a_429_older_than_two_hours_with_no_reading_sends_one_report_and_fails() {
        let link = link(1, || PlanError::Limited { until: None });
        let (mut conn, state_dir) = world("loud", None);
        FAILED
            .put(&mut conn, &json!({"since": START - 7300, "at": START - 600, "why": "HTTP 429", "until": START - 300}))
            .unwrap();
        let found = at(&mut conn, &state_dir, &link, START);
        assert!(matches!(found, Current::Failed { .. }), "{found:?}");
        assert_eq!(reports(&conn).len(), 1);
        assert!(reports(&conn)[0].contains("HTTP 429, waiting since"));
    }

    #[test]
    fn a_different_failure_keeps_its_hour() {
        let link = link(1, || PlanError::Http(401));
        let (mut conn, state_dir) = world("other", Some(ESTIMATED_FOR + 60));
        let found = at(&mut conn, &state_dir, &link, START);
        assert!(matches!(found, Current::Failed { .. }), "{found:?}");
        assert_eq!(reports(&conn).len(), 1);
    }

    #[test]
    fn a_reset_date_that_is_no_date_is_a_changed_answer_in_errors() {
        let mut link = MockProvider::new();
        link.expect_plan().returning(|| {
            Ok(Plan {
                week: 37.0,
                week_reset: "soon".into(),
                window: None,
                window_reset: None,
                kind: None,
            })
        });
        let (mut conn, state_dir) = world("changed", None);

        let found = at(&mut conn, &state_dir, &link, START);

        assert_eq!(
            found,
            Current::Failed {
                since: START,
                why: "the answer changed".into()
            }
        );
        assert_eq!(
            reports(&conn),
            ["Can't read your Claude plan's usage: the answer changed"]
        );
    }
}

#[test]
fn the_waiting_line_names_the_reading_s_age_and_who_set_the_wait() {
    let wait = |asked| Wait {
        until: 100_000,
        asked,
    };
    let told = UsageWords::waiting(wait(true), &last(), 90_000 + 14 * 60);
    assert!(told.starts_with("Waiting for the usage read. Anthropic asked to wait until "));
    assert!(
        told.ends_with("Estimated from the last reading, 14 min old."),
        "{told}"
    );
    let none = UsageWords::waiting(wait(false), &last(), 90_000);
    assert!(none.contains("5 minutes after the last"), "{none}");
}

#[test]
fn an_old_reading_reads_in_hours_days_and_weeks() {
    let wait = Wait {
        until: 100_000,
        asked: true,
    };
    for (secs, words) in [
        (29 * 60, "29 min"),
        (90 * 60, "2 h"),
        (3 * 86_400, "3 d"),
        (9 * 86_400, "1 w"),
    ] {
        let told = UsageWords::waiting(wait, &last(), last().at + secs);
        assert!(
            told.ends_with(&format!("from the last reading, {words} old.")),
            "{told}"
        );
    }
}
