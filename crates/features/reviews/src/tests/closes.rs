use super::*;

#[test]
fn a_closed_review_window_names_what_replaced_it() {
    assert_eq!(
        Close::why_closed(Kind::Review, Some("failing-check pass")),
        "replaced by the failing-check pass"
    );
    assert_eq!(
        Close::why_closed(Kind::Review, Some("conflict pass")),
        "replaced by the conflict pass"
    );
    assert_eq!(
        Close::why_closed(Kind::Review, None),
        "replaced by a newer review"
    );
    assert_eq!(
        Close::why_closed(Kind::Fix, None),
        "its job ended, the review starts"
    );
}

mod parts {
    use super::*;
    use crate::sessionworld::{World, KEY, NOW};
    use prw_pr::picture::Picture;

    const ID: &str = "orders-301-review";

    fn attached(world: &mut World, attached: bool) {
        world
            .sessions
            .expect_info()
            .returning(move |_| Ok(serde_json::json!({ "attached": attached })));
    }

    #[test]
    fn a_review_window_open_in_a_terminal_holds_its_pr_and_a_closed_one_does_not() {
        for (open, held) in [(true, Some("open_in_terminal")), (false, None)] {
            let mut w = World::new("terminal");
            let session = w.live(ID, Kind::Review, "idle", NOW - 300);
            attached(&mut w, open);
            let state_dir = w.state_dir();
            let close = Close::of(&state_dir, &w.sessions, &w.programs);
            assert_eq!(close.blocked(&session, NOW - 60), held, "attached {open}");
        }
    }

    #[test]
    fn a_working_review_session_is_at_work_unless_its_pr_is_in_the_paused_list_given() {
        for (paused, at_work) in [(vec![], true), (vec![KEY.to_string()], false)] {
            let mut w = World::new("at-work");
            w.picture(&Picture {
                key: KEY.into(),
                ..Picture::default()
            });
            w.live(ID, Kind::Review, "working", NOW - 30);
            attached(&mut w, false);
            let found = w.ctx(|state_dir, sessions, programs, ctx| {
                Close::of(state_dir, sessions, programs)
                    .at_work(ctx, KEY, &paused)
                    .unwrap()
            });
            assert_eq!(found, at_work, "{paused:?}");
        }
    }

    #[test]
    fn an_older_idle_review_is_closed_once_and_the_log_says_it_was_replaced() {
        let mut w = World::new("replace");
        w.live(ID, Kind::Review, "idle", NOW - 300);
        w.gone_on_end();
        w.ends(ID, 1);
        let (closed, said) = prw_core::log::captured(|| {
            w.ctx(|state_dir, sessions, programs, ctx| {
                Close::of(state_dir, sessions, programs)
                    .replace(ctx, KEY, ID)
                    .unwrap()
            })
        });
        assert!(closed);
        assert_eq!(
            Record::get(&w.conn, &ID.parse().unwrap())
                .unwrap()
                .unwrap()
                .state,
            "ended"
        );
        assert!(
            said.contains(&format!("{KEY}: {ID} closed: replaced by a newer review")),
            "{said:?}"
        );
    }

    #[test]
    fn a_working_session_is_not_replaced() {
        let mut w = World::new("working");
        w.live(ID, Kind::Review, "working", NOW - 30);
        w.ends(ID, 0);
        let closed = w.ctx(|state_dir, sessions, programs, ctx| {
            Close::of(state_dir, sessions, programs)
                .replace(ctx, KEY, ID)
                .unwrap()
        });
        assert!(!closed);
        assert_eq!(
            Record::get(&w.conn, &ID.parse().unwrap())
                .unwrap()
                .unwrap()
                .state,
            "working"
        );
    }

    #[test]
    fn an_ended_pass_of_your_own_pr_with_nothing_to_answer_closes_its_window_once() {
        let mut w = World::new("check");
        w.live(ID, Kind::Review, "idle", NOW - 900);
        w.picture(&Picture {
            key: KEY.into(),
            mine: true,
            ..Picture::default()
        });
        w.ctx(|_, _, _, ctx| Close::pass_ended(ctx, KEY).unwrap());
        w.detached_until_ended(ID);
        let said = prw_core::log::captured(|| {
            w.ctx(|state_dir, sessions, programs, ctx| {
                let close = Close::of(state_dir, sessions, programs);
                close.check(ctx, KEY).unwrap();
                close.check(ctx, KEY).unwrap();
            });
        })
        .1;
        assert_eq!(
            Record::get(&w.conn, &ID.parse().unwrap())
                .unwrap()
                .unwrap()
                .state,
            "ended"
        );
        assert_eq!(
            said.iter()
                .filter(|line| line.contains("closed: nothing to answer"))
                .count(),
            1,
            "{said:?}"
        );
    }

