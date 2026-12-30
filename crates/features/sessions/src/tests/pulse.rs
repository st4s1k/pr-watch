use super::*;
use crate::lane::Direct;
use crate::record::{Change, Line};
use crate::Session;
use prw_core::cli::provider::MockProvider;
use prw_core::macwait::{self, Macwait};
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::sessions::MockSessions;
use prw_core::table::Who;
use prw_pr::item::ItemEvent;
use prw_pr::items::PrItem;
use prw_store::store;
use prw_types::clock;

const T0: i64 = 1_000_000;
const MINUTE: i64 = 60;

struct World {
    dir: StateDir,
    conn: Db,
}

impl Drop for World {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.dir));
    }
}

#[test]
fn a_test_run_never_has_the_real_home_as_its_home() {
    testkit::RealHome::refuse_as_home();
    if let (Some(home), Some(real)) = (
        prw_types::computer::Computer::user_dir(),
        testkit::RealHome::path(),
    ) {
        assert_ne!(home, real);
    }
}

fn world(name: &str) -> World {
    let dir = StateDir::new(
        std::env::temp_dir().join(format!("prw-pulse-{}-{name}", std::process::id())),
    );
    let yours = dir.join("your-docker");
    std::fs::create_dir_all(&yours).unwrap();
    std::fs::write(yours.join("config.json"), "{}").unwrap();
    std::env::set_var("DOCKER_CONFIG", &yours);
    let home = dir.join("home");
    std::fs::create_dir_all(&home).unwrap();
    std::env::set_var("HOME", &home);
    let conn = store::open(&dir.join("pr-watch.db")).unwrap();
    World { dir, conn }
}

fn working(w: &mut World, id: &str, kind: Kind) -> Record {
    on(w, (id, kind), ("acme-orders#171", ""))
}

fn sid(id: &str) -> prw_types::SessionId {
    id.parse().unwrap()
}

fn on(w: &mut World, id_kind: (&str, Kind), pr_key: (&str, &str)) -> Record {
    on_in(w, id_kind, pr_key, "")
}

fn on_in(w: &mut World, (id, kind): (&str, Kind), (pr, key): (&str, &str), folder: &str) -> Record {
    if kind == Kind::Fix {
        finding(w, pr, "f1", &[ItemEvent::Found]);
    }
    let wanted = Record {
        kind,
        pr: pr.into(),
        key: crate::sessionkey::SessionKey::parse(key),
        conversation: format!("claude-{id}").parse().ok(),
        folder: folder.into(),
        since: T0 - 3600,
        began: T0 - 3600,
        state: "starting".into(),
        ..Record::new(sid(id))
    };
    Record::claim(&mut w.conn, &wanted, false).unwrap();
    let tool = Change {
        state: Some(Session::Working),
        event: "tool",
        tool: Some("Bash"),
        ..Change::default()
    };
    Record::change(&mut w.conn, &sid(id), &tool, T0).unwrap();
    Record::get(&w.conn, &sid(id)).unwrap().unwrap()
}

fn finding(w: &mut World, pr: &str, id: &str, events: &[ItemEvent]) {
    let mut reg = prw_store::registry::Registry::default();
    prw_pr::register(&mut reg);
    keep::Keep::on(&w.conn).put_item(pr, id, "finding").unwrap();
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
    finding(&mut w, "acme-orders#171", "f1", &[ItemEvent::Carried]);
    let acts = look_at(&mut w, T0 + 16 * MINUTE);
    assert!(
        matches!(&acts[..], [.., Act::Nudge(_, Sign::Silent, items)] if items == "the work you were asked for"),
        "{acts:?}"
    );
}

fn look_at(w: &mut World, now: i64) -> Vec<Act> {
    Pulse::look_on(&w.conn, &w.dir, now).unwrap().acts
}

