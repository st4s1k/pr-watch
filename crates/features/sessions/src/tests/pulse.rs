use super::*;
use crate::record::Change;
use crate::Session;
use prw_core::store;
use prw_core::table::Who;
use prw_pr::item::ItemEvent;
use prw_pr::items::PrItem;

const T0: i64 = 1_000_000;
const MINUTE: i64 = 60;

struct World {
    dir: StateDir,
    conn: Connection,
}

impl Drop for World {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.dir));
    }
}

fn world(name: &str) -> World {
    let dir = StateDir::new(
        std::env::temp_dir().join(format!("prw-pulse-{}-{name}", std::process::id())),
    );
    let conn = store::open(&dir.join("pr-watch.db")).unwrap();
    World { dir, conn }
}

/// A session of `kind` on the PR, Working since a tool call at `T0`.
fn working(w: &mut World, id: &str, kind: Kind) -> Record {
    on(w, (id, kind), ("acme-orders#171", ""))
}

/// The same on `pr` and the ticket `key`.
fn on(w: &mut World, (id, kind): (&str, Kind), (pr, key): (&str, &str)) -> Record {
    if kind == Kind::Fix {
        finding(w, pr, "f1", &[ItemEvent::Found]);
    }
    let wanted = Record {
        id: id.into(),
        kind,
        pr: pr.into(),
        key: key.into(),
        claude: format!("claude-{id}"),
        since: T0 - 3600,
        began: T0 - 3600,
        state: "starting".into(),
        ..Record::default()
    };
    Record::claim(&mut w.conn, &wanted, false).unwrap();
    let tool = Change {
        state: Some(Session::Working),
        event: "tool",
        tool: Some("Bash"),
        ..Change::default()
    };
    Record::change(&mut w.conn, id, &tool, T0).unwrap();
    Record::get(&w.conn, id).unwrap().unwrap()
}

/// A finding of `pr`, moved by the app through `events`.
fn finding(w: &mut World, pr: &str, id: &str, events: &[ItemEvent]) {
    let mut reg = prw_core::table::Registry::default();
    prw_pr::register(&mut reg);
    keep::put_item(&mut w.conn, pr, id, "finding").unwrap();
    for event in events {
        let item = PrItem::of(pr, id).machine(&w.conn).unwrap();
        let moved = item.advance(*event, Who::App).send(&mut w.conn, &reg, T0);
        moved.unwrap();
    }
}

#[test]
fn a_fix_session_hears_the_ids_it_owes_and_owes_nothing_when_none_is_left() {
    let mut w = world("owed");
    working(&mut w, "fix-1", Kind::Fix);
    let acts = look_at(&mut w, T0 + 16 * MINUTE);
    assert!(
        matches!(&acts[..], [.., Act::Nudge(_, _, items)] if items == "f1 (Open)"),
        "{acts:?}"
    );
    // the push carried the finding's fix: nothing waits for the fix session, so a stop is no sign (`signs`), and
    // the silence of one that still works names no item
    finding(&mut w, "acme-orders#171", "f1", &[ItemEvent::Carried]);
    let acts = look_at(&mut w, T0 + 16 * MINUTE);
    assert!(
        matches!(&acts[..], [.., Act::Nudge(_, Sign::Silent, items)] if items == "the work you were asked for"),
        "{acts:?}"
    );
}

fn look_at(w: &mut World, now: i64) -> Vec<Act> {
    Pulse::new(&mut w.conn, &w.dir).look(now)
}

fn nudges(acts: &[Act]) -> usize {
    acts.iter()
        .filter(|act| matches!(act, Act::Nudge(..)))
        .count()
}

fn looks(acts: &[Act]) -> usize {
    acts.iter()
        .filter(|act| matches!(act, Act::Look(..)))
        .count()
}

#[test]
fn silent_14_minutes_no_sign_16_one_message() {
    let mut w = world("silent");
    working(&mut w, "fix-1", Kind::Fix);
    let mut at = |minutes| look_at(&mut w, T0 + minutes * MINUTE);
    assert_eq!(nudges(&at(14)), 0);
    let acts = at(16);
    assert_eq!(nudges(&acts), 1, "{acts:?}");
    assert!(
        matches!(&acts[..], [.., Act::Nudge(_, Sign::Silent, _)]),
        "{acts:?}"
    );
}