    #[test]
    fn a_window_open_in_a_terminal_is_not_closed_when_its_pass_ends() {
        let mut w = World::new("held");
        w.live(ID, Kind::Review, "idle", NOW - 900);
        w.picture(&Picture {
            key: KEY.into(),
            mine: true,
            ..Picture::default()
        });
        w.ctx(|_, _, _, ctx| Close::pass_ended(ctx, KEY).unwrap());
        attached(&mut w, true);
        w.ends(ID, 0);
        w.ctx(|state_dir, sessions, programs, ctx| {
            Close::of(state_dir, sessions, programs)
                .check(ctx, KEY)
                .unwrap();
        });
        assert_eq!(
            Record::get(&w.conn, &ID.parse().unwrap())
                .unwrap()
                .unwrap()
                .state,
            "idle"
        );
    }

    #[test]
    fn a_working_fix_session_takes_a_worker_and_an_idle_one_takes_none() {
        for (state, workers) in [("working", vec![KEY.to_string()]), ("idle", vec![])] {
            let mut w = World::new("worker");
            w.picture(&Picture {
                key: KEY.into(),
                ..Picture::default()
            });
            w.live("orders-301-fix", Kind::Fix, state, NOW - 30);
            attached(&mut w, false);
            let (found, free, at_once) = w.ctx(|state_dir, sessions, programs, ctx| {
                let close = Close::of(state_dir, sessions, programs);
                (
                    close.workers(ctx).unwrap(),
                    close.free(ctx, "prs").unwrap(),
                    crate::reviewrules::Rules::at_once(state_dir, "prs"),
                )
            });
            assert_eq!(found, workers, "{state}");
            assert_eq!(free, at_once - workers.len(), "{state}");
        }
    }

    #[test]
    fn a_slow_host_is_counted_as_attached_and_a_gone_host_is_not() {
        let mut slow = World::new("slow-attached");
        let slow_session = slow.live(ID, Kind::Review, "idle", NOW - 300);
        slow.sessions.expect_info().returning(|id| {
            Err(prw_core::session::ClientError::Session {
                id: id.to_string(),
                why: std::io::Error::new(std::io::ErrorKind::TimedOut, "no answer in 10s"),
            })
        });
        let slow_dir = slow.state_dir();
        assert_eq!(
            Close::of(&slow_dir, &slow.sessions, &slow.programs).blocked(&slow_session, NOW - 60),
            Some("open_in_terminal")
        );

        let mut gone = World::new("gone-attached");
        let gone_session = gone.live(ID, Kind::Review, "idle", NOW - 300);
        gone.sessions
            .expect_info()
            .returning(|id| Err(prw_core::session::ClientError::NotRunning(id.to_string())));
        let gone_dir = gone.state_dir();
        assert_eq!(
            Close::of(&gone_dir, &gone.sessions, &gone.programs).blocked(&gone_session, NOW - 60),
            None
        );
    }

    const BAD_ID: &str = "orders-302-review";

    fn with_an_unreadable_row(name: &str, state: &str) -> World {
        let mut w = World::new(name);
        w.live(ID, Kind::Review, state, NOW - 900);
        w.conn
            .write(|tx| {
                tx.exec(
                    "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state)
                     VALUES (?1, 'unread', '', 'orders#302', '', ?1, '', 1, 'working')",
                    [BAD_ID],
                )
            })
            .unwrap();
        w
    }