fn call(w: &mut World, sessions: &MockSessions, programs: &MockPrograms, act: Act, now: i64) {
    Reach {
        state_dir: &w.dir,
        sessions,
        programs,
        claude: &MockProvider::new(),
        notifier: &MockNotifier::new(),
    }
    .call(&Direct::on(&mut w.conn), act, now);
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
    Pulse::put_told_on(&w.conn, &session, told);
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
    Pulse::put_told_on(&w.conn, &session, told);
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
fn eight_hours_of_sleep_via_tick_at_does_not_mark_session_idle() {
    uncounted::reset();
    let mut w = world("sleep-tick");
    working(&mut w, "fix-1", Kind::Fix);
    let eight_hours = 8 * 60 * MINUTE;
    uncounted::tick_at(T0, std::time::Duration::from_secs(0));
    uncounted::tick_at(T0 + eight_hours, std::time::Duration::from_secs(0));
    let acts = look_at(&mut w, T0 + eight_hours + MINUTE);
    assert_eq!(nudges(&acts), 0, "{acts:?}");
    uncounted::reset();
}

#[test]
fn a_closed_idle_session_is_not_watched() {
    let mut w = world("closed");
    working(&mut w, "fix-1", Kind::Fix);
    Record::set_state(&mut w.conn, &sid("fix-1"), Session::Ended).unwrap();
    assert_eq!(look_at(&mut w, T0 + 60 * MINUTE), []);
}

#[test]
fn a_judge_that_made_its_move_is_closed() {
    let mut w = world("judge");
    let judge = working(&mut w, "fix-1-watch", Kind::Watch);
    Record::set_state(&mut w.conn, &sid("fix-1-watch"), Session::Idle).unwrap();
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
    Record::change(&mut w.conn, &sid("fix-2"), &beat, T0 + 19 * MINUTE).unwrap();
    let acts = look_at(&mut w, T0 + 20 * MINUTE);
    assert_eq!(nudges(&acts), 1, "{acts:?}");
}

fn build_wait_of(w: &World, waiter: &str) -> macwait::Held {
    Macwait::new(&w.dir).begin(
        "/work/else",
        macwait::Wait::Build {
            of: Some("fix-9".into()),
            waiter: Some(waiter.into()),
        },
    )
}

#[test]
fn a_session_that_waits_for_a_build_hears_nothing_until_the_wait_is_over() {
    let mut w = world("build-wait");
    working(&mut w, "fix-1", Kind::Fix);
    let late = T0 + 20 * MINUTE;
    let held = build_wait_of(&w, "fix-1");
    let acts = look_at(&mut w, late);
    assert_eq!(nudges(&acts), 0, "{acts:?}");
    drop(held);
    let acts = look_at(&mut w, late);
    assert_eq!(nudges(&acts), 1, "{acts:?}");
    let _of_another = build_wait_of(&w, "fix-2");
    let acts = look_at(&mut w, late);
    assert_eq!(nudges(&acts), 1, "{acts:?}");
}

#[test]
fn a_session_whose_turn_ended_while_it_waits_for_a_build_is_not_idle() {
    let mut w = world("build-wait-idle");
    working(&mut w, "fix-1", Kind::Fix);
    Record::set_state(&mut w.conn, &sid("fix-1"), Session::Idle).unwrap();
    let session = Record::live(&w.conn).unwrap().remove(0);
    let late = T0 + 60 * MINUTE;
    let held = build_wait_of(&w, "fix-1");
    let acts = look_at(&mut w, late);
    assert_eq!(nudges(&acts), 0, "{acts:?}");
    assert!(Pulse::holds(&w.conn, &w.dir, &session, late));
    drop(held);
    let acts = look_at(&mut w, late);
    assert_eq!(nudges(&acts), 1, "{acts:?}");
    assert!(!Pulse::holds(&w.conn, &w.dir, &session, late));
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
    keep::Keep::on(&w.conn)
        .note_put(OWNER_BEAT, "acme-orders#171", &T0.to_string())
        .unwrap();
    let acts = look_at(&mut w, T0 + MINUTE);
    assert!(
        !acts.iter().any(|act| matches!(act, Act::Beat(..))),
        "{acts:?}"
    );
}

#[test]
fn a_chat_on_a_pr_never_beats_for_its_clock() {
    let mut w = world("chat-beat");
    working(&mut w, "orders-171-pr-chat", Kind::Chat);
    let acts = look_at(&mut w, T0 + MINUTE);
    assert!(
        acts.contains(&Act::SessionBeat("orders-171-pr-chat".into(), T0)),
        "the chat's own beat is kept: {acts:?}"
    );
    assert!(
        !acts.iter().any(|act| matches!(act, Act::Beat(..))),
        "a chat is no session on its card: {acts:?}"
    );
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
    Pulse::put_told_on(&w.conn, &session, looked);
    let acts = look_at(&mut w, T0 + 60 * MINUTE);
    assert_eq!(looks(&acts), 0, "{acts:?}");

    keep::Keep::on(&w.conn).note_del(SIGN, "fix-1").unwrap();
    let sent = format!("{}:{}:{T0}", session.began, crate::keepgoing::LIMIT);
    keep::Keep::on(&w.conn)
        .note_put(NUDGES, "fix-1", &sent)
        .unwrap();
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
fn a_stop_that_cannot_be_read_sends_no_nudge_and_closes_no_session() {
    let mut w = world("stop-unread");
    working(&mut w, "fix-1", Kind::Fix);
    let session = stopped(&mut w, "fix-1", T0);
    Tell::of("fix-1", "acme-orders#171")
        .stop(&mut w.conn)
        .unwrap();
    let at = T0 + 2 * MINUTE;
    assert!(!Pulse::holds(&w.conn, &w.dir, &session, at));

    prw_store::testhelp::TestDb::hide_note(&w.conn, "tellstopped", "acme-orders#171").unwrap();
    let (acts, lines) = prw_core::log::captured(|| look_at(&mut w, at));

    assert_eq!(nudges(&acts), 0, "{acts:?}");
    let said = lines
        .iter()
        .filter(|line| line.starts_with("fix-1: no nudge: its notes could not be read: "));
    assert_eq!(said.count(), 1, "{lines:?}");
    let (held, lines) = prw_core::log::captured(|| Pulse::holds(&w.conn, &w.dir, &session, at));
    assert!(held);
    assert_eq!(lines.len(), 1, "{lines:?}");
}

#[test]
fn a_session_beat_is_kept_under_its_own_id() {
    let mut w = world("session-beat");
    Pulse::apply_db(&mut w.conn, Act::SessionBeat("fix-1".into(), 100));
    let kept = keep::Keep::on(&w.conn)
        .note_get(SESSION_BEAT, "fix-1")
        .unwrap();
    assert_eq!(kept.as_deref(), Some("100"));
}

#[test]
fn the_later_beat_of_two_sessions_on_one_pr_stays() {
    let mut w = world("beats");
    Pulse::apply_db(&mut w.conn, Act::Beat("acme-orders#171".into(), 100));
    Pulse::apply_db(&mut w.conn, Act::Beat("acme-orders#171".into(), 50));
    let kept = keep::Keep::on(&w.conn)
        .note_get(OWNER_BEAT, "acme-orders#171")
        .unwrap();
    assert_eq!(kept.as_deref(), Some("100"));
}

fn stopped(w: &mut World, id: &str, at: i64) -> Record {
    let stop = Change {
        state: Some(Session::Idle),
        event: "stop",
        ..Change::default()
    };
    Record::change(&mut w.conn, &sid(id), &stop, at).unwrap();
    Record::get(&w.conn, &sid(id)).unwrap().unwrap()
}

fn sent_signs(acts: &[Act]) -> Vec<Sign> {
    acts.iter()
        .filter_map(|act| {
            if let Act::Nudge(_, sign, _) = act {
                Some(*sign)
            } else {
                None
            }
        })
        .collect()
}

#[test]
fn an_idle_fix_session_with_open_items_is_told_after_two_minutes_on_any_model() {
    let mut w = world("idle");
    working(&mut w, "fix-1", Kind::Fix);
    stopped(&mut w, "fix-1", T0 + MINUTE);
    let early = look_at(&mut w, T0 + 3 * MINUTE - 1);
    assert_eq!(nudges(&early), 0, "{early:?}");
    let acts = look_at(&mut w, T0 + 3 * MINUTE);
    assert_eq!(sent_signs(&acts), [Sign::IdleOpen], "{acts:?}");
    assert!(
        matches!(&acts[..], [.., Act::Nudge(_, _, items)] if items == "f1 (Open)"),
        "{acts:?}"
    );
}

#[test]
fn the_watch_looks_10_awake_minutes_after_the_message_and_holds_the_session_till_then() {
    let mut w = world("idlelook");
    working(&mut w, "fix-1", Kind::Fix);
    let session = stopped(&mut w, "fix-1", T0);
    let told = Told {
        sign: Sign::IdleOpen,
        at: T0 + 2 * MINUTE,
        step: Step::Told,
    };
    assert!(
        Pulse::holds(&w.conn, &w.dir, &session, T0 + MINUTE),
        "no message yet"
    );
    Pulse::put_told_on(&w.conn, &session, told);
    assert!(
        Pulse::holds(&w.conn, &w.dir, &session, T0 + 29 * MINUTE),
        "29 minutes idle, not looked at"
    );
    let mut at = |minutes| look_at(&mut w, T0 + minutes * MINUTE);
    assert_eq!(looks(&at(11)), 0);
    assert_eq!(looks(&at(12)), 1);
    let looked = Told {
        step: Step::Looked,
        ..told
    };
    Pulse::put_told_on(&w.conn, &session, looked);
    assert!(
        !Pulse::holds(&w.conn, &w.dir, &session, T0 + 13 * MINUTE),
        "the watch looked"
    );
}

#[test]
fn a_look_that_keeps_breaking_lets_the_idle_session_go_at_30_minutes() {
    let mut w = world("brokenlook");
    working(&mut w, "fix-1", Kind::Fix);
    let session = stopped(&mut w, "fix-1", T0);
    let told = Told {
        sign: Sign::IdleOpen,
        at: T0 + 2 * MINUTE,
        step: Step::Told,
    };
    Pulse::put_told_on(&w.conn, &session, told);
    assert!(Pulse::holds(
        &w.conn,
        &w.dir,
        &session,
        T0 + 30 * MINUTE - 1
    ));
    assert!(
        !Pulse::holds(&w.conn, &w.dir, &session, T0 + 30 * MINUTE),
        "the sign still at told after 30 idle minutes: the close and the pass's end go on"
    );
}

#[test]
fn a_session_that_reported_its_result_gets_no_message_and_no_look() {
    let mut w = world("reported");
    let session = working(&mut w, "fix-1", Kind::Fix);
    stopped(&mut w, "fix-1", T0 + MINUTE);
    keep::Keep::on(&w.conn)
        .put_done("acme-orders#171", "fix-1", "pushed", false, T0 + MINUTE)
        .unwrap();
    let acts = look_at(&mut w, T0 + 30 * MINUTE);
    assert_eq!((nudges(&acts), looks(&acts)), (0, 0), "{acts:?}");
    assert!(
        !Pulse::holds(&w.conn, &w.dir, &session, T0 + 3 * MINUTE),
        "its 30 minute close stays"
    );
}

#[test]
fn a_wait_on_pr_watch_is_no_wait_and_a_wait_for_a_person_is() {
    let mut w = world("waits");
    working(&mut w, "fix-1", Kind::Fix);
    stopped(&mut w, "fix-1", T0);
    let line = |on: &str| Line {
        doing: "x".into(),
        waits: "the push".into(),
        on: on.into(),
        at: T0,
    };
    Record::set_line(&mut w.conn, &sid("fix-1"), &line("PR Watch")).unwrap();
    let acts = look_at(&mut w, T0 + 2 * MINUTE);
    assert_eq!(sent_signs(&acts), [Sign::IdleOpen], "{acts:?}");
    Record::set_line(&mut w.conn, &sid("fix-1"), &line("you")).unwrap();
    let acts = look_at(&mut w, T0 + 2 * MINUTE);
    assert_eq!(nudges(&acts), 0, "{acts:?}");
}

fn pass(w: &mut World, id: &str, step: Option<usize>, mine: bool) {
    let pr = "acme-orders#171";
    w.conn
        .write(|tx| tx.exec(
            "INSERT INTO states (tbl, key, state, version, since, \"by\", why) VALUES ('pass', ?1, 'running', 1, ?2, 'app', 'x')",
            prw_store::store::params![pr, T0],
        ))
        .unwrap();
    keep::Keep::on(&w.conn)
        .note_put(prw_pr::engine::PASS_SESSION, pr, id)
        .unwrap();
    if let Some(step) = step {
        let moves = serde_json::json!([[step, T0]]).to_string();
        keep::Keep::on(&w.conn)
            .note_put(prw_pr::engine::REVIEW_MOVES, pr, &moves)
            .unwrap();
    }
    let picture = prw_pr::picture::Picture {
        key: pr.into(),
        mine,
        ..Default::default()
    };
    let facts = serde_json::to_string(&picture).unwrap();
    keep::Keep::on(&w.conn)
        .put_picture("pr", pr, T0, &facts)
        .unwrap();
}

fn items_of(acts: &[Act]) -> String {
    acts.iter()
        .find_map(|act| {
            if let Act::Nudge(_, _, items) = act {
                Some(items.clone())
            } else {
                None
            }
        })
        .unwrap_or_default()
}

#[test]
fn an_idle_review_hears_the_steps_left_and_a_private_one_skips_its_own() {
    let mut w = world("review");
    working(&mut w, "review-1", Kind::Review);
    stopped(&mut w, "review-1", T0);
    pass(&mut w, "review-1", Some(3), false);
    let acts = look_at(&mut w, T0 + 2 * MINUTE);
    let said =
        "reading the code, looking for problems, posting comments, posting the verdict, end-pass";
    assert_eq!(items_of(&acts), said, "{acts:?}");

    let mut private = world("reviewprivate");
    working(&mut private, "review-1", Kind::Review);
    stopped(&mut private, "review-1", T0);
    pass(&mut private, "review-1", Some(3), true);
    let acts = look_at(&mut private, T0 + 2 * MINUTE);
    assert_eq!(
        items_of(&acts),
        "reading the code, looking for problems, self-end",
        "{acts:?}"
    );

    let mut first = world("reviewbefore");
    working(&mut first, "review-1", Kind::Review);
    stopped(&mut first, "review-1", T0);
    pass(&mut first, "review-1", None, false);
    let acts = look_at(&mut first, T0 + 2 * MINUTE);
    assert_eq!(
        items_of(&acts),
        "start-pass, the review's steps and end-pass",
        "{acts:?}"
    );
}

#[test]
fn an_idle_review_gets_one_message_however_many_checks_look() {
    let mut w = world("reviewonce");
    working(&mut w, "review-1", Kind::Review);
    stopped(&mut w, "review-1", T0);
    pass(&mut w, "review-1", Some(3), false);
    let now = T0 + 3 * MINUTE;
    let acts = look_at(&mut w, now);
    assert_eq!(nudges(&acts), 1, "{acts:?}");
    let session = Record::get(&w.conn, &sid("review-1")).unwrap().unwrap();
    let sent = format!("{}:1:{now}", session.began);
    keep::Keep::on(&w.conn)
        .note_put(NUDGES, "review-1", &sent)
        .unwrap();
    let told = Told {
        sign: Sign::IdleOpen,
        at: now,
        step: Step::Told,
    };
    Pulse::put_told_on(&w.conn, &session, told);
    let after_check = look_at(&mut w, now + MINUTE);
    assert_eq!((nudges(&after_check), looks(&after_check)), (0, 0));
    let after_look = look_at(&mut w, now + 10 * MINUTE);
    assert_eq!((nudges(&after_look), looks(&after_look)), (0, 1));
}

#[test]
fn a_short_pass_an_end_pass_on_its_way_or_a_prompt_in_the_window_get_no_message() {
    let mut w = world("nomessage");
    working(&mut w, "review-1", Kind::Review);
    stopped(&mut w, "review-1", T0);
    pass(&mut w, "review-1", Some(3), false);
    keep::Keep::on(&w.conn)
        .note_put(prw_pr::engine::PASS_SHORT, "acme-orders#171", "conflict\tx")
        .unwrap();
    assert_eq!(nudges(&look_at(&mut w, T0 + 3 * MINUTE)), 0, "a short pass");
    keep::Keep::on(&w.conn)
        .note_del(prw_pr::engine::PASS_SHORT, "acme-orders#171")
        .unwrap();
    keep::Keep::on(&w.conn)
        .note_put(
            prw_pr::engine::REVIEW_END,
            "acme-orders#171",
            "{\"state\":\"pending\"}",
        )
        .unwrap();
    assert_eq!(
        nudges(&look_at(&mut w, T0 + 3 * MINUTE)),
        0,
        "end-pass on its way"
    );
    keep::Keep::on(&w.conn)
        .note_del(prw_pr::engine::REVIEW_END, "acme-orders#171")
        .unwrap();
    assert_eq!(
        nudges(&look_at(&mut w, T0 + 3 * MINUTE)),
        1,
        "control: both gone"
    );

    let idle = stopped(&mut w, "review-1", T0);
    let asking = [Call {
        what: "AskUserQuestion {}".into(),
        ..Call::default()
    }];
    assert!(Pulse::held(&idle, &asking, None), "a question dialog");
    let approval = Record {
        event: "approval".into(),
        ..idle.clone()
    };
    assert!(Pulse::held(&approval, &[], None), "an approval");
    let answered = [Call {
        what: "AskUserQuestion {}".into(),
        result: "yes".into(),
        ..Call::default()
    }];
    assert!(!Pulse::held(&idle, &answered, None));
}

#[test]
fn a_third_message_is_never_sent_and_the_count_is_in_one_note() {
    let mut w = world("third");
    working(&mut w, "fix-1", Kind::Fix);
    let session = stopped(&mut w, "fix-1", T0);
    let sent = format!("{}:{}:{T0}", session.began, crate::keepgoing::LIMIT);
    keep::Keep::on(&w.conn)
        .note_put(NUDGES, "fix-1", &sent)
        .unwrap();
    let at = T0 + 30 * MINUTE;
    let acts = look_at(&mut w, at);
    assert_eq!(nudges(&acts), 0, "{acts:?}");
    let counted = Act::Count(session, Sign::IdleOpen, at);
    assert!(acts.contains(&counted), "{acts:?}");
}

#[test]
fn a_message_of_an_old_sender_is_no_message() {
    let mut w = world("oldnote");
    let session = working(&mut w, "fix-1", Kind::Fix);
    stopped(&mut w, "fix-1", T0);
    let sent = format!("{}:1:{}", session.began, T0 + MINUTE);
    keep::Keep::on(&w.conn)
        .note_put("reviewgoon", "acme-orders#171", &sent)
        .unwrap();
    let acts = look_at(&mut w, T0 + 3 * MINUTE);
    assert_eq!(sent_signs(&acts), [Sign::IdleOpen], "{acts:?}");
}

fn background_turn(w: &World, at: i64) -> std::path::PathBuf {
    let path = w.dir.join("transcript.jsonl");
    let user = serde_json::json!({"type": "user", "timestamp": prw_types::clock::stamp(at),
        "message": {"content": "go on"}});
    let run = serde_json::json!({"type": "assistant", "message": {"content": [
        {"type": "tool_use", "input": {"command": "cargo test", "run_in_background": true}}]}});
    std::fs::write(&path, format!("{user}\n{run}\n")).unwrap();
    path
}

#[test]
fn a_background_run_of_an_earlier_start_does_not_hold_the_session() {
    let mut w = world("heldsince");
    working(&mut w, "fix-1", Kind::Fix);
    let idle = stopped(&mut w, "fix-1", T0);
    let plan_turn = background_turn(&w, idle.began - 60);
    assert!(
        !Pulse::held(&idle, &[], Some(&plan_turn)),
        "the plan's run, before this start"
    );
    let own_turn = background_turn(&w, idle.began + 60);
    assert!(
        Pulse::held(&idle, &[], Some(&own_turn)),
        "control: its own run"
    );
}

#[test]
fn a_session_that_never_began_is_not_held_so_its_start_limit_still_closes_it() {
    let mut w = world("starting");
    working(&mut w, "fix-1", Kind::Fix);
    let back = Change {
        state: Some(Session::Starting),
        event: "start",
        ..Change::default()
    };
    Record::change(&mut w.conn, &sid("fix-1"), &back, T0).unwrap();
    let session = Record::get(&w.conn, &sid("fix-1")).unwrap().unwrap();
    assert_eq!(session.state, "starting");
    assert!(!Pulse::holds(&w.conn, &w.dir, &session, T0));
}

#[test]
fn a_wait_names_pr_watch_only_as_a_whole_name() {
    let line = |on: &str| Line {
        waits: "x".into(),
        on: on.into(),
        ..Line::default()
    };
    for app in [
        "PR Watch",
        "pr-watch",
        "prw",
        "the app",
        "The App (PR Watch)",
    ] {
        assert!(!line(app).for_a_person(), "{app}");
    }
    for person in ["the approver", "the application owner", "you", "Priya"] {
        assert!(line(person).for_a_person(), "{person}");
    }
}

#[test]
fn a_review_with_no_picture_is_not_private_and_ends_with_end_pass() {
    let mut w = world("nopicture");
    working(&mut w, "review-1", Kind::Review);
    stopped(&mut w, "review-1", T0);
    pass(&mut w, "review-1", Some(3), false);
    w.conn
        .write(|tx| tx.exec("DELETE FROM pictures", []))
        .unwrap();
    let acts = look_at(&mut w, T0 + 2 * MINUTE);
    assert_eq!(
        items_of(&acts),
        "reading the code, looking for problems, posting comments, posting the verdict, end-pass",
        "{acts:?}"
    );
}

#[test]
fn an_unknown_skill_starts_the_session_again_once_and_the_second_ends_it_for_good() {
    let mut w = world("unknown-skill");
    let session = working(&mut w, "fix-1", Kind::Fix);
    assert_eq!(Pulse::skill_tried(&w.conn, &session), None);
    let (sessions, programs) = closing();
    call(
        &mut w,
        &sessions,
        &programs,
        Act::UnknownSkill(session.clone(), 1),
        T0,
    );
    assert_eq!(
        Pulse::skill_tried(&w.conn, &session),
        Some(1),
        "started again once"
    );
    let state = |w: &World| Record::get(&w.conn, &sid("fix-1")).unwrap().unwrap().state;
    let (sessions, programs) = closing();
    call(
        &mut w,
        &sessions,
        &programs,
        Act::UnknownSkill(session.clone(), 2),
        T0 + MINUTE,
    );
    assert_eq!(state(&w), "ended", "the second answer ends it");
    assert_eq!(
        Pulse::skill_tried(&w.conn, &session),
        Some(1),
        "no third start"
    );
}

fn pass_ended(w: &mut World) {
    w.conn
        .write(|tx| tx.exec("UPDATE states SET state = 'ended' WHERE tbl = 'pass'", []))
        .unwrap();
}

#[test]
fn a_conflict_or_check_session_owes_its_job_only_while_its_own_pass_runs() {
    let job = "the job PR Watch gave you";
    for (name, kind) in [("conflict", Kind::Conflict), ("checks", Kind::Check)] {
        let mut w = world(name);
        working(&mut w, "job-1", kind);
        stopped(&mut w, "job-1", T0);
        let own = look_at(&mut w, T0 + 3 * MINUTE);
        assert_eq!(items_of(&own), job, "no pass of its own: {own:?}");
        pass(&mut w, "job-1", None, false);
        let running = look_at(&mut w, T0 + 6 * MINUTE);
        assert_eq!(items_of(&running), job, "{name} pass running: {running:?}");
        pass_ended(&mut w);
        let ended = look_at(&mut w, T0 + 9 * MINUTE);
        assert_eq!(nudges(&ended), 0, "{name} pass ended: {ended:?}");
    }
}

#[test]
fn a_finished_short_pass_gets_no_nudge_after_another_pass_queues() {
    let job = "the job PR Watch gave you";
    for (name, kind) in [("conflict", Kind::Conflict), ("checks", Kind::Check)] {
        let mut w = world(&format!("short-requeue-{name}"));
        working(&mut w, "job-1", kind);
        stopped(&mut w, "job-1", T0);
        pass(&mut w, "job-1", None, false);
        pass_ended(&mut w);
        keep::Keep::on(&w.conn)
            .put_done("acme-orders#171", "job-1", "done", true, T0)
            .unwrap();
        prw_store::door::Kept::forget(&mut w.conn, prw_pr::engine::PASS, "acme-orders#171")
            .unwrap();
        keep::Keep::on(&w.conn)
            .note_del(prw_pr::engine::PASS_SESSION, "acme-orders#171")
            .unwrap();
        let after_queue = look_at(&mut w, T0 + 3 * MINUTE);
        assert_eq!(
            nudges(&after_queue),
            0,
            "{name} pass ended and cleared: {after_queue:?}"
        );

        on(&mut w, ("own-1", kind), ("acme-orders#172", ""));
        stopped(&mut w, "own-1", T0);
        let own = look_at(&mut w, T0 + 3 * MINUTE);
        assert_eq!(items_of(&own), job, "{name} own-PR session: {own:?}");
    }
}

fn closing() -> (MockSessions, MockPrograms) {
    let mut sessions = MockSessions::new();
    sessions.expect_end().times(1).returning(|_| Ok(()));
    sessions
        .expect_info()
        .returning(|id| Err(prw_core::session::ClientError::NotRunning(id.to_string())));
    sessions
        .expect_start()
        .returning(|_, _, _, _| Err(prw_core::session::StartError::NoCommand));
    (sessions, no_docker())
}

fn no_docker() -> MockPrograms {
    let mut programs = MockPrograms::new();
    programs
        .expect_docker_prune()
        .returning(|_| Err(prw_core::process::Failed::Said("no docker".into())));
    programs
}

#[test]
fn ownstop_marked_idle_session_has_no_sign() {
    let mut w = world("ownstop-idle");
    let session = working(&mut w, "fix-1", Kind::Fix);
    stopped(&mut w, "fix-1", T0);
    crate::ownstop::OwnStop::of(&w.conn, "fix-1")
        .put(&crate::ownstop::OwnStopMark {
            state: crate::ownstop::OwnStop::WAITS.into(),
            word: "settled".into(),
            tried: None,
        })
        .unwrap();
    let acts = look_at(&mut w, T0 + 16 * MINUTE);
    assert_eq!(nudges(&acts), 0, "{acts:?}");
    assert_eq!(looks(&acts), 0, "{acts:?}");
    assert!(
        Pulse::holds(&w.conn, &w.dir, &session, T0 + 60 * MINUTE),
        "marked session stays held for reap"
    );
}

fn hearing(sends: impl Into<mockall::TimesRange>) -> MockSessions {
    let mut sessions = MockSessions::new();
    sessions.expect_send().times(sends).returning(|_, _| Ok(()));
    sessions
}

fn tick(w: &mut World, last: &LastLook, now: i64) -> bool {
    tick_with(w, &hearing(..), last, now)
}

fn tick_with(w: &mut World, sessions: &MockSessions, last: &LastLook, now: i64) -> bool {
    Reach {
        state_dir: &w.dir,
        sessions,
        programs: &MockPrograms::new(),
        claude: &MockProvider::new(),
        notifier: &MockNotifier::new(),
    }
    .run_at(&Direct::on(&mut w.conn), last, now)
}

#[test]
fn pulse_run_keeps_stamp_in_memory_without_touching_db_and_respects_60s_window() {
    let mut w = world("stamp-memory");
    let reader = store::read(&w.dir.join("pr-watch.db")).unwrap();
    let version_before = reader.rx().data_version().unwrap();
    let stamp = LastLook::never();

    let ran_first = tick(&mut w, &stamp, T0);
    assert!(ran_first, "first call runs at once");
    assert_eq!(reader.rx().data_version().unwrap(), version_before);
    assert_eq!(
        keep::Keep::on(&w.conn).note_get("pulse", "all").unwrap(),
        None
    );

    let ran_second = tick(&mut w, &stamp, T0 + 30);
    assert!(!ran_second, "second call within 60 s does nothing");
    assert_eq!(reader.rx().data_version().unwrap(), version_before);

    let ran_after_60s = tick(&mut w, &stamp, T0 + 60);
    assert!(ran_after_60s, "call after 60 s runs again");
    assert_eq!(reader.rx().data_version().unwrap(), version_before);

    let fresh_process_stamp = LastLook::never();
    let ran_fresh = tick(&mut w, &fresh_process_stamp, T0 + 61);
    assert!(ran_fresh, "fresh process runs at once");
    assert_eq!(reader.rx().data_version().unwrap(), version_before);
}

fn nudged(w: &mut World, session: &Record, sends: usize, at: i64) -> u32 {
    let sessions = hearing(sends);
    let programs = MockPrograms::new();
    let nudge = Act::Nudge(session.clone(), Sign::Silent, "f1".into());
    call(w, &sessions, &programs, nudge, at);
    Pulse::sent(&w.conn, session).0
}

#[test]
fn a_nudge_at_a_prompt_is_not_counted_and_goes_once_after_the_prompt() {
    let mut w = world("nudgeprompt");
    let session = Record {
        host: Some(sid("fix-1")),
        ..working(&mut w, "fix-1", Kind::Fix)
    };

    Record::set_state(&mut w.conn, &session.id, Session::WaitsForApproval).unwrap();
    assert_eq!(nudged(&mut w, &session, 0, T0 + 1000), 0);
    Record::set_state(&mut w.conn, &session.id, Session::Idle).unwrap();
    assert_eq!(nudged(&mut w, &session, 1, T0 + 1100), 1);
}

fn home_of_claude(w: &World) -> std::path::PathBuf {
    let projects = w.dir.join("claude-home").join("projects");
    std::fs::create_dir_all(projects.join("one-folder")).unwrap();
    std::fs::create_dir_all(projects.join("other-folder")).unwrap();
    std::env::set_var("CLAUDE_CONFIG_DIR", w.dir.join("claude-home"));
    projects
}

fn slug(path: &std::path::Path) -> String {
    let real = prw_types::hostpath::HostPath::canonical(path).unwrap();
    real.to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

fn log_at(projects: &std::path::Path, folder: &str, id: &str) -> std::path::PathBuf {
    let dir = projects.join(folder);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("claude-{id}.jsonl"));
    std::fs::write(&path, "{}\n").unwrap();
    path
}

fn written(path: &std::path::Path) -> i64 {
    let time = std::fs::metadata(path).unwrap().modified().unwrap();
    i64::try_from(
        time.duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs(),
    )
    .unwrap()
}

fn beat_of(acts: &[Act]) -> i64 {
    acts.iter()
        .find_map(|act| {
            if let Act::Beat(_, at) = act {
                Some(*at)
            } else {
                None
            }
        })
        .unwrap_or_else(|| panic!("no beat in {acts:?}"))
}

fn listed() -> usize {
    prw_core::cli::log::SessionLog::folders_listed()
}

#[cfg(unix)]
fn mark_of(w: &World, name: &str, pid: u32) -> std::path::PathBuf {
    let marks = w.dir.join("macwait");
    std::fs::create_dir_all(&marks).unwrap();
    let mark = macwait::Mark {
        pid,
        since: clock::now(),
        folder: format!("{}/work", w.dir.display()),
        key: None,
        wait: macwait::Wait::Mac,
    };
    let file = marks.join(name);
    std::fs::write(&file, serde_json::to_string(&mark).unwrap()).unwrap();
    file
}

#[cfg(unix)]
const GONE: u32 = 2_000_000_000;

#[cfg(unix)]
#[test]
fn a_look_with_no_live_session_opens_no_folder_and_reads_no_mark() {
    let w = world("no-live");
    home_of_claude(&w);
    let dead = mark_of(&w, "dead.json", GONE);
    let before = listed();
    let mut w = w;
    let acts = look_at(&mut w, T0 + MINUTE);
    assert!(acts.is_empty(), "{acts:?}");
    assert_eq!(listed(), before, "a folder under projects was listed");
    assert!(dead.exists(), "a mark was read");
}

#[test]
fn a_live_session_whose_log_is_at_its_own_path_is_found_and_no_folder_is_listed() {
    let mut w = world("own-path");
    let projects = home_of_claude(&w);
    let work = w.dir.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let log = log_at(&projects, &slug(&work), "fix-1");
    on_in(
        &mut w,
        ("fix-1", Kind::Fix),
        ("acme-orders#171", ""),
        &work.to_string_lossy(),
    );
    let before = listed();
    let acts = look_at(&mut w, T0 + MINUTE);
    assert_eq!(beat_of(&acts), written(&log), "{acts:?}");
    assert_eq!(listed(), before, "the folders were scanned");
}

#[cfg(unix)]
#[test]
fn a_live_session_in_a_symlinked_folder_is_found_at_the_real_path_and_no_folder_is_listed() {
    let mut w = world("own-path-link");
    let projects = home_of_claude(&w);
    let work = w.dir.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let link = w.dir.join("link");
    std::os::unix::fs::symlink(&work, &link).unwrap();
    let log = log_at(&projects, &slug(&work), "fix-1");
    on_in(
        &mut w,
        ("fix-1", Kind::Fix),
        ("acme-orders#171", ""),
        &link.to_string_lossy(),
    );
    let before = listed();
    let acts = look_at(&mut w, T0 + MINUTE);
    assert_eq!(beat_of(&acts), written(&log), "{acts:?}");
    assert_eq!(listed(), before, "the folders were scanned");
}

#[test]
fn a_log_under_another_folder_is_found_by_one_scan_and_not_looked_for_again() {
    let mut w = world("elsewhere");
    let projects = home_of_claude(&w);
    let log = log_at(&projects, "other-folder", "fix-1");
    let work = w.dir.join("work").to_string_lossy().into_owned();
    on_in(&mut w, ("fix-1", Kind::Fix), ("acme-orders#171", ""), &work);
    let before = listed();
    let first = look_at(&mut w, T0 + MINUTE);
    assert_eq!(beat_of(&first), written(&log), "{first:?}");
    assert_eq!(listed(), before + 1);
    let second = look_at(&mut w, T0 + 2 * MINUTE);
    assert_eq!(beat_of(&second), written(&log), "{second:?}");
    assert_eq!(listed(), before + 1, "the second look scanned again");
}

#[test]
fn a_session_with_no_log_yet_is_found_the_moment_its_file_appears_at_its_own_path() {
    let mut w = world("appears");
    let projects = home_of_claude(&w);
    let work = w.dir.join("work");
    std::fs::create_dir_all(&work).unwrap();
    on_in(
        &mut w,
        ("fix-1", Kind::Fix),
        ("acme-orders#171", ""),
        &work.to_string_lossy(),
    );
    let first = look_at(&mut w, T0 + MINUTE);
    assert_eq!(beat_of(&first), T0, "{first:?}");
    let log = log_at(&projects, &slug(&work), "fix-1");
    let second = look_at(&mut w, T0 + 2 * MINUTE);
    assert_eq!(beat_of(&second), written(&log), "{second:?}");
}

#[test]
fn a_log_not_found_anywhere_is_scanned_for_again_only_after_ten_minutes() {
    let mut w = world("ten-minutes");
    let projects = home_of_claude(&w);
    let work = w.dir.join("work").to_string_lossy().into_owned();
    on_in(&mut w, ("fix-1", Kind::Fix), ("acme-orders#171", ""), &work);
    let before = listed();
    look_at(&mut w, T0 + MINUTE);
    look_at(&mut w, T0 + 5 * MINUTE);
    assert_eq!(listed(), before + 1, "scanned again inside ten minutes");
    let log = log_at(&projects, "other-folder", "fix-1");
    let later = look_at(&mut w, T0 + 12 * MINUTE);
    assert_eq!(listed(), before + 2);
    assert_eq!(beat_of(&later), written(&log), "{later:?}");
}

#[test]
fn a_kept_log_that_is_gone_from_the_disk_is_looked_for_again() {
    let mut w = world("gone");
    let projects = home_of_claude(&w);
    let old = log_at(&projects, "other-folder", "fix-1");
    let work = w.dir.join("work").to_string_lossy().into_owned();
    on_in(&mut w, ("fix-1", Kind::Fix), ("acme-orders#171", ""), &work);
    look_at(&mut w, T0 + MINUTE);
    std::fs::remove_file(&old).unwrap();
    let moved = log_at(&projects, "one-folder", "fix-1");
    let again = look_at(&mut w, T0 + 2 * MINUTE);
    assert_eq!(beat_of(&again), written(&moved), "{again:?}");
}

#[test]
fn sessions_without_a_log_share_one_listing_of_the_folders() {
    let mut w = world("one-listing");
    home_of_claude(&w);
    for n in 1..=5 {
        let work = w
            .dir
            .join(format!("work-{n}"))
            .to_string_lossy()
            .into_owned();
        on_in(
            &mut w,
            (&format!("fix-{n}"), Kind::Fix),
            (&format!("acme-orders#{}", 170 + n), ""),
            &work,
        );
    }
    let before = listed();
    look_at(&mut w, T0 + MINUTE);
    assert_eq!(listed(), before + 1);
}

#[cfg(unix)]
#[test]
fn a_look_deletes_the_mark_of_a_process_that_is_gone_and_keeps_a_live_one() {
    let mut w = world("dead-mark");
    home_of_claude(&w);
    working(&mut w, "fix-1", Kind::Fix);
    let dead = mark_of(&w, "dead.json", GONE);
    let alive = mark_of(&w, "alive.json", std::process::id());
    look_at(&mut w, T0 + MINUTE);
    assert!(!dead.exists(), "the dead mark stayed");
    assert!(alive.exists(), "the live mark was deleted");
}

#[test]
fn a_nudge_decided_for_a_sessions_old_run_is_not_sent_to_its_new_run() {
    let mut w = world("nudgeoldrun");
    let stale = Record {
        host: Some(sid("fix-1")),
        ..working(&mut w, "fix-1", Kind::Fix)
    };
    Record::set_state(&mut w.conn, &stale.id, Session::Ended).unwrap();
    let again = Record {
        began: T0,
        ..stale.clone()
    };
    Record::claim(&mut w.conn, &again, true).unwrap();

    nudged(&mut w, &stale, 0, T0 + 60);

    let note = keep::Keep::on(&w.conn).note_get(NUDGES, "fix-1").unwrap();
    assert_eq!(note, None);
}

fn serve_renamed(w: &World, from: &str, to: &str) {
    prw_store::testhelp::TestDb::rename_table(&w.dir.join("pr-watch.db"), from, to).unwrap();
}

fn nudged_to_the_limit(w: &World, session: &Record) {
    let sent = format!("{}:{}:{T0}", session.began, crate::keepgoing::LIMIT);
    keep::Keep::on(&w.conn)
        .note_put(NUDGES, session.id.as_str(), &sent)
        .unwrap();
}

#[test]
fn a_nudge_count_that_cannot_be_read_sends_no_nudge() {
    let mut w = world("unreadcount");
    let session = working(&mut w, "fix-1", Kind::Fix);
    nudged_to_the_limit(&w, &session);
    let at = T0 + 30 * MINUTE;
    serve_renamed(&w, "serve", "serve_gone");

    let (acts, lines) = prw_core::log::captured(|| look_at(&mut w, at));

    assert_eq!(nudges(&acts), 0, "{acts:?}");
    let told: Vec<_> = lines
        .iter()
        .filter(|line| line.starts_with("fix-1: no nudge: its notes could not be read: "))
        .collect();
    assert_eq!(told.len(), 1, "{lines:?}");
    assert!(told[0].contains("serve"), "the reason is told: {told:?}");

    assert!(
        acts.iter().all(Pulse::is_db_only),
        "only a call types a message: {acts:?}"
    );
    serve_renamed(&w, "serve_gone", "serve");
    assert_eq!(
        Pulse::sent(&w.conn, &session),
        (crate::keepgoing::LIMIT, T0)
    );
    let acts = look_at(&mut w, at);
    assert!(
        acts.iter()
            .any(|act| matches!(act, Act::Count(_, Sign::Silent, when) if *when == at)),
        "{acts:?}"
    );
}

fn note_unread(w: &mut World, kind: &str, id: &str) {
    let name = format!("note:{kind}:{id}");
    w.conn
        .write(|tx| {
            tx.exec(
                "INSERT OR REPLACE INTO serve (name, value) VALUES (?1, x'ff')",
                [&name],
            )
        })
        .unwrap();
    assert!(keep::Keep::on(&w.conn).note_get(kind, id).is_err());
}

#[test]
fn one_unread_note_of_a_session_is_enough_to_send_no_nudge() {
    for note in [SIGN, NUDGES] {
        let mut w = world(&format!("unread-{note}"));
        let session = working(&mut w, "fix-1", Kind::Fix);
        note_unread(&mut w, note, "fix-1");
        let (act, lines) = prw_core::log::captured(|| {
            let sign = Some(Sign::Silent);
            Pulse::decide(&w.conn, &session, sign, None, None, T0 + 30 * MINUTE)
        });
        assert_eq!(act, None, "{note}");
        assert_eq!(lines.len(), 1, "{note}: {lines:?}");
    }
}

#[test]
fn a_question_that_cannot_be_read_gets_no_nudge_into_it() {
    let mut w = world("unreadasking");
    working(&mut w, "fix-1", Kind::Fix);
    stopped(&mut w, "fix-1", T0);
    note_unread(&mut w, crate::event::ASKING, "fix-1");
    let acts = look_at(&mut w, T0 + 3 * MINUTE);
    assert_eq!(nudges(&acts), 0, "{acts:?}");
}

#[test]
fn an_idle_session_whose_sign_cannot_be_read_is_still_held() {
    let mut w = world("unreadhold");
    working(&mut w, "fix-1", Kind::Fix);
    let session = stopped(&mut w, "fix-1", T0);
    serve_renamed(&w, "serve", "serve_gone");
    assert!(Pulse::holds(&w.conn, &w.dir, &session, T0 + MINUTE));
}

#[test]
fn a_question_that_cannot_be_read_keeps_the_sign_so_a_looked_at_session_is_not_nudged_again() {
    let mut w = world("unreadaskingkeeps");
    working(&mut w, "fix-1", Kind::Fix);
    let session = stopped(&mut w, "fix-1", T0);
    let looked = Told {
        sign: Sign::IdleOpen,
        at: T0 + 2 * MINUTE,
        step: Step::Looked,
    };
    Pulse::put_told_on(&w.conn, &session, looked);
    let sent = format!("{}:1:{}", session.began, T0 + 2 * MINUTE);
    keep::Keep::on(&w.conn)
        .note_put(NUDGES, "fix-1", &sent)
        .unwrap();
    note_unread(&mut w, crate::event::ASKING, "fix-1");

    let (acts, lines) = prw_core::log::captured(|| look_at(&mut w, T0 + 20 * MINUTE));

    assert!(
        !acts.iter().any(|act| matches!(act, Act::Clear(_))),
        "{acts:?}"
    );
    assert!(
        matches!(
            &acts[..],
            [Act::SessionBeat(..), Act::Beat(..), Act::Log(..)]
        ),
        "the beats and the log entry stay: {acts:?}"
    );
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].starts_with("fix-1: no nudge: its notes could not be read: "),
        "{lines:?}"
    );
    for act in acts {
        Pulse::apply_db(&mut w.conn, act);
    }
    keep::Keep::on(&w.conn)
        .note_del(crate::event::ASKING, "fix-1")
        .unwrap();
    let acts = look_at(&mut w, T0 + 21 * MINUTE);
    assert_eq!(nudges(&acts), 0, "{acts:?}");
    assert_eq!(Pulse::told(&w.conn, &session).unwrap(), Some(looked));
}

