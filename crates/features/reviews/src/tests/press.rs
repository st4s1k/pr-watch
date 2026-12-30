use super::*;
use crate::rules::pass::ByHand;
use crate::sessionworld::{Mocks, World, KEY, NOW};
use mockall::predicate::eq;
use prw_settings::prauto::PrAuto;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

mod could_not_read;
mod goes_on;
mod waiting_look;

const ID: &str = "orders-301-review";

fn pressed(w: &mut World, word: &str) -> Said {
    let mocks = Mocks::default();
    let pr: PrKey = KEY.parse().unwrap();
    w.ctx(|state_dir, sessions, programs, ctx| {
        let press = mocks.reviews(state_dir, sessions, programs).press();
        match word {
            "pause" => press.pause_in(&DirectCtx::on(ctx), &pr),
            "resume" => press.resume_in(&DirectCtx::on(ctx), &pr, false),
            "resume-force" => press.resume_in(&DirectCtx::on(ctx), &pr, true),
            "stop" => press.stop(ctx, &pr),
            "close" => press.close_in(&DirectCtx::on(ctx), &pr),
            "now" => press.now_with(ctx, &pr, false, AskFor::Full),
            "first" => press.now_with(ctx, &pr, false, AskFor::First),
            "now-auto" => press.now_with(ctx, &pr, true, AskFor::Full),
            "auto-off" => press.auto_in(&DirectCtx::on(ctx), &pr, false),
            way => press.busy_in(&DirectCtx::on(ctx), &pr, way, true),
        }
    })
}

fn sent(w: &mut World, text: &'static str) {
    let sid: prw_types::SessionId = ID.parse().unwrap();
    w.sessions
        .expect_send()
        .with(eq(sid), eq(text))
        .times(1)
        .returning(|_, _| Ok(()));
}

fn escaped(w: &mut World) {
    let sid: prw_types::SessionId = ID.parse().unwrap();
    w.sessions
        .expect_press()
        .withf(move |id, keys| *id == sid && keys == b"\x1b")
        .times(1)
        .returning(|_, _| Ok(()));
    w.sessions.expect_send().times(0);
}

fn state(w: &mut World) -> Option<String> {
    w.ctx(|_, _, _, ctx| ReviewPass::of(KEY).state(ctx).unwrap())
}

fn moved(w: &mut World, event: PassEvent, who: Who) {
    w.ctx(|_, _, _, ctx| {
        ReviewPass::of(KEY).advance(ctx, event, who).unwrap();
    });
}

fn refused(said: &Said, line: &str) {
    assert!(!said.ok, "{}", said.message);
    assert!(said.message.ends_with(line), "{}", said.message);
}

#[test]
fn pause_presses_escape_once_without_a_message_and_holds_the_pass() {
    let mut w = World::new("pause");
    w.watched();
    w.running(ID);
    w.live(ID, Kind::Review, "working", NOW - 60);
    escaped(&mut w);
    let said = pressed(&mut w, "pause");
    assert!(said.ok, "{}", said.message);
    assert!(
        said.message
            .ends_with("paused · goes on next, in its own session"),
        "{}",
        said.message
    );
    assert_eq!(state(&mut w).as_deref(), Some("paused"));
    let held = Hold::kept(&w.conn, KEY).unwrap();
    let reasons: Vec<_> = held.iter().map(|hold| hold.reason).collect();
    assert_eq!(reasons, [Reason::Pause]);
}

#[test]
fn auto_off_drops_a_queued_pass_and_leaves_a_running_one() {
    let mut w = World::new("auto-off-queued");
    w.watched();
    w.queued();
    let said = pressed(&mut w, "auto-off");
    assert!(said.ok, "{}", said.message);
    assert_ne!(state(&mut w).as_deref(), Some("queued"));

    let mut w = World::new("auto-off-running");
    w.watched();
    w.running(ID);
    w.live(ID, Kind::Review, "working", NOW - 60);
    let said = pressed(&mut w, "auto-off");
    assert!(said.ok, "{}", said.message);
    assert_eq!(state(&mut w).as_deref(), Some("running"));
}

#[test]
fn pause_with_no_running_review_is_refused() {
    let mut w = World::new("pause-none");
    w.watched();
    w.queued();
    let said = pressed(&mut w, "pause");
    refused(&said, "no review runs to pause");
}

#[test]
fn resume_with_no_paused_review_is_refused() {
    let mut w = World::new("resume-none");
    w.watched();
    w.running(ID);
    let said = pressed(&mut w, "resume");
    refused(&said, "no review is paused");
}

#[test]
fn resume_with_a_free_worker_says_continue_once() {
    let mut w = World::new("resume");
    w.watched();
    w.running(ID);
    w.live(ID, Kind::Review, "working", NOW - 60);
    moved(&mut w, PassEvent::Pause, Who::You);
    sent(&mut w, "continue");
    let said = pressed(&mut w, "resume");
    assert!(said.ok, "{}", said.message);
    assert!(said.message.ends_with(": goes on"), "{}", said.message);
    assert_eq!(state(&mut w).as_deref(), Some("running"));
}

#[test]
fn stop_ends_the_running_session_once() {
    let mut w = World::new("stop");
    w.watched();
    w.running(ID);
    w.live(ID, Kind::Review, "idle", NOW - 900);
    w.gone_on_end();
    w.ends(ID, 1);
    let said = pressed(&mut w, "stop");
    assert!(said.ok, "{}", said.message);
    assert!(said.message.ends_with(": stopped"), "{}", said.message);
    assert_eq!(state(&mut w).as_deref(), Some("ended"));
    assert_eq!(
        Record::get(&w.conn, &ID.parse().unwrap())
            .unwrap()
            .unwrap()
            .state,
        "ended"
    );
}

#[test]
fn stop_ends_a_running_pass_whose_pr_was_merged_or_closed_meanwhile() {
    for pr_state in ["merged", "closed"] {
        let mut w = World::new(&format!("stop-{pr_state}"));
        w.watched();
        w.running(ID);
        w.live(ID, Kind::Review, "working", NOW - 60);
        w.conn
            .write(|tx| {
                tx.exec(
                    "UPDATE states SET state = ?1 WHERE tbl = 'pr' AND key = ?2",
                    [pr_state, KEY],
                )
            })
            .unwrap();
        w.ctx(|_, _, _, ctx| {
            let row = PullRequest::read(ctx, KEY).unwrap().unwrap();
            assert!(!row.is_open(), "{pr_state}");
        });
        w.gone_on_end();
        w.ends(ID, 1);
        let said = pressed(&mut w, "stop");
        assert!(said.ok, "{pr_state}: {}", said.message);
        assert!(
            said.message.ends_with(": stopped"),
            "{pr_state}: {}",
            said.message
        );
        assert_eq!(state(&mut w).as_deref(), Some("ended"), "{pr_state}");
        assert_eq!(
            Record::get(&w.conn, &ID.parse().unwrap())
                .unwrap()
                .unwrap()
                .state,
            "ended",
            "{pr_state}"
        );
    }
}

