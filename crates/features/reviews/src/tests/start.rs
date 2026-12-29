use super::*;
use crate::textpass::TextPass;
use prw_types::statedir::StateDir;

#[test]
fn a_review_is_told_its_folder_is_no_checkout_and_which_repo_to_name() {
    let words = Start::first_words(
        &PrKey::new("api".parse().unwrap(), prw_types::PrNumber::new(7)),
        "ghe.acme.test/acme/api",
        "abcdef0123",
        false,
        &[],
        None,
    );
    assert!(words.contains("not a git repo"));
    assert!(words.contains("pr-watch read pr api 7"));
    assert!(words.contains("pr-watch read pr api 7 file <path>"));
    assert!(!words.contains("{repo}"));
}

fn every_scope() -> [(ReadScope, Pass); 5] {
    let reviewed = || "abe13d0".to_string();
    [
        (ReadScope::Whole { reviewed: None }, Pass::MineFirst),
        (
            ReadScope::SincePush {
                reviewed: reviewed(),
            },
            Pass::MineRecheck,
        ),
        (
            ReadScope::SameHead {
                reviewed: reviewed(),
                why: crate::ticketmark::Why::Edited,
            },
            Pass::MineRecheck,
        ),
        (ReadScope::TextOnly, Pass::Description),
        (ReadScope::ReferencesOnly, Pass::MineFirst),
    ]
}

#[test]
fn a_pass_is_chosen_from_what_was_seen() {
    let others = |ended, by_hand| Seen::Others { ended, by_hand };
    let mine = every_scope().map(|(scope, pass)| (Seen::Mine(scope), pass));
    let cases = [
        (others(false, false), Pass::Full),
        (others(true, false), Pass::Recheck),
        (others(true, true), Pass::Full),
        (Seen::Short, Pass::Full),
    ];
    for (number, (seen, pass)) in cases.into_iter().chain(mine).enumerate() {
        assert_eq!(seen.pass(), pass, "case {number}");
    }
}

#[test]
fn every_pass_of_the_users_own_pr_loads_the_private_review_step() {
    let others = |ended, by_hand| Seen::Others { ended, by_hand };
    let step = |seen: Seen| {
        Job {
            kind: Kind::Review,
            pass: seen.pass(),
            ..Job::default()
        }
        .step()
        .map_or(String::new(), |step| format!("{step:?}"))
    };
    let mine = every_scope().map(|(scope, _)| (Seen::Mine(scope), "Review"));
    let cases = [
        (others(false, false), "Others"),
        (others(true, false), "Others"),
        (others(false, true), "Others"),
        (others(true, true), "Others"),
        (Seen::Short, "Others"),
    ];
    for (number, (seen, step_name)) in cases.into_iter().chain(mine).enumerate() {
        assert_eq!(step(seen), step_name, "case {number}");
    }
}

#[test]
fn a_stop_after_a_finished_pass_still_rechecks() {
    use crate::sessionworld::{World, KEY};
    let mut w = World::new("stop-then-recheck");
    w.watched();
    w.ctx(|_, _, _, ctx| {
        prw_pr::engine::PassEnded::keep(ctx.conn, KEY, "aaaa001", ctx.now).unwrap();
        ReviewPass::of(KEY).stopped_on(ctx).unwrap();
        let picture = ctx.picture(KEY).unwrap();
        let seen = Start::seen(ctx, KEY, &picture, ByHand::No, false).unwrap();
        assert_eq!(seen.pass(), Pass::Recheck);
    });
}

#[test]
fn a_text_read_before_the_pr_has_a_head_reads_back() {
    let dir = std::env::temp_dir().join(format!("prw-rv-text-no-head-{}", std::process::id()));
    let mut conn = prw_store::store::open(&dir.join("pr-watch.db")).unwrap();
    let (state_dir, mut reg) = (
        StateDir::new(&dir),
        prw_store::registry::Registry::default(),
    );
    prw_pr::register(&mut reg);
    let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, 0);
    TextPass::begin(&mut ctx, "orders#7", &ReadScope::Whole { reviewed: None }).unwrap();
    TextPass::finish(&mut ctx, "orders#7").unwrap();
    prw_store::keep::Keep::on(&conn)
        .note_put(crate::textpass::CHANGED, "orders#7", "edited")
        .unwrap();
    let marks = Marks::of(&conn, "orders#7").unwrap();
    assert_eq!(
        ReadScope::of(&Picture::default(), &marks, ByHand::No),
        ReadScope::TextOnly
    );
    drop(conn);
    std::fs::remove_dir_all(dir).unwrap();
}

mod parts {
    use super::*;
    use crate::parts::ReviewParts;
    use crate::queue::Waiting;
    use crate::sessionworld::{Mocks, World, KEY, NOW};
    use mockall::predicate::eq;
    use prw_core::PlanError;
    use prw_pr::picture::Picture;
    use prw_store::prjob::MockJobSpawning;
    use prw_store::store::SCHEMA;
    use prw_store::testhelp::TestDb;
    use std::sync::Arc;

    const ID: &str = "orders-301-review";

    fn quiet_entry() -> Entry {
        Entry {
            at: NOW - 100,
            event_at: NOW - 10,
            waiting: Waiting {
                pushes: true,
                ..Waiting::default()
            },
            ..Entry::default()
        }
    }

    #[test]
    fn a_queue_step_writes_one_span() {
        let mut w = World::new("step-span");
        let mocks = Mocks::default();
        w.ctx(|state_dir, sessions, programs, ctx| {
            let (stepped, lines) = prw_core::spans::Spans::caught(state_dir, || {
                mocks
                    .reviews(state_dir, sessions, programs)
                    .start()
                    .next(ctx)
            });
            stepped.unwrap();
            assert_eq!(lines.len(), 1);
            assert_eq!(lines[0]["span"], "queue.step");
            assert_eq!(lines[0]["ok"], true);
        });
    }

    #[test]
    fn a_paused_pass_goes_on_once_when_a_worker_is_free() {
        let mut w = World::new("goes-on");
        w.running(ID);
        w.live(ID, Kind::Review, "working", NOW - 60);
        w.ctx(|_, _, _, ctx| {
            let pass = ReviewPass::of(KEY);
            pass.advance(ctx, PassEvent::Pause, Who::You).unwrap();
            pass.resume_next(ctx, Some(&crate::goeson::GoesOn::First))
                .unwrap();
        });
        let sid: prw_types::SessionId = ID.parse().unwrap();
        w.sessions
            .expect_send()
            .with(eq(sid), eq("continue"))
            .times(1)
            .returning(|_, _| Ok(()));
        let mocks = Mocks::default();
        w.ctx(|state_dir, sessions, programs, ctx| {
            mocks
                .reviews(state_dir, sessions, programs)
                .start()
                .next(ctx)
                .unwrap();
            assert_eq!(
                ReviewPass::of(KEY).state(ctx).unwrap().as_deref(),
                Some("running")
            );
        });
        assert_eq!(Hold::kept(&w.conn, KEY).unwrap(), Vec::<Hold>::new());
    }

    fn paused_for(w: &mut World, net_held: bool) {
        w.running(ID);
        w.live(ID, Kind::Review, "working", NOW - 60);
        w.ctx(|_, _, _, ctx| {
            let pass = ReviewPass::of(KEY);
            pass.advance(ctx, PassEvent::Pause, Who::App).unwrap();
            pass.resume_next(ctx, Some(&crate::goeson::GoesOn::First))
                .unwrap();
            if net_held {
                let hold = Hold {
                    reason: Reason::Network,
                    since: NOW - 30,
                    until: None,
                    limit: None,
                };
                Hold::put(ctx.conn, KEY, vec![hold]).unwrap();
            }
        });
    }

    fn goes_on_times(w: &mut World, times: usize) {
        let sid: prw_types::SessionId = ID.parse().unwrap();
        w.sessions
            .expect_send()
            .with(eq(sid), eq("continue"))
            .times(times)
            .returning(|_, _| Ok(()));
    }

    fn next_with(w: &mut World, unread: &[&str]) -> Option<String> {
        let mocks = Mocks::default();
        let unread: Vec<String> = unread.iter().map(ToString::to_string).collect();
        w.ctx(|state_dir, sessions, programs, ctx| {
            mocks
                .reviews(state_dir, sessions, programs)
                .start()
                .with_unread(unread)
                .next(ctx)
                .unwrap();
            ReviewPass::of(KEY).state(ctx).unwrap()
        })
    }

    #[test]
    fn a_pass_paused_by_a_lost_network_waits_while_its_repo_is_unread() {
        let mut w = World::new("net-waits");
        paused_for(&mut w, true);
        goes_on_times(&mut w, 0);
        for _ in 0..2 {
            assert_eq!(next_with(&mut w, &["orders"]).as_deref(), Some("paused"));
        }
        assert_eq!(Hold::kept(&w.conn, KEY).unwrap().len(), 1);
    }

    #[test]
    fn a_pass_paused_by_a_lost_network_goes_on_when_another_repo_is_the_unread_one() {
        let mut w = World::new("net-other-repo");
        paused_for(&mut w, true);
        goes_on_times(&mut w, 1);
        assert_eq!(next_with(&mut w, &["billing"]).as_deref(), Some("running"));
        assert_eq!(Hold::kept(&w.conn, KEY).unwrap(), Vec::<Hold>::new());
    }

    #[test]
    fn a_pass_paused_for_another_reason_goes_on_while_its_repo_is_unread() {
        let mut w = World::new("net-plain-pause");
        paused_for(&mut w, false);
        goes_on_times(&mut w, 1);
        assert_eq!(next_with(&mut w, &["orders"]).as_deref(), Some("running"));
    }

    #[test]
    fn a_pass_paused_by_a_lost_network_goes_on_once_when_its_repo_is_read_again() {
        let mut w = World::new("net-back");
        paused_for(&mut w, true);
        goes_on_times(&mut w, 1);
        assert_eq!(next_with(&mut w, &["orders"]).as_deref(), Some("paused"));
        assert_eq!(next_with(&mut w, &[]).as_deref(), Some("running"));
        assert_eq!(next_with(&mut w, &[]).as_deref(), Some("running"));
        assert_eq!(Hold::kept(&w.conn, KEY).unwrap(), Vec::<Hold>::new());
    }

    #[test]
    fn a_pass_tells_its_live_session_once_and_a_pass_with_no_session_tells_nothing() {
        let mut w = World::new("tell");
        w.running(ID);
        w.live(ID, Kind::Review, "working", NOW - 60);
        let sid: prw_types::SessionId = ID.parse().unwrap();
        w.sessions
            .expect_send()
            .with(eq(sid), eq("continue"))
            .times(1)
            .returning(|_, _| Ok(()));
        let mocks = Mocks::default();
        w.ctx(|state_dir, sessions, programs, ctx| {
            let start = mocks.reviews(state_dir, sessions, programs).start();
            start.go_on(ctx, KEY);
            start.go_on(ctx, "orders#999");
        });
    }

    #[test]
    fn a_go_on_to_a_session_whose_record_cannot_be_read_is_kept_and_told_once_after() {
        let mut w = World::new("tell-unread");
        w.running(ID);
        w.live(ID, Kind::Review, "working", NOW - 60);
        let sid: prw_types::SessionId = ID.parse().unwrap();
        w.sessions
            .expect_send()
            .with(eq(sid), eq("continue"))
            .times(1)
            .returning(|_, _| Ok(()));
        let mocks = Mocks::default();
        w.ctx(|state_dir, sessions, programs, ctx| {
            let start = mocks.reviews(state_dir, sessions, programs).start();
            TestDb::set_schema(&state_dir.db(), SCHEMA + 1).unwrap();
            start.go_on(ctx, KEY);
            start.send_held(ctx);
            TestDb::set_schema(&state_dir.db(), SCHEMA).unwrap();
            start.send_held(ctx);
            start.send_held(ctx);
        });
    }

    fn told_continue_once(w: &mut World) {
        let sid: prw_types::SessionId = ID.parse().unwrap();
        w.sessions
            .expect_send()
            .with(eq(sid), eq("continue"))
            .times(1)
            .returning(|_, _| Ok(()));
    }