#[test]
fn unread_notes_of_a_session_with_no_sign_write_no_line() {
    let mut w = world("unreadnosign");
    working(&mut w, "fix-1", Kind::Fix);
    serve_renamed(&w, "serve", "serve_gone");
    let (acts, lines) = prw_core::log::captured(|| look_at(&mut w, T0 + MINUTE));
    assert!(acts.iter().all(Pulse::is_db_only), "{acts:?}");
    let told: Vec<_> = lines
        .iter()
        .filter(|line| line.contains("no nudge"))
        .collect();
    assert!(told.is_empty(), "{told:?}");
}

fn damage(w: &mut World, id: &str) {
    put_kind(w, id, "unread");
}

fn put_kind(w: &mut World, id: &str, kind: &str) {
    let put = |tx: &prw_store::store::Tx<'_>| {
        tx.exec(
            "UPDATE sessions SET kind = ?2 WHERE id = ?1",
            prw_store::store::params![id, kind],
        )
    };
    w.conn.write(put).unwrap();
}

fn rename(w: &World, from: &str, to: &str) {
    prw_store::testhelp::TestDb::rename_table(&w.dir.join("pr-watch.db"), from, to).unwrap();
}

fn ticked(w: &mut World, last: &LastLook, now: i64) -> Vec<String> {
    let (ran, said) = prw_core::log::captured(|| tick(w, last, now));
    assert!(ran, "the look at {now} ran");
    said
}