struct CheckMeanwhile {
    checks: Arc<AtomicUsize>,
    starts: Arc<AtomicUsize>,
}

impl CheckMeanwhile {
    fn as_the_session_closes(w: &mut World) -> Self {
        let (checks, starts) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let (checked, started) = (Arc::clone(&checks), Arc::clone(&starts));
        let dir = w.dir.clone();
        let sid: prw_types::SessionId = ID.parse().unwrap();
        w.sessions
            .expect_end()
            .with(eq(sid))
            .times(1)
            .returning(move |_| {
                let state_dir = StateDir::new(&dir);
                let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
                conn.write(|tx| tx.exec("UPDATE sessions SET state = 'ended' WHERE id = ?1", [ID]))
                    .unwrap();
                Self::check(&state_dir, &mut conn, Arc::clone(&started));
                checked.fetch_add(1, Ordering::SeqCst);
                Ok(())
            });
        Self { checks, starts }
    }

    fn check(state_dir: &StateDir, conn: &mut prw_store::store::Db, started: Arc<AtomicUsize>) {
        let mut reg = prw_store::registry::Registry::default();
        prw_pr::register(&mut reg);
        crate::register(&mut reg);
        let (mut sessions, programs) = World::fakes();
        sessions
            .expect_info()
            .returning(|id| Err(prw_core::session::ClientError::NotRunning(id.to_string())));
        sessions.expect_start().returning(move |_, _, _, _| {
            started.fetch_add(1, Ordering::SeqCst);
            Ok(())
        });
        sessions.expect_end().returning(|_| Ok(()));
        let mocks = Mocks::default();
        let mut ctx = Ctx::at(conn, &reg, state_dir, NOW);
        let mut found = Vec::new();
        let mut round = ctx.round(&[], &[], &mut found);
        let parts = ReviewParts {
            include_mine: true,
            ..mocks.reviews(state_dir, &sessions, &programs)
        };
        prw_store::store::Db::read_step_in(
            &mut round,
            |round| round.conn,
            |round| crate::act::Act::run(round, &parts),
        );
    }

    fn stays_stopped_by_you(&self, w: &mut World) {
        let said = pressed(w, "stop");
        assert_eq!(self.checks.load(Ordering::SeqCst), 1);
        assert!(said.ok, "{}", said.message);
        assert!(said.message.ends_with(": stopped"), "{}", said.message);
        assert_eq!(self.starts.load(Ordering::SeqCst), 0);
        assert_eq!(state(w).as_deref(), Some("ended"));
        assert!(Entry::get(&w.conn, KEY).unwrap().is_none());
        let runs = crate::runs::Runs::list(&w.conn, KEY).unwrap();
        assert_eq!(runs.len(), 1, "{runs:?}");
        assert_eq!(runs[0]["outcome"], "stopped", "{runs:?}");
        assert_eq!(runs[0]["why"], "stopped by you", "{runs:?}");
    }
}

#[test]
fn a_check_while_your_stop_closes_the_session_keeps_it_your_stop() {
    let mut w = World::new("stop-race");
    w.watched();
    w.running(ID);
    w.live(ID, Kind::Review, "working", NOW - 60);
    crate::lock::Lock {
        id: "9001".into(),
        session: ID.into(),
        head: "abc1230".into(),
        step: 3,
        began: NOW - 600,
        at: NOW - 120,
        ..crate::lock::Lock::default()
    }
    .put(&mut w.conn, KEY)
    .unwrap();
    w.gone_on_end();
    CheckMeanwhile::as_the_session_closes(&mut w).stays_stopped_by_you(&mut w);
    assert_eq!(
        crate::lock::Lock::get(&w.conn, KEY).unwrap().unwrap().stop,
        Some(StopCause::StopPressed)
    );
}

#[test]
fn a_check_while_your_stop_closes_a_private_review_keeps_it_your_stop() {
    let mut w = World::new("stop-race-mine");
    w.watched();
    w.picture(&Picture {
        key: KEY.into(),
        head: "abc1230".parse().ok(),
        mine: true,
        ..Picture::default()
    });
    w.running(ID);
    w.live(ID, Kind::Review, "working", NOW - 60);
    w.gone_on_end();
    CheckMeanwhile::as_the_session_closes(&mut w).stays_stopped_by_you(&mut w);
    assert!(crate::lock::Lock::get(&w.conn, KEY).unwrap().is_none());
}

#[test]
fn your_stop_of_a_queued_pass_holds_the_head() {
    let mut w = World::new("stop-queued-holds");
    w.watched();
    w.ctx(|_, _, _, ctx| {
        prw_pr::request::PullRequest::first_seen(
            ctx,
            KEY,
            prw_pr::event::PrEvent::SeenOpen,
            prw_pr::pr::Pr::WaitsForApproval,
        )
        .unwrap();
        ReviewPass::of(KEY).queue(ctx).unwrap();
    });
    let said = pressed(&mut w, "stop");
    assert!(said.ok, "{}", said.message);
    w.ctx(|_, _, _, ctx| {
        let head = ctx.picture(KEY).unwrap().head_str().to_string();
        assert!(crate::stops::Stops::waits(ctx.conn, KEY, &head).unwrap());
    });
}

#[test]
fn stop_with_no_review_is_refused() {
    let mut w = World::new("stop-none");
    w.watched();
    let said = pressed(&mut w, "stop");
    refused(&said, "no review to stop");
}

#[test]
fn close_ends_an_ended_reviews_session_once() {
    let mut w = World::new("close");
    w.watched();
    w.live(ID, Kind::Review, "idle", NOW - 900);
    w.gone_on_end();
    w.ends(ID, 1);
    let said = pressed(&mut w, "close");
    assert!(said.ok, "{}", said.message);
    assert!(
        said.message.ends_with(": its session is closed"),
        "{}",
        said.message
    );
    assert_eq!(
        Record::get(&w.conn, &ID.parse().unwrap())
            .unwrap()
            .unwrap()
            .state,
        "ended"
    );
}