#[test]
fn the_look_comes_only_10_minutes_after_the_message() {
    let mut w = world("look");
    let session = working(&mut w, "fix-1", Kind::Fix);
    let told = Told {
        sign: Sign::Silent,
        at: T0 + 16 * MINUTE,
        step: Step::Told,
    };
    Pulse::new(&mut w.conn, &w.dir).put_told(&session, told);
    let mut at = |minutes| look_at(&mut w, T0 + minutes * MINUTE);
    assert_eq!((nudges(&at(25)), looks(&at(25))), (0, 0), "9 minutes after");
    assert_eq!(
        (nudges(&at(26)), looks(&at(26))),
        (0, 1),
        "10 minutes after"
    );
}

#[test]
fn a_sign_that_went_is_forgotten_and_a_given_up_one_is_not_looked_at_again() {
    let mut w = world("clear");
    let session = working(&mut w, "fix-1", Kind::Fix);
    let told = Told {
        sign: Sign::Silent,
        at: T0,
        step: Step::GivenUp,
    };
    Pulse::new(&mut w.conn, &w.dir).put_told(&session, told);
    let acts = look_at(&mut w, T0 + 40 * MINUTE);
    assert_eq!(looks(&acts), 0, "{acts:?}");
    let beating = look_at(&mut w, T0 + 2 * MINUTE);
    assert!(
        beating.iter().any(|act| matches!(act, Act::Clear(_))),
        "{beating:?}"
    );
}

#[test]
fn a_sleep_over_the_gap_counts_as_nothing() {
    let mut w = world("sleep");
    working(&mut w, "fix-1", Kind::Fix);
    uncounted::paused(true, T0 + MINUTE);
    uncounted::paused(false, T0 + 31 * MINUTE);
    let acts = look_at(&mut w, T0 + 32 * MINUTE);
    assert_eq!(nudges(&acts), 0, "{acts:?}");
}

#[test]
fn a_closed_idle_session_is_not_watched() {
    let mut w = world("closed");
    working(&mut w, "fix-1", Kind::Fix);
    Record::set_state(&mut w.conn, "fix-1", Session::Ended).unwrap();
    assert_eq!(look_at(&mut w, T0 + 60 * MINUTE), []);
}

#[test]
fn a_judge_that_made_its_move_is_closed() {
    let mut w = world("judge");
    let judge = working(&mut w, "fix-1-watch", Kind::Watch);
    Record::set_state(&mut w.conn, "fix-1-watch", Session::Idle).unwrap();
    let acts = look_at(&mut w, T0 + MINUTE);
    assert_eq!(acts.len(), 1, "{acts:?}");
    assert!(matches!(&acts[0], Act::CloseJudge(closed) if closed.id == judge.id));
}

#[test]
fn every_session_silent_at_once_is_a_wait_of_the_mac_and_one_alone_is_not() {
    let mut w = world("all");
    working(&mut w, "fix-1", Kind::Fix);
    on(&mut w, ("fix-2", Kind::Conflict), ("acme-orders#172", ""));
    let acts = look_at(&mut w, T0 + 20 * MINUTE);
    assert_eq!(nudges(&acts), 0, "{acts:?}");
    let beat = Change {
        state: Some(Session::Working),
        event: "tool",
        tool: Some("Bash"),
        ..Change::default()
    };
    Record::change(&mut w.conn, "fix-2", &beat, T0 + 19 * MINUTE).unwrap();
    let acts = look_at(&mut w, T0 + 20 * MINUTE);
    assert_eq!(nudges(&acts), 1, "{acts:?}");
}

