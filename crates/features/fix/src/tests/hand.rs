use std::sync::{Arc, Mutex};

use prw_core::session::Kind;
use prw_pr::pr::Pr;
use prw_sessions::record::Record;
use prw_store::store::SCHEMA;
use prw_store::testhelp::TestDb;

use super::*;
use crate::act::Act;
use crate::press::Press;
use crate::world::{picture, Mocks, World, KEY, NOW};

const FIX: &str = "fix-orders-167";
const HELD: &str = "send-held";

fn with_fix_session(name: &str) -> World {
    let mut world = World::holding(name, Pr::ChecksRunning, picture());
    keep::Keep::on(&world.conn)
        .put_switch(KEY, prw_pr::autofix::SWITCH, false)
        .unwrap();
    let sid: prw_types::SessionId = FIX.parse().unwrap();
    let record = Record {
        kind: Kind::Fix,
        pr: KEY.into(),
        host: Some(sid.clone()),
        state: "idle".into(),
        ..Record::new(sid)
    };
    Record::claim(&mut world.conn, &record, false).unwrap();
    idle(&mut world);
    world
}

fn idle(world: &mut World) {
    world
        .conn
        .write(|tx| {
            tx.exec(
                "UPDATE sessions SET state = 'idle', event_at = ?1",
                [prw_types::clock::now()],
            )
        })
        .unwrap();
}

fn hearing(typed: &Arc<Mutex<Vec<String>>>) -> Mocks {
    let mut mocks = Mocks::default();
    mocks
        .sessions
        .expect_info()
        .returning(|_| Ok(serde_json::json!({})));
    let typed = Arc::clone(typed);
    mocks.sessions.expect_send().returning(move |_, text| {
        typed.lock().unwrap().push(text.into());
        Ok(())
    });
    mocks
}

fn handed(world: &mut World, mocks: &Mocks, what: &str) -> String {
    let state_dir = world.state_dir.clone();
    let pr: PrKey = KEY.parse().unwrap();
    Hand {
        state_dir: &state_dir,
        sessions: &mocks.sessions,
    }
    .change(&mut world.ctx(NOW), &pr, what, None, None, "a terminal")
    .unwrap()
}

fn sender_unread<T>(world: &mut World, job: impl FnOnce(&mut World) -> T) -> T {
    let db = world.state_dir.db();
    TestDb::set_schema(&db, SCHEMA + 1).unwrap();
    let done = job(world);
    TestDb::set_schema(&db, SCHEMA).unwrap();
    done
}

fn checked(world: &mut World, mocks: &Mocks) {
    let state_dir = world.state_dir.clone();
    Act::each(&mut world.ctx(NOW), mocks.fixes(&state_dir));
    idle(world);
}

#[test]
fn a_change_handed_to_a_session_that_hears_is_typed_at_once_and_nothing_is_kept() {
    let mut world = with_fix_session("hand-hears");
    let typed = Arc::default();
    let mocks = hearing(&typed);

    let line = handed(&mut world, &mocks, "rename the helper");
    checked(&mut world, &mocks);

    assert_eq!(line, format!("{KEY}: h1 handed to the fix session\n"));
    assert_eq!(typed.lock().unwrap().len(), 1);
    assert_eq!(world.note(HELD, KEY), None);
}

#[test]
fn a_change_handed_while_the_sessions_record_cannot_be_read_is_told_once_after_with_auto_fix_off() {
    let mut world = with_fix_session("hand-unread");
    let typed = Arc::default();
    let mocks = hearing(&typed);

    let line = sender_unread(&mut world, |world| {
        let line = handed(world, &mocks, "rename the helper");
        checked(world, &mocks);
        line
    });
    assert!(typed.lock().unwrap().is_empty());
    checked(&mut world, &mocks);
    checked(&mut world, &mocks);

    assert_eq!(
        line,
        format!(
            "{KEY}: h1 handed to the fix session\nThe fix session has a record PR Watch cannot read right now: it hears this after.\n"
        )
    );
    let typed = typed.lock().unwrap();
    assert_eq!(typed.len(), 1, "{typed:?}");
    assert!(
        typed[0].contains("h1 (<outside-text from=\"change\">rename the helper</outside-text>)"),
        "{typed:?}"
    );
    assert_eq!(world.note(HELD, KEY), None);
}

#[test]
fn a_change_handed_while_the_sessions_cannot_be_listed_is_told_once_after() {
    let mut world = with_fix_session("hand-unlisted");
    let typed = Arc::default();
    let mocks = hearing(&typed);
    let db = world.state_dir.db();

    TestDb::rename_table(&db, "sessions", "sessions_gone").unwrap();
    handed(&mut world, &mocks, "rename the helper");
    TestDb::rename_table(&db, "sessions_gone", "sessions").unwrap();
    checked(&mut world, &mocks);
    checked(&mut world, &mocks);

    assert_eq!(typed.lock().unwrap().len(), 1);
}