#[test]
fn close_refuses_a_review_that_has_not_ended() {
    let mut w = World::new("close-running");
    w.watched();
    w.running(ID);
    w.live(ID, Kind::Review, "working", NOW - 60);
    w.ends(ID, 0);
    let said = pressed(&mut w, "close");
    refused(&said, "its review has not ended: Stop ends it");
}

#[test]
fn close_with_no_session_says_so() {
    let mut w = World::new("close-none");
    w.watched();
    let said = pressed(&mut w, "close");
    refused(&said, "no session is open");
}

#[test]
fn now_refuses_a_running_a_paused_and_an_ending_review_each_with_its_line() {
    let mut w = World::new("now");
    w.watched();
    w.running(ID);
    let said = pressed(&mut w, "now");
    refused(&said, "its review runs now");
    moved(&mut w, PassEvent::Pause, Who::You);
    let said = pressed(&mut w, "now");
    refused(&said, "its review is paused: Resume it");
    moved(&mut w, PassEvent::Resume, Who::App);
    moved(&mut w, PassEvent::End, Who::Session(ID));
    let said = pressed(&mut w, "now");
    refused(&said, "its review is posting its end: Stop ends it");
}

#[test]
fn the_busy_word_refuses_a_way_it_does_not_know_before_it_keeps_anything() {
    let mut w = World::new("busy");
    w.watched();
    w.queued();
    let said = pressed(&mut w, "nap");
    refused(&said, "nap is not a way");
    assert_eq!(
        Settings::of(&w.state_dir()).setting("auto_review")["when_busy"],
        Value::Null
    );
}

#[test]
fn a_pr_held_by_its_fix_session_waits_and_asks_nothing_while_a_worker_is_free() {
    let mut w = World::new("now-held");
    w.watched();
    w.opened();
    Settings::put(
        &w.state_dir(),
        &["auto_review", "at_once", "prs"],
        serde_json::json!(4),
    )
    .unwrap();
    w.live("orders-301-fix", Kind::Fix, "working", NOW - 30);
    w.sessions
        .expect_info()
        .returning(|_| Ok(serde_json::json!({ "attached": false })));
    w.sessions
        .expect_screen()
        .returning(|_| Ok(serde_json::json!({})));
    let said = pressed(&mut w, "now");
    assert!(said.ok, "{}", said.message);
    assert!(said.extra["busy"].is_null(), "{}", said.extra);
    assert_eq!(
        said.message,
        "orders #301: queued, waits for orders-301-fix to close"
    );
    assert_eq!(state(&mut w).as_deref(), Some("queued"));
}

#[test]
fn now_with_auto_turns_the_switch_on_and_asks_for_the_review_by_hand() {
    let mut w = World::new("now-auto");
    w.watched();
    w.opened();
    Settings::put(
        &w.state_dir(),
        &["auto_review", "at_once", "prs"],
        serde_json::json!(4),
    )
    .unwrap();
    w.live("orders-301-fix", Kind::Fix, "working", NOW - 30);
    w.sessions
        .expect_info()
        .returning(|_| Ok(serde_json::json!({ "attached": false })));
    w.sessions
        .expect_screen()
        .returning(|_| Ok(serde_json::json!({})));
    w.ctx(|state_dir, _, _, ctx| {
        let off = PrAutoSet {
            key: KEY,
            author: "",
            mine: false,
        };
        off.set(ctx, state_dir, false).unwrap();
    });
    let said = pressed(&mut w, "now-auto");
    assert!(said.ok, "{}", said.message);
    w.ctx(|state_dir, _, _, ctx| {
        assert!(PrAuto::of(ctx.conn, &Settings::of(state_dir), KEY, "", false).on);
        let entry = Entry::get(ctx.conn, KEY).unwrap().unwrap();
        assert!(entry.asked.is_some());
    });
}

fn setup_stopped(w: &mut World) {
    std::env::set_var("CLAUDE_CONFIG_DIR", w.dir.join("claude"));
    let folder = w.state_dir().join("jobs").join(ID);
    std::fs::create_dir_all(&folder).unwrap();
    let real = prw_types::hostpath::HostPath::canonical_or(&folder);
    let mangled: String = real
        .to_string_lossy()
        .chars()
        .map(|sign| {
            if sign.is_ascii_alphanumeric() {
                sign
            } else {
                '-'
            }
        })
        .collect();
    let project = w.dir.join("claude/projects").join(mangled);
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(project.join("claude-abc.jsonl"), "{}\n").unwrap();
    w.watched();
    w.running(ID);
    w.live(ID, Kind::Review, "idle", NOW - 900);
    w.conn
        .write(|tx| {
            tx.exec(
                &format!("UPDATE sessions SET claude = 'claude-abc' WHERE id = '{ID}'"),
                [],
            )
        })
        .unwrap();
    Settings::put(
        &w.state_dir(),
        &["auto_review", "at_once", "prs"],
        serde_json::json!(2),
    )
    .unwrap();
    w.gone_on_end();
    w.ends(ID, 1);
    let stopped = pressed(w, "stop");
    assert!(stopped.ok, "{}", stopped.message);
}

#[test]
fn resume_after_stop_on_same_head_resumes_the_stopped_conversation() {
    let mut w = World::new("resume-stopped-same");
    setup_stopped(&mut w);
    w.sessions
        .expect_start()
        .withf(|id, _, _, command| {
            id.as_str() == ID
                && command
                    .windows(2)
                    .any(|pair| pair == ["--resume", "claude-abc"])
        })
        .times(1)
        .returning(|_, _, _, _| Ok(()));
    let said = pressed(&mut w, "resume");
    assert!(said.ok, "{}", said.message);
    assert!(
        said.message.ends_with(": resumed in the same conversation"),
        "{}",
        said.message
    );
    assert_eq!(state(&mut w).as_deref(), Some("running"));
    assert!(keep::Keep::on(&w.conn)
        .note_get(REVIEW_STOPPED, KEY)
        .unwrap()
        .is_none());
}

#[test]
fn resume_after_stop_on_moved_head_starts_a_fresh_pass() {
    let mut w = World::new("resume-stopped-moved");
    setup_stopped(&mut w);
    w.picture(&Picture {
        key: KEY.into(),
        head: "def4560".parse().ok(),
        ..Picture::default()
    });
    w.sessions
        .expect_start()
        .withf(|_, _, _, command| !command.iter().any(|arg| arg == "--resume"))
        .times(1)
        .returning(|_, _, _, _| Ok(()));
    let said = pressed(&mut w, "resume");
    assert!(said.ok, "{}", said.message);
    assert!(
        said.message.ends_with(": head moved, started a new pass"),
        "{}",
        said.message
    );
    assert_eq!(state(&mut w).as_deref(), Some("running"));
}