#[test]
fn a_run_under_a_mac_wait_mark_is_not_silence() {
    let mut w = world("mark");
    let session = working(&mut w, "fix-1", Kind::Fix);
    let marks = w.dir.join("macwait");
    std::fs::create_dir_all(&marks).unwrap();
    let mark = macwait::Mark {
        pid: std::process::id(),
        since: clock::now(),
        folder: format!("{}/work", w.dir.display()),
        key: None,
    };
    std::fs::write(marks.join("1.json"), serde_json::to_string(&mark).unwrap()).unwrap();
    let mut under = session.clone();
    under.folder = w.dir.display().to_string();
    assert!(Pulse::waits_for_the_mac(
        &Macwait::new(&w.dir).live(),
        &under
    ));
    assert!(!Pulse::waits_for_the_mac(
        &Macwait::new(&w.dir).live(),
        &session
    ));
}

#[test]
fn the_session_that_works_a_pr_beats_for_its_clock() {
    let mut w = world("beat");
    working(&mut w, "fix-1", Kind::Fix);
    let acts = look_at(&mut w, T0 + MINUTE);
    assert!(
        acts.contains(&Act::Beat("acme-orders#171".into(), T0)),
        "{acts:?}"
    );
    keep::note_put(&mut w.conn, OWNER_BEAT, "acme-orders#171", &T0.to_string()).unwrap();
    let acts = look_at(&mut w, T0 + MINUTE);
    assert!(
        !acts.iter().any(|act| matches!(act, Act::Beat(..))),
        "{acts:?}"
    );
}

#[test]
fn a_keep_going_message_of_the_last_10_minutes_counts_as_the_message() {
    let mut w = world("count");
    let session = on(
        &mut w,
        ("plan-1", Kind::Plan),
        ("acme-orders#171", "SHOP-1"),
    );
    let sent = format!("{}:1:{}", session.began, T0 + 12 * MINUTE);
    keep::note_put(&mut w.conn, "ticketgoon", "SHOP-1", &sent).unwrap();
    let acts = look_at(&mut w, T0 + 16 * MINUTE);
    assert_eq!(nudges(&acts), 0, "{acts:?}");
    let counted = Act::Count(session, Sign::Silent, T0 + 12 * MINUTE);
    assert!(acts.contains(&counted), "{acts:?}");
}

#[test]
fn a_sign_gets_one_look_and_the_watch_sends_two_messages_a_start() {
    let mut w = world("once");
    let session = working(&mut w, "fix-1", Kind::Fix);
    let looked = Told {
        sign: Sign::Silent,
        at: T0,
        step: Step::Looked,
    };
    Pulse::new(&mut w.conn, &w.dir).put_told(&session, looked);
    let acts = look_at(&mut w, T0 + 60 * MINUTE);
    assert_eq!(looks(&acts), 0, "{acts:?}");

    keep::note_del(&mut w.conn, SIGN, "fix-1").unwrap();
    let sent = format!("{}:{}:{T0}", session.began, crate::keepgoing::LIMIT);
    keep::note_put(&mut w.conn, NUDGES, "fix-1", &sent).unwrap();
    let at = T0 + 30 * MINUTE;
    let acts = look_at(&mut w, at);
    assert_eq!(nudges(&acts), 0, "{acts:?}");
    assert!(
        acts.contains(&Act::Count(session, Sign::Silent, at)),
        "{acts:?}"
    );
}

#[test]
fn a_session_you_stopped_telling_gets_no_message() {
    let mut w = world("stopped");
    working(&mut w, "fix-1", Kind::Fix);
    Tell::of("fix-1", "acme-orders#171")
        .stop(&mut w.conn)
        .unwrap();
    let acts = look_at(&mut w, T0 + 16 * MINUTE);
    assert_eq!(nudges(&acts), 0, "{acts:?}");
}

#[test]
fn the_later_beat_of_two_sessions_on_one_pr_stays() {
    let mut w = world("beats");
    let mut pulse = Pulse::new(&mut w.conn, &w.dir);
    pulse.do_act(Act::Beat("acme-orders#171".into(), 100), 0);
    pulse.do_act(Act::Beat("acme-orders#171".into(), 50), 0);
    let kept = keep::note_get(&w.conn, OWNER_BEAT, "acme-orders#171").unwrap();
    assert_eq!(kept.as_deref(), Some("100"));
}
