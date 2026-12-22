use std::cell::RefCell;

use prw_core::session::Kind;
use prw_pr::lane::DirectCtx;
use prw_pr::picture::{Picture, Thread};
use prw_pr::pr::Pr;
use prw_sessions::record::Record;
use prw_store::keep::SayEvent;
use prw_store::store::SCHEMA;
use prw_store::testhelp::TestDb;

use crate::pushworld::{picture, Mocks, World, KEY};

use super::*;

#[derive(Default)]
struct Heard {
    holds: std::cell::Cell<bool>,
    runs_already: std::cell::Cell<bool>,
    told: RefCell<Vec<String>>,
    reopened: RefCell<Vec<(String, String)>>,
}

impl Hears for Heard {
    fn tell(&self, _session: &Record, text: &str) -> Result<Sent, Error> {
        if self.holds.get() {
            return Ok(Sent::NotNow(prw_sessions::wait::Wait::Approval));
        }
        self.told.borrow_mut().push(text.into());
        Ok(Sent::Typed)
    }

    fn reopen(&self, session: &Record, text: &str) -> Result<(), Error> {
        if self.runs_already.get() {
            return Err(Error::Sessions(prw_sessions::Error::RunsAlready(
                session.id.to_string(),
            )));
        }
        self.reopened
            .borrow_mut()
            .push((session.id.to_string(), text.into()));
        Ok(())
    }
}

fn pushed(name: &str, resolved: &[&str]) -> World {
    let mut world = World::new(name);
    let resolved_threads = resolved
        .iter()
        .map(|id| Thread {
            id: (*id).into(),
            ..Thread::default()
        })
        .collect();
    let threads = ["thread-one", "thread-two", "a-comment"]
        .iter()
        .filter(|id| !resolved.contains(id))
        .map(|id| Thread {
            id: (*id).into(),
            kind: if *id == "a-comment" {
                "conversation".into()
            } else {
                String::new()
            },
            ..Thread::default()
        })
        .collect();
    let pushed = Picture {
        threads,
        resolved_threads,
        ..picture("pushed")
    };
    world.pr(KEY, Pr::WaitsForApproval, pushed);
    world.session("fix-1", Kind::Fix);
    for thread in ["thread-one", "thread-two"] {
        post(&world, thread);
    }
    world
}

fn post(world: &World, thread: &str) {
    world.reply(KEY, thread, "Fixed.");
    let id = world.written(KEY).last().unwrap().id;
    for event in [SayEvent::Due, SayEvent::Claim, SayEvent::Done] {
        world.move_reply(id, event);
    }
}

fn closed(name: &str, resolved: &[&str]) -> World {
    let world = pushed(name, resolved);
    world.end("fix-1");
    world
}

fn word(world: &mut World, heard: &Heard) {
    word_at(world, heard, "pushed");
}

fn word_at(world: &mut World, heard: &Heard, head: &str) {
    word_fixing(world, heard, head, &[]);
}

fn word_fixing(world: &mut World, heard: &Heard, head: &str, ids: &[&str]) {
    let ids: Vec<String> = ids.iter().map(|id| (*id).into()).collect();
    let mut ctx = world.ctx(crate::pushworld::NOW);
    SettleWord { hears: heard }.after_push_in(&DirectCtx::on(&mut ctx), KEY, head, &ids);
}

#[test]
fn a_closed_fix_session_is_reopened_once_with_the_threads_to_resolve() {
    let mut world = closed("settle-reopen", &[]);
    let heard = Heard::default();
    word(&mut world, &heard);

    let reopened = heard.reopened.borrow();
    assert_eq!(reopened.len(), 1);
    let (session, text) = &reopened[0];
    assert_eq!(session, "fix-1");
    assert!(
        text.contains("thread-one") && text.contains("thread-two"),
        "{text}"
    );
}

#[test]
fn the_same_push_told_twice_reopens_nothing_the_second_time() {
    let mut world = closed("settle-twice", &[]);
    let heard = Heard::default();
    word(&mut world, &heard);
    word(&mut world, &heard);

    assert_eq!(heard.reopened.borrow().len(), 1);
}

#[test]
fn a_resolved_thread_is_not_named_and_none_left_reopens_nothing() {
    let mut one = closed("settle-one-resolved", &["thread-one"]);
    let heard = Heard::default();
    word(&mut one, &heard);
    let text = heard.reopened.borrow()[0].1.clone();
    assert!(
        !text.contains("thread-one") && text.contains("thread-two"),
        "{text}"
    );

    let mut all = closed("settle-all-resolved", &["thread-one", "thread-two"]);
    let heard = Heard::default();
    word(&mut all, &heard);
    assert!(heard.reopened.borrow().is_empty());
}