fn moved_head_resume_starts_a_full_pass_by_hand(name: &str, auto_review_on: bool) {
    let mut w = World::new(name);
    setup_stopped(&mut w);
    w.picture(&Picture {
        key: KEY.into(),
        head: "def4560".parse().ok(),
        ..Picture::default()
    });
    if !auto_review_on {
        w.ctx(|state_dir, _, _, ctx| {
            PrAutoSet {
                key: KEY,
                author: "",
                mine: false,
            }
            .set(ctx, state_dir, false)
            .unwrap();
        });
    }
    w.sessions
        .expect_start()
        .withf(|_, _, _, command| !command.iter().any(|arg| arg == "--resume"))
        .times(1)
        .returning(|_, _, _, _| Ok(()));
    let said = pressed(&mut w, "resume");
    assert!(said.ok, "{}", said.message);
    assert!(
        said.message.ends_with(": head moved, started a new pass"),
        "{}",
        said.message
    );
    assert_eq!(state(&mut w).as_deref(), Some("running"));
    w.ctx(|_, _, _, ctx| {
        assert!(ReviewPass::of(KEY).by_hand(ctx).unwrap());
    });
}

#[test]
fn resume_after_a_push_starts_a_full_pass_by_hand_with_auto_review_off() {
    moved_head_resume_starts_a_full_pass_by_hand("resume-moved-auto-off", false);
}

#[test]
fn resume_after_a_push_starts_a_full_pass_by_hand_with_auto_review_on() {
    moved_head_resume_starts_a_full_pass_by_hand("resume-moved-auto-on", true);
}

#[test]
fn a_resume_that_fails_to_start_leaves_the_stop_as_it_was() {
    let mut w = World::new("resume-stopped-err-stops");
    setup_stopped(&mut w);
    let head = w.ctx(|_, _, _, ctx| ctx.picture(KEY).unwrap().head_str().to_string());
    let note = keep::Keep::on(&w.conn)
        .note_get(REVIEW_STOPPED, KEY)
        .unwrap();
    assert!(note.is_some());
    w.sessions
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Err(prw_core::session::StartError::EndedAtOnce("boom".into())));
    let failed = pressed(&mut w, "resume");
    assert!(!failed.ok, "{}", failed.message);
    assert_eq!(state(&mut w).as_deref(), Some("ended"));
    assert_eq!(
        keep::Keep::on(&w.conn)
            .note_get(REVIEW_STOPPED, KEY)
            .unwrap(),
        note
    );
    w.ctx(|_, _, _, ctx| {
        assert!(crate::stops::Stops::waits(ctx.conn, KEY, &head).unwrap());
        assert!(Entry::get(ctx.conn, KEY).unwrap().is_none());
    });
}

#[test]
fn resume_after_stop_asks_when_claimed_and_goes_on_with_force() {
    let mut w = World::new("resume-stopped-claimed");
    setup_stopped(&mut w);
    keep::Keep::on(&w.conn)
        .note_put(
            "review-claim",
            KEY,
            &serde_json::to_string(&crate::claim::Claim::new(
                "orders-301-other",
                "abc1230",
                "ben",
                NOW,
            ))
            .unwrap(),
        )
        .unwrap();
    let blocked = pressed(&mut w, "resume");
    assert!(!blocked.ok, "{}", blocked.message);
    assert_eq!(blocked.extra["ask"]["yes"], "Resume anyway");
    w.sessions
        .expect_start()
        .withf(|id, _, _, command| {
            id.as_str() == ID
                && command
                    .windows(2)
                    .any(|pair| pair == ["--resume", "claude-abc"])
        })
        .times(1)
        .returning(|_, _, _, _| Ok(()));
    let forced = pressed(&mut w, "resume-force");
    assert!(forced.ok, "{}", forced.message);
    assert!(
        forced
            .message
            .ends_with(": resumed in the same conversation"),
        "{}",
        forced.message
    );
}

#[test]
fn resume_when_no_worker_is_free_resumes_the_same_conversation_once_a_worker_frees() {
    let mut w = World::new("resume-stopped-busy");
    setup_stopped(&mut w);
    Settings::put(
        &w.state_dir(),
        &["auto_review", "at_once", "prs"],
        serde_json::json!(1),
    )
    .unwrap();
    w.picture(&Picture {
        key: "orders#302".into(),
        head: "bbb2220".parse().ok(),
        ..Picture::default()
    });
    for (event, by) in [("seen_draft", "check"), ("new_head", "app")] {
        prw_store::door::Call {
            tbl: "pr",
            key: "orders#302",
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut w.conn, &w.reg, NOW)
        .unwrap();
    }
    w.ctx(|_, _, _, ctx| {
        let pass = ReviewPass::of("orders#302");
        pass.queue(ctx).unwrap();
        pass.advance(ctx, PassEvent::Start, Who::App).unwrap();
        pass.started(ctx, "orders-302-review", ByHand::No).unwrap();
    });
    let other_id: prw_types::SessionId = "orders-302-review".parse().unwrap();
    let other = Record {
        kind: Kind::Review,
        pr: "orders#302".into(),
        host: Some(other_id.clone()),
        since: NOW - 300,
        began: NOW - 300,
        state: "working".into(),
        ..Record::new(other_id)
    };
    Record::claim(&mut w.conn, &other, false).unwrap();

    let queued = pressed(&mut w, "resume");
    assert!(queued.ok, "{}", queued.message);
    assert_eq!(state(&mut w).as_deref(), Some("queued"));

    w.ctx(|_, _, _, ctx| {
        ReviewPass::of("orders#302")
            .advance(ctx, PassEvent::Stop, Who::You)
            .unwrap();
    });
    w.conn
        .write(|tx| {
            tx.exec(
                "UPDATE sessions SET state = 'ended' WHERE id = 'orders-302-review'",
                [],
            )
        })
        .unwrap();

    w.sessions
        .expect_start()
        .withf(|id, _, _, command| {
            id.as_str() == ID
                && command
                    .windows(2)
                    .any(|pair| pair == ["--resume", "claude-abc"])
        })
        .times(1)
        .returning(|_, _, _, _| Ok(()));
    let mocks = Mocks::default();
    w.ctx(|state_dir, sessions, programs, ctx| {
        mocks
            .reviews(state_dir, sessions, programs)
            .start()
            .next(ctx)
            .unwrap();
    });
    assert_eq!(state(&mut w).as_deref(), Some("running"));
}