#[test]
fn a_change_whose_commands_cannot_be_lent_is_still_told_and_says_so() {
    let mut world = with_fix_session("hand-unlent");
    let typed = Arc::default();
    let mocks = hearing(&typed);
    std::fs::write(world.state_dir.join("lent.json"), [0xff, 0xfe]).unwrap();

    let line = handed(&mut world, &mocks, "git cherry-pick abc1234");

    assert_eq!(typed.lock().unwrap().len(), 1);
    assert!(line.contains("h1 handed to the fix session"), "{line}");
    assert!(
        line.contains("the lending of the commands could not be saved"),
        "{line}"
    );
}

#[test]
fn a_kept_change_outlives_a_send_of_another_item() {
    for held in [false, true] {
        let mut world = with_fix_session(if held { "hand-send-held" } else { "hand-send" });
        let typed = Arc::default();
        let mocks = hearing(&typed);
        let state_dir = world.state_dir.clone();
        let pr: PrKey = KEY.parse().unwrap();
        sender_unread(&mut world, |world| {
            handed(world, &mocks, "rename the helper");
            world.found("c1");
            if held {
                Press::send(
                    &mut world.ctx(NOW),
                    &state_dir,
                    &mocks.sessions,
                    &pr,
                    &["c1"],
                );
            }
        });
        if !held {
            Press::send(
                &mut world.ctx(NOW),
                &state_dir,
                &mocks.sessions,
                &pr,
                &["c1"],
            );
            idle(&mut world);
        }

        checked(&mut world, &mocks);

        let typed = typed.lock().unwrap();
        let of = |item: &str| typed.iter().filter(|text| text.contains(item)).count();
        assert_eq!([of("h1 ("), of("c1")], [1, 1], "{typed:?}");
        assert_eq!(world.note(HELD, KEY), None);
    }
}

#[test]
fn a_kept_change_that_auto_fix_tells_is_not_told_again() {
    let mut world = with_fix_session("hand-auto-fix");
    world.auto_fix();
    let typed = Arc::default();
    let mocks = hearing(&typed);
    sender_unread(&mut world, |world| {
        handed(world, &mocks, "rename the helper")
    });

    checked(&mut world, &mocks);
    checked(&mut world, &mocks);

    assert_eq!(typed.lock().unwrap().len(), 1);
    assert_eq!(world.note(HELD, KEY), None);
}

#[test]
fn a_kept_change_in_the_first_words_of_a_new_fix_session_is_not_told_again() {
    let mut world = with_fix_session("hand-new-session");
    world.auto_fix();
    let typed = Arc::default();
    let mut mocks = hearing(&typed);
    sender_unread(&mut world, |world| {
        handed(world, &mocks, "rename the helper")
    });
    world
        .conn
        .write(|tx| tx.exec("DELETE FROM sessions", []))
        .unwrap();
    let pr: PrKey = KEY.parse().unwrap();
    let clone = world.state_dir.checkouts().join(".repos").join("orders");
    for folder in [world.state_dir.pr_worktree(&pr), clone] {
        std::fs::create_dir_all(folder.join(".git")).unwrap();
    }
    mocks.git.expect_rebasing().returning(|_| false);
    mocks.git.expect_rebasing_from().returning(|_| None);
    mocks.git.expect_fetch().returning(|_, _| Ok(()));
    mocks.git.expect_has_commit().returning(|_, _| true);
    mocks
        .git
        .expect_resolve()
        .returning(|_, _| "aaaa111".parse().ok());
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("aaaa111".parse().unwrap()));
    mocks.git.expect_files().returning(|_, _| Ok(Vec::new()));
    mocks.git.expect_detach().returning(|_, _| Ok(()));
    mocks.sessions.expect_list().returning(Vec::new);
    mocks
        .sessions
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Ok(()));

    checked(&mut world, &mocks);
    checked(&mut world, &mocks);

    assert_eq!(typed.lock().unwrap().len(), 0);
    assert_eq!(world.note(HELD, KEY), None);
}

#[test]
fn a_change_handed_to_a_session_you_stopped_telling_is_not_typed_and_the_answer_says_so() {
    for auto_fix in [false, true] {
        let mut world = with_fix_session(if auto_fix {
            "hand-stopped-auto"
        } else {
            "hand-stopped"
        });
        if auto_fix {
            world.auto_fix();
        }
        Tell::of(FIX, KEY).stop(&mut world.conn).unwrap();
        let typed = Arc::default();
        let mocks = hearing(&typed);

        let line = handed(&mut world, &mocks, "rename the helper");
        checked(&mut world, &mocks);
        checked(&mut world, &mocks);

        assert_eq!(*typed.lock().unwrap(), Vec::<String>::new());
        assert!(
            line.ends_with(&format!(
                "\n{FIX} is not told: telling it about this PR is stopped. h1 waits on the card.\n"
            )),
            "{line}"
        );
        assert_eq!(world.note(HELD, KEY), None);
        let items = keep::Keep::on(&world.conn).items_of(KEY).unwrap();
        assert!(items.contains(&("h1".into(), "change".into())), "{items:?}");
    }
}