#[test]
fn a_session_that_cannot_be_read_leaves_the_rest_watched() {
    let mut w = world("unread-row");
    working(&mut w, "fix-1", Kind::Fix);
    on(&mut w, ("fix-2", Kind::Conflict), ("acme-orders#172", ""));
    damage(&mut w, "fix-2");
    let acts = look_at(&mut w, T0 + 16 * MINUTE);
    assert_eq!(nudges(&acts), 1, "{acts:?}");
    assert!(
        matches!(&acts[..], [.., Act::Nudge(told, Sign::Silent, _)] if told.id == sid("fix-1")),
        "{acts:?}"
    );
}

#[test]
fn a_read_that_fails_is_said_once_over_three_looks_and_the_next_look_works() {
    let mut w = world("unread-table");
    working(&mut w, "fix-1", Kind::Fix);
    let last = LastLook::never();
    rename(&w, "sessions", "sessions_gone");
    assert!(Pulse::look_on(&w.conn, &w.dir, T0).is_err());
    let said: Vec<String> = (0..3)
        .flat_map(|look| ticked(&mut w, &last, T0 + look * MINUTE))
        .collect();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].starts_with("the sessions could not be looked at: "),
        "{said:?}"
    );
    rename(&w, "sessions_gone", "sessions");
    assert_eq!(nudges(&look_at(&mut w, T0 + 16 * MINUTE)), 1);
}