#[test]
fn resume_when_queued_and_head_moves_starts_a_fresh_pass() {
    let mut w = World::new("resume-stopped-busy-moved");
    setup_stopped(&mut w);
    Settings::put(
        &w.state_dir(),
        &["auto_review", "at_once", "prs"],
        serde_json::json!(1),
    )
    .unwrap();
    w.picture(&Picture {
        key: "orders#302".into(),
        head: "bbb2220".parse().ok(),
        ..Picture::default()
    });
    for (event, by) in [("seen_draft", "check"), ("new_head", "app")] {
        prw_store::door::Call {
            tbl: "pr",
            key: "orders#302",
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut w.conn, &w.reg, NOW)
        .unwrap();
    }
    w.ctx(|_, _, _, ctx| {
        let pass = ReviewPass::of("orders#302");
        pass.queue(ctx).unwrap();
        pass.advance(ctx, PassEvent::Start, Who::App).unwrap();
        pass.started(ctx, "orders-302-review", ByHand::No).unwrap();
    });
    let other_id: prw_types::SessionId = "orders-302-review".parse().unwrap();
    let other = Record {
        kind: Kind::Review,
        pr: "orders#302".into(),
        host: Some(other_id.clone()),
        since: NOW - 300,
        began: NOW - 300,
        state: "working".into(),
        ..Record::new(other_id)
    };
    Record::claim(&mut w.conn, &other, false).unwrap();

    let queued = pressed(&mut w, "resume");
    assert!(queued.ok, "{}", queued.message);

    w.ctx(|_, _, _, ctx| {
        ReviewPass::of("orders#302")
            .advance(ctx, PassEvent::Stop, Who::You)
            .unwrap();
    });
    w.conn
        .write(|tx| {
            tx.exec(
                "UPDATE sessions SET state = 'ended' WHERE id = 'orders-302-review'",
                [],
            )
        })
        .unwrap();
    w.picture(&Picture {
        key: KEY.into(),
        head: "def4560".parse().ok(),
        ..Picture::default()
    });

    w.sessions
        .expect_start()
        .withf(|_, _, _, command| !command.iter().any(|arg| arg == "--resume"))
        .times(1)
        .returning(|_, _, _, _| Ok(()));
    let mocks = Mocks::default();
    w.ctx(|state_dir, sessions, programs, ctx| {
        mocks
            .reviews(state_dir, sessions, programs)
            .start()
            .next(ctx)
            .unwrap();
    });
    assert_eq!(state(&mut w).as_deref(), Some("running"));
}

#[test]
fn a_failed_resume_restores_stopped_note_and_rolls_back_pass_to_ended() {
    let mut w = World::new("resume-stopped-err");
    setup_stopped(&mut w);
    w.sessions
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Err(prw_core::session::StartError::EndedAtOnce("boom".into())));
    let failed = pressed(&mut w, "resume");
    assert!(!failed.ok, "{}", failed.message);
    assert_eq!(state(&mut w).as_deref(), Some("ended"));
    assert!(keep::Keep::on(&w.conn)
        .note_get(REVIEW_STOPPED, KEY)
        .unwrap()
        .is_some());

    let mut w = World::new("resume-stopped-none");
    setup_stopped(&mut w);
    w.sessions = prw_core::sessions::MockSessions::new();
    w.live("orders-301-fix", Kind::Fix, "working", NOW - 30);
    w.sessions
        .expect_info()
        .returning(|_| Ok(serde_json::json!({"attached": true})));
    w.sessions
        .expect_screen()
        .returning(|_| Ok(serde_json::json!({})));
    let blocked = pressed(&mut w, "resume");
    assert!(!blocked.ok, "{}", blocked.message);
    assert_eq!(state(&mut w).as_deref(), Some("ended"));
    assert!(keep::Keep::on(&w.conn)
        .note_get(REVIEW_STOPPED, KEY)
        .unwrap()
        .is_some());
}

#[test]
fn resume_after_stop_asks_only_for_active_teammate_github_lock() {
    let mut w = World::new("resume-stopped-dismissed-lock");
    setup_stopped(&mut w);
    w.picture(&Picture {
        key: KEY.into(),
        head: "abc1230".parse().ok(),
        reviews: vec![
            prw_pr::picture::Review {
                by: "alice".into(),
                state: "DISMISSED".into(),
                mine: false,
                lock: Some(prw_pr::lockline::Lock {
                    step: 2,
                    of: 6,
                    name: "Ticket".into(),
                    ..prw_pr::lockline::Lock::default()
                }),
                ..prw_pr::picture::Review::default()
            },
            prw_pr::picture::Review {
                by: "bob".into(),
                state: "APPROVED".into(),
                mine: false,
                lock: Some(prw_pr::lockline::Lock {
                    step: 6,
                    of: 6,
                    name: "Verdict".into(),
                    ..prw_pr::lockline::Lock::default()
                }),
                ..prw_pr::picture::Review::default()
            },
        ],
        ..Picture::default()
    });
    w.sessions
        .expect_start()
        .withf(|_, _, _, command| {
            command
                .windows(2)
                .any(|pair| pair == ["--resume", "claude-abc"])
        })
        .times(1)
        .returning(|_, _, _, _| Ok(()));
    let said = pressed(&mut w, "resume");
    assert!(said.ok, "{}", said.message);

    let mut w = World::new("resume-stopped-active-lock");
    setup_stopped(&mut w);
    w.picture(&Picture {
        key: KEY.into(),
        head: "abc1230".parse().ok(),
        reviews: vec![prw_pr::picture::Review {
            by: "alice".into(),
            state: "CHANGES_REQUESTED".into(),
            mine: false,
            lock: Some(prw_pr::lockline::Lock {
                step: 2,
                of: 6,
                name: "Ticket".into(),
                ..prw_pr::lockline::Lock::default()
            }),
            ..prw_pr::picture::Review::default()
        }],
        ..Picture::default()
    });
    let blocked = pressed(&mut w, "resume");
    assert!(!blocked.ok, "{}", blocked.message);
    assert!(blocked.message.contains("alice"), "{}", blocked.message);
    assert_eq!(blocked.extra["ask"]["yes"], "Resume anyway");
    w.sessions
        .expect_start()
        .withf(|_, _, _, command| {
            command
                .windows(2)
                .any(|pair| pair == ["--resume", "claude-abc"])
        })
        .times(1)
        .returning(|_, _, _, _| Ok(()));
    let forced = pressed(&mut w, "resume-force");
    assert!(forced.ok, "{}", forced.message);
}