    #[test]
    fn a_kept_go_on_stays_while_the_sessions_cannot_be_read_and_is_told_once_after() {
        let mut w = World::new("held-unread-host");
        w.running(ID);
        w.live(ID, Kind::Review, "waits_for_approval", NOW - 60);
        told_continue_once(&mut w);
        let mocks = Mocks::default();
        w.ctx(|state_dir, sessions, programs, ctx| {
            let start = mocks.reviews(state_dir, sessions, programs).start();
            start.go_on(ctx, KEY);
            in_state(ctx, "idle");
            TestDb::rename_table(&state_dir.db(), "sessions", "sessions_gone").unwrap();
            let ((), lines) = prw_core::log::captured(|| start.send_held(ctx));
            TestDb::rename_table(&state_dir.db(), "sessions_gone", "sessions").unwrap();
            start.send_held(ctx);
            start.send_held(ctx);
            assert!(
                lines.len() == 1 && lines[0].contains(KEY) && lines[0].contains("continue"),
                "{lines:?}"
            );
        });
    }

    #[test]
    fn a_go_on_whose_session_cannot_be_looked_up_is_kept_and_told_once_after() {
        let mut w = World::new("resume-unread-host");
        paused_for(&mut w, false);
        told_continue_once(&mut w);
        let mocks = Mocks::default();
        w.ctx(|state_dir, sessions, programs, ctx| {
            let start = mocks.reviews(state_dir, sessions, programs).start();
            TestDb::rename_table(&state_dir.db(), "sessions", "sessions_gone").unwrap();
            start.resume(ctx, KEY).unwrap();
            TestDb::rename_table(&state_dir.db(), "sessions_gone", "sessions").unwrap();
            start.send_held(ctx);
            start.send_held(ctx);
        });
    }

    #[test]
    fn a_kept_go_on_stays_while_its_pass_cannot_be_read_and_is_told_once_after() {
        let mut w = World::new("held-unread-pass");
        w.running(ID);
        w.live(ID, Kind::Review, "waits_for_approval", NOW - 60);
        told_continue_once(&mut w);
        let mocks = Mocks::default();
        w.ctx(|state_dir, sessions, programs, ctx| {
            let start = mocks.reviews(state_dir, sessions, programs).start();
            start.go_on(ctx, KEY);
            in_state(ctx, "idle");
            TestDb::rename_table(&state_dir.db(), "states", "states_gone").unwrap();
            start.send_held(ctx);
            TestDb::rename_table(&state_dir.db(), "states_gone", "states").unwrap();
            start.send_held(ctx);
            start.send_held(ctx);
        });
    }

    #[test]
    fn a_kept_go_on_of_a_session_that_is_gone_or_a_pass_that_does_not_run_is_dropped() {
        for (name, gone) in [("held-gone", true), ("held-paused", false)] {
            let mut w = World::new(name);
            w.running(ID);
            w.live(ID, Kind::Review, "waits_for_approval", NOW - 60);
            w.sessions.expect_send().times(0);
            let mocks = Mocks::default();
            w.ctx(|state_dir, sessions, programs, ctx| {
                let start = mocks.reviews(state_dir, sessions, programs).start();
                start.go_on(ctx, KEY);
                let held = |ctx: &Ctx| {
                    keep::Keep::on(ctx.conn)
                        .note_get(CONTINUE_HELD, KEY)
                        .unwrap()
                };
                assert!(held(ctx).is_some());
                if gone {
                    ctx.conn
                        .write(|tx| tx.exec("DELETE FROM sessions", []))
                        .unwrap();
                } else {
                    ReviewPass::of(KEY)
                        .advance(ctx, PassEvent::Pause, Who::You)
                        .unwrap();
                }
                start.send_held(ctx);
                assert_eq!(held(ctx), None);
            });
        }
    }

    #[test]
    fn a_paused_pass_whose_session_cannot_be_looked_up_gets_no_escape_and_the_log_says_why() {
        let mut w = World::new("escape-unread-host");
        w.running(ID);
        w.live(ID, Kind::Review, "working", NOW - 60);
        w.sessions.expect_press().times(0);
        let mocks = Mocks::default();
        w.ctx(|state_dir, sessions, programs, ctx| {
            let start = mocks.reviews(state_dir, sessions, programs).start();
            TestDb::rename_table(&state_dir.db(), "sessions", "sessions_gone").unwrap();
            let ((), lines) = prw_core::log::captured(|| start.escape_in(&DirectCtx::on(ctx), KEY));
            assert!(
                lines.len() == 1
                    && lines[0].contains(KEY)
                    && lines[0].contains("Escape")
                    && lines[0].contains("no such table"),
                "{lines:?}"
            );
        });
    }

    fn in_state(ctx: &mut Ctx, state: &str) {
        ctx.conn
            .write(|tx| tx.exec("UPDATE sessions SET state = ?1", [state]))
            .unwrap();
    }

    #[test]
    fn a_pass_inside_its_quiet_time_is_held_and_the_plan_is_not_read() {
        let mut w = World::new("quiet");
        let mocks = Mocks::default();
        let holds = w.ctx(|state_dir, sessions, programs, ctx| {
            let rules = Rules::read(state_dir);
            mocks
                .reviews(state_dir, sessions, programs)
                .start()
                .holds_for(ctx, &rules, &quiet_entry())
                .unwrap()
        });
        let reasons: Vec<_> = holds.iter().map(|hold| hold.reason).collect();
        assert_eq!(reasons, [Reason::Quiet]);
    }

    #[test]
    fn a_plan_that_cannot_be_read_holds_no_pass() {
        let mut w = World::new("noplan");
        std::env::set_var("CLAUDE_CONFIG_DIR", w.dir.join("claude"));
        prw_core::config::Settings::put(
            &w.state_dir(),
            &["usage", "read"],
            serde_json::json!(true),
        )
        .unwrap();
        let mut mocks = Mocks::default();
        mocks
            .claude
            .expect_plan()
            .returning(|| Err(PlanError::NoNetwork));
        let holds = w.ctx(|state_dir, sessions, programs, ctx| {
            let rules = Rules::read(state_dir);
            mocks
                .reviews(state_dir, sessions, programs)
                .start()
                .holds_for(ctx, &rules, &Entry::default())
                .unwrap()
        });
        assert!(
            holds.iter().all(|hold| hold.reason != Reason::Usage),
            "{:?}",
            holds.iter().map(|hold| hold.reason).collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_pass_not_reviewed_by_itself_is_dropped_and_starts_no_session() {
        let mut w = World::new("drop");
        w.queued();
        prw_core::config::Settings::put(
            &w.state_dir(),
            &["auto_review", "on"],
            serde_json::json!(false),
        )
        .unwrap();
        w.picture(&Picture {
            key: KEY.into(),
            head: "abc1230".parse().ok(),
            ..Picture::default()
        });
        Entry {
            at: NOW - 100,
            ..Entry::default()
        }
        .put(&mut w.conn, KEY)
        .unwrap();
        let mocks = Mocks::default();
        let began = w.ctx(|state_dir, sessions, programs, ctx| {
            let began = mocks
                .reviews(state_dir, sessions, programs)
                .start()
                .begin(ctx, KEY)
                .unwrap();
            assert_ne!(
                ReviewPass::of(KEY).state(ctx).unwrap().as_deref(),
                Some("queued")
            );
            began
        });
        assert_eq!(began, None);
        assert!(Entry::get(&w.conn, KEY).unwrap().is_none());
    }

    fn switched(w: &World, on: bool) {
        prw_store::keep::Keep::on(&w.conn)
            .put_switch(KEY, prw_settings::prauto::PrAuto::SWITCH, on)
            .unwrap();
    }

    fn pushed(w: &mut World) -> Option<String> {
        w.ctx(|state_dir, _, _, ctx| {
            crate::act::Act::queue_if_needed(ctx, &Rules::read(state_dir), KEY).unwrap();
            ReviewPass::of(KEY).state(ctx).unwrap()
        })
    }

    #[test]
    fn a_pass_on_a_pr_switched_off_starts_nothing_and_one_switched_on_starts() {
        let mut w = World::new("pr-switch");
        w.watched();
        w.opened();
        switched(&w, false);
        assert_ne!(pushed(&mut w).as_deref(), Some("queued"));
        switched(&w, true);
        assert_eq!(pushed(&mut w).as_deref(), Some("queued"));
    }

    fn text_marked(w: &World) {
        prw_store::keep::Keep::on(&w.conn)
            .note_put(crate::textpass::CHANGED, KEY, "title or description edited")
            .unwrap();
    }

    #[test]
    fn a_mark_that_stays_during_a_running_pass_does_not_queue_it_a_second_time() {
        let mut w = World::new("mark-running");
        w.watched();
        w.running("s1");
        text_marked(&w);
        assert_eq!(pushed(&mut w).as_deref(), Some("running"));
    }

    #[test]
    fn a_mark_does_not_queue_a_pass_you_stopped_at_that_head() {
        let mut w = World::new("mark-stopped");
        w.watched();
        w.opened();
        text_marked(&w);
        crate::stops::Stops::hold(&w.conn, KEY, "abc1230").unwrap();
        assert_ne!(pushed(&mut w).as_deref(), Some("queued"));
        crate::stops::Stops::clear(&w.conn, KEY).unwrap();
        assert_eq!(pushed(&mut w).as_deref(), Some("queued"));
    }

    #[test]
    fn a_switch_turned_off_after_queuing_drops_the_pass_at_the_start() {
        let mut w = World::new("pr-switch-late");
        w.watched();
        w.queued();
        Entry {
            at: NOW - 100,
            ..Entry::default()
        }
        .put(&mut w.conn, KEY)
        .unwrap();
        switched(&w, false);
        let mocks = Mocks::default();
        let began = w.ctx(|state_dir, sessions, programs, ctx| {
            mocks
                .reviews(state_dir, sessions, programs)
                .start()
                .begin(ctx, KEY)
                .unwrap()
        });
        assert_eq!(began, None);
        assert!(Entry::get(&w.conn, KEY).unwrap().is_none());
    }

    #[test]
    fn a_queue_step_starts_its_due_pass_after_its_own_span_is_written() {
        let mut w = World::new("step-then-start");
        w.watched();
        w.queued();
        Entry {
            at: NOW - 100,
            ..Entry::default()
        }
        .put(&mut w.conn, KEY)
        .unwrap();
        switched(&w, false);
        let mocks = Mocks::default();
        let (lines, left) = w.ctx(|state_dir, sessions, programs, ctx| {
            let (stepped, lines) = prw_core::spans::Spans::caught(state_dir, || {
                mocks
                    .reviews(state_dir, sessions, programs)
                    .start()
                    .next(ctx)
            });
            stepped.unwrap();
            (lines, Entry::get(ctx.conn, KEY).unwrap())
        });
        assert!(left.is_none());
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0]["span"], "queue.step");
    }

    fn lined_up(name: &str, jobs: MockJobSpawning) -> World {
        let mut w = World::new(name);
        w.watched();
        w.queued();
        Entry {
            at: NOW - 100,
            ..Entry::default()
        }
        .put(&mut w.conn, KEY)
        .unwrap();
        w.reg.run_jobs_on(Arc::new(jobs));
        w
    }

    #[test]
    fn a_check_hands_a_due_review_to_its_job_and_leaves_a_pr_whose_job_runs() {
        let review = PrWork::Review { resuming: false };
        for (name, jobs) in [
            ("handed", MockJobSpawning::starts_once(KEY, review)),
            ("runs", MockJobSpawning::runs(KEY)),
        ] {
            let mut w = lined_up(name, jobs);
            let mocks = Mocks::default();
            let state = w.ctx(|state_dir, sessions, programs, ctx| {
                mocks
                    .reviews(state_dir, sessions, programs)
                    .start()
                    .next(ctx)
                    .unwrap();
                ReviewPass::of(KEY).state(ctx).unwrap()
            });
            assert_eq!(state.as_deref(), Some("queued"), "{name}");
            assert!(Entry::get(&w.conn, KEY).unwrap().is_some(), "{name}");
        }
    }

