use super::*;
use crate::short::{CHECKS, CONFLICT};
use prw_pr::picture::{Checks, FailedCheck, MainDiff};
use std::sync::Mutex;

const FULL_REVIEW: &str = "pr-watch review start-pass orders 301 --full";

fn failing(checks: &[&str]) -> Picture {
    let rows: Vec<FailedCheck> = checks
        .iter()
        .map(|name| FailedCheck {
            name: (*name).into(),
            ..FailedCheck::default()
        })
        .collect();
    Picture {
        key: KEY.into(),
        head: "abc1230".parse().ok(),
        checks: Checks {
            failing: u32::try_from(rows.len()).unwrap(),
            total: 3,
            rows,
            ..Checks::default()
        },
        ..Picture::default()
    }
}

fn conflicting() -> Picture {
    Picture {
        key: KEY.into(),
        head: "abc1230".parse().ok(),
        main_diff: MainDiff {
            conflicts: true,
            ..MainDiff::default()
        },
        ..Picture::default()
    }
}

fn workers(w: &World, count: u64) {
    Settings::put(
        &w.state_dir(),
        &["auto_review", "at_once", "prs"],
        json!(count),
    )
    .unwrap();
}

fn look_waits(w: &mut World, picture: &Picture, kind: &short::Kind) {
    w.picture(picture);
    w.ctx(|state_dir, _, _, ctx| short::Kind::look(ctx, state_dir).unwrap());
    assert_eq!(look(w), Some(kind.key));
    assert!(entry(w).short);
}

fn world_with_a_busy_worker(name: &str) -> World {
    let mut w = World::new(name);
    w.watched();
    w.opened();
    workers(&w, 1);
    w.other_runs();
    w
}

fn look(w: &World) -> Option<&'static str> {
    short::Kind::of(&w.conn, KEY).map(|(kind, _)| kind.key)
}

fn entry(w: &World) -> Entry {
    Entry::get(&w.conn, KEY).unwrap().unwrap()
}

fn looked_into(w: &World, kind: &short::Kind) -> Option<String> {
    keep::Keep::on(&w.conn)
        .note_get("short-done", &format!("{}/{KEY}", kind.key))
        .unwrap()
}

fn first_words_of_the_next_start(w: &mut World) -> String {
    let words = Arc::new(Mutex::new(String::new()));
    let heard = Arc::clone(&words);
    goes_on::other_ends(w);
    w.gone_on_end();
    w.sessions
        .expect_start()
        .withf(|id, _, _, _| id.as_str() == ID)
        .times(1)
        .returning(move |_, _, _, command| {
            *heard.lock().unwrap() = command.join(" ");
            Ok(())
        });
    let mocks = Mocks::default();
    w.ctx(|state_dir, sessions, programs, ctx| {
        mocks
            .reviews(state_dir, sessions, programs)
            .start()
            .begin(ctx, KEY)
            .unwrap()
    })
    .unwrap();
    let words = words.lock().unwrap().clone();
    words
}

fn review_now_replaces(name: &str, picture: &Picture, kind: &short::Kind) {
    let mut w = world_with_a_busy_worker(name);
    look_waits(&mut w, picture, kind);

    let said = pressed(&mut w, "now");

    assert!(said.ok, "{}", said.message);
    assert_eq!(state(&mut w).as_deref(), Some("queued"));
    assert_eq!(look(&w), None);
    let entry = entry(&w);
    assert!(entry.asked.is_some() && !entry.short, "{entry:?}");
    let words = first_words_of_the_next_start(&mut w);
    assert!(words.contains(FULL_REVIEW), "{words}");
}

#[test]
fn review_now_replaces_a_waiting_look_at_a_failing_check_with_a_full_review() {
    review_now_replaces("now-checks-look", &failing(&["build"]), &CHECKS);
}

#[test]
fn review_now_replaces_a_waiting_look_at_a_conflict_with_a_full_review() {
    review_now_replaces("now-conflict-look", &conflicting(), &CONFLICT);
}

#[test]
fn a_replaced_look_leaves_the_checks_looked_into_as_they_were_before_it() {
    let mut w = world_with_a_busy_worker("now-look-mark");
    look_waits(&mut w, &failing(&["build"]), &CHECKS);
    moved(&mut w, PassEvent::Start, Who::App);
    moved(&mut w, PassEvent::Done, Who::Session(ID));
    let before = looked_into(&w, &CHECKS);
    assert!(before.is_some());
    look_waits(&mut w, &failing(&["build", "lint"]), &CHECKS);
    assert_ne!(looked_into(&w, &CHECKS), before);

    pressed(&mut w, "now");

    assert_eq!(looked_into(&w, &CHECKS), before);
}

#[test]
fn a_review_that_replaced_a_look_starts_with_auto_review_turned_off_after_the_press() {
    let mut w = world_with_a_busy_worker("now-look-auto-off");
    look_waits(&mut w, &failing(&["build"]), &CHECKS);
    pressed(&mut w, "now");
    pressed(&mut w, "auto-off");
    assert_eq!(state(&mut w).as_deref(), Some("queued"));

    goes_on::other_ends(&mut w);
    workers(&w, 2);
    CheckMeanwhile::check(&w.state_dir(), &mut w.conn, Arc::default());

    assert_eq!(state(&mut w).as_deref(), Some("running"));
}

#[test]
fn review_now_on_a_waiting_full_review_moves_the_same_entry_to_the_front() {
    let mut w = world_with_a_busy_worker("now-full-waits");
    w.ctx(|_, _, _, ctx| ReviewPass::of(KEY).queue(ctx).unwrap());
    Entry {
        at: NOW - 900,
        lines: 40,
        placed: Some(3),
        ..Entry::default()
    }
    .put(&mut w.conn, KEY)
    .unwrap();

    let said = pressed(&mut w, "now");

    assert!(said.ok, "{}", said.message);
    let entry = entry(&w);
    assert_eq!((entry.at, entry.lines), (NOW - 900, 40));
    assert!(entry.asked.is_some() && entry.placed.is_none(), "{entry:?}");
}

#[test]
fn review_now_is_refused_while_the_look_runs_and_the_look_goes_on() {
    let mut w = world_with_a_busy_worker("now-look-runs");
    look_waits(&mut w, &failing(&["build"]), &CHECKS);
    moved(&mut w, PassEvent::Start, Who::App);

    let said = pressed(&mut w, "now");

    refused(&said, "its review runs now");
    assert_eq!(state(&mut w).as_deref(), Some("running"));
    assert_eq!(look(&w), Some(CHECKS.key));
}