#[test]
fn review_now_releases_a_held_pr() {
    let mut w = World::new("now-releases-held");
    w.watched();
    w.ctx(|_, _, _, ctx| {
        prw_pr::request::PullRequest::first_seen(
            ctx,
            KEY,
            prw_pr::event::PrEvent::SeenOpen,
            prw_pr::pr::Pr::WaitsForApproval,
        )
        .unwrap();
        prw_pr::request::PullRequest::load(ctx, KEY)
            .unwrap()
            .move_to_quiet(ctx)
            .unwrap();
        assert!(prw_pr::request::PullRequest::load(ctx, KEY)
            .unwrap()
            .is_held());
    });
    w.sessions
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Ok(()));
    let said = pressed(&mut w, "now");
    assert!(said.ok, "{}", said.message);
    w.ctx(|_, _, _, ctx| {
        assert!(prw_pr::request::PullRequest::load(ctx, KEY)
            .unwrap()
            .is_in_review());
    });
}

fn review_rules_file(w: &World) -> std::path::PathBuf {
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
    rules
}

fn now_says_why_and_stays_queued(w: &mut World, why: &str) {
    w.sessions.expect_start().times(0);
    let said = pressed(w, "now");
    assert!(!said.ok, "{}", said.message);
    let start = format!("orders #301: Could not start: {why}");
    assert!(said.message.starts_with(&start), "{}", said.message);
    assert_eq!(state(w).as_deref(), Some("queued"));
    let entry = Entry::get(&w.conn, KEY).unwrap().unwrap();
    assert!(entry.asked.is_some());
}

#[test]
fn review_now_says_at_once_that_the_instructions_list_cannot_be_read() {
    let mut w = World::new("now-cut-list");
    w.watched();
    w.opened();
    review_rules_file(&w);
    let list = w.state_dir().join("instructions").join("list.json");
    let whole = std::fs::read(&list).unwrap();
    std::fs::write(&list, &whole[..whole.len() / 2]).unwrap();
    let why = format!(
        "your instructions list cannot be read: {}: ",
        list.display()
    );
    now_says_why_and_stays_queued(&mut w, &why);
}

#[test]
fn review_now_says_at_once_that_an_instructions_file_is_gone() {
    let mut w = World::new("now-gone-file");
    w.watched();
    w.opened();
    let rules = review_rules_file(&w);
    std::fs::remove_file(&rules).unwrap();
    let why = format!("your layer is gone: file {}", rules.display());
    now_says_why_and_stays_queued(&mut w, &why);
}

#[test]
fn resume_at_a_prompt_keeps_continue_and_says_it_once_after_the_prompt() {
    let mut w = World::new("resume-prompt");
    w.watched();
    w.running(ID);
    w.live(ID, Kind::Review, "waits_for_approval", NOW - 60);
    moved(&mut w, PassEvent::Pause, Who::You);
    sent(&mut w, "continue");
    let said = pressed(&mut w, "resume");
    assert!(said.ok, "{}", said.message);
    let kept = w.ctx(|_, _, _, ctx| {
        prw_store::keep::Keep::on(ctx.conn)
            .notes("continue-held")
            .unwrap()
            .len()
    });
    assert_eq!(kept, 1);
    w.conn
        .write(|tx| tx.exec("UPDATE sessions SET state = 'idle' WHERE id = ?1", [ID]))
        .unwrap();
    w.ctx(|state_dir, sessions, programs, ctx| {
        let mocks = Mocks::default();
        let start = mocks.reviews(state_dir, sessions, programs).start();
        start.send_held(ctx);
        start.send_held(ctx);
    });
}

#[test]
fn pause_is_refused_while_the_review_asks_a_question_and_presses_no_key() {
    let mut w = World::new("pause-asks");
    w.watched();
    w.running(ID);
    w.live(ID, Kind::Review, "waits_for_approval", NOW - 60);
    w.sessions.expect_press().times(0);
    let said = pressed(&mut w, "pause");
    refused(&said, "it waits at a question: answer it first");
    assert_eq!(state(&mut w).as_deref(), Some("running"));
}

#[test]
fn front_ignores_hours_hold_and_asks_when_worker_is_busy() {
    let mut w = World::new("front-ignores-hours");
    w.watched();
    w.queued();
    w.other_runs();
    Hold::put(
        &mut w.conn,
        KEY,
        vec![Hold {
            reason: Reason::Hours,
            since: NOW - 60,
            until: Some(NOW + 7200),
            limit: None,
        }],
    )
    .unwrap();
    let said = w.ctx(|state_dir, sessions, programs, ctx| {
        let mocks = Mocks::default();
        let press = mocks.reviews(state_dir, sessions, programs).press();
        press.front_in(&DirectCtx::on(ctx), KEY, "orders #301")
    });
    assert!(said.ok, "{}", said.message);
    assert_eq!(
        said.extra["busy"]["title"], "The PR-review worker is busy",
        "{} / {}",
        said.message, said.extra
    );
}

#[test]
fn front_still_answers_limit_hold_when_hours_hold_is_also_present() {
    let mut w = World::new("front-keeps-limit");
    w.watched();
    w.queued();
    w.other_runs();
    Hold::put(
        &mut w.conn,
        KEY,
        vec![
            Hold {
                reason: Reason::Hours,
                since: NOW - 60,
                until: Some(NOW + 7200),
                limit: None,
            },
            Hold {
                reason: Reason::Limit,
                since: NOW - 60,
                until: Some(NOW + 3600),
                limit: None,
            },
        ],
    )
    .unwrap();
    let said = w.ctx(|state_dir, sessions, programs, ctx| {
        let mocks = Mocks::default();
        let press = mocks.reviews(state_dir, sessions, programs).press();
        press.front_in(&DirectCtx::on(ctx), KEY, "orders #301")
    });
    assert!(said.ok, "{}", said.message);
    assert_eq!(said.message, "orders #301: queued, held by limit");
    assert!(said.extra["busy"].is_null(), "{}", said.extra);
}

const SECOND: &str = "orders#302";