#[test]
fn a_session_that_cannot_be_read_is_named_once_over_ten_looks_and_again_after_it_was_readable() {
    let mut w = world("unread-named");
    working(&mut w, "fix-1", Kind::Fix);
    on(&mut w, ("fix-2", Kind::Conflict), ("acme-orders#172", ""));
    let last = LastLook::never();
    let named = |w: &mut World, looks: std::ops::Range<i64>| -> Vec<String> {
        looks
            .flat_map(|look| ticked(w, &last, T0 + look * MINUTE))
            .filter(|line| line.contains("could not be read"))
            .collect()
    };
    damage(&mut w, "fix-1");
    let said = named(&mut w, 0..10);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].starts_with("acme-orders#171: its session fix-1 could not be read: "),
        "{said:?}"
    );
    damage(&mut w, "fix-2");
    let said = named(&mut w, 10..12);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("its session fix-2 "), "{said:?}");
    put_kind(&mut w, "fix-1", "fix");
    assert_eq!(named(&mut w, 12..13), [""; 0]);
    damage(&mut w, "fix-1");
    let said = named(&mut w, 13..15);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("its session fix-1 "), "{said:?}");
}

#[test]
fn a_look_that_could_not_read_a_session_keeps_the_place_of_its_log() {
    let mut w = world("unread-place");
    working(&mut w, "fix-1", Kind::Fix);
    let last = LastLook::never();
    let listed = prw_core::cli::log::SessionLog::folders_listed;
    ticked(&mut w, &last, T0);
    let before = listed();
    assert_eq!(before, 1, "the first look searches for the log");
    rename(&w, "sessions", "sessions_gone");
    ticked(&mut w, &last, T0 + MINUTE);
    rename(&w, "sessions_gone", "sessions");
    ticked(&mut w, &last, T0 + 2 * MINUTE);
    assert_eq!(listed(), before, "after a read that failed as a whole");
    damage(&mut w, "fix-1");
    ticked(&mut w, &last, T0 + 3 * MINUTE);
    put_kind(&mut w, "fix-1", "fix");
    ticked(&mut w, &last, T0 + 4 * MINUTE);
    assert_eq!(listed(), before, "after a row that could not be read");
}

