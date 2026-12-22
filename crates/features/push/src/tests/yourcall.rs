use super::*;
use crate::pushworld::{picture, World, KEY, NOW};
use prw_pr::picture::Picture;

fn call(moves: bool) -> YourCall<'static> {
    YourCall {
        key: "acme-orders#171",
        job: "push-1",
        word: "push_refused",
        because: "[remote rejected] HEAD -> x (pre-receive hook declined)",
        moves,
    }
}

#[test]
fn a_refused_push_whose_read_finds_another_state_still_goes_to_your_call() {
    assert_eq!(call(false).target(Some(Pr::InReview)), Some(Pr::YourCall));
    assert_eq!(call(false).target(Some(Pr::Staged)), Some(Pr::YourCall));
}

#[test]
fn a_move_that_may_follow_the_read_goes_to_the_state_it_found() {
    assert_eq!(
        call(true).target(Some(Pr::BehindMain)),
        Some(Pr::BehindMain)
    );
}

#[test]
fn a_living_owner_keeps_the_pr_whatever_the_caller_allows() {
    assert_eq!(call(true).target(None), None);
    assert_eq!(call(false).target(None), None);
}

#[test]
fn a_move_to_another_state_keeps_the_callers_cause_before_what_the_read_found() {
    let why = call(true).moved_because("GitHub says Behind main");
    assert!(why.starts_with("[remote rejected] HEAD -> x"), "{why}");
    assert!(
        why.ends_with("read before Your call: GitHub says Behind main"),
        "{why}"
    );
}

#[test]
fn a_state_with_no_row_to_your_call_for_the_app_is_refused_and_one_with_a_row_is_not() {
    let mut reg = prw_store::registry::Registry::default();
    prw_pr::pr::register(&mut reg);
    let table = reg.table(prw_pr::engine::PR).unwrap();
    assert!(!YourCall::has_a_row(table, Pr::Staged.id()));
    for state in [
        Pr::InReview,
        Pr::Merging,
        Pr::Fixing,
        Pr::BehindMain,
        Pr::CheckFailing,
    ] {
        assert!(YourCall::has_a_row(table, state.id()), "{}", state.id());
    }
}

#[test]
fn the_apps_call_for_open_comments_notes_findings_and_one_with_unsaved_files_does_not() {
    let mut world = World::new("called-for-findings");
    let open = Picture {
        teammate_comments: 1,
        ..picture("h")
    };
    world.pr(KEY, Pr::YourCall, open);
    let since = PullRequest::load(&world.ctx(NOW), KEY)
        .unwrap()
        .kept()
        .since;

    YourCall::note_the_fact(&mut world.ctx(NOW), KEY, true).unwrap();
    assert_eq!(Fact::noted(&world.conn, CALLED_FOR, KEY, since), Ok(None));

    YourCall::note_the_fact(&mut world.ctx(NOW), KEY, false).unwrap();
    assert_eq!(
        Fact::noted(&world.conn, CALLED_FOR, KEY, since),
        Ok(Some(Fact::Findings))
    );
}

#[test]
fn the_apps_call_for_a_conflict_notes_it_with_unsaved_files_or_without() {
    for unsaved in [true, false] {
        let mut world = World::new("called-for-conflicts");
        let mut conflicted = picture("h");
        conflicted.main_diff.conflicts = true;
        world.pr(KEY, Pr::YourCall, conflicted);
        let since = PullRequest::load(&world.ctx(NOW), KEY)
            .unwrap()
            .kept()
            .since;

        YourCall::note_the_fact(&mut world.ctx(NOW), KEY, unsaved).unwrap();

        assert_eq!(
            Fact::noted(&world.conn, CALLED_FOR, KEY, since),
            Ok(Some(Fact::Conflicts)),
            "unsaved {unsaved}"
        );
    }
}

#[test]
fn an_unreadable_picture_leaves_the_pr_unchanged_before_your_call() {
    let mut world = World::new("yourcall-unread-picture");
    world.pr(KEY, Pr::Fixing, picture("head"));
    world
        .conn
        .write(|tx| {
            tx.exec(
                "UPDATE pictures SET facts = 'unread' WHERE tbl = 'pr' AND key = ?1",
                [KEY],
            )
        })
        .unwrap();
    let mocks = crate::pushworld::Mocks::default();
    let call = YourCall {
        key: KEY,
        job: "",
        word: "",
        because: "test",
        moves: true,
    };
    assert!(call
        .send(&mut world.ctx(NOW), &mocks.git, &mocks.host)
        .is_err());
    assert_eq!(
        PullRequest::load(&world.ctx(NOW), KEY).unwrap().state(),
        Pr::Fixing
    );
}