    #[test]
    fn a_queued_review_whose_picture_cannot_be_read_leaves_the_one_worker_to_the_next_pr() {
        const NEXT: &str = "orders#302";
        let mut w = World::new("unread-leaves-worker");
        w.watched();
        w.queued();
        w.picture(&Picture {
            key: NEXT.into(),
            head: "abc1230".parse().ok(),
            ..Picture::default()
        });
        w.ctx(|_, _, _, ctx| {
            ReviewPass::of(NEXT)
                .advance(ctx, PassEvent::Queue, Who::App)
                .unwrap();
        });
        for (key, asked) in [(KEY, 1), (NEXT, 2)] {
            Entry {
                at: NOW - 100,
                asked: Some(asked),
                ..Entry::default()
            }
            .put(&mut w.conn, key)
            .unwrap();
        }
        prw_core::config::Settings::put(
            &w.state_dir(),
            &["auto_review", "at_once", PRS],
            serde_json::json!(1),
        )
        .unwrap();
        w.conn
            .write(|tx| {
                tx.exec(
                    "UPDATE pictures SET facts = 'unread' WHERE tbl = 'pr' AND key = ?1",
                    [KEY],
                )
            })
            .unwrap();
        let starts = MockJobSpawning::starts_once(NEXT, PrWork::Review { resuming: false });
        w.reg.run_jobs_on(Arc::new(starts));
        assert_eq!(next_with(&mut w, &[]).as_deref(), Some("queued"));
    }

    #[test]
    fn a_review_whose_job_still_starts_it_takes_a_worker() {
        let mut w = lined_up("takes-worker", MockJobSpawning::runs(KEY));
        let mocks = Mocks::default();
        let (free, all) = w.ctx(|state_dir, sessions, programs, ctx| {
            let start = mocks.reviews(state_dir, sessions, programs).start();
            (start.plan(ctx).unwrap().0, Rules::at_once(state_dir, PRS))
        });
        assert_eq!(free[PRS], all - 1);
    }

    fn free_of_two_beside(name: &str, kind: &str, pr: &str) -> usize {
        const WAITS: &str = "orders#303";
        let mut w = World::new(name);
        w.watched();
        prw_core::config::Settings::put(
            &w.state_dir(),
            &["auto_review", "at_once", "prs"],
            serde_json::json!(2),
        )
        .unwrap();
        for key in ["orders#302", WAITS] {
            w.picture(&Picture {
                key: key.into(),
                ..Picture::default()
            });
        }
        w.running("orders-301-review");
        w.live(
            "orders-301-review",
            prw_core::session::Kind::Review,
            "working",
            NOW - 60,
        );
        w.conn
            .write(|tx| {
                tx.exec(
                    "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state)
                     VALUES ('orders-302-fix', ?1, '', ?2, '', '', '', 1, 'working')",
                    [kind, pr],
                )
            })
            .unwrap();
        w.ctx(|_, _, _, ctx| {
            prw_pr::request::PullRequest::first_seen(
                ctx,
                WAITS,
                prw_pr::event::PrEvent::SeenOpen,
                prw_pr::pr::Pr::WaitsForApproval,
            )
            .unwrap();
            ReviewPass::of(WAITS).queue(ctx).unwrap();
        });
        Entry::default().put(&mut w.conn, WAITS).unwrap();
        w.sessions
            .expect_info()
            .returning(|_| Ok(serde_json::json!({ "attached": false })));
        let mocks = Mocks::default();
        w.ctx(|state_dir, sessions, programs, ctx| {
            let start = mocks.reviews(state_dir, sessions, programs).start();
            start.plan(ctx).unwrap().0[PRS]
        })
    }

    fn handed_over_beside_an_unreadable_chat(
        name: &str,
        limit: usize,
        one_runs: bool,
        kind: &str,
    ) -> Vec<String> {
        let mut w = World::new(name);
        w.watched();
        prw_core::config::Settings::put(
            &w.state_dir(),
            &["auto_review", "at_once", "prs"],
            serde_json::json!(limit),
        )
        .unwrap();
        if one_runs {
            w.running(ID);
        }
        for (key, at) in [("orders#302", 1), ("orders#303", 2)] {
            w.picture(&Picture {
                key: key.into(),
                ..Picture::default()
            });
            w.ctx(|_, _, _, ctx| {
                prw_pr::request::PullRequest::first_seen(
                    ctx,
                    key,
                    prw_pr::event::PrEvent::SeenOpen,
                    prw_pr::pr::Pr::WaitsForApproval,
                )
                .unwrap();
                ReviewPass::of(key).queue(ctx).unwrap();
            });
            Entry {
                at,
                asked: Some(1),
                ..Entry::default()
            }
            .put(&mut w.conn, key)
            .unwrap();
        }
        w.conn
            .write(|tx| {
                tx.exec(
                    "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, cli)
                     VALUES ('orders-302-chat', ?1, '', 'orders#302', '', '', '', 1, 'working', 'unread')",
                    [kind],
                )
            })
            .unwrap();
        w.reg.run_jobs_on(Arc::new(MockJobSpawning::starts_any()));
        let mocks = Mocks::default();
        let ((), said) = prw_core::log::captured(|| {
            w.ctx(|state_dir, sessions, programs, ctx| {
                mocks
                    .reviews(state_dir, sessions, programs)
                    .start()
                    .next(ctx)
                    .unwrap();
            });
        });
        said.iter()
            .filter_map(|line| line.strip_suffix(": review started"))
            .map(String::from)
            .collect()
    }

