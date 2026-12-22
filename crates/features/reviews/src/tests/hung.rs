use super::*;
use crate::rules::pass::ByHand;
use crate::runs::Runs;
use crate::sessionworld::{World, KEY, NOW, PR_UNREAD};
use prw_core::session::Kind as SessionKind;
use prw_pr::picture::Picture;

const ID: &str = "orders-301-review";

fn claimed(w: &mut World) {
    Claim::take(&mut w.conn, KEY, &Claim::new(ID, "h301", "ann", NOW), false).unwrap();
}

#[test]
fn a_hung_pass_ends_its_session_once_and_lets_go_of_its_claims() {
    let mut w = World::new("hung");
    w.running(ID);
    w.live(ID, SessionKind::Review, "idle", NOW - 900);
    claimed(&mut w);
    w.gone_on_end();
    w.ends(ID, 1);
    w.ctx(|state_dir, sessions, programs, ctx| {
        Hung::of(state_dir, sessions, programs)
            .end_running(ctx, KEY, PassEvent::Hung, Who::App, StopCause::NoAnswer)
            .unwrap();
        assert_eq!(
            ReviewPass::of(KEY).state(ctx).unwrap().as_deref(),
            Some("queued")
        );
    });
    assert_eq!(
        Record::get(&w.conn, &ID.parse().unwrap())
            .unwrap()
            .unwrap()
            .state,
        "ended"
    );
    assert_eq!(
        Claim::of_session(&w.conn, ID).unwrap(),
        Vec::<String>::new()
    );
}

#[test]
fn a_pass_whose_session_ended_already_ends_no_session() {
    let mut w = World::new("gone");
    w.running(ID);
    w.live(ID, SessionKind::Review, "ended", NOW - 900);
    w.ends(ID, 0);
    w.ctx(|state_dir, sessions, programs, ctx| {
        Hung::of(state_dir, sessions, programs)
            .end_running(ctx, KEY, PassEvent::Stop, Who::You, StopCause::StopPressed)
            .unwrap();
    });
}

fn with_lock(w: &mut World) {
    Lock {
        id: "9001".into(),
        session: ID.into(),
        head: "abc123".into(),
        step: 3,
        began: NOW - 600,
        at: NOW - 120,
        ..Lock::default()
    }
    .put(&mut w.conn, KEY)
    .unwrap();
}

fn kept_stop(w: &World) -> (Option<StopCause>, bool) {
    let lock = Lock::get(&w.conn, KEY).unwrap().unwrap();
    (lock.stop, lock.again)
}

fn starts_again(w: &mut World, session: &str) {
    w.ctx(|_, _, _, ctx| {
        let pass = ReviewPass::of(KEY);
        pass.advance(ctx, PassEvent::Start, Who::App).unwrap();
        pass.started(ctx, ID, ByHand::No).unwrap();
    });
    w.conn
        .write(|tx| {
            tx.exec(
                "UPDATE sessions SET state = ?2 WHERE id = ?1",
                [ID, session],
            )
        })
        .unwrap();
}

#[test]
fn a_time_limit_stop_says_on_the_lock_whether_the_pass_is_tried_again() {
    let mut w = World::new("limit-retry");
    w.watched();
    w.running(ID);
    w.live(ID, SessionKind::Review, "working", NOW - 60);
    with_lock(&mut w);
    w.gone_on_end();
    w.ends(ID, 2);
    w.ctx(|state_dir, sessions, programs, ctx| {
        ctx.now = NOW + 4 * 3600;
        Hung::of(state_dir, sessions, programs).run(ctx).unwrap();
    });
    assert_eq!(kept_stop(&w), (Some(StopCause::TimeLimit), true));

    starts_again(&mut w, "working");
    w.ctx(|state_dir, sessions, programs, ctx| {
        ctx.now = NOW + 4 * 3600;
        Hung::of(state_dir, sessions, programs).run(ctx).unwrap();
    });
    assert_eq!(kept_stop(&w), (Some(StopCause::TimeLimit), false));
}