#[test]
fn a_live_holder_is_told_and_nothing_is_reopened() {
    let mut world = pushed("settle-live", &[]);
    let heard = Heard::default();
    word(&mut world, &heard);

    assert_eq!(heard.told.borrow().len(), 1);
    assert!(heard.reopened.borrow().is_empty());
}

#[test]
fn a_posted_reply_to_a_conversation_comment_reopens_nothing() {
    let mut world = closed("settle-comment", &["thread-one", "thread-two"]);
    post(&world, "a-comment");
    let heard = Heard::default();
    word(&mut world, &heard);

    assert!(heard.reopened.borrow().is_empty());
}

#[test]
fn a_later_push_reopens_only_for_a_reply_not_yet_named() {
    let mut world = closed("settle-later", &[]);
    let heard = Heard::default();
    word(&mut world, &heard);
    word_at(&mut world, &heard, "a-later-head");
    assert_eq!(heard.reopened.borrow().len(), 1);

    post(&world, "thread-two");
    word_at(&mut world, &heard, "a-third-head");
    let reopened = heard.reopened.borrow();
    assert_eq!(reopened.len(), 2);
    let text = &reopened[1].1;
    assert!(
        !text.contains("thread-one") && text.contains("thread-two"),
        "{text}"
    );
}

#[test]
fn a_word_to_a_session_at_a_prompt_is_kept_and_told_once_after_the_prompt() {
    let mut world = pushed("settle-prompt", &[]);
    let heard = Heard::default();
    heard.holds.set(true);
    word(&mut world, &heard);
    let held = heard.told.borrow().len();
    heard.holds.set(false);

    resend(&mut world, &heard);
    resend(&mut world, &heard);

    assert_eq!(held, 0);
    assert_eq!(heard.told.borrow().len(), 1);
}

#[test]
fn a_reopen_that_finds_the_session_runs_already_unclaims_its_threads() {
    let mut world = closed("settle-runs-already", &[]);
    let heard = Heard::default();
    heard.runs_already.set(true);
    word(&mut world, &heard);
    assert!(heard.reopened.borrow().is_empty());
    assert!(keep::Keep::on(&world.conn)
        .note_get(TOLD, &format!("{KEY}/thread-one"))
        .unwrap()
        .is_none());

    heard.runs_already.set(false);
    word(&mut world, &heard);
    let reopened = heard.reopened.borrow();
    assert_eq!(reopened.len(), 1);
    assert!(reopened[0].1.contains("thread-one"));
    assert!(reopened[0].1.contains("thread-two"));
}

#[test]
fn after_push_in_with_no_fix_session_leaves_threads_unclaimed() {
    let mut world = World::new("settle-no-fix");
    let threads = ["thread-one", "thread-two"]
        .iter()
        .map(|id| Thread {
            id: (*id).into(),
            ..Thread::default()
        })
        .collect();
    world.pr(
        KEY,
        Pr::WaitsForApproval,
        Picture {
            threads,
            ..picture("pushed")
        },
    );
    post(&world, "thread-one");
    post(&world, "thread-two");
    let heard = Heard::default();
    {
        let mut ctx = world.ctx(crate::pushworld::NOW);
        SettleWord { hears: &heard }.after_push_in(&DirectCtx::on(&mut ctx), KEY, "pushed", &[]);
    }
    assert!(heard.reopened.borrow().is_empty());
    assert!(keep::Keep::on(&world.conn)
        .note_get(TOLD, &format!("{KEY}/thread-one"))
        .unwrap()
        .is_none());
    assert!(keep::Keep::on(&world.conn)
        .note_get(TOLD, &format!("{KEY}/thread-two"))
        .unwrap()
        .is_none());

    world.session("fix-1", Kind::Fix);
    world.end("fix-1");
    {
        let mut ctx = world.ctx(crate::pushworld::NOW);
        SettleWord { hears: &heard }.after_push_in(&DirectCtx::on(&mut ctx), KEY, "pushed", &[]);
    }
    let reopened = heard.reopened.borrow();
    assert_eq!(reopened.len(), 1);
    assert!(reopened[0].1.contains("thread-one"));
    assert!(reopened[0].1.contains("thread-two"));
}