fn two_queued(name: &str, placed: [Option<u32>; 2]) -> World {
    let mut w = World::new(name);
    w.queued();
    for (event, by) in [("seen_draft", "check"), ("new_head", "app")] {
        prw_store::door::Call {
            tbl: "pr",
            key: SECOND,
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut w.conn, &w.reg, NOW)
        .unwrap();
    }
    w.ctx(|_, _, _, ctx| ReviewPass::of(SECOND).queue(ctx).unwrap());
    for (key, placed) in [KEY, SECOND].into_iter().zip(placed) {
        let entry = Entry {
            at: NOW,
            placed,
            ..Entry::default()
        };
        entry.put(&mut w.conn, key).unwrap();
    }
    w
}

fn ordered(w: &mut World, keys: &[&str], reset: bool) -> Said {
    let mocks = Mocks::default();
    w.ctx(|state_dir, sessions, programs, ctx| {
        mocks
            .reviews(state_dir, sessions, programs)
            .press()
            .order(ctx, keys, reset, None)
    })
}

fn places(w: &World) -> [Option<u32>; 2] {
    [KEY, SECOND].map(|key| Entry::get(&w.conn, key).unwrap().unwrap().placed)
}

fn hide(w: &World, table: &str) {
    let gone = format!("{table}_gone");
    prw_store::testhelp::TestDb::rename_table(&w.state_dir().db(), table, &gone).unwrap();
}

fn show(w: &World, table: &str) {
    let gone = format!("{table}_gone");
    prw_store::testhelp::TestDb::rename_table(&w.state_dir().db(), &gone, table).unwrap();
}

fn not_saved(said: &Said, why: &str) {
    assert!(!said.ok, "{}", said.message);
    assert!(
        said.message.starts_with("The queue order was not saved: "),
        "{}",
        said.message
    );
    assert!(said.message.contains(why), "{}", said.message);
}

#[test]
fn an_order_places_the_queued_reviews_and_a_reset_takes_the_places_away() {
    let mut w = two_queued("order", [None, None]);
    let said = ordered(&mut w, &[SECOND, KEY], false);
    assert!(said.ok, "{}", said.message);
    assert_eq!(
        said.message,
        "Queue reordered by you: orders #302, orders #301"
    );
    assert_eq!(places(&w), [Some(1), Some(0)]);

    let said = ordered(&mut w, &[], true);
    assert!(said.ok, "{}", said.message);
    assert_eq!(said.message, "Queue back to the automatic order");
    assert_eq!(places(&w), [None, None]);
}

#[test]
fn an_order_that_names_no_queued_review_is_refused_with_its_line() {
    let mut w = two_queued("order-none", [None, None]);
    let said = ordered(&mut w, &[], false);
    assert!(!said.ok);
    assert_eq!(said.message, "which order?");
    let said = ordered(&mut w, &["orders#999"], false);
    assert!(!said.ok);
    assert_eq!(said.message, "Nothing of that is queued now.");
}

#[test]
fn a_reset_says_not_saved_when_the_queued_reviews_cannot_be_read() {
    let mut w = two_queued("reset-unread", [Some(1), Some(0)]);
    hide(&w, "states");
    let said = ordered(&mut w, &[], true);
    show(&w, "states");
    not_saved(&said, "states");
    assert_eq!(places(&w), [Some(1), Some(0)]);
}

#[test]
fn an_order_says_not_saved_when_the_queued_reviews_cannot_be_read() {
    let mut w = two_queued("order-unread", [None, None]);
    hide(&w, "states");
    let said = ordered(&mut w, &[SECOND, KEY], false);
    show(&w, "states");
    not_saved(&said, "states");
    assert_eq!(places(&w), [None, None]);
}

#[test]
fn an_order_says_not_saved_when_an_entry_cannot_be_read() {
    let mut w = two_queued("order-entry-unread", [None, None]);
    hide(&w, "serve");
    let said = ordered(&mut w, &[SECOND, KEY], false);
    show(&w, "serve");
    not_saved(&said, "serve");
    assert_eq!(places(&w), [None, None]);
}

#[test]
fn an_order_whose_second_write_fails_says_not_saved_and_keeps_no_part_of_it() {
    let mut w = two_queued("order-half", [None, None]);
    prw_store::testhelp::TestDb::refuse_updates_of(
        &w.state_dir().db(),
        "serve",
        "note:queue:orders#302",
        "disk says no",
    )
    .unwrap();
    let said = ordered(&mut w, &[SECOND, KEY], false);
    not_saved(&said, "disk says no");
    assert_eq!(places(&w), [None, None]);
}

#[test]
fn an_order_skips_a_queued_review_whose_entry_is_gone() {
    let mut w = two_queued("order-entry-gone", [None, None]);
    Entry::del(&mut w.conn, KEY).unwrap();
    let said = ordered(&mut w, &[KEY, SECOND], false);
    assert!(said.ok, "{}", said.message);
    assert!(Entry::get(&w.conn, KEY).unwrap().is_none());
    assert_eq!(
        Entry::get(&w.conn, SECOND).unwrap().unwrap().placed,
        Some(1)
    );
}

const EDITED: (&str, &str) = ("ticket-edited-at", "ORD-5 edited");
const DECIDED: (&str, &str) = ("ticket-decided-at", "ORD-5's decisions changed");

fn yours(name: &str) -> World {
    let mut w = World::new(name);
    w.watched();
    w.picture(&Picture {
        key: KEY.into(),
        head: "abc1230".parse().ok(),
        mine: true,
        ..Picture::default()
    });
    w.opened();
    w.sessions
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Ok(()));
    w
}

fn yours_marked(name: &str, (head_note, said): (&str, &str)) -> World {
    yours_noted(name, &[("ticket-changed", said), (head_note, "abc1230")])
}

fn waits_in_line(w: &mut World) {
    w.ctx(|_, _, _, ctx| ReviewPass::of(KEY).queue(ctx).unwrap());
    Entry {
        at: NOW - 100,
        ..Entry::default()
    }
    .put(&mut w.conn, KEY)
    .unwrap();
}

fn picked(w: &World) -> prw_sessions::options::Pass {
    Record::last_of_pr(&w.conn, KEY, Kind::Review)
        .unwrap()
        .unwrap()
        .pass
}

fn dragged_to_the_top(w: &mut World) -> Said {
    let mocks = Mocks::default();
    w.ctx(|state_dir, sessions, programs, ctx| {
        mocks
            .reviews(state_dir, sessions, programs)
            .press()
            .order_in(&DirectCtx::on(ctx), &[KEY], false, Some(KEY))
    })
}