#[test]
fn a_review_past_its_time_limit_is_tried_again_when_its_pr_cannot_be_read() {
    for sql in PR_UNREAD {
        let mut w = World::new("limit-pr-unread");
        w.watched();
        w.running(ID);
        w.live(ID, SessionKind::Review, "working", NOW - 60);
        with_lock(&mut w);
        w.gone_on_end();
        w.ends(ID, 1);
        w.pr_unread(sql);
        let state = w.ctx(|state_dir, sessions, programs, ctx| {
            ctx.now = NOW + 4 * 3600;
            Hung::of(state_dir, sessions, programs).run(ctx).unwrap();
            ReviewPass::of(KEY).state(ctx).unwrap()
        });
        assert_eq!(state.as_deref(), Some("queued"), "{sql}");
        let entry = Entry::get(&w.conn, KEY).unwrap();
        let entry = entry.unwrap();
        assert!(entry.retry, "{sql}");
        assert_eq!(entry.head, "abc1230", "{sql}");
        assert_eq!(kept_stop(&w), (Some(StopCause::TimeLimit), true), "{sql}");
    }
}

#[test]
fn an_idle_stop_says_on_the_lock_whether_the_pass_is_tried_again() {
    let mut w = World::new("idle-stop");
    w.watched();
    w.running(ID);
    w.live(ID, SessionKind::Review, "idle", NOW - 7200);
    with_lock(&mut w);
    w.gone_on_end();
    w.ends(ID, 2);
    w.ctx(|state_dir, sessions, programs, ctx| {
        Hung::of(state_dir, sessions, programs).run(ctx).unwrap();
    });
    assert_eq!(kept_stop(&w), (Some(StopCause::NoAnswer), true));

    starts_again(&mut w, "idle");
    w.ctx(|state_dir, sessions, programs, ctx| {
        Hung::of(state_dir, sessions, programs).run(ctx).unwrap();
    });
    assert_eq!(kept_stop(&w), (Some(StopCause::NoAnswer), false));
}

#[test]
fn a_lock_kept_by_an_older_version_is_read_with_its_time_limit() {
    for word in ["TimeLimit", "TimeLimitRetry", "TimeLimitFinal"] {
        let w = World::new("limit-older-lock");
        let kept = serde_json::json!({"id": "9001", "session": ID, "stop": word});
        prw_store::keep::Keep::on(&w.conn)
            .note_put("review-lock", KEY, &kept.to_string())
            .unwrap();
        assert_eq!(kept_stop(&w), (Some(StopCause::TimeLimit), false), "{word}");
    }
}

#[test]
fn any_stop_but_yours_is_tried_once() {
    let mut w = World::new("any-stop-once");
    w.watched();
    w.running(ID);
    w.live(ID, SessionKind::Review, "working", NOW - 60);
    w.gone_on_end();
    w.ends(ID, 2);
    w.ctx(|state_dir, sessions, programs, ctx| {
        Runs::begin(ctx, KEY, ID, 1).unwrap();
        Runs::moved(ctx, KEY, 3).unwrap();
        let retried = Hung::of(state_dir, sessions, programs)
            .end_running(ctx, KEY, PassEvent::Hung, Who::App, StopCause::AppError)
            .unwrap();
        assert!(retried, "first non-Stop stop retries once");
        assert_eq!(
            ReviewPass::of(KEY).state(ctx).unwrap().as_deref(),
            Some("queued")
        );
        let pass = ReviewPass::of(KEY);
        pass.advance(ctx, PassEvent::Start, Who::App).unwrap();
        pass.started(ctx, ID, ByHand::No).unwrap();
        Runs::begin(ctx, KEY, ID, 1).unwrap();
        Runs::moved(ctx, KEY, 6).unwrap();
    });
    w.conn
        .write(|tx| tx.exec("UPDATE sessions SET state = 'working' WHERE id = ?1", [ID]))
        .unwrap();
    w.ctx(|state_dir, sessions, programs, ctx| {
        ctx.now = NOW + 60;
        let retried = Hung::of(state_dir, sessions, programs)
            .end_running(ctx, KEY, PassEvent::Hung, Who::App, StopCause::AppError)
            .unwrap();
        assert!(!retried, "second stop at same head does not retry");
        assert_eq!(
            ReviewPass::of(KEY).state(ctx).unwrap().as_deref(),
            Some("ended")
        );
    });
    let runs = Runs::list(&w.conn, KEY).unwrap();
    assert_eq!(runs.len(), 2, "{runs:?}");
    assert_eq!(runs[0]["outcome"], "stopped");
    assert!(runs[0]["why"].as_str().unwrap_or("").contains("Verdict"));
    assert!(runs[1]["why"].as_str().unwrap_or("").contains("Code"));
}