fn late(world: &mut World, heard: &Heard) {
    let mut ctx = world.ctx(crate::pushworld::NOW);
    SettleWord { hears: heard }.after_replies_in(&DirectCtx::on(&mut ctx), KEY);
}

fn resend(world: &mut World, heard: &Heard) {
    let mut ctx = world.ctx(crate::pushworld::NOW);
    SettleWord { hears: heard }.resend_in(&DirectCtx::on(&mut ctx), KEY);
}

#[test]
fn a_late_reply_reopens_the_closed_fix_session_with_the_open_threads() {
    let mut world = closed("settle-late-reopen", &[]);
    let heard = Heard::default();
    late(&mut world, &heard);

    assert!(heard.told.borrow().is_empty());
    let reopened = heard.reopened.borrow();
    assert_eq!(reopened.len(), 1);
    let (session, text) = &reopened[0];
    assert_eq!(session, "fix-1");
    assert!(text.starts_with("PR Watch posted your replies."), "{text}");
    assert!(
        text.contains("thread-one") && text.contains("thread-two"),
        "{text}"
    );
}

#[test]
fn a_late_word_at_a_prompt_is_held_and_told_once() {
    let mut world = pushed("settle-late-prompt", &[]);
    let heard = Heard::default();
    heard.holds.set(true);
    late(&mut world, &heard);
    assert!(heard.told.borrow().is_empty());
    assert_eq!(world.note(HELD, KEY).as_deref(), Some("\n"));

    heard.holds.set(false);
    resend(&mut world, &heard);
    {
        let told = heard.told.borrow();
        assert_eq!(told.len(), 1);
        assert!(
            told[0].starts_with("PR Watch posted your replies."),
            "{}",
            told[0]
        );
    }
    assert_eq!(world.note(HELD, KEY), None);

    resend(&mut world, &heard);
    assert_eq!(heard.told.borrow().len(), 1);
    assert!(heard.reopened.borrow().is_empty());
}

fn at_a_prompt_after_a_push(name: &str, ids: &[&str]) -> (World, Heard) {
    let mut world = pushed(name, &[]);
    let heard = Heard::default();
    heard.holds.set(true);
    word_fixing(&mut world, &heard, "aaaa1111", ids);
    (world, heard)
}

fn told_once(world: &mut World, heard: &Heard, start: &str) {
    resend(world, heard);
    let told = heard.told.borrow();
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].starts_with(start), "{told:?}");
    assert_eq!(world.note(HELD, KEY), None);
}

#[test]
fn a_push_word_held_at_a_prompt_outlives_a_late_reply_at_the_same_prompt() {
    let (mut world, heard) = at_a_prompt_after_a_push("settle-push-late", &["F1", "F2"]);
    late(&mut world, &heard);
    assert_eq!(world.note(HELD, KEY).as_deref(), Some("aaaa1111\nF1,F2"));

    heard.holds.set(false);
    resend(&mut world, &heard);
    told_once(
        &mut world,
        &heard,
        "PR Watch pushed aaaa111, which fixes F1, F2, and posted your replies.",
    );
}

#[test]
fn a_late_reply_after_the_prompt_says_the_held_push_word_once() {
    let (mut world, heard) = at_a_prompt_after_a_push("settle-push-late-free", &["F1", "F2"]);
    heard.holds.set(false);
    late(&mut world, &heard);
    told_once(
        &mut world,
        &heard,
        "PR Watch pushed aaaa111, which fixes F1, F2, and posted your replies.",
    );
}

#[test]
fn a_second_push_names_the_findings_of_the_held_first_one() {
    for (name, second_is_held) in [
        ("settle-two-pushes", false),
        ("settle-two-pushes-held", true),
    ] {
        let (mut world, heard) = at_a_prompt_after_a_push(name, &["F1"]);
        heard.holds.set(second_is_held);
        word_fixing(&mut world, &heard, "bbbb2222", &["F2"]);
        assert_eq!(heard.told.borrow().is_empty(), second_is_held);

        heard.holds.set(false);
        resend(&mut world, &heard);
        told_once(
            &mut world,
            &heard,
            "PR Watch pushed bbbb222, which fixes F1, F2, and posted your replies.",
        );
    }
}