    #[test]
    fn a_chat_that_cannot_be_read_starts_no_review_past_the_limit() {
        assert_eq!(
            handed_over_beside_an_unreadable_chat("unread-chat", 1, true, "chat"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_pr_whose_session_cannot_be_read_takes_one_place_and_not_the_next_prs_too() {
        for kind in ["chat", "review"] {
            assert_eq!(
                handed_over_beside_an_unreadable_chat("unread-one-place", 2, false, kind),
                ["orders#302", "orders#303"],
                "{kind}"
            );
        }
    }

    #[test]
    fn a_fix_session_on_another_pr_takes_the_last_place() {
        assert_eq!(free_of_two_beside("fix-place", "fix", "orders#302"), 0);
    }

    #[test]
    fn a_session_that_cannot_be_read_keeps_the_place_of_its_pr() {
        assert_eq!(
            free_of_two_beside("unread-place", "unread", "orders#302"),
            0
        );
    }

    #[test]
    fn a_fix_session_with_no_pr_takes_no_place() {
        assert_eq!(free_of_two_beside("fix-no-pr", "fix", ""), 1);
    }

    #[test]
    fn a_session_with_no_pr_that_cannot_be_read_takes_no_place() {
        assert_eq!(free_of_two_beside("unread-no-pr", "unread", ""), 1);
    }

    #[cfg(unix)]
    #[test]
    fn holds_for_checks_plan_limit_for_only_signed_in_provider() {
        use std::os::unix::fs::PermissionsExt;

        let mut w = World::new("agy-only-hold");
        let bin = w.dir.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let fake_agy = bin.join("agy");
        std::fs::write(&fake_agy, "#!/bin/sh\necho 'Gemini 4 Neon'\n").unwrap();
        std::fs::set_permissions(&fake_agy, std::fs::Permissions::from_mode(0o755)).unwrap();

        let prev_path = std::env::var_os("PATH");
        let prev_places = std::env::var_os("PRW_PLACES");
        std::env::set_var("PATH", &bin);
        std::env::set_var("PRW_PLACES", &bin);
        prw_core::cli::providers::Providers::clear_cache();

        prw_core::config::Settings::put(
            &w.state_dir(),
            &["sessions", "usage_fallback"],
            serde_json::json!(false),
        )
        .unwrap();
        prw_store::keep::Keep::on(&w.conn)
            .note_put("plan-until", "agy", &(NOW + 3600).to_string())
            .unwrap();

        let mocks = Mocks::default();
        let holds = w.ctx(|state_dir, sessions, programs, ctx| {
            let rules = Rules::read(state_dir);
            mocks
                .reviews(state_dir, sessions, programs)
                .start()
                .holds_for(ctx, &rules, &Entry::default())
                .unwrap()
        });

        match prev_path {
            Some(v) => std::env::set_var("PATH", v),
            None => std::env::remove_var("PATH"),
        }
        match prev_places {
            Some(v) => std::env::set_var("PRW_PLACES", v),
            None => std::env::remove_var("PRW_PLACES"),
        }
        prw_core::cli::providers::Providers::clear_cache();

        assert!(
            holds.iter().any(|hold| hold.reason == Reason::Plan),
            "{:?}",
            holds.iter().map(|hold| hold.reason).collect::<Vec<_>>()
        );
    }

    #[cfg(unix)]
    #[test]
    fn holds_for_puts_plan_hold_when_agy_5h_bucket_is_zero_and_blocks_fallback_to_exhausted_agy() {
        use std::os::unix::fs::PermissionsExt;

        let mut w = World::new("agy-5h-zero-hold");
        let bin = w.dir.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let fake_agy = bin.join("agy");
        std::fs::write(
            &fake_agy,
            "#!/bin/sh\nif [ \"$1\" = \"usage\" ]; then\n  echo '{\"command\":{\"data\":{\"groups\":[{\"name\":\"Gemini Models\",\"description\":\"\",\"buckets\":[{\"id\":\"g-5h\",\"name\":\"5h\",\"window\":\"5h\",\"remaining_fraction\":0.0,\"reset_time\":\"2026-12-05T15:00:00Z\"},{\"id\":\"g-7d\",\"name\":\"Weekly\",\"window\":\"7d\",\"remaining_fraction\":0.8,\"reset_time\":\"2026-12-10T00:00:00Z\"}]},{\"name\":\"Claude and GPT models\",\"description\":\"\",\"buckets\":[{\"id\":\"c-5h\",\"name\":\"5h\",\"window\":\"5h\",\"remaining_fraction\":1.0,\"reset_time\":\"\"}]}]}}}'\nelse\n  echo 'gemini-4-neon  Gemini 4 Neon'\nfi\n",
        )
        .unwrap();
        std::fs::set_permissions(&fake_agy, std::fs::Permissions::from_mode(0o755)).unwrap();
        let fake_claude = bin.join("claude");
        std::fs::write(&fake_claude, "#!/bin/sh\necho '{\"loggedIn\":true}'\n").unwrap();
        std::fs::set_permissions(&fake_claude, std::fs::Permissions::from_mode(0o755)).unwrap();

        let prev_path = std::env::var_os("PATH");
        let prev_places = std::env::var_os("PRW_PLACES");
        std::env::set_var("PATH", &bin);
        std::env::set_var("PRW_PLACES", &bin);
        prw_core::cli::providers::Providers::clear_cache();

        prw_core::config::Settings::put(
            &w.state_dir(),
            &["sessions", "cli"],
            serde_json::json!("agy"),
        )
        .unwrap();
        prw_core::config::Settings::put(
            &w.state_dir(),
            &["sessions", "usage_fallback"],
            serde_json::json!(false),
        )
        .unwrap();
        let mocks = Mocks::default();
        let agy_holds = w.ctx(|state_dir, sessions, programs, ctx| {
            let rules = Rules::read(state_dir);
            mocks
                .reviews(state_dir, sessions, programs)
                .start()
                .holds_for(ctx, &rules, &Entry::default())
                .unwrap()
        });

        prw_core::config::Settings::put(
            &w.state_dir(),
            &["sessions", "usage_fallback"],
            serde_json::json!(true),
        )
        .unwrap();
        let agy_pool_fallback_holds = w.ctx(|state_dir, sessions, programs, ctx| {
            let rules = Rules::read(state_dir);
            mocks
                .reviews(state_dir, sessions, programs)
                .start()
                .holds_for(ctx, &rules, &Entry::default())
                .unwrap()
        });

        let both_out = serde_json::json!({
            "at": NOW,
            "groups": [
                {"name": "Gemini Models", "description": "", "buckets": [{"id": "g-5h", "name": "5h", "window": "5h", "remaining_fraction": 0.0, "reset_time": "2026-12-05T15:00:00Z"}]},
                {"name": "Claude and GPT models", "description": "", "buckets": [{"id": "c-5h", "name": "5h", "window": "5h", "remaining_fraction": 0.0, "reset_time": "2026-12-05T15:00:00Z"}]}
            ]
        });
        prw_store::keep::Keep::on(&w.conn)
            .note_put("usage-agy", "answer", &both_out.to_string())
            .unwrap();

        prw_core::config::Settings::put(
            &w.state_dir(),
            &["sessions", "cli"],
            serde_json::json!("claude"),
        )
        .unwrap();
        prw_core::config::Settings::put(
            &w.state_dir(),
            &["sessions", "usage_fallback"],
            serde_json::json!(true),
        )
        .unwrap();
        prw_store::keep::Keep::on(&w.conn)
            .note_put("plan-until", "claude", &(NOW + 3600).to_string())
            .unwrap();
        let claude_holds = w.ctx(|state_dir, sessions, programs, ctx| {
            let rules = Rules::read(state_dir);
            mocks
                .reviews(state_dir, sessions, programs)
                .start()
                .holds_for(ctx, &rules, &Entry::default())
                .unwrap()
        });

        match prev_path {
            Some(v) => std::env::set_var("PATH", v),
            None => std::env::remove_var("PATH"),
        }
        match prev_places {
            Some(v) => std::env::set_var("PRW_PLACES", v),
            None => std::env::remove_var("PRW_PLACES"),
        }
        prw_core::cli::providers::Providers::clear_cache();

        assert!(
            agy_holds.iter().any(|hold| hold.reason == Reason::Plan),
            "agy 5h=0 must place a plan hold: {:?}",
            agy_holds.iter().map(|hold| hold.reason).collect::<Vec<_>>()
        );
        assert!(
            !agy_pool_fallback_holds
                .iter()
                .any(|hold| hold.reason == Reason::Plan),
            "agy with remaining Claude/GPT pool and fallback on must not place a plan hold: {:?}",
            agy_pool_fallback_holds
                .iter()
                .map(|hold| hold.reason)
                .collect::<Vec<_>>()
        );
        assert!(
            claude_holds.iter().any(|hold| hold.reason == Reason::Plan),
            "exhausted agy must not clear claude plan hold: {:?}",
            claude_holds
                .iter()
                .map(|hold| hold.reason)
                .collect::<Vec<_>>()
        );
    }

    fn setup_launch(w: &mut World, mine: bool) {
        w.watched();
        prw_core::config::Settings::put(&w.state_dir(), &["me"], serde_json::json!("me")).unwrap();
        prw_core::config::Settings::put(
            &w.state_dir(),
            &["auto_review", "on"],
            serde_json::json!(true),
        )
        .unwrap();
        let skill = w.state_dir().join("skills/prw-pr-review");
        std::fs::create_dir_all(&skill).unwrap();
        std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-review\n---\n").unwrap();
        let home_skill = w.dir.join(".claude/skills/prw-pr-review");
        std::fs::create_dir_all(&home_skill).unwrap();
        std::fs::write(
            home_skill.join("SKILL.md"),
            "---\nname: prw-pr-review\n---\n",
        )
        .unwrap();
        w.picture(&Picture {
            key: KEY.into(),
            head: "a000301".parse().ok(),
            author: if mine { "me".into() } else { "ann".into() },
            mine,
            ..Picture::default()
        });
        w.queued();
        Entry {
            at: NOW - 100,
            asked: Some(1),
            ..Entry::default()
        }
        .put(&mut w.conn, KEY)
        .unwrap();
    }

    fn fake_facts(host: &mut prw_core::githost::MockGitHost) {
        facts_at(host, "a000301");
    }

    fn facts_at(host: &mut prw_core::githost::MockGitHost, head: &'static str) {
        host.expect_facts().returning(move |_, _| {
            Ok(prw_core::githost::Facts {
                open: true,
                head: head.parse().unwrap(),
                author: "ann".parse().unwrap(),
                base: "main".into(),
                default_branch: "main".into(),
            })
        });
    }

    #[test]
    fn begin_claims_and_posts_lock_before_starting_session() {
        use std::sync::{Arc, Mutex};

        let mut w = World::new("pre-lock-order");
        setup_launch(&mut w, false);
        let events = Arc::new(Mutex::new(Vec::<&'static str>::new()));

        let mut mocks = Mocks::default();
        fake_facts(&mut mocks.host);
        let ev_lock = Arc::clone(&events);
        mocks
            .host
            .expect_review()
            .withf(|_, number, event, head, body, inline| {
                *number == prw_types::PrNumber::new(301)
                    && *event == prw_core::githost::ReviewEvent::RequestChanges
                    && head.as_str() == "a000301"
                    && body.contains("**Reviewing** · step 2 of 6")
                    && inline.is_empty()
            })
            .times(1)
            .returning(move |_, _, _, _, _, _| {
                ev_lock.lock().unwrap().push("lock");
                prw_core::githost::Wrote::Done("9001".into())
            });
        mocks
            .host
            .expect_fold_old_reviews()
            .times(1)
            .returning(|_, _, _| Ok(()));

        let ev_start = Arc::clone(&events);
        w.sessions
            .expect_start()
            .times(1)
            .returning(move |_, _, _, _| {
                ev_start.lock().unwrap().push("start");
                Ok(())
            });
        w.gone_on_end();

        let id = w
            .ctx(|state_dir, sessions, programs, ctx| {
                ReviewParts {
                    host: Some(&mocks.host),
                    ..mocks.reviews(state_dir, sessions, programs)
                }
                .start()
                .begin(ctx, KEY)
                .unwrap()
            })
            .unwrap();

        assert_eq!(*events.lock().unwrap(), vec!["lock", "start"]);
        let lock = crate::lock::Lock::get(&w.conn, KEY).unwrap().unwrap();
        assert_eq!(lock.step, 2);
        assert_eq!(lock.id, "9001");
        let moves: Vec<usize> = crate::runs::Runs::moves(&w.conn, KEY)
            .unwrap()
            .into_iter()
            .map(|(step, _)| step)
            .collect();
        assert_eq!(moves.last().copied(), Some(2));

        let record = Record::get(&w.conn, &id.parse().unwrap()).unwrap().unwrap();
        let opening = record.first.split("\nYour words:").next().unwrap();
        assert!(opening.contains("head: a000301"), "{opening}");
        assert!(opening.contains("lock: 9001"), "{opening}");
        assert!(
            !opening.contains("start-pass"),
            "opening prompt must not ask for start-pass: {opening}"
        );
    }

    fn slow_launch(w: &mut World) -> Mocks {
        launch_taking(w, std::time::Duration::from_millis(1_600))
    }

    fn launch_taking(w: &mut World, time: std::time::Duration) -> Mocks {
        setup_launch(w, false);
        let mut mocks = Mocks::default();
        fake_facts(&mut mocks.host);
        mocks
            .host
            .expect_review()
            .times(1)
            .returning(|_, _, _, _, _, _| prw_core::githost::Wrote::Done("9001".into()));
        mocks
            .host
            .expect_fold_old_reviews()
            .times(1)
            .returning(|_, _, _| Ok(()));
        w.sessions
            .expect_start()
            .times(1)
            .returning(move |_, _, _, _| {
                std::thread::sleep(time);
                Ok(())
            });
        w.gone_on_end();
        mocks
    }

    #[test]
    fn a_teammates_review_starts_beside_a_session_of_another_pr_that_cannot_be_read() {
        let mut w = World::new("unread-pre-lock");
        w.conn
            .write(|tx| {
                tx.exec(
                    "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state)
                     VALUES ('orders-302-review', 'review', '', 'orders#302', '', 'orders-302-review', '', 1, 'working')",
                    [],
                )
            })
            .unwrap();
        w.runs_unread("orders-302-review");
        let mocks = launch_taking(&mut w, std::time::Duration::ZERO);

        let started = w
            .ctx(|state_dir, sessions, programs, ctx| {
                ReviewParts {
                    host: Some(&mocks.host),
                    ..mocks.reviews(state_dir, sessions, programs)
                }
                .start()
                .begin(ctx, KEY)
            })
            .unwrap();

        assert_eq!(started.as_deref(), Some(ID));
        let live = Record::live_rows(&w.conn).unwrap();
        assert!(
            live.iter()
                .any(|row| row.as_ref().is_err_and(|row| row.pr == "orders#302")),
            "{live:?}"
        );
    }

    fn running_after(w: &World) -> i64 {
        prw_store::door::StateRow::list(&w.conn)
            .unwrap()
            .into_iter()
            .find(|row| row.tbl == "pass" && row.key == KEY && row.state == "running")
            .expect("the pass is running")
            .since
            - NOW
    }

    #[test]
    fn a_review_a_check_starts_is_stamped_when_its_session_started() {
        let mut w = World::new("slow-start-check");
        let mocks = slow_launch(&mut w);

        w.ctx(|state_dir, sessions, programs, ctx| {
            ReviewParts {
                host: Some(&mocks.host),
                ..mocks.reviews(state_dir, sessions, programs)
            }
            .start()
            .begin(ctx, KEY)
            .unwrap()
        })
        .expect("the review started");

        let after = running_after(&w);
        assert!(
            after >= 2,
            "a review whose session took 1.6 s to start is stamped {after} s after the check's time, not 2 or more"
        );
    }

    #[test]
    fn a_review_a_press_starts_is_never_stamped_in_the_future() {
        struct RealTimeLane<'a, 'b> {
            ctx: std::cell::RefCell<&'a mut Ctx<'b>>,
            began: std::time::Instant,
        }

        impl CtxLane for RealTimeLane<'_, '_> {
            fn read<T>(&self, job: impl FnOnce(&mut Ctx) -> T) -> Result<T, Failure> {
                let mut guard = self.ctx.borrow_mut();
                guard.now = NOW + i64::try_from(self.began.elapsed().as_secs()).unwrap();
                Ok(job(&mut guard))
            }

            fn write<T: Send + 'static>(
                &self,
                job: impl FnOnce(&mut Ctx) -> T + Send + 'static,
            ) -> Result<T, Failure> {
                self.read(job)
            }
        }

        let mut w = World::new("slow-start-press");
        let mocks = slow_launch(&mut w);
        let began = prw_types::clock::begin();

        w.ctx(|state_dir, sessions, programs, ctx| {
            ReviewParts {
                host: Some(&mocks.host),
                ..mocks.reviews(state_dir, sessions, programs)
            }
            .start()
            .begin_in(
                &RealTimeLane {
                    ctx: std::cell::RefCell::new(ctx),
                    began,
                },
                KEY,
            )
            .unwrap()
        })
        .expect("the review started");

        let ended = i64::try_from(began.elapsed().as_secs()).unwrap() + 1;
        let after = running_after(&w);
        assert!(
            (1..=ended).contains(&after),
            "a review whose session took 1.6 s to start is stamped {after} s after the press, not 1 to {ended}"
        );
    }

    fn posting(head: &'static str, posts: usize) -> Mocks {
        posting_as("9001", head, posts)
    }

    fn posting_as(lock: &'static str, head: &'static str, posts: usize) -> Mocks {
        let mut mocks = Mocks::default();
        facts_at(&mut mocks.host, head);
        mocks.host.expect_review_off().returning(|_, _, _| false);
        mocks
            .host
            .expect_review()
            .times(posts)
            .returning(move |_, _, _, _, _, _| prw_core::githost::Wrote::Done(lock.into()));
        mocks
            .host
            .expect_fold_old_reviews()
            .times(posts)
            .returning(|_, _, _| Ok(()));
        mocks
    }

    fn posting_and_dismissing(head: &'static str, times: usize) -> Mocks {
        dismissing(posting(head, times), times)
    }

    fn dismissing(mut mocks: Mocks, times: usize) -> Mocks {
        mocks
            .host
            .expect_edit_review()
            .times(times)
            .returning(|_, _, _, _| prw_core::githost::Wrote::Done("9001".into()));
        mocks
            .host
            .expect_dismiss()
            .withf(|_, _, id, _| id == "9001")
            .times(times)
            .returning(|_, _, _, _| prw_core::githost::Wrote::Done(String::new()));
        mocks
    }

    fn launch_fails(w: &mut World, times: usize) {
        w.sessions
            .expect_start()
            .times(times)
            .returning(|_, _, _, _| Err(prw_core::session::StartError::EndedAtOnce("boom".into())));
    }

    fn starts(w: &mut World, mocks: &Mocks) -> bool {
        start_one(w, mocks, false)
    }

    fn resumes(w: &mut World, mocks: &Mocks) -> bool {
        start_one(w, mocks, true)
    }

    fn start_one(w: &mut World, mocks: &Mocks, resuming: bool) -> bool {
        w.ctx(|state_dir, sessions, programs, ctx| {
            ReviewParts {
                host: Some(&mocks.host),
                ..mocks.reviews(state_dir, sessions, programs)
            }
            .start()
            .start_one(ctx, KEY, resuming)
        })
    }

    fn picked_after_a_ticket_edit(name: &str, asked: ByHand, resuming: bool) -> (Pass, bool) {
        let mut w = World::new(name);
        setup_launch(&mut w, true);
        switched(&w, true);
        let notes = prw_store::keep::Keep::on(&w.conn);
        notes
            .note_put("ticket-changed", KEY, "ORD-5 edited")
            .unwrap();
        notes.note_put("ticket-edited-at", KEY, "a000301").unwrap();
        let mut entry = Entry {
            at: NOW - 100,
            ..Entry::default()
        };
        entry.ask_again(&mut w.conn, asked).unwrap();
        entry.put(&mut w.conn, KEY).unwrap();
        w.sessions
            .expect_start()
            .times(1)
            .returning(|_, _, _, _| Ok(()));
        assert!(start_one(&mut w, &Mocks::default(), resuming));
        let session = Record::last_of_pr(&w.conn, KEY, Kind::Review)
            .unwrap()
            .unwrap();
        let by_hand = w.ctx(|_, _, _, ctx| ReviewPass::of(KEY).by_hand(ctx).unwrap());
        (session.pass, by_hand)
    }

    #[test]
    fn an_edited_ticket_at_the_same_head_starts_as_a_recheck() {
        assert_eq!(
            picked_after_a_ticket_edit("edited-by-itself", ByHand::No, false),
            (Pass::MineRecheck, false)
        );
    }

    #[test]
    fn review_now_after_a_ticket_edit_starts_as_a_full_review() {
        assert_eq!(
            picked_after_a_ticket_edit("edited-pressed", ByHand::Whole, false),
            (Pass::MineFirst, true)
        );
    }

    #[test]
    fn go_first_after_a_ticket_edit_starts_as_a_recheck() {
        assert_eq!(
            picked_after_a_ticket_edit("edited-first", ByHand::First, false),
            (Pass::MineRecheck, true)
        );
    }

    #[test]
    fn a_resumed_pass_after_a_ticket_edit_stays_a_recheck() {
        assert_eq!(
            picked_after_a_ticket_edit("edited-resumed", ByHand::No, true),
            (Pass::MineRecheck, true)
        );
    }

    fn assert_no_lock_and_no_claim(w: &World) {
        assert!(crate::lock::Lock::get(&w.conn, KEY).unwrap().is_none());
        assert!(crate::claim::Claim::held(&w.conn, KEY, NOW)
            .unwrap()
            .is_none());
    }

    fn unstarted(w: &World) -> Option<String> {
        keep::Keep::on(&w.conn).note_get(UNSTARTED, KEY).unwrap()
    }

    #[test]
    fn begin_rolls_back_lock_and_claim_when_session_launch_fails() {
        let mut w = World::new("pre-lock-rollback");
        setup_launch(&mut w, false);
        let mocks = posting_and_dismissing("a000301", 1);
        launch_fails(&mut w, 1);
        w.gone_on_end();

        let result = w.ctx(|state_dir, sessions, programs, ctx| {
            ReviewParts {
                host: Some(&mocks.host),
                ..mocks.reviews(state_dir, sessions, programs)
            }
            .start()
            .begin(ctx, KEY)
        });

        assert!(result.is_err());
        assert_no_lock_and_no_claim(&w);
        assert_eq!(crate::runs::Runs::moves(&w.conn, KEY).unwrap(), Vec::new());
        assert_eq!(
            crate::runs::Runs::list(&w.conn, KEY).unwrap(),
            Vec::<serde_json::Value>::new()
        );
    }

    #[test]
    fn a_start_that_fails_again_at_the_same_head_writes_nothing_more_on_the_pr() {
        let mut w = World::new("unstarted-same-head");
        setup_launch(&mut w, false);
        let mocks = posting_and_dismissing("a000301", 1);
        launch_fails(&mut w, 3);
        w.gone_on_end();

        for _ in 0..3 {
            assert!(!starts(&mut w, &mocks));
            assert_no_lock_and_no_claim(&w);
        }
    }

    #[test]
    fn a_resumed_review_that_fails_again_at_the_same_head_writes_nothing_more_on_the_pr() {
        let mut w = World::new("unstarted-resumed");
        setup_launch(&mut w, false);
        let mocks = posting_and_dismissing("a000301", 1);
        launch_fails(&mut w, 3);
        w.gone_on_end();

        for _ in 0..3 {
            assert!(!resumes(&mut w, &mocks));
            assert_no_lock_and_no_claim(&w);
        }
    }

    fn resumed_words(
        w: &mut World,
        short: Option<&crate::short::Kind>,
        pass_info: Option<&str>,
    ) -> String {
        w.ctx(|_, _, _, ctx| {
            Start::input_words(
                ctx,
                KEY,
                &InputWords {
                    pr_key: &KEY.parse().unwrap(),
                    picture: &ctx.picture(KEY).unwrap(),
                    gh_repo: "github.com/acme/orders",
                    short,
                    resuming: true,
                    by_hand: true,
                    pass_info,
                },
            )
            .unwrap()
        })
    }

    #[test]
    fn a_resumed_review_without_its_lock_is_told_to_start_the_pass() {
        let mut w = World::new("resumed-words-unlocked");
        setup_launch(&mut w, false);
        let words = resumed_words(&mut w, None, None);
        assert!(words.starts_with("Go on where you stopped.\n"), "{words}");
        assert!(
            words.contains("`pr-watch review start-pass orders 301 --full`"),
            "{words}"
        );
    }

    #[test]
    fn a_resumed_review_with_its_lock_goes_on_at_step_2() {
        let mut w = World::new("resumed-words-locked");
        setup_launch(&mut w, false);
        assert_eq!(
            resumed_words(&mut w, None, Some("head: b000301\nlock: 9001\n")),
            "Go on where you stopped.\nPR Watch already claimed and locked this PR (step 1 is done). Start at step 2 with `pr-watch review heartbeat orders 301 --step 2` and finish with `pr-watch review end-pass orders 301 --head b000301`.\nhead: b000301\nlock: 9001\n"
        );
    }

    #[test]
    fn a_resumed_pass_that_takes_no_lock_is_only_told_to_go_on() {
        let mut own = World::new("resumed-words-mine");
        setup_launch(&mut own, true);
        assert_eq!(
            resumed_words(&mut own, None, None),
            "Go on where you stopped."
        );
        let mut short = World::new("resumed-words-short");
        setup_launch(&mut short, false);
        assert_eq!(
            resumed_words(&mut short, Some(&crate::short::CONFLICT), None),
            "Go on where you stopped."
        );
    }

    #[test]
    fn a_start_that_works_after_a_failed_one_leaves_the_lock_to_its_session() {
        let mut w = World::new("unstarted-then-works");
        setup_launch(&mut w, false);
        launch_fails(&mut w, 1);
        w.sessions
            .expect_start()
            .times(1)
            .returning(|_, _, _, _| Ok(()));
        w.gone_on_end();

        assert!(!starts(&mut w, &posting_and_dismissing("a000301", 1)));
        assert_eq!(unstarted(&w).as_deref(), Some("a000301"));
        assert!(starts(&mut w, &posting("a000301", 0)));

        let live: Vec<Record> = Record::live_rows(&w.conn)
            .unwrap()
            .into_iter()
            .map(Result::unwrap)
            .collect();
        assert_eq!(live.len(), 1);
        assert!(
            live[0]
                .first
                .contains("Run a new pass: `pr-watch review start-pass orders 301"),
            "{}",
            live[0].first
        );
        assert_eq!(unstarted(&w), None);
    }

    #[test]
    fn a_new_head_after_a_failed_start_is_locked_before_its_session_starts() {
        let mut w = World::new("unstarted-new-head");
        setup_launch(&mut w, false);
        launch_fails(&mut w, 2);
        w.gone_on_end();

        assert!(!starts(&mut w, &posting_and_dismissing("a000301", 1)));
        w.picture(&Picture {
            key: KEY.into(),
            head: "b000301".parse().ok(),
            author: "ann".into(),
            ..Picture::default()
        });

        assert!(!starts(&mut w, &posting_and_dismissing("b000301", 1)));
        assert_no_lock_and_no_claim(&w);
    }

    #[test]
    fn a_lock_github_refuses_is_tried_again_before_the_session_starts() {
        let mut w = World::new("unstarted-lock-refused");
        setup_launch(&mut w, false);
        launch_fails(&mut w, 1);
        w.gone_on_end();
        let mut refusing = Mocks::default();
        fake_facts(&mut refusing.host);
        refusing
            .host
            .expect_review()
            .times(1)
            .returning(|_, _, _, _, _, _| {
                prw_core::githost::Wrote::Refused(prw_core::githost::Why("HTTP 422".into()))
            });

        assert!(!starts(&mut w, &refusing));
        assert_eq!(unstarted(&w), None);

        assert!(!starts(&mut w, &posting_and_dismissing("a000301", 1)));
    }

    fn second_try_with_its_lock_on(w: &mut World) {
        setup_launch(w, false);
        Entry {
            at: NOW,
            asked: Some(1),
            retry: true,
            ..Entry::default()
        }
        .put(&mut w.conn, KEY)
        .unwrap();
        crate::lock::Lock {
            id: "9001".into(),
            session: ID.into(),
            head: "a000301".into(),
            step: 2,
            began: NOW - 60,
            at: NOW - 60,
            ..crate::lock::Lock::default()
        }
        .put(&mut w.conn, KEY)
        .unwrap();
        let stop = crate::lockbody::Stop {
            cause: crate::lockbody::StopCause::NoAnswer,
            next: crate::lockbody::Next::TriesAgain,
        };
        crate::lock::Lock::record_stop(&mut w.conn, KEY, stop).unwrap();
    }

    fn check_at(w: &mut World, mocks: &Mocks, now: i64) {
        w.ctx(|state_dir, sessions, programs, ctx| {
            ctx.now = now;
            let parts = ReviewParts {
                host: Some(&mocks.host),
                ..mocks.reviews(state_dir, sessions, programs)
            };
            let close = parts.close();
            parts.session_words(&mocks.host, &close).sweep(ctx);
            parts.start().next(ctx).unwrap();
        });
    }

    fn lock_on_pr(w: &World) -> Option<String> {
        crate::lock::Lock::get(&w.conn, KEY)
            .unwrap()
            .map(|lock| lock.id)
    }

    #[test]
    fn a_second_try_whose_start_fails_for_ten_minutes_gives_its_lock_back_until_it_starts() {
        const MINUTE: i64 = 60;
        let mut w = World::new("second-try-cannot-start");
        second_try_with_its_lock_on(&mut w);
        let list = w.state_dir().join("instructions/list.json");
        std::fs::create_dir_all(list.parent().unwrap()).unwrap();
        std::fs::write(&list, "{").unwrap();
        w.gone_on_end();
        let mut mocks = Mocks::default();
        fake_facts(&mut mocks.host);
        mocks.host.expect_review_off().returning(|_, _, _| false);
        mocks
            .host
            .expect_edit_review()
            .withf(|_, _, id, body| {
                id == "9001"
                    && body.contains("The session stopped answering. It tries once more by itself.")
            })
            .times(1)
            .returning(|_, _, _, _| prw_core::githost::Wrote::Done("9001".into()));
        mocks
            .host
            .expect_dismiss()
            .withf(|_, _, id, _| id == "9001")
            .times(1)
            .returning(|_, _, _, _| prw_core::githost::Wrote::Done(String::new()));

        for minute in 0..=9 {
            check_at(&mut w, &mocks, NOW + minute * MINUTE);
        }
        assert_eq!(lock_on_pr(&w).as_deref(), Some("9001"), "9 minutes");
        for minute in 10..=13 {
            check_at(&mut w, &mocks, NOW + minute * MINUTE);
        }
        assert_eq!(lock_on_pr(&w), None, "13 minutes");
        let reported = prw_errors::Record::list(&w.conn, false)
            .unwrap()
            .iter()
            .filter(|record| record.source == format!("review-start:{KEY}"))
            .count();
        assert_eq!(reported, 1);

        std::fs::remove_file(&list).unwrap();
        mocks
            .host
            .expect_review()
            .times(1)
            .returning(|_, _, _, _, _, _| prw_core::githost::Wrote::Done("9002".into()));
        mocks
            .host
            .expect_fold_old_reviews()
            .returning(|_, _, _| Ok(()));
        w.sessions
            .expect_start()
            .times(1)
            .returning(|_, _, _, _| Ok(()));
        check_at(&mut w, &mocks, NOW + 14 * MINUTE);
        let state = w.ctx(|_, _, _, ctx| ReviewPass::of(KEY).state(ctx).unwrap());
        assert_eq!(state.as_deref(), Some("running"));
        assert_eq!(lock_on_pr(&w).as_deref(), Some("9002"));
    }

    fn runs_beside(conn: &mut prw_store::store::Db, holder: &str) {
        let sid: prw_types::SessionId = holder.parse().unwrap();
        let running = Record {
            kind: Kind::Review,
            pr: KEY.into(),
            host: Some(sid.clone()),
            since: prw_types::clock::now(),
            began: prw_types::clock::now(),
            state: "starting".into(),
            ..Record::new(sid)
        };
        Record::claim(conn, &running, false).unwrap();
    }

    struct Begun {
        started: Result<Option<String>, Error>,
        dismissed: usize,
    }

    fn begin_while_locking(
        w: &mut World,
        meanwhile: impl Fn(&mut prw_store::store::Db) + Send + Sync + 'static,
    ) -> Begun {
        use std::sync::atomic::{AtomicUsize, Ordering};

        setup_launch(w, false);
        let db_path = w.state_dir().db();
        let mut mocks = Mocks::default();
        fake_facts(&mut mocks.host);
        mocks.host.expect_review_off().returning(|_, _, _| false);
        mocks
            .host
            .expect_review()
            .times(1)
            .returning(move |_, _, _, _, _, _| {
                let mut conn = prw_store::store::open(&db_path).unwrap();
                meanwhile(&mut conn);
                prw_core::githost::Wrote::Done("9001".into())
            });
        mocks
            .host
            .expect_fold_old_reviews()
            .returning(|_, _, _| Ok(()));
        mocks
            .host
            .expect_edit_review()
            .returning(|_, _, _, _| prw_core::githost::Wrote::Done("9001".into()));
        let dismissed = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&dismissed);
        mocks
            .host
            .expect_dismiss()
            .withf(|_, _, id, _| id == "9001")
            .returning(move |_, _, _, _| {
                count.fetch_add(1, Ordering::SeqCst);
                prw_core::githost::Wrote::Done(String::new())
            });
        w.sessions.expect_start().times(0);
        w.gone_on_end();

        let started = w.ctx(|state_dir, sessions, programs, ctx| {
            ReviewParts {
                host: Some(&mocks.host),
                ..mocks.reviews(state_dir, sessions, programs)
            }
            .start()
            .begin(ctx, KEY)
        });
        Begun {
            started,
            dismissed: dismissed.load(Ordering::SeqCst),
        }
    }

    fn begin_losing_to(w: &mut World, holder: &str) -> usize {
        let holder = holder.to_string();
        let begun = begin_while_locking(w, move |conn| runs_beside(conn, &holder));
        assert_eq!(begun.started.unwrap(), None);
        begun.dismissed
    }

    #[derive(Debug, Default, PartialEq)]
    struct Holds {
        lock: Option<String>,
        lock_session: Option<String>,
        claim_session: Option<String>,
    }

    impl Holds {
        fn on(w: &World) -> Self {
            let lock = crate::lock::Lock::get(&w.conn, KEY).unwrap();
            let claim = crate::claim::Claim::held(&w.conn, KEY, NOW).unwrap();
            Self {
                lock: lock.as_ref().map(|lock| lock.id.clone()),
                lock_session: lock.map(|lock| lock.session),
                claim_session: claim.map(|claim| claim.session),
            }
        }

        fn all_of(session: &str, lock: &str) -> Self {
            Self {
                lock: Some(lock.into()),
                lock_session: Some(session.into()),
                claim_session: Some(session.into()),
            }
        }
    }

    #[derive(Debug, PartialEq)]
    struct Left {
        dismissed: usize,
        holds: Holds,
    }

    impl Left {
        fn after(begun: &Begun, w: &World) -> Self {
            Self {
                dismissed: begun.dismissed,
                holds: Holds::on(w),
            }
        }

        fn all_of(session: &str) -> Self {
            Self {
                dismissed: 0,
                holds: Holds::all_of(session, "9001"),
            }
        }

        fn nothing() -> Self {
            Self {
                dismissed: 1,
                holds: Holds::default(),
            }
        }
    }

    #[test]
    fn a_second_start_that_fails_leaves_the_lock_and_claim_of_the_running_session() {
        let mut w = World::new("pre-lock-second-fails");
        let db_path = w.state_dir().db();
        let newer = db_path.clone();

        let begun = begin_while_locking(&mut w, move |conn| {
            runs_beside(conn, ID);
            TestDb::set_schema(&newer, SCHEMA + 1).unwrap();
        });
        TestDb::set_schema(&db_path, SCHEMA).unwrap();

        assert!(begun.started.is_err());
        assert_eq!(Left::after(&begun, &w), Left::all_of(ID));
        assert_eq!(unstarted(&w), None, "a session runs at this head");
    }

    #[test]
    fn a_start_whose_words_cannot_be_read_takes_its_lock_and_claim_back() {
        let mut w = World::new("pre-lock-no-words");

        let begun = begin_while_locking(&mut w, |conn| {
            keep::Keep::on(conn)
                .note_put(crate::rules::pass::NEWS_NOTE, KEY, "{}")
                .unwrap();
            TestDb::hide_note(conn, crate::rules::pass::NEWS_NOTE, KEY).unwrap();
        });

        assert!(begun.started.is_err());
        assert_eq!(Left::after(&begun, &w), Left::nothing());
        assert_eq!(unstarted(&w).as_deref(), Some("a000301"));
    }

    #[test]
    fn a_failed_start_that_cannot_read_the_sessions_leaves_the_lock_and_says_why() {
        let mut w = World::new("pre-lock-unread-sessions");

        let (begun, said) = prw_core::log::captured(|| {
            begin_while_locking(&mut w, |conn| {
                runs_beside(conn, ID);
                conn.write(|tx| tx.exec("UPDATE sessions SET cli = 'unread' WHERE id = ?1", [ID]))
                    .unwrap();
            })
        });

        assert!(begun.started.is_err());
        assert_eq!(Left::after(&begun, &w), Left::all_of(ID));
        assert_eq!(unstarted(&w), None, "the next start finds its lock");
        let kept = format!("{KEY}: the pre-start lock stays: its sessions could not be read: ");
        assert_eq!(
            said.iter().filter(|line| line.starts_with(&kept)).count(),
            1,
            "{said:?}"
        );
    }

    fn begin(w: &mut World, mocks: &Mocks, resuming: bool) -> Result<Option<String>, Error> {
        w.ctx(|state_dir, sessions, programs, ctx| {
            ReviewParts {
                host: Some(&mocks.host),
                ..mocks.reviews(state_dir, sessions, programs)
            }
            .start()
            .begin_as_in(&DirectCtx::on(ctx), KEY, resuming)
        })
    }

    fn lock_left_by(w: &mut World, session: &str) {
        setup_launch(w, false);
        crate::claim::Claim::take(
            &mut w.conn,
            KEY,
            &crate::claim::Claim::new(session, "a000301", "ann", NOW),
            true,
        )
        .unwrap();
        crate::lock::Lock {
            id: "9001".into(),
            session: session.into(),
            head: "a000301".into(),
            step: 2,
            began: NOW,
            at: NOW,
            ..crate::lock::Lock::default()
        }
        .put(&mut w.conn, KEY)
        .unwrap();
        w.gone_on_end();
    }

    fn ended(w: &mut World, session: &str) {
        w.live(session, Kind::Review, "working", NOW - 60);
        Record::set_state(
            &mut w.conn,
            &session.parse().unwrap(),
            prw_sessions::Session::Ended,
        )
        .unwrap();
    }

    #[test]
    fn a_start_that_died_on_a_database_write_gives_its_lock_to_the_next_start() {
        let mut w = World::new("pre-lock-died-half-way");
        setup_launch(&mut w, false);
        w.gone_on_end();
        w.sessions
            .expect_start()
            .times(1)
            .returning(|_, _, _, _| Ok(()));
        let db = w.state_dir().db();
        TestDb::refuse_inserts_of(&db, "serve", "%session-model%", "the disk is full").unwrap();

        let failed = begin(&mut w, &posting("a000301", 1), false).unwrap_err();
        assert!(failed.to_string().contains("the disk is full"), "{failed}");
        TestDb::accept_inserts(&db, "serve").unwrap();
        assert_eq!(Holds::on(&w), Holds::all_of(ID, "9001"));
        w.conn
            .write(|tx| tx.exec("UPDATE sessions SET began = began - 120", []))
            .unwrap();

        let next = dismissing(posting_as("9002", "a000301", 1), 1);
        let started = begin(&mut w, &next, false).unwrap().unwrap();

        assert_ne!(started, ID);
        assert_eq!(Holds::on(&w), Holds::all_of(&started, "9002"));
    }

    #[test]
    fn a_claim_by_a_name_with_no_session_is_left_alone() {
        let mut w = World::new("pre-lock-claim-by-hand");
        lock_left_by(&mut w, "by-hand");

        let refused = begin(&mut w, &posting("a000301", 0), false).unwrap_err();

        assert!(
            refused.to_string().contains("is held by session by-hand"),
            "{refused}"
        );
        assert_eq!(Holds::on(&w), Holds::all_of("by-hand", "9001"));
    }

    #[test]
    fn a_claim_of_a_session_that_has_not_ended_is_left_alone() {
        let mut w = World::new("pre-lock-claim-live");
        lock_left_by(&mut w, "my-chat");
        let chat = Record {
            kind: Kind::Chat,
            since: prw_types::clock::now(),
            ..Record::new("my-chat".parse().unwrap())
        };
        Record::claim_chat(&mut w.conn, &chat, None).unwrap();

        let refused = begin(&mut w, &posting("a000301", 0), false).unwrap_err();

        assert!(
            refused.to_string().contains("is held by session my-chat"),
            "{refused}"
        );
        assert_eq!(Holds::on(&w), Holds::all_of("my-chat", "9001"));
    }

    #[test]
    fn a_claim_whose_session_cannot_be_read_is_left_alone() {
        let mut w = World::new("pre-lock-claim-unread");
        lock_left_by(&mut w, ID);
        ended(&mut w, ID);
        w.conn
            .write(|tx| tx.exec("UPDATE sessions SET cli = 'unread' WHERE id = ?1", [ID]))
            .unwrap();

        assert!(begin(&mut w, &posting("a000301", 0), false).is_err());

        assert_eq!(Holds::on(&w), Holds::all_of(ID, "9001"));
    }

    fn swept(w: &mut World, mocks: &Mocks) -> usize {
        w.ctx(|state_dir, sessions, programs, ctx| {
            let parts = ReviewParts {
                host: Some(&mocks.host),
                ..mocks.reviews(state_dir, sessions, programs)
            };
            parts.session_words(&mocks.host, &parts.close()).sweep(ctx)
        })
    }

    #[test]
    fn a_lock_left_by_a_failed_start_comes_off_once_no_start_can_follow() {
        let stopped: fn(&mut World) = |w| w.ctx(|_, _, _, ctx| Act::drop_queued(ctx, KEY).unwrap());
        let over_the_days_limit: fn(&mut World) = |w| {
            let hold = Hold {
                reason: Reason::Limit,
                since: NOW,
                until: None,
                limit: None,
            };
            Hold::put(&mut w.conn, KEY, vec![hold]).unwrap();
        };
        for (why, no_start_follows) in [
            ("stopped", stopped),
            ("over the day's limit", over_the_days_limit),
        ] {
            let mut w = World::new("pre-lock-no-next-start");
            lock_left_by(&mut w, ID);
            ended(&mut w, ID);
            assert_eq!(swept(&mut w, &Mocks::default()), 0, "{why}");
            assert_eq!(Holds::on(&w), Holds::all_of(ID, "9001"), "{why}");

            no_start_follows(&mut w);
            let mut mocks = dismissing(Mocks::default(), 1);
            mocks.host.expect_review_off().returning(|_, _, _| false);
            assert_eq!(swept(&mut w, &mocks), 1, "{why}");
            assert_eq!(Holds::on(&w), Holds::default(), "{why}");
        }
    }

    #[test]
    fn a_resumed_review_keeps_the_lock_and_claim_it_left() {
        let mut w = World::new("pre-lock-resumes-own");
        lock_left_by(&mut w, ID);
        ended(&mut w, ID);
        w.sessions
            .expect_start()
            .times(1)
            .returning(|_, _, _, _| Ok(()));

        let started = begin(&mut w, &posting("a000301", 0), true).unwrap();

        assert_eq!(started.as_deref(), Some(ID));
        assert_eq!(Holds::on(&w), Holds::all_of(ID, "9001"));
    }

    #[test]
    fn a_second_start_leaves_the_lock_and_claim_of_its_own_running_session() {
        let mut w = World::new("pre-lock-same-session");

        let dismissed = begin_losing_to(&mut w, ID);

        let lock = crate::lock::Lock::get(&w.conn, KEY).unwrap();
        let claim = crate::claim::Claim::held(&w.conn, KEY, NOW).unwrap();
        assert_eq!(
            (
                dismissed,
                lock.map(|lock| (lock.id, lock.session)),
                claim.map(|claim| claim.session),
            ),
            (0, Some(("9001".into(), ID.into())), Some(ID.into())),
        );
    }

    #[test]
    fn a_start_that_loses_to_another_session_cancels_its_own_lock_and_claim() {
        let mut w = World::new("pre-lock-other-session");

        let dismissed = begin_losing_to(&mut w, &format!("{ID}-2"));

        assert_eq!(dismissed, 1);
        assert!(crate::lock::Lock::get(&w.conn, KEY).unwrap().is_none());
        assert!(crate::claim::Claim::held(&w.conn, KEY, NOW)
            .unwrap()
            .is_none());
    }

    #[test]
    fn a_gone_piece_of_the_others_step_posts_no_lock_and_starts_no_session() {
        let mut w = World::new("pre-lock-gone-piece");
        setup_launch(&mut w, false);
        let rules = w.dir.join("review-rules.md");
        std::fs::write(&rules, "be kind").unwrap();
        prw_sessions::Instructions {
            state_dir: &w.state_dir(),
        }
        .add_typed(&prw_answers::instructions::InstructionAdd {
            kind: "file".into(),
            value: rules.display().to_string(),
            step: Some("others".into()),
            ..prw_answers::instructions::InstructionAdd::default()
        })
        .unwrap();
        std::fs::remove_file(&rules).unwrap();

        let mut mocks = Mocks::default();
        fake_facts(&mut mocks.host);
        w.sessions.expect_start().times(0);

        let said = w
            .ctx(|state_dir, sessions, programs, ctx| {
                ReviewParts {
                    host: Some(&mocks.host),
                    ..mocks.reviews(state_dir, sessions, programs)
                }
                .start()
                .begin(ctx, KEY)
            })
            .unwrap_err()
            .to_string();

        assert!(
            said.contains("Could not start: your layer is gone: file"),
            "{said}"
        );
        assert!(crate::lock::Lock::get(&w.conn, KEY).unwrap().is_none());
        assert!(crate::claim::Claim::held(&w.conn, KEY, NOW)
            .unwrap()
            .is_none());
    }

    #[test]
    fn begin_skips_pre_lock_for_private_and_short_passes() {
        let mut w_mine = World::new("pre-lock-skip-mine");
        setup_launch(&mut w_mine, true);
        let mocks_mine = Mocks::default();
        w_mine
            .sessions
            .expect_start()
            .times(1)
            .returning(|_, _, _, _| Ok(()));
        w_mine.gone_on_end();
        let started_mine = w_mine.ctx(|state_dir, sessions, programs, ctx| {
            ReviewParts {
                host: Some(&mocks_mine.host),
                ..mocks_mine.reviews(state_dir, sessions, programs)
            }
            .start()
            .begin(ctx, KEY)
            .unwrap()
        });
        assert!(started_mine.is_some());

        let mut w_short = World::new("pre-lock-skip-short");
        setup_launch(&mut w_short, false);
        prw_store::keep::Keep::on(&w_short.conn)
            .note_put("pass-short", KEY, "conflict\ta000301")
            .unwrap();
        let mocks_short = Mocks::default();
        w_short
            .sessions
            .expect_start()
            .times(1)
            .returning(|_, _, _, _| Ok(()));
        w_short.gone_on_end();
        let started_short = w_short.ctx(|state_dir, sessions, programs, ctx| {
            ReviewParts {
                host: Some(&mocks_short.host),
                ..mocks_short.reviews(state_dir, sessions, programs)
            }
            .start()
            .begin(ctx, KEY)
            .unwrap()
        });
        assert!(started_short.is_some());
    }

    #[test]
    fn begin_reaps_dead_working_session_before_pre_locking() {
        let mut w = World::new("pre-lock-reap-dead");
        setup_launch(&mut w, false);
        w.live(ID, Kind::Review, "working", NOW - 60);
        Record::set_restarted(&mut w.conn, &ID.parse().unwrap(), true).unwrap();
        w.gone_on_end();

        let mut mocks = Mocks::default();
        fake_facts(&mut mocks.host);
        mocks
            .host
            .expect_review()
            .times(1)
            .returning(|_, _, _, _, _, _| prw_core::githost::Wrote::Done("9001".into()));
        mocks
            .host
            .expect_fold_old_reviews()
            .times(1)
            .returning(|_, _, _| Ok(()));

        w.sessions
            .expect_start()
            .times(1)
            .returning(|_, _, _, _| Ok(()));

        let id = w.ctx(|state_dir, sessions, programs, ctx| {
            ReviewParts {
                host: Some(&mocks.host),
                ..mocks.reviews(state_dir, sessions, programs)
            }
            .start()
            .begin_as_in(&DirectCtx::on(ctx), KEY, true)
            .unwrap()
        });

        assert_eq!(id.as_deref(), Some(ID));
        let claim = crate::claim::Claim::held(&w.conn, KEY, NOW)
            .unwrap()
            .unwrap();
        assert_eq!(claim.session, ID);
        let lock = crate::lock::Lock::get(&w.conn, KEY).unwrap().unwrap();
        assert_eq!(lock.session, ID);
    }

    #[test]
    fn begin_rebinds_claim_and_lock_when_launcher_allocates_another_id() {
        let mut w = World::new("pre-lock-rebind-id");
        setup_launch(&mut w, false);
        let db_path = w.state_dir().db();

        let mut mocks = Mocks::default();
        fake_facts(&mut mocks.host);
        mocks
            .host
            .expect_review()
            .times(1)
            .returning(move |_, _, _, _, _, _| {
                let mut conn = prw_store::store::open(&db_path).unwrap();
                let sid: prw_types::SessionId = ID.parse().unwrap();
                let concurrent = Record {
                    kind: Kind::Review,
                    pr: KEY.into(),
                    host: Some(sid.clone()),
                    since: NOW - 10,
                    began: NOW - 10,
                    state: "starting".into(),
                    ..Record::new(sid.clone())
                };
                Record::claim(&mut conn, &concurrent, false).unwrap();
                Record::set_state(&mut conn, &sid, prw_sessions::Session::Ended).unwrap();
                prw_core::githost::Wrote::Done("9001".into())
            });
        mocks
            .host
            .expect_fold_old_reviews()
            .times(1)
            .returning(|_, _, _| Ok(()));

        w.sessions
            .expect_start()
            .times(1)
            .returning(|_, _, _, _| Ok(()));
        w.gone_on_end();

        let id = w
            .ctx(|state_dir, sessions, programs, ctx| {
                ReviewParts {
                    host: Some(&mocks.host),
                    ..mocks.reviews(state_dir, sessions, programs)
                }
                .start()
                .begin(ctx, KEY)
                .unwrap()
            })
            .unwrap();

        assert_eq!(id, "orders-301-review-2");
        let claim = crate::claim::Claim::held(&w.conn, KEY, NOW)
            .unwrap()
            .unwrap();
        assert_eq!(claim.session, id);
        let lock = crate::lock::Lock::get(&w.conn, KEY).unwrap().unwrap();
        assert_eq!(lock.session, id);
    }

    #[test]
    fn plan_checks_workers_and_holds_once_across_multiple_queued_prs() {
        let mut w = World::new("plan-once");
        std::env::set_var("CLAUDE_CONFIG_DIR", w.dir.join("claude"));
        prw_core::config::Settings::put(
            &w.state_dir(),
            &["usage", "read"],
            serde_json::json!(true),
        )
        .unwrap();
        w.live("orders-99-review", Kind::Review, "idle", NOW - 60);
        w.sessions
            .expect_info()
            .times(1)
            .returning(|_| Ok(serde_json::json!({"attached": false})));
        for key in ["orders#301", "orders#302", "orders#303"] {
            let picture = Picture {
                key: key.into(),
                head: "aaaa001".parse().ok(),
                ..Picture::default()
            };
            prw_store::keep::Keep::on(&w.conn)
                .put_picture(
                    prw_pr::engine::PR,
                    key,
                    NOW,
                    &serde_json::to_string(&picture).unwrap(),
                )
                .unwrap();
            w.ctx(|_, _, _, ctx| {
                ReviewPass::of(key)
                    .advance(ctx, PassEvent::Queue, Who::App)
                    .unwrap();
                Entry {
                    at: NOW - 1000,
                    event_at: NOW - 1000,
                    ..Entry::default()
                }
                .put(ctx.conn, key)
                .unwrap();
            });
        }
        let mut mocks = Mocks::default();
        mocks
            .claude
            .expect_plan()
            .times(1)
            .returning(|| Err(PlanError::NoNetwork));
        let (_, due) = w.ctx(|state_dir, sessions, programs, ctx| {
            mocks
                .reviews(state_dir, sessions, programs)
                .start()
                .plan(ctx)
                .unwrap()
        });
        assert_eq!(due.len(), 3);
    }

    #[test]
    fn a_queue_step_checks_usage_holds_before_its_own_span_starts() {
        let mut w = World::new("step-usage-outside-span");
        std::env::set_var("CLAUDE_CONFIG_DIR", w.dir.join("claude"));
        prw_core::config::Settings::put(
            &w.state_dir(),
            &["usage", "read"],
            serde_json::json!(true),
        )
        .unwrap();
        w.watched();
        w.queued();
        Entry {
            at: NOW - 100,
            ..Entry::default()
        }
        .put(&mut w.conn, KEY)
        .unwrap();
        switched(&w, false);
        let mut mocks = Mocks::default();
        mocks.claude.expect_plan().times(1).returning(|| {
            assert_ne!(
                tracing::Span::current()
                    .metadata()
                    .map(tracing::Metadata::name),
                Some("queue.step"),
            );
            Err(PlanError::NoNetwork)
        });
        let lines = w.ctx(|state_dir, sessions, programs, ctx| {
            let (stepped, lines) = prw_core::spans::Spans::caught(state_dir, || {
                mocks
                    .reviews(state_dir, sessions, programs)
                    .start()
                    .next(ctx)
            });
            stepped.unwrap();
            lines
        });
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0]["span"], "queue.step");
        assert_eq!(lines[0]["ok"], true);
    }

    #[test]
    fn other_ready_probing_does_not_clobber_primary_claude_wait() {
        use crate::sessionworld::{World, NOW};
        use prw_usage::agy::SourceId;
        use prw_usage::held::Held;

        let mut w = World::new("other-ready-no-clobber");
        let state_dir = w.state_dir();
        let empty_bin = w.dir.join("empty-bin");
        std::fs::create_dir_all(&empty_bin).unwrap();
        let prev_path = std::env::var_os("PATH");
        let prev_places = std::env::var_os("PRW_PLACES");
        std::env::set_var("PATH", &empty_bin);
        std::env::set_var("PRW_PLACES", &empty_bin);
        prw_core::cli::providers::Providers::clear_cache();

        Settings::put(
            &state_dir,
            &["sessions", "usage_fallback"],
            serde_json::json!(true),
        )
        .unwrap();
        Settings::put(
            &state_dir,
            &["usage", "mode"],
            serde_json::json!("calendar"),
        )
        .unwrap();
        Settings::put(&state_dir, &["usage", "points"], serde_json::json!(10)).unwrap();
        prw_store::keep::Keep::on(&w.conn)
            .note_put(
                "usage-agy",
                "pools",
                &serde_json::json!({
                    "at": NOW,
                    "pools": [{"source": "agy-claude", "week": 95.0, "week_reset": NOW + 86_400, "window": null, "window_reset": null, "at": NOW}]
                })
                .to_string(),
            )
            .unwrap();
        Held::put_wait(
            &mut w.conn,
            SourceId::Claude,
            "review",
            "pace gate",
            NOW + 600,
        )
        .unwrap();

        let mocks = Mocks::default();
        let ready = w.ctx(|sd, sessions, programs, ctx| {
            let start = mocks.reviews(sd, sessions, programs).start();
            RoundHolds::other_ready(
                &start,
                ctx,
                &Settings::of(sd),
                prw_core::cli::Cli::Claude,
                &[],
            )
            .unwrap()
        });
        match prev_path {
            Some(v) => std::env::set_var("PATH", v),
            None => std::env::remove_var("PATH"),
        }
        match prev_places {
            Some(v) => std::env::set_var("PRW_PLACES", v),
            None => std::env::remove_var("PRW_PLACES"),
        }
        prw_core::cli::providers::Providers::clear_cache();

        assert!(!ready);
        assert!(Held::waiting_for(&w.conn, SourceId::Claude, "review", NOW).is_some());
        assert_eq!(
            Held::waiting_for(&w.conn, SourceId::AgyClaude, "review", NOW),
            None
        );
    }

    #[test]
    fn login_resolution_follows_account_presence() {
        for (name, host_name, resolve_login) in [
            ("start-no-acc", "rv-start-no-acc.example.test", false),
            ("start-with-acc", "rv-start-with-acc.example.test", true),
        ] {
            let mut w = World::new(name);
            setup_launch(&mut w, false);
            let cfg = serde_json::json!({
                "notifications": false,
                "repos": [{"repo": "acme/orders", "name": "orders", "host": host_name}]
            });
            std::fs::write(w.state_dir().config(), cfg.to_string()).unwrap();

            let mut mocks = Mocks::default();
            fake_facts(&mut mocks.host);
            mocks
                .host
                .expect_review()
                .times(1)
                .returning(|_, _, _, _, _, _| prw_core::githost::Wrote::Done("9001".into()));
            mocks
                .host
                .expect_fold_old_reviews()
                .times(1)
                .returning(|_, _, _| Ok(()));
            if resolve_login {
                mocks
                    .host
                    .expect_login()
                    .withf(move |h| h == host_name)
                    .times(1)
                    .returning(|_| Ok("me".parse().unwrap()));
            } else {
                mocks.host.expect_login().never();
            }
            w.sessions
                .expect_start()
                .times(1)
                .returning(|_, _, _, _| Ok(()));
            w.gone_on_end();
            let id = w.ctx(|state_dir, sessions, programs, ctx| {
                ReviewParts {
                    host: Some(&mocks.host),
                    resolve_login,
                    ..mocks.reviews(state_dir, sessions, programs)
                }
                .start()
                .begin(ctx, KEY)
                .unwrap()
            });
            assert!(id.is_some());
        }
    }

    #[test]
    fn teammate_review_gate_hold_sets_waiting_for_gate_and_resumes() {
        use prw_core::plan::Plan;

        let mut w = World::new("review-gate-hold");
        setup_launch(&mut w, false);
        let reopen = NOW + 3600;
        std::env::set_var("PRW_NOW", clock::stamp(NOW));
        Settings::put(
            &w.state_dir(),
            &["sessions", "cli"],
            serde_json::json!("claude"),
        )
        .unwrap();
        Settings::put(
            &w.state_dir(),
            &["sessions", "usage_fallback"],
            serde_json::json!(false),
        )
        .unwrap();
        Settings::put(&w.state_dir(), &["usage", "read"], serde_json::json!(true)).unwrap();
        Settings::put(
            &w.state_dir(),
            &["usage", "stop_window"],
            serde_json::json!(90),
        )
        .unwrap();
        Entry {
            at: NOW - 100,
            ..Entry::default()
        }
        .put(&mut w.conn, KEY)
        .unwrap();

        let mut closed = Mocks::default();
        closed.notifier.expect_send().returning(|_, _| ());
        closed.claude.expect_plan().returning(move || {
            Ok(Plan {
                week: 95.0,
                week_reset: clock::stamp(reopen),
                window: Some(95.0),
                window_reset: Some(clock::stamp(reopen)),
                kind: None,
            })
        });
        w.ctx(|sd, sessions, programs, ctx| {
            closed
                .reviews(sd, sessions, programs)
                .start()
                .next(ctx)
                .unwrap();
        });
        let holds = Hold::kept(&w.conn, KEY).unwrap();
        assert!(holds.iter().any(|h| h.reason == Reason::Usage));
        let note = prw_store::keep::Keep::on(&w.conn)
            .note_get(crate::start::REVIEW_GATE, KEY)
            .unwrap()
            .expect("review-gate note kept");
        let parsed: serde_json::Value = serde_json::from_str(&note).unwrap();
        assert_eq!(parsed["resume_to"], "reviewing_now");
        assert_eq!(parsed["until"], reopen);

        let rules = Rules::read(&w.state_dir());
        let manual_entry = Entry {
            at: NOW - 100,
            asked: Some(1),
            ..Entry::default()
        };
        let manual_holds = StartRule::holds_for_entry(
            &RoundHoldsSnap {
                now: NOW,
                plan_reset: None,
                agy_reset: None,
                usage_held: Some((reopen, "5 h stop".into())),
                day_started: None,
                other_ready: false,
            },
            &rules,
            &manual_entry,
        );
        assert!(
            !manual_holds.iter().any(|h| h.reason == Reason::Usage),
            "Review now bypasses local usage gate"
        );

        let later = NOW + 600;
        std::env::set_var("PRW_NOW", clock::stamp(later));
        prw_store::keep::Keep::on(&w.conn)
            .note_del("usage-plan", "last")
            .unwrap();
        let mut open = Mocks::default();
        open.claude.expect_plan().returning(move || {
            Ok(Plan {
                week: 10.0,
                week_reset: clock::stamp(reopen),
                window: Some(10.0),
                window_reset: Some(clock::stamp(reopen)),
                kind: None,
            })
        });
        w.sessions
            .expect_start()
            .times(1)
            .returning(|_, _, _, _| Ok(()));
        w.gone_on_end();
        w.ctx(|sd, sessions, programs, ctx| {
            open.reviews(sd, sessions, programs)
                .start()
                .next(ctx)
                .unwrap();
        });
        assert_eq!(
            prw_store::keep::Keep::on(&w.conn)
                .note_get(crate::start::REVIEW_GATE, KEY)
                .unwrap(),
            None
        );
        std::env::remove_var("PRW_NOW");
    }

    #[test]
    fn sync_gate_does_not_overwrite_non_review_pr_gate_resume_to() {
        use prw_core::plan::Plan;
        use prw_pr::engine::PrGate;
        use prw_pr::pr::Pr;
        use prw_pr::request::PullRequest;

        let mut w = World::new("sync-gate-keep-fixing");
        setup_launch(&mut w, true);
        let reopen = NOW + 3600;
        std::env::set_var("PRW_NOW", clock::stamp(NOW));
        Settings::put(
            &w.state_dir(),
            &["sessions", "cli"],
            serde_json::json!("claude"),
        )
        .unwrap();
        Settings::put(
            &w.state_dir(),
            &["sessions", "usage_fallback"],
            serde_json::json!(false),
        )
        .unwrap();
        Settings::put(&w.state_dir(), &["usage", "read"], serde_json::json!(true)).unwrap();
        Settings::put(
            &w.state_dir(),
            &["usage", "stop_window"],
            serde_json::json!(90),
        )
        .unwrap();
        w.ctx(|_, _, _, ctx| {
            let pr = PullRequest::load(ctx, KEY).unwrap();
            pr.enter(ctx, Pr::Fixing, Who::App, "has findings").unwrap();
            let pr = PullRequest::load(ctx, KEY).unwrap();
            pr.hold_for_gate(ctx, Pr::Fixing, "5 h stop", reopen)
                .unwrap();
        });
        Entry {
            at: NOW - 100,
            mine: true,
            ..Entry::default()
        }
        .put(&mut w.conn, KEY)
        .unwrap();

        let mut closed = Mocks::default();
        closed.notifier.expect_send().returning(|_, _| ());
        closed.claude.expect_plan().returning(move || {
            Ok(Plan {
                week: 95.0,
                week_reset: clock::stamp(reopen + 600),
                window: Some(95.0),
                window_reset: Some(clock::stamp(reopen + 600)),
                kind: None,
            })
        });
        w.ctx(|sd, sessions, programs, ctx| {
            closed
                .reviews(sd, sessions, programs)
                .start()
                .next(ctx)
                .unwrap();
        });

        let gate = PrGate::read(&w.conn, KEY)
            .unwrap()
            .expect("pr-gate preserved");
        assert_eq!(gate.resume_to, "fixing");
        std::env::remove_var("PRW_NOW");
    }

    #[test]
    fn drop_queued_leaves_waiting_for_gate_for_own_pr_in_review() {
        use prw_pr::engine::PrGate;
        use prw_pr::pr::Pr;
        use prw_pr::request::PullRequest;

        let mut w = World::new("drop-queued-leaves-gate");
        setup_launch(&mut w, true);
        let reopen = NOW + 3600;
        Entry {
            at: NOW - 100,
            mine: true,
            ..Entry::default()
        }
        .put(&mut w.conn, KEY)
        .unwrap();
        w.ctx(|_, _, _, ctx| {
            let pr = PullRequest::load(ctx, KEY).unwrap();
            pr.hold_for_gate(ctx, Pr::InReview, "5 h stop", reopen)
                .unwrap();
        });
        assert_eq!(
            w.ctx(|_, _, _, ctx| PullRequest::load(ctx, KEY).unwrap().state()),
            Pr::WaitingForGate
        );

        w.ctx(|_, _, _, ctx| crate::act::Act::drop_queued(ctx, KEY).unwrap());

        assert_eq!(
            w.ctx(|_, _, _, ctx| PullRequest::load(ctx, KEY).unwrap().state()),
            Pr::InReview
        );
        assert_eq!(PrGate::read(&w.conn, KEY).unwrap(), None);
    }

    #[test]
    fn start_one_gate_hold_preserves_non_usage_holds_and_logs_write_errors() {
        use prw_core::plan::Plan;

        let mut w = World::new("start-one-gate-holds");
        setup_launch(&mut w, false);
        let reopen = NOW + 3600;
        std::env::set_var("PRW_NOW", clock::stamp(NOW));
        Settings::put(
            &w.state_dir(),
            &["sessions", "cli"],
            serde_json::json!("claude"),
        )
        .unwrap();
        Settings::put(
            &w.state_dir(),
            &["sessions", "usage_fallback"],
            serde_json::json!(false),
        )
        .unwrap();
        Settings::put(&w.state_dir(), &["usage", "read"], serde_json::json!(true)).unwrap();
        Settings::put(
            &w.state_dir(),
            &["usage", "stop_window"],
            serde_json::json!(90),
        )
        .unwrap();
        Entry {
            at: NOW - 100,
            ..Entry::default()
        }
        .put(&mut w.conn, KEY)
        .unwrap();
        let existing = Hold {
            reason: Reason::Hours,
            since: NOW - 300,
            until: Some(NOW + 1800),
            limit: None,
        };
        Hold::put(&mut w.conn, KEY, vec![existing.clone()]).unwrap();
        let mut mocks = Mocks::default();
        fake_facts(&mut mocks.host);
        mocks.notifier.expect_send().returning(|_, _| ());
        mocks.claude.expect_plan().returning(move || {
            Ok(Plan {
                week: 95.0,
                week_reset: clock::stamp(reopen),
                window: Some(95.0),
                window_reset: Some(clock::stamp(reopen)),
                kind: None,
            })
        });
        let started = w.ctx(|sd, sessions, programs, ctx| {
            mocks
                .reviews(sd, sessions, programs)
                .start()
                .start_one(ctx, KEY, false)
        });
        assert!(!started);
        let holds = Hold::kept(&w.conn, KEY).unwrap();
        assert!(
            holds.iter().any(|h| h.reason == Reason::Hours),
            "existing non-usage hold must be preserved: {holds:?}"
        );
        assert!(
            holds.iter().any(|h| h.reason == Reason::Usage),
            "usage hold must be added: {holds:?}"
        );

        prw_store::testhelp::TestDb::refuse_inserts_of(
            &w.state_dir().db(),
            "serve",
            "note:review-gate:%",
            "disk full",
        )
        .unwrap();
        prw_store::testhelp::TestDb::refuse_updates_of(
            &w.state_dir().db(),
            "serve",
            "note:review-gate:%",
            "disk full",
        )
        .unwrap();
        let (_, logged) = prw_core::log::captured(|| {
            w.ctx(|sd, sessions, programs, ctx| {
                mocks
                    .reviews(sd, sessions, programs)
                    .start()
                    .start_one(ctx, KEY, false)
            })
        });
        assert!(
            logged
                .iter()
                .any(|line| line.contains("hold review for gate")),
            "sync_gate write error must be logged: {logged:?}"
        );
        std::env::remove_var("PRW_NOW");
    }
}