const SIX_PM: i64 = 1_762_020_000 - 1_762_020_000 % clock::DAY + 18 * 3600;
const NINE_PM: i64 = SIX_PM + 3 * 3600;
const LIMIT_SAID: &str = "You've hit your session limit · resets 9pm (UTC)";

fn build_step(w: &mut World, ticket: &str) {
    w.conn
        .write(|tx| {
            tx.exec(
                "INSERT INTO states (tbl, key, state, version, since, \"by\", why) VALUES ('step', ?1, 'build', 1, ?2, 'you', 'x')",
                prw_store::store::params![ticket, SIX_PM],
            )
        })
        .unwrap();
}

fn answered(w: &World, folder: &str, id: &str, said: &str, at: i64) {
    let answer = claude_answer(said, at);
    let log = log_at(&home_of_claude(w), &slug(std::path::Path::new(folder)), id);
    std::fs::write(log, format!("{answer}\n")).unwrap();
}

fn limited(w: &mut World, id: &str, kind: Kind) -> Record {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let work = w.dir.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let folder = work.to_string_lossy().into_owned();
    if kind == Kind::Fix {
        on_in(w, (id, kind), ("acme-orders#171", ""), &folder);
    } else {
        build_step(w, "PRJ-7");
        on_in(w, (id, kind), ("", "PRJ-7"), &folder);
    }
    answered(w, &folder, id, LIMIT_SAID, SIX_PM);
    stopped(w, id, SIX_PM)
}

fn limited_agy(w: &mut World, id: &str) -> Record {
    limited(w, id, Kind::Build);
    w.conn
        .write(|tx| tx.exec("UPDATE sessions SET cli = 'agy'", []))
        .unwrap();
    let logs = w
        .dir
        .join("home/.gemini/antigravity-cli/brain")
        .join(format!("claude-{id}"))
        .join(".system_generated/logs");
    std::fs::create_dir_all(&logs).unwrap();
    std::fs::write(logs.join("transcript_full.jsonl"), "").unwrap();
    Record::get(&w.conn, &sid(id)).unwrap().unwrap()
}