#[test]
fn your_stop_is_not_tried_again() {
    let mut w = World::new("your-stop-no-retry");
    w.watched();
    w.running(ID);
    w.live(ID, SessionKind::Review, "working", NOW - 60);
    w.gone_on_end();
    w.ends(ID, 1);
    w.ctx(|state_dir, sessions, programs, ctx| {
        let retried = Hung::of(state_dir, sessions, programs)
            .end_running(ctx, KEY, PassEvent::Stop, Who::You, StopCause::StopPressed)
            .unwrap();
        assert!(!retried);
        assert_eq!(
            ReviewPass::of(KEY).state(ctx).unwrap().as_deref(),
            Some("ended")
        );
    });
}

fn its_record_unreadable_once_told_to_end(w: &mut World) {
    let dir = w.dir.clone();
    w.sessions
        .expect_end()
        .with(mockall::predicate::eq(
            ID.parse::<prw_types::SessionId>().unwrap(),
        ))
        .times(1)
        .returning(move |_| {
            prw_store::store::open(&StateDir::new(&dir).db())
                .unwrap()
                .write(|tx| tx.exec("UPDATE sessions SET kind = 'unread' WHERE id = ?1", [ID]))
                .unwrap();
            Ok(())
        });
}

#[test]
fn a_stop_whose_session_close_fails_says_so_and_the_next_reap_ends_the_session() {
    let mut w = World::new("close-fails");
    w.watched();
    w.running(ID);
    w.live(ID, SessionKind::Review, "working", NOW - 60);
    claimed(&mut w);
    w.gone_on_end();
    its_record_unreadable_once_told_to_end(&mut w);
    w.ctx(|state_dir, sessions, programs, ctx| {
        let ended = Hung::of(state_dir, sessions, programs).end_running(
            ctx,
            KEY,
            PassEvent::Stop,
            Who::You,
            StopCause::StopPressed,
        );
        assert!(ended.is_err());
        assert_eq!(
            ReviewPass::of(KEY).state(ctx).unwrap().as_deref(),
            Some("ended")
        );
    });
    assert_eq!(
        Claim::of_session(&w.conn, ID).unwrap(),
        Vec::<String>::new()
    );
    w.conn
        .write(|tx| tx.exec("UPDATE sessions SET kind = 'review' WHERE id = ?1", [ID]))
        .unwrap();
    let sid = ID.parse().unwrap();
    assert_eq!(
        Record::get(&w.conn, &sid).unwrap().unwrap().state,
        "working"
    );
    w.ctx(|state_dir, sessions, programs, ctx| {
        End::of(state_dir, sessions, programs)
            .reap(ctx.conn)
            .unwrap();
    });
    assert_eq!(Record::get(&w.conn, &sid).unwrap().unwrap().state, "ended");
}

#[test]
fn a_short_pass_is_not_tried_again() {
    let mut w = World::new("short-no-retry");
    w.watched();
    w.running(ID);
    w.live(ID, SessionKind::Review, "idle", NOW - 7200);
    prw_store::keep::Keep::on(&w.conn)
        .note_put(prw_pr::engine::PASS_SHORT, KEY, "conflict\th301")
        .unwrap();
    w.gone_on_end();
    w.ends(ID, 1);
    w.ctx(|state_dir, sessions, programs, ctx| {
        Hung::of(state_dir, sessions, programs).run(ctx).unwrap();
        assert_eq!(
            ReviewPass::of(KEY).state(ctx).unwrap().as_deref(),
            Some("ended")
        );
        let head = ctx.picture(KEY).unwrap().head_str().to_string();
        assert!(!crate::stops::Stops::waits(ctx.conn, KEY, &head).unwrap());
    });
    assert_eq!(Runs::list(&w.conn, KEY).unwrap().len(), 0);
}