    #[test]
    fn a_session_row_that_cannot_be_read_does_not_stop_the_closing_of_the_others() {
        let mut w = with_an_unreadable_row("unread-close", "idle");
        w.picture(&Picture {
            key: KEY.into(),
            mine: true,
            ..Picture::default()
        });
        w.ctx(|_, _, _, ctx| Close::pass_ended(ctx, KEY).unwrap());
        w.detached_until_ended(ID);
        let (done, said) = prw_core::log::captured(|| {
            w.ctx(|state_dir, sessions, programs, ctx| {
                Close::of(state_dir, sessions, programs).run(ctx)
            })
        });
        done.unwrap();
        assert_eq!(
            Record::get(&w.conn, &ID.parse().unwrap())
                .unwrap()
                .unwrap()
                .state,
            "ended"
        );
        let named: Vec<&String> = said.iter().filter(|line| line.contains(BAD_ID)).collect();
        assert_eq!(named.len(), 1, "{said:?}");
        assert!(named[0].starts_with("orders#302: "), "{said:?}");
        assert!(
            named[0].contains("unread is no kind of session"),
            "{said:?}"
        );
    }

    #[test]
    fn a_pr_whose_window_check_fails_does_not_stop_the_check_of_the_next_pr() {
        let mut w = World::new("check-fails");
        w.live(ID, Kind::Review, "idle", NOW - 900);
        w.picture(&Picture {
            key: KEY.into(),
            mine: true,
            ..Picture::default()
        });
        w.conn
            .write(|tx| {
                tx.exec(
                    "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state)
                     VALUES (?1, 'unread', '', 'orders#302', '', ?1, '', 1, 'idle')",
                    [BAD_ID],
                )?;
                tx.exec(
                    "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state)
                     VALUES ('orders-302-other', 'review', '', 'orders#302', '', '', '', 2, 'idle')",
                    [],
                )
            })
            .unwrap();
        w.ctx(|_, _, _, ctx| {
            Close::pass_ended(ctx, KEY).unwrap();
            Close::pass_ended(ctx, "orders#302").unwrap();
        });
        w.detached_until_ended(ID);
        let (done, said) = prw_core::log::captured(|| {
            w.ctx(|state_dir, sessions, programs, ctx| {
                Close::of(state_dir, sessions, programs).run(ctx)
            })
        });
        done.unwrap();
        assert_eq!(
            Record::get(&w.conn, &ID.parse().unwrap())
                .unwrap()
                .unwrap()
                .state,
            "ended"
        );
        assert!(
            said.iter().any(
                |line| line.starts_with("orders#302: its review window could not be checked: ")
            ),
            "{said:?}"
        );
    }

    #[test]
    fn a_session_row_that_cannot_be_read_takes_a_worker_for_its_pr_and_none_without_one() {
        for (pr, since, workers) in [
            ("orders#302", 1, vec![KEY, "orders#302"]),
            (KEY, 1, vec![KEY]),
            (KEY, NOW, vec![KEY]),
            ("", 1, vec![KEY]),
        ] {
            let mut w = with_an_unreadable_row("unread-workers", "working");
            w.conn
                .write(|tx| {
                    tx.exec(
                        "UPDATE sessions SET pr = ?1, since = ?2 WHERE id = ?3",
                        prw_store::store::params![pr, since, BAD_ID],
                    )
                })
                .unwrap();
            attached(&mut w, false);
            let ((direct, in_lane), said) = prw_core::log::captured(|| {
                w.ctx(|state_dir, sessions, programs, ctx| {
                    let close = Close::of(state_dir, sessions, programs);
                    let direct = close.workers(ctx);
                    (
                        direct,
                        close
                            .workers_in_lane(&DirectCtx::on(ctx))
                            .map(|all| all.prs),
                    )
                })
            });
            assert_eq!(direct.unwrap(), workers, "{pr}");
            assert_eq!(in_lane.unwrap(), workers, "{pr}");
            assert_eq!(said, Vec::<String>::new(), "{pr}");
        }
    }

    #[test]
    fn a_sessions_table_that_cannot_be_read_still_fails_the_closing() {
        let mut w = World::new("table-gone");
        w.live(ID, Kind::Review, "idle", NOW - 900);
        let db = w.state_dir().db();
        prw_store::testhelp::TestDb::rename_table(&db, "sessions", "sessions_gone").unwrap();
        w.ctx(|state_dir, sessions, programs, ctx| {
            let close = Close::of(state_dir, sessions, programs);
            assert!(close.run(ctx).is_err());
            assert!(close.workers(ctx).is_err());
        });
        prw_store::testhelp::TestDb::rename_table(&db, "sessions_gone", "sessions").unwrap();
    }
}
