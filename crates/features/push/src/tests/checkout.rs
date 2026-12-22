use std::path::PathBuf;

use prw_core::git::MockGit;
use prw_core::githost::MockGitHost;
use prw_core::session::Kind;
use prw_pr::lane::DirectCtx;
use prw_sessions::record::Record;
use prw_store::checkouts::UNSAVED;
use prw_store::CheckoutsError;
use prw_types::prkey::PrKey;

use crate::pushworld::{picture, Mocks, World, KEY, NOW};

use super::*;

fn checked_out(world: &World) -> PathBuf {
    let pr: PrKey = KEY.parse().unwrap();
    let clone = world.state_dir.checkouts().join(".repos").join("orders");
    let place = world.state_dir.pr_worktree(&pr);
    std::fs::create_dir_all(clone.join(".git")).unwrap();
    std::fs::create_dir_all(place.join(".git")).unwrap();
    place
}

fn moved_and_dirty() -> MockGit {
    let mut git = MockGit::new();
    git.expect_rebasing().returning(|_| false);
    git.expect_fetch().returning(|_, _| Ok(()));
    git.expect_has_commit().returning(|_, _| true);
    git.expect_head()
        .returning(|_| Ok("0000111".parse().unwrap()));
    git.expect_resolve()
        .returning(|_, _| "bbbb222".parse().ok());
    git.expect_files()
        .returning(|_, _| Ok(vec!["b.txt".into()]));
    git
}

fn ensure(world: &mut World) -> Result<PathBuf, Error> {
    let (git, branches) = (moved_and_dirty(), MockGitHost::new());
    let state_dir = world.state_dir.clone();
    let repo = world.repo();
    let checkout = Checkout {
        state_dir: &state_dir,
        git: &git,
        branches: &branches,
    };
    let pr: PrKey = KEY.parse().unwrap();
    checkout.ensure(&world.ctx(NOW), &repo, &pr, &picture("head"))
}

#[test]
fn a_dirty_checkout_with_no_session_says_the_changes_are_left_from_an_earlier_session() {
    let mut world = World::new("dirty-alone");
    checked_out(&world);
    let why = ensure(&mut world).unwrap_err();
    assert!(
        matches!(&why, Error::Unsaved(said) if said.starts_with(UNSAVED)),
        "{why}"
    );
}

#[test]
fn a_dirty_checkout_with_a_live_session_keeps_its_owner_is_working_there() {
    let mut world = World::new("dirty-held");
    let place = checked_out(&world);
    let sid: prw_types::SessionId = "fix167".parse().unwrap();
    let record = Record {
        kind: Kind::Fix,
        pr: KEY.into(),
        host: Some(sid.clone()),
        folder: place.to_string_lossy().into_owned(),
        ..Record::new(sid)
    };
    Record::claim(&mut world.conn, &record, false).unwrap();
    let why = ensure(&mut world).unwrap_err();
    assert!(
        matches!(
            why,
            Error::Checkouts(CheckoutsError::OwnerWorking(ref at)) if *at == place
        ),
        "{why}"
    );
}

#[test]
fn a_stopped_rebase_stays_for_another_asker() {
    let mut world = World::new("stopped-stays");
    let place = checked_out(&world);
    world.pr(KEY, prw_pr::pr::Pr::ConflictsWithMain, picture("head"));
    let mut ctx = world.ctx(NOW);
    prw_pr::request::PullRequest::read(&ctx, KEY)
        .unwrap()
        .unwrap()
        .stop(&mut ctx)
        .unwrap();
    let why = ensure(&mut world).unwrap_err();
    assert!(
        matches!(&why, Error::Refused(said) if said == "stopped by you"),
        "{why}"
    );
    assert!(place.exists());
}

fn no_checkout_is_touched(world: &mut World) {
    let mut mocks = Mocks::default();
    mocks.git.expect_rebasing().returning(|_| false);
    mocks.git.expect_fetch().never();
    let state_dir = world.state_dir.clone();
    let repo = world.repo();
    let checkout = Checkout::of(&state_dir, &mocks.git, &mocks.host);
    let pr: PrKey = KEY.parse().unwrap();
    let mut ctx = world.ctx(NOW);
    let direct = checkout.ensure(&ctx, &repo, &pr, &picture("head"));
    let in_lane = checkout.ensure_in(&DirectCtx::on(&mut ctx), &repo, &pr, &picture("head"));
    for said in [direct, in_lane] {
        assert!(matches!(&said, Err(Error::Stored(_))), "{said:?}");
    }
}

#[test]
fn no_checkout_is_touched_when_the_sessions_cannot_be_read() {
    let mut world = World::new("ensure-sessions");
    checked_out(&world);
    world.sessions_unreadable();
    no_checkout_is_touched(&mut world);
}

#[test]
fn no_checkout_is_touched_when_its_pr_cannot_be_read() {
    let mut world = World::new("ensure-pr");
    checked_out(&world);
    world.prs_unreadable();
    no_checkout_is_touched(&mut world);
}

#[test]
fn keep_and_throw_away_touch_nothing_when_the_sessions_cannot_be_read() {
    let mut world = World::new("press-sessions");
    world.pr(KEY, prw_pr::pr::Pr::YourCall, picture("aaaa111"));
    checked_out(&world);
    world.sessions_unreadable();
    let mut mocks = Mocks::default();
    mocks.git.expect_fetch().never();
    let state_dir = world.state_dir.clone();
    let checkout = Checkout::of(&state_dir, &mocks.git, &mocks.host);
    let pr: PrKey = KEY.parse().unwrap();
    for how in [Press::Keep, Press::Throw] {
        let why = checkout.press(&world.ctx(NOW), &pr, how).unwrap_err();
        assert!(why.line.contains("sessions"), "{why}");
    }
}