#[test]
fn a_finding_in_both_pushes_is_named_once() {
    let (mut world, heard) = at_a_prompt_after_a_push("settle-same-finding", &["F1", "F2"]);
    heard.holds.set(false);
    word_fixing(&mut world, &heard, "bbbb2222", &["F2", "F3"]);
    told_once(
        &mut world,
        &heard,
        "PR Watch pushed bbbb222, which fixes F1, F2, F3, and posted your replies.",
    );
}

#[test]
fn a_late_word_with_nothing_to_resolve_tells_nobody() {
    let mut world = pushed("settle-late-nothing", &["thread-one", "thread-two"]);
    let heard = Heard::default();
    late(&mut world, &heard);

    assert!(heard.told.borrow().is_empty());
    assert!(heard.reopened.borrow().is_empty());
    assert_eq!(world.note(HELD, KEY), None);
}

#[test]
fn a_word_to_a_session_whose_record_cannot_be_read_is_kept_and_told_once_after() {
    let mut world = pushed("settle-unread", &[]);
    let state_dir = world.state_dir.clone();
    let mut mocks = Mocks::default();
    mocks
        .sessions
        .expect_send()
        .withf(|host, text| host.as_str() == "fix-1" && text.contains("thread-one"))
        .times(1)
        .returning(|_, _| Ok(()));
    let hears = SessionsHear {
        state_dir: &state_dir,
        parts: mocks.parts(),
    };
    let word = SettleWord { hears: &hears };

    TestDb::set_schema(&state_dir.db(), SCHEMA + 1).unwrap();
    {
        let mut ctx = world.ctx(crate::pushworld::NOW);
        let lane = DirectCtx::on(&mut ctx);
        word.after_push_in(&lane, KEY, "pushed", &[]);
        word.resend_in(&lane, KEY);
    }
    assert!(world.note(HELD, KEY).is_some());
    TestDb::set_schema(&state_dir.db(), SCHEMA).unwrap();
    {
        let mut ctx = world.ctx(crate::pushworld::NOW);
        let lane = DirectCtx::on(&mut ctx);
        word.resend_in(&lane, KEY);
        word.resend_in(&lane, KEY);
    }
    assert_eq!(world.note(HELD, KEY), None);
}

fn unread(world: &mut World, say: impl FnOnce(&mut World)) {
    let db = world.state_dir.db();
    TestDb::rename_table(&db, "sessions", "sessions_gone").unwrap();
    say(world);
    TestDb::rename_table(&db, "sessions_gone", "sessions").unwrap();
}

#[test]
fn a_word_said_while_the_sessions_cannot_be_read_is_kept_and_told_once_after() {
    for (name, first) in [
        ("settle-unread-push", "PR Watch pushed"),
        ("settle-unread-late", "PR Watch posted"),
    ] {
        let mut world = pushed(name, &[]);
        let heard = Heard::default();
        unread(&mut world, |world| {
            if name.ends_with("push") {
                word(world, &heard);
            } else {
                late(world, &heard);
            }
            resend(world, &heard);
        });
        assert!(heard.told.borrow().is_empty());

        resend(&mut world, &heard);
        resend(&mut world, &heard);

        let told = heard.told.borrow();
        assert_eq!(told.len(), 1, "{told:?}");
        assert!(
            told[0].starts_with(first) && told[0].contains("thread-one"),
            "{told:?}"
        );
        assert_eq!(world.note(HELD, KEY), None);
    }
}

#[test]
fn a_late_word_with_nothing_to_resolve_is_not_kept_while_the_sessions_cannot_be_read() {
    let mut world = pushed("settle-unread-nothing", &["thread-one", "thread-two"]);
    let heard = Heard::default();
    unread(&mut world, |world| late(world, &heard));

    assert_eq!(world.note(HELD, KEY), None);
}

#[test]
fn a_kept_word_of_a_pr_that_had_no_session_is_dropped_once_the_sessions_are_read() {
    for (name, resolved) in [
        ("settle-unread-nobody", &[][..]),
        (
            "settle-unread-nobody-resolved",
            &["thread-one", "thread-two"][..],
        ),
    ] {
        let mut world = pushed(name, resolved);
        world
            .conn
            .write(|tx| tx.exec("DELETE FROM sessions", []))
            .unwrap();
        let heard = Heard::default();
        unread(&mut world, |world| word(world, &heard));
        assert!(world.note(HELD, KEY).is_some());

        resend(&mut world, &heard);

        assert_eq!(world.note(HELD, KEY), None);
        assert!(heard.told.borrow().is_empty());
    }
}