fn claude_answer(said: &str, at: i64) -> serde_json::Value {
    serde_json::json!({
        "type": "assistant",
        "timestamp": clock::stamp(at),
        "isApiErrorMessage": true,
        "message": {"role": "assistant", "content": [{"type": "text", "text": said}]},
    })
}

fn agy_answer(said: &str, at: i64) -> serde_json::Value {
    serde_json::json!({
        "step_index": 1,
        "source": "MODEL",
        "type": "PLANNER_RESPONSE",
        "status": "ERROR",
        "error": said,
        "created_at": clock::stamp(at),
        "content": "",
    })
}

fn hits_again(w: &mut World, session: &Record, answer: &serde_json::Value, at: i64) -> Record {
    use std::io::Write as _;

    let path = LogPlace::of(&[session], at).path(session).unwrap();
    let mut log = std::fs::OpenOptions::new().append(true).open(path).unwrap();
    writeln!(log, "{answer}").unwrap();
    stopped(w, session.id.as_str(), at)
}

fn sent_twice_before(w: &World, session: &Record) {
    let sent = format!(
        "{}:{}:{}",
        session.began,
        crate::keepgoing::LIMIT,
        SIX_PM - 5 * MINUTE
    );
    keep::Keep::on(&w.conn)
        .note_put(NUDGES, session.id.as_str(), &sent)
        .unwrap();
    let looked = Told {
        sign: Sign::IdleOpen,
        at: SIX_PM - 5 * MINUTE,
        step: Step::Looked,
    };
    Pulse::put_told_on(&w.conn, session, looked);
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Heard {
    messages: usize,
    looks: usize,
}

impl Heard {
    fn add(&mut self, other: &Heard) {
        self.messages += other.messages;
        self.looks += other.looks;
    }
}

fn each_minute(w: &mut World, from: i64, until: i64) -> Heard {
    let mut heard = Heard::default();
    for now in (from..until).step_by(60) {
        for act in look_at(w, now) {
            if let Act::Nudge(session, sign, _) = &act {
                heard.messages += 1;
                Pulse::keep_nudge(&mut w.conn, session, *sign, now);
            } else if let Act::Look(session, sign) = &act {
                heard.looks += 1;
                let looked = Told {
                    sign: *sign,
                    at: now,
                    step: Step::Looked,
                };
                Pulse::put_told_on(&w.conn, session, looked);
            } else {
                assert!(Pulse::is_db_only(&act), "{act:?}");
                Pulse::apply_db(&mut w.conn, act);
            }
        }
    }
    heard
}

fn waits_for_the_reset_then_goes_on(name: &str, id: &str, kind: Kind, sent_before: bool) {
    let mut w = world(name);
    let session = limited(&mut w, id, kind);
    if sent_before {
        sent_twice_before(&w, &session);
    }
    let waiting = each_minute(&mut w, SIX_PM, NINE_PM);
    assert_eq!(waiting, Heard::default(), "18:00 to 21:00");
    for at in [SIX_PM + 3600, NINE_PM + 5 * MINUTE] {
        assert!(Pulse::holds(&w.conn, &w.dir, &session, at), "alive at {at}");
    }
    let acts = look_at(&mut w, NINE_PM + 5 * MINUTE);
    assert_eq!(sent_signs(&acts), [Sign::IdleOpen], "{acts:?}");
    let woken = each_minute(&mut w, NINE_PM + 5 * MINUTE, NINE_PM + 9 * MINUTE);
    assert_eq!(
        woken,
        Heard {
            messages: 1,
            looks: 0
        },
        "one message wakes it"
    );
}

#[test]
fn a_build_session_at_the_plans_limit_is_left_alone_until_the_reset_and_told_once_after() {
    waits_for_the_reset_then_goes_on("limitbuild", "PRJ-7-build", Kind::Build, false);
}

#[test]
fn two_messages_before_the_limit_do_not_keep_back_the_one_after_its_reset() {
    waits_for_the_reset_then_goes_on("limitsent", "PRJ-7-build", Kind::Build, true);
}

#[test]
fn a_fix_session_at_the_plans_limit_waits_for_the_reset_too() {
    waits_for_the_reset_then_goes_on("limitfix", "fix-1", Kind::Fix, true);
}

#[test]
fn a_check_session_at_the_plans_limit_waits_for_the_reset_too() {
    waits_for_the_reset_then_goes_on("limitcheck", "check-1", Kind::Check, true);
}

#[test]
fn a_conflict_session_at_the_plans_limit_waits_for_the_reset_too() {
    waits_for_the_reset_then_goes_on("limitconflict", "conflict-1", Kind::Conflict, true);
}

#[test]
fn an_app_that_was_off_during_the_limit_still_sends_the_message_after_the_reset() {
    let mut w = world("limitoff");
    let session = limited(&mut w, "PRJ-7-build", Kind::Build);
    sent_twice_before(&w, &session);
    let acts = look_at(&mut w, NINE_PM + 5 * MINUTE);
    assert_eq!(sent_signs(&acts), [Sign::IdleOpen], "{acts:?}");
}

#[test]
fn a_refused_call_or_a_question_before_the_limit_sends_nothing_until_the_reset() {
    let mut w = world("limitquestion");
    let session = limited(&mut w, "PRJ-7-build", Kind::Build);
    let asks = Change {
        state: Some(Session::Idle),
        event: "stop",
        now: Some("Shall I go on?"),
        ..Change::default()
    };
    Record::change(&mut w.conn, &session.id, &asks, SIX_PM).unwrap();
    let waiting = each_minute(&mut w, SIX_PM, NINE_PM);
    assert_eq!(waiting, Heard::default());
}

#[test]
fn a_session_silent_for_30_minutes_after_the_reset_is_let_go() {
    let mut w = world("limitover");
    let session = limited(&mut w, "PRJ-7-build", Kind::Build);
    each_minute(&mut w, SIX_PM, NINE_PM + 30 * MINUTE);
    assert!(Pulse::holds(
        &w.conn,
        &w.dir,
        &session,
        NINE_PM + 30 * MINUTE - 1
    ));
    assert!(!Pulse::holds(
        &w.conn,
        &w.dir,
        &session,
        NINE_PM + 31 * MINUTE
    ));
}

#[test]
fn a_review_at_the_plans_limit_is_not_held_for_its_reset() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let mut w = world("limitreview");
    pass(&mut w, "review-1", Some(2), false);
    let session = working(&mut w, "review-1", Kind::Review);
    let work = w.dir.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let folder = work.to_string_lossy().into_owned();
    answered(&w, &folder, "review-1", LIMIT_SAID, SIX_PM);
    let session = Record {
        folder,
        state: "idle".into(),
        event_at: SIX_PM,
        ..session
    };
    assert!(!Pulse::holds(&w.conn, &w.dir, &session, SIX_PM + 3600));
}

#[test]
fn a_background_run_from_before_the_limit_does_not_keep_back_the_message_after_the_reset() {
    let mut w = world("limitbackground");
    let session = limited(&mut w, "PRJ-7-build", Kind::Build);
    let log = LogPlace::of(&[&session], SIX_PM).path(&session).unwrap();
    let run = std::fs::read_to_string(background_turn(&w, SIX_PM - MINUTE)).unwrap();
    let limit = std::fs::read_to_string(&log).unwrap();
    std::fs::write(&log, format!("{run}{limit}")).unwrap();
    assert!(Pulse::holds(&w.conn, &w.dir, &session, SIX_PM + 3600));
    let acts = look_at(&mut w, NINE_PM + 5 * MINUTE);
    assert_eq!(sent_signs(&acts), [Sign::IdleOpen], "{acts:?}");
}

fn hits_the_same_limit_after_each_message(
    w: &mut World,
    mut session: Record,
    answer: impl Fn(i64) -> serde_json::Value,
) {
    session = hits_again(w, &session, &answer(SIX_PM), SIX_PM);
    let mut heard = Heard::default();
    let gone = (SIX_PM..SIX_PM + 12 * 3600).step_by(60).find(|now| {
        let minute = each_minute(w, *now, now + 60);
        if minute.messages > 0 {
            session = hits_again(w, &session, &answer(*now), *now);
        }
        heard.add(&minute);
        !Pulse::holds(&w.conn, &w.dir, &session, *now)
    });
    assert_eq!(
        heard,
        Heard {
            messages: 2,
            looks: 1
        }
    );
    let last_guess = SIX_PM + 3 * 3600;
    assert_eq!(gone, Some(last_guess + 30 * MINUTE), "let go in the end");
}

#[test]
fn a_spend_limit_that_names_no_reset_gets_two_messages_and_one_look_and_is_let_go() {
    let mut w = world("limitspend");
    let session = limited(&mut w, "PRJ-7-build", Kind::Build);
    let said = "You've hit your monthly spend limit · /usage-credits to raise it";
    hits_the_same_limit_after_each_message(&mut w, session, |at| claude_answer(said, at));
}