#[test]
fn a_pr_stopped_twice_waits() {
    use crate::act::Act;
    use crate::sessionworld::Mocks;
    use prw_core::config::Settings;
    use prw_store::check::{AutoBranch, AutoWork, Round};

    let mut w = World::new("stopped-twice-waits");
    w.watched();
    let state_dir = w.state_dir();
    Settings::put(&state_dir, &["auto_review", "on"], serde_json::json!(true)).unwrap();
    Settings::put(
        &state_dir,
        &["working_hours", "on"],
        serde_json::json!(false),
    )
    .unwrap();
    w.ctx(|_, _, _, ctx| {
        prw_pr::request::PullRequest::first_seen(
            ctx,
            KEY,
            prw_pr::event::PrEvent::SeenOpen,
            prw_pr::pr::Pr::WaitsForApproval,
        )
        .unwrap();
        let pass = ReviewPass::of(KEY);
        pass.queue(ctx).unwrap();
        pass.advance(ctx, PassEvent::Start, Who::App).unwrap();
        pass.started(ctx, ID, ByHand::No).unwrap();
    });
    w.live(ID, SessionKind::Review, "working", NOW - 60);
    w.gone_on_end();
    w.ends(ID, 2);
    w.ctx(|state_dir, sessions, programs, ctx| {
        Hung::of(state_dir, sessions, programs)
            .end_running(ctx, KEY, PassEvent::Hung, Who::App, StopCause::AppError)
            .unwrap();
        let pass = ReviewPass::of(KEY);
        pass.advance(ctx, PassEvent::Start, Who::App).unwrap();
        pass.started(ctx, ID, ByHand::No).unwrap();
    });
    w.conn
        .write(|tx| tx.exec("UPDATE sessions SET state = 'working' WHERE id = ?1", [ID]))
        .unwrap();
    w.ctx(|state_dir, sessions, programs, ctx| {
        ctx.now = NOW + 60;
        Hung::of(state_dir, sessions, programs)
            .end_running(ctx, KEY, PassEvent::Hung, Who::App, StopCause::AppError)
            .unwrap();
    });

    let mocks = Mocks::default();
    w.sessions
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Ok(()));
    let mut found: () = ();
    let mut run_act = |w: &mut World, now: i64| {
        let mut round = Round {
            state_dir: &state_dir,
            conn: &mut w.conn,
            registry: &w.reg,
            now,
            settings: prw_core::config::Settings::of(&state_dir),
            auto_work: AutoWork {
                fix: false,
                push: false,
            },
            auto_branch: AutoBranch {
                merge: false,
                rebase: false,
            },
            repos: &[],
            failed: &[],
            cut_prs: &[],
            left_behind: Vec::new(),
            main_shas: Round::no_shas(),
            jira_me: None,
            jira_updated: None,
            pictures: &(),
            found: &mut found,
        };
        let parts = crate::parts::ReviewParts {
            include_mine: true,
            ..mocks.reviews(&state_dir, &w.sessions, &w.programs)
        };
        Act::run(&mut round, &parts);
    };

    run_act(&mut w, NOW + 120);
    w.ctx(|_, _, _, ctx| {
        assert_eq!(
            ReviewPass::of(KEY).state(ctx).unwrap().as_deref(),
            Some("ended"),
            "stopped twice must wait at the same head"
        );
    });

    w.picture(&Picture {
        key: KEY.into(),
        head: "def4560".parse().ok(),
        ..Picture::default()
    });
    run_act(&mut w, NOW + 180);
    w.ctx(|_, _, _, ctx| {
        assert_eq!(
            ReviewPass::of(KEY).state(ctx).unwrap().as_deref(),
            Some("running"),
            "new head starts a new pass"
        );
    });
}