#[test]
fn a_word_said_while_the_open_threads_cannot_be_read_is_kept_and_told_once_after() {
    let said_for = format!("{KEY}/thread-one");
    for (name, is_push, first) in [
        ("settle-picture-push", true, "PR Watch pushed"),
        ("settle-picture-late", false, "PR Watch posted"),
        ("settle-said-push", true, "PR Watch pushed"),
        ("settle-said-late", false, "PR Watch posted"),
    ] {
        let mut world = pushed(name, &[]);
        world.keep_note(prw_pr::items::SAID, &said_for, "fixed: renamed");
        let facts = keep::Keep::on(&world.conn)
            .picture(prw_pr::engine::PR, KEY)
            .unwrap()
            .unwrap();
        let put = |world: &World, facts: &str| {
            keep::Keep::on(&world.conn)
                .put_picture(prw_pr::engine::PR, KEY, crate::pushworld::NOW, facts)
                .unwrap();
        };
        let heard = Heard::default();

        if name.contains("picture") {
            put(&world, "not a picture");
        } else {
            TestDb::hide_note(&world.conn, prw_pr::items::SAID, &said_for).unwrap();
        }
        if is_push {
            word(&mut world, &heard);
        } else {
            late(&mut world, &heard);
        }
        resend(&mut world, &heard);
        assert!(heard.told.borrow().is_empty(), "{name}");
        for thread in ["thread-one", "thread-two"] {
            assert_eq!(world.note(TOLD, &format!("{KEY}/{thread}")), None, "{name}");
        }

        put(&world, &facts);
        if !name.contains("picture") {
            TestDb::show_note(&world.conn, prw_pr::items::SAID, &said_for).unwrap();
        }
        resend(&mut world, &heard);
        resend(&mut world, &heard);
        let told = heard.told.borrow();
        assert_eq!(told.len(), 1, "{name}: {told:?}");
        assert!(
            told[0].starts_with(first)
                && told[0].contains("thread-one")
                && told[0].contains("thread-two"),
            "{told:?}"
        );
        assert_eq!(world.note(HELD, KEY), None);
    }
}

#[test]
fn a_kept_late_word_with_nothing_to_resolve_is_dropped_once_the_threads_are_read() {
    let mut world = pushed("settle-late-moot", &["thread-one", "thread-two"]);
    world.keep_note(HELD, KEY, "\n");
    let heard = Heard::default();

    resend(&mut world, &heard);

    assert_eq!(world.note(HELD, KEY), None);
    assert!(heard.told.borrow().is_empty());
}

#[test]
fn a_session_you_stopped_telling_hears_no_word_and_is_not_reopened() {
    for (name, is_push, ended) in [
        ("settle-stopped-push", true, false),
        ("settle-stopped-late", false, false),
        ("settle-stopped-push-ended", true, true),
        ("settle-stopped-late-ended", false, true),
    ] {
        let mut world = if ended {
            closed(name, &[])
        } else {
            pushed(name, &[])
        };
        let tell = Tell::of("fix-1", KEY);
        tell.stop(&mut world.conn).unwrap();
        world.keep_note(HELD, KEY, "before\nf1");
        let heard = Heard::default();

        if is_push {
            word(&mut world, &heard);
        } else {
            late(&mut world, &heard);
        }
        resend(&mut world, &heard);
        assert!(heard.told.borrow().is_empty(), "{name}");
        assert!(heard.reopened.borrow().is_empty(), "{name}");
        assert_eq!(world.note(HELD, KEY), None, "{name}");

        tell.again(&mut world.conn).unwrap();
        late(&mut world, &heard);
        let texts = heard.told.borrow().len() + heard.reopened.borrow().len();
        assert_eq!(texts, 1, "{name}: the threads still wait for it");
    }
}

#[test]
fn a_word_said_while_the_stop_cannot_be_read_is_kept_and_told_once_after() {
    let mut world = pushed("settle-stop-unread", &[]);
    Tell::of("another", KEY).stop(&mut world.conn).unwrap();
    let heard = Heard::default();

    TestDb::hide_note(&world.conn, "tellstopped", KEY).unwrap();
    word(&mut world, &heard);
    resend(&mut world, &heard);
    assert!(heard.told.borrow().is_empty());

    TestDb::show_note(&world.conn, "tellstopped", KEY).unwrap();
    resend(&mut world, &heard);
    resend(&mut world, &heard);
    assert_eq!(heard.told.borrow().len(), 1);
    assert_eq!(world.note(HELD, KEY), None);
}