#[test]
fn an_agy_quota_error_that_names_no_reset_is_let_go_the_same_way() {
    let mut w = world("limitagy");
    let session = limited_agy(&mut w, "PRJ-7-build");
    let said = "RESOURCE_EXHAUSTED: quota exceeded";
    hits_the_same_limit_after_each_message(&mut w, session, |at| agy_answer(said, at));
}

#[test]
fn a_build_session_at_the_fable_limit_is_let_go_after_30_minutes() {
    let mut w = world("limitfable");
    let session = limited(&mut w, "PRJ-7-build", Kind::Build);
    let said = "You've reached your Fable limit for this week";
    let session = hits_again(&mut w, &session, &claude_answer(said, SIX_PM), SIX_PM);
    assert!(Pulse::holds(&w.conn, &w.dir, &session, SIX_PM + MINUTE));
    assert!(!Pulse::holds(
        &w.conn,
        &w.dir,
        &session,
        SIX_PM + 30 * MINUTE
    ));
}

#[derive(Clone, Copy)]
enum Door {
    Direct,
    Laned,
}

fn hosts() -> MockSessions {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    let running = Arc::new(AtomicBool::new(true));
    let ended = Arc::clone(&running);
    let mut sessions = MockSessions::new();
    sessions.expect_info().returning(move |id| {
        if running.load(Ordering::SeqCst) {
            Ok(serde_json::json!({"id": id.as_str(), "attached": false}))
        } else {
            Err(prw_core::session::ClientError::NotRunning(id.to_string()))
        }
    });
    sessions.expect_end().returning(move |_| {
        ended.store(false, Ordering::SeqCst);
        Ok(())
    });
    sessions
}

fn wall_clock_at(now: i64) {
    std::env::set_var("PRW_NOW", clock::stamp(now));
}

fn reaped_through(w: &mut World, door: Door, id: &str, now: i64) -> Record {
    w.conn
        .write(|tx| tx.exec("UPDATE sessions SET host = id", []))
        .unwrap();
    wall_clock_at(now);
    let sessions = hosts();
    let programs = no_docker();
    let end = crate::end::End::of(&w.dir, &sessions, &programs);
    match door {
        Door::Direct => end.reap(&mut w.conn),
        Door::Laned => end.reap_in(&Direct::on(&mut w.conn)),
    }
    .unwrap();
    Record::get(&w.conn, &sid(id)).unwrap().unwrap()
}

fn sleeps_from_six_pm() {
    uncounted::reset();
    wall_clock_at(SIX_PM);
    uncounted::tick();
}

fn stays_awake_to(now: i64, since: i64) {
    let awake = u64::try_from(now - since).unwrap();
    uncounted::tick_at(
        now,
        prw_types::awakeclock::AwakeClock::now() + std::time::Duration::from_secs(awake),
    );
}

fn is_kept_when_the_first_look_after_a_sleep_over_the_reset_comes_through(door: Door, name: &str) {
    let mut w = world(name);
    limited(&mut w, "PRJ-7-build", Kind::Build);
    sleeps_from_six_pm();
    let kept = reaped_through(&mut w, door, "PRJ-7-build", NINE_PM + 3600);
    uncounted::reset();
    assert_eq!((kept.state.as_str(), kept.ended_why.as_str()), ("idle", ""));
}

#[test]
fn the_session_round_keeps_a_session_whose_reset_passed_while_the_mac_slept() {
    is_kept_when_the_first_look_after_a_sleep_over_the_reset_comes_through(
        Door::Laned,
        "sleepround",
    );
}

#[test]
fn a_step_of_a_check_keeps_a_session_whose_reset_passed_while_the_mac_slept() {
    is_kept_when_the_first_look_after_a_sleep_over_the_reset_comes_through(
        Door::Direct,
        "sleepstep",
    );
}

#[test]
fn a_session_kept_over_a_sleep_past_its_reset_is_told_once_to_go_on() {
    let mut w = world("sleeptold");
    limited(&mut w, "PRJ-7-build", Kind::Build);
    sleeps_from_six_pm();
    let woke = NINE_PM + 3600;
    reaped_through(&mut w, Door::Laned, "PRJ-7-build", woke);
    let sessions = hearing(1);
    let last = LastLook::never();
    for now in (woke..woke + 5 * MINUTE).step_by(60) {
        wall_clock_at(now);
        stays_awake_to(now, woke);
        assert!(
            tick_with(&mut w, &sessions, &last, now),
            "the look at {now} ran"
        );
    }
    uncounted::reset();
}

#[test]
fn a_session_silent_after_its_reset_on_an_awake_mac_is_closed_30_minutes_later() {
    let mut w = world("awakereset");
    limited(&mut w, "PRJ-7-build", Kind::Build);
    uncounted::reset();
    let closed = (SIX_PM..=NINE_PM + 3600).step_by(60).find_map(|now| {
        stays_awake_to(now, SIX_PM);
        let seen = reaped_through(&mut w, Door::Laned, "PRJ-7-build", now);
        (seen.state == "ended").then_some((now, seen.ended_why))
    });
    uncounted::reset();
    assert_eq!(
        closed,
        Some((NINE_PM + 30 * MINUTE, "idle too long".to_string()))
    );
}

#[test]
fn an_idle_session_that_owes_work_is_kept_over_a_sleep_with_no_plan_limit() {
    let mut w = world("sleepowed");
    working(&mut w, "fix-1", Kind::Fix);
    stopped(&mut w, "fix-1", SIX_PM);
    sleeps_from_six_pm();
    let kept = reaped_through(&mut w, Door::Laned, "fix-1", NINE_PM + 3600);
    uncounted::reset();
    assert_eq!((kept.state.as_str(), kept.ended_why.as_str()), ("idle", ""));
}

fn app_starts(w: &World, now: i64) {
    wall_clock_at(now);
    uncounted::keep_in(w.dir.sleep_spans()).unwrap();
}

fn app_runs(w: &World, from: i64, to: i64) {
    app_starts(w, from);
    let running = prw_types::awakeclock::AwakeClock::now();
    for now in (from..=to).step_by(30) {
        let on = std::time::Duration::from_secs(u64::try_from(now - from).unwrap());
        uncounted::tick_at(now, running + on);
    }
}

fn is_kept_when_the_app_was_off_at_the_reset(name: &str, id: &str, kind: Kind) {
    let mut w = world(name);
    limited(&mut w, id, kind);
    app_runs(&w, SIX_PM, SIX_PM + 10 * MINUTE);
    app_starts(&w, NINE_PM + 3600);
    let kept = reaped_through(&mut w, Door::Laned, id, NINE_PM + 3600);
    assert_eq!((kept.state.as_str(), kept.ended_why.as_str()), ("idle", ""));
    let acts = look_at(&mut w, NINE_PM + 3600);
    assert_eq!(sent_signs(&acts), [Sign::IdleOpen], "{acts:?}");
}

#[test]
fn a_build_session_whose_reset_passed_while_the_app_was_off_is_kept_and_told_to_go_on() {
    is_kept_when_the_app_was_off_at_the_reset("offbuild", "PRJ-7-build", Kind::Build);
}

#[test]
fn a_fix_session_whose_reset_passed_while_the_app_was_off_is_kept_and_told_to_go_on() {
    is_kept_when_the_app_was_off_at_the_reset("offfix", "fix-1", Kind::Fix);
}

#[test]
fn a_session_silent_after_its_reset_is_closed_once_the_app_ran_30_minutes_of_it() {
    let mut w = world("offcloses");
    limited(&mut w, "PRJ-7-build", Kind::Build);
    app_runs(&w, SIX_PM, NINE_PM + 20 * MINUTE);
    let back = NINE_PM + 3 * 3600;
    app_starts(&w, back);
    let closed = (back..=back + 3600).step_by(60).find_map(|now| {
        stays_awake_to(now, back);
        let seen = reaped_through(&mut w, Door::Laned, "PRJ-7-build", now);
        (seen.state == "ended").then_some((now, seen.ended_why))
    });
    assert_eq!(
        closed,
        Some((back + 10 * MINUTE, "idle too long".to_string()))
    );
}

#[test]
fn only_a_session_that_is_not_a_review_is_closed_for_a_refused_subscription() {
    let mut w = world("subscription-refused-kinds");
    let said = "Claude Code can't use your Claude subscription";
    let transcript = w.dir.join("transcript.jsonl");
    std::fs::write(&transcript, format!("{}\n", claude_answer(said, T0))).unwrap();
    let acts_for = |w: &mut World, (id, kind): (&str, Kind), pr: &str| {
        let session = on(w, (id, kind), (pr, ""));
        let mut acts = Vec::new();
        let early = Pulse::push_early_act(&w.conn, &session, Some(&transcript), &[], &mut acts);
        (early, acts)
    };

    let (early, acts) = acts_for(&mut w, ("refused-build", Kind::Build), "acme-orders#171");
    assert!(
        early && matches!(&acts[..], [Act::SubscriptionRefused(..)]),
        "{acts:?}"
    );

    let (early, acts) = acts_for(&mut w, ("refused-review", Kind::Review), "acme-orders#172");
    assert!(!early && acts.is_empty(), "{acts:?}");
}