#[test]
fn retry_preserves_news_and_by_hand_for_same_head_pass() {
    let mut w = World::new("retry-preserves-news-by-hand");
    w.watched();
    w.running(ID);
    w.live(ID, SessionKind::Review, "working", NOW - 60);
    let since = prw_pr::picture::Mark {
        at: "2026-12-15T00:00:00Z".into(),
        ..prw_pr::picture::Mark::default()
    };
    w.ctx(|_, _, _, ctx| {
        let pass = ReviewPass::of(KEY);
        pass.started(ctx, ID, ByHand::First).unwrap();
        pass.news_put(ctx, &since).unwrap();
    });
    w.gone_on_end();
    w.ends(ID, 1);
    w.ctx(|state_dir, sessions, programs, ctx| {
        let retried = Hung::of(state_dir, sessions, programs)
            .end_running(ctx, KEY, PassEvent::Hung, Who::App, StopCause::NoAnswer)
            .unwrap();
        assert!(retried);
        let pass = ReviewPass::of(KEY);
        assert_eq!(pass.state(ctx).unwrap().as_deref(), Some("queued"));
        assert_eq!(pass.news(ctx).unwrap(), Some(since));
        let entry = crate::queue::Entry::get(ctx.conn, KEY).unwrap().unwrap();
        assert!(entry.retry);
        assert!(entry.asked.is_some());
    });
}

#[test]
fn a_stop_that_cannot_read_the_session_ends_nothing() {
    use prw_store::testhelp::TestDb;

    let mut w = World::new("unread-stop");
    w.watched();
    w.running(ID);
    w.live(ID, SessionKind::Review, "working", NOW - 60);
    w.ends(ID, 0);
    let db = w.state_dir().db();
    TestDb::rename_table(&db, "sessions", "sessions_gone").unwrap();
    let ended = w.ctx(|state_dir, sessions, programs, ctx| {
        assert_eq!(
            ReviewPass::of(KEY).session(ctx).unwrap().as_deref(),
            Some(ID)
        );
        Hung::of(state_dir, sessions, programs).end_running(
            ctx,
            KEY,
            PassEvent::Stop,
            Who::You,
            StopCause::StopPressed,
        )
    });
    TestDb::rename_table(&db, "sessions_gone", "sessions").unwrap();

    assert!(ended.is_err(), "{ended:?}");
    w.ctx(|_, _, _, ctx| {
        assert_eq!(
            ReviewPass::of(KEY).state(ctx).unwrap().as_deref(),
            Some("running")
        );
    });
    assert_eq!(
        Record::get(&w.conn, &ID.parse().unwrap())
            .unwrap()
            .unwrap()
            .state,
        "working"
    );
}

#[test]
fn a_stopped_review_lets_its_pr_go_before_its_session_is_told_to_end() {
    use std::sync::{Arc, Mutex};

    let mut w = World::new("let-go-first");
    w.watched();
    w.running(ID);
    w.live(ID, SessionKind::Review, "working", NOW - 60);
    claimed(&mut w);
    w.gone_on_end();
    let seen = Arc::new(Mutex::new(None));
    let (dir, seen_at_end) = (w.dir.clone(), Arc::clone(&seen));
    w.sessions.expect_end().times(1).returning(move |_| {
        let conn = prw_store::store::open(&StateDir::new(&dir).db()).unwrap();
        *seen_at_end.lock().unwrap() = Some(Claim::of_session(&conn, ID).unwrap());
        Ok(())
    });
    w.ctx(|state_dir, sessions, programs, ctx| {
        Hung::of(state_dir, sessions, programs)
            .end_running(ctx, KEY, PassEvent::Stop, Who::You, StopCause::StopPressed)
            .unwrap();
    });
    assert_eq!(*seen.lock().unwrap(), Some(Vec::<String>::new()));
}

#[test]
fn a_stopped_review_leaves_the_claim_of_another_session_alone() {
    const OTHER_ID: &str = "orders-301-review-2";
    let mut w = World::new("other-claim");
    w.watched();
    w.running(ID);
    w.live(ID, SessionKind::Review, "working", NOW - 60);
    Claim::take(
        &mut w.conn,
        KEY,
        &Claim::new(OTHER_ID, "h301", "ann", NOW),
        false,
    )
    .unwrap();
    w.gone_on_end();
    w.ends(ID, 1);
    w.ctx(|state_dir, sessions, programs, ctx| {
        Hung::of(state_dir, sessions, programs)
            .end_running(ctx, KEY, PassEvent::Stop, Who::You, StopCause::StopPressed)
            .unwrap();
    });
    assert_eq!(
        Claim::of_session(&w.conn, OTHER_ID).unwrap(),
        vec![KEY.to_string()]
    );
}
