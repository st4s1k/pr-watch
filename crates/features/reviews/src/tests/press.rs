use super::*;
use crate::sessionworld::{World, KEY, NOW};
use mockall::predicate::eq;
use prw_core::claudelink::MockClaudeLink;
use prw_core::notifier::MockNotifier;

const ID: &str = "orders-301-review";

fn pressed(w: &mut World, word: &str) -> Said {
    let (link, notifier) = (MockClaudeLink::new(), MockNotifier::new());
    let pr: PrKey = KEY.parse().unwrap();
    w.ctx(|state_dir, sessions, programs, ctx| {
        let press = Press::of(state_dir, sessions, programs, &link, &notifier);
        match word {
            "pause" => press.pause(ctx, &pr),
            "resume" => press.resume(ctx, &pr),
            "stop" => press.stop(ctx, &pr),
            "close" => press.close(ctx, &pr),
            "now" => press.now(ctx, &pr),
            way => press.busy(ctx, &pr, way, true),
        }
    })
}

fn sent(w: &mut World, text: &'static str) {
    w.sessions
        .expect_send()
        .with(eq(ID), eq(text))
        .times(1)
        .returning(|_, _| Ok(()));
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
fn pause_sends_escape_once_and_holds_the_pass() {
    let mut w = World::new("pause");
    w.watched();
    w.running(ID);
    w.live(ID, Kind::Review, "working", NOW - 60);
    sent(&mut w, "\u{1b}");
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
    let reasons: Vec<_> = held.iter().map(|hold| hold.reason.as_str()).collect();
    assert_eq!(reasons, ["pause"]);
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
    assert_eq!(Record::get(&w.conn, ID).unwrap().unwrap().state, "ended");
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
    assert_eq!(Record::get(&w.conn, ID).unwrap().unwrap().state, "ended");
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
    let said = pressed(&mut w, "now");
    assert!(said.ok, "{}", said.message);
    assert!(said.extra["busy"].is_null(), "{}", said.extra);
    assert_eq!(
        said.message,
        "orders #301: queued, waits for orders-301-fix to close"
    );
    assert_eq!(state(&mut w).as_deref(), Some("queued"));
}