#[test]
fn go_first_or_a_drag_to_the_top_keeps_a_waiting_recheck_a_recheck() {
    for (name, mark) in [("first-edited", EDITED), ("first-decided", DECIDED)] {
        for (way, move_up) in [
            ("press", (|w| pressed(w, "first")) as fn(&mut World) -> Said),
            ("drag", dragged_to_the_top),
        ] {
            let mut w = yours_marked(name, mark);
            waits_in_line(&mut w);
            let said = move_up(&mut w);
            assert!(said.ok, "{}", said.message);
            assert_eq!(
                picked(&w),
                prw_sessions::options::Pass::MineRecheck,
                "{name} {way}"
            );
        }
    }
}

#[test]
fn review_now_on_a_marked_pr_with_nothing_in_line_is_a_full_review() {
    for (name, mark) in [("now-edited", EDITED), ("now-decided", DECIDED)] {
        let mut w = yours_marked(name, mark);
        let said = pressed(&mut w, "now");
        assert!(said.ok, "{}", said.message);
        assert_eq!(picked(&w), prw_sessions::options::Pass::MineFirst, "{name}");
    }
}

#[test]
fn review_now_that_waits_in_line_stays_a_full_review_after_go_first() {
    let mut w = yours_marked("now-then-first", EDITED);
    w.ctx(|_, _, _, ctx| {
        let picture = ctx.picture(KEY).unwrap();
        Press::ask_for(ctx, KEY, &picture, AskFor::Full).unwrap();
    });
    let said = pressed(&mut w, "first");
    assert!(said.ok, "{}", said.message);
    assert_eq!(picked(&w), prw_sessions::options::Pass::MineFirst);
}

fn held_for_the_hours(w: &mut World) {
    let hold = Hold {
        reason: Reason::Hours,
        since: NOW - 60,
        until: Some(NOW + 7200),
        limit: None,
    };
    Hold::put(&mut w.conn, KEY, vec![hold]).unwrap();
}

#[test]
fn review_now_on_a_pr_that_waits_for_the_hours_is_a_full_review() {
    for (name, mark) in [("hours-edited", EDITED), ("hours-decided", DECIDED)] {
        let mut w = yours_marked(name, mark);
        waits_in_line(&mut w);
        held_for_the_hours(&mut w);
        let said = pressed(&mut w, "now");
        assert!(said.ok, "{}", said.message);
        assert_eq!(picked(&w), prw_sessions::options::Pass::MineFirst, "{name}");
    }
}

const TEXT_EDITED: &[(&str, &str)] = &[
    ("text-changed", "title or description edited"),
    ("text-read", r#"{"head":"abc1230","print":"p"}"#),
];

fn yours_noted(name: &str, notes: &[(&str, &str)]) -> World {
    let w = yours(name);
    for (kind, text) in notes {
        keep::Keep::on(&w.conn).note_put(kind, KEY, text).unwrap();
    }
    w
}

#[test]
fn a_drag_to_the_top_outside_the_hours_keeps_a_waiting_recheck_a_recheck() {
    let mut w = yours_marked("hours-drag", EDITED);
    waits_in_line(&mut w);
    held_for_the_hours(&mut w);
    let said = dragged_to_the_top(&mut w);
    assert!(said.ok, "{}", said.message);
    assert_eq!(picked(&w), prw_sessions::options::Pass::MineRecheck);
}

#[test]
fn go_first_keeps_a_waiting_short_pass_on_the_text_and_review_now_makes_it_a_full_review() {
    use prw_sessions::options::Pass;
    for (word, pass) in [("first", Pass::Description), ("now", Pass::MineFirst)] {
        let mut w = yours_noted("waits-text", TEXT_EDITED);
        waits_in_line(&mut w);
        let said = pressed(&mut w, word);
        assert!(said.ok, "{}", said.message);
        assert_eq!(picked(&w), pass, "{word}");
    }
}

#[test]
fn review_now_after_an_edit_of_only_the_text_is_a_full_review() {
    let mut w = yours_noted("now-text", TEXT_EDITED);
    let said = pressed(&mut w, "now");
    assert!(said.ok, "{}", said.message);
    assert_eq!(picked(&w), prw_sessions::options::Pass::MineFirst);
}

#[test]
fn review_now_advances_your_call_and_stopped_and_re_reviews_new_head() {
    for (name, from_state) in [("now-your-call", "your_call"), ("now-stopped", "stopped")] {
        let mut w = World::new(name);
        w.watched();
        w.picture(&Picture {
            key: KEY.into(),
            head: "abc1230".parse().ok(),
            mine: false,
            ..Picture::default()
        });
        w.opened();
        w.conn
            .write(|tx| {
                tx.exec(
                    "UPDATE states SET state = ?1 WHERE tbl = 'pr' AND key = ?2",
                    [from_state, KEY],
                )
            })
            .unwrap();
        w.sessions
            .expect_start()
            .times(1)
            .returning(|_, _, _, _| Ok(()));

        let said = pressed(&mut w, "now");
        assert!(said.ok, "{name}: {}", said.message);
        let pr_state = w.ctx(|_, _, _, ctx| PullRequest::load(ctx, KEY).unwrap().state());
        assert_eq!(pr_state, prw_pr::pr::Pr::InReview, "{name}");

        let sid = Record::last_of_pr(&w.conn, KEY, Kind::Review)
            .unwrap()
            .unwrap()
            .id;
        w.ctx(|_, _, _, ctx| {
            ReviewPass::of(KEY)
                .settle(ctx, sid.as_str(), "abc1230")
                .unwrap();
        });
        let after_review = w.ctx(|_, _, _, ctx| PullRequest::load(ctx, KEY).unwrap().state());
        assert_eq!(after_review, prw_pr::pr::Pr::WaitsForApproval, "{name}");

        w.picture(&Picture {
            key: KEY.into(),
            head: "def4560".parse().ok(),
            mine: false,
            ..Picture::default()
        });
        let pass_after = w.ctx(|state_dir, sessions, programs, ctx| {
            ctx.now = NOW + 60;
            let close = crate::Close::of(state_dir, sessions, programs);
            let hung = crate::hung::Hung::of(state_dir, sessions, programs);
            crate::Act::discover(ctx, state_dir, &close, &hung, false).unwrap();
            ReviewPass::of(KEY).state(ctx).unwrap()
        });
        assert_eq!(pass_after.as_deref(), Some("queued"), "{name}");
    }
}
