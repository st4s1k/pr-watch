use prw_core::git::{Files, MockGit};
use prw_sessions::testhelp::TestSessions;
use prw_store::checkouts::{LEFTOVERS_ACT, UNSAVED};
use prw_types::prkey::PrKey;

use crate::world::{picture, Mocks, World, KEY, NOW};

use super::*;

#[test]
fn leftovers_off_the_head_block_a_rebase_with_no_session_there() {
    let mut world = World::behind("leftovers");
    let place = world.worktree();
    let mut git = MockGit::new();
    git.expect_rebasing().returning(|_| false);
    git.expect_head()
        .returning(|_| Ok("0000111".parse().unwrap()));
    git.expect_files()
        .withf(|_, which| *which == Files::Changed)
        .returning(|_, _| Ok(vec!["b.txt".into()]));
    let branches = Mocks::default().host;
    let state_dir = world.state_dir.clone();
    let pr: PrKey = KEY.parse().unwrap();
    let tree = Worktree {
        state_dir: &state_dir,
        pr: &pr,
        git: &git,
        branches: &branches,
    };
    assert!(tree.blocks(&world.ctx(NOW), "cccc333").unwrap());
    assert!(tree.blocks(&world.ctx(NOW), "0000111").unwrap());
    world.session(&place.to_string_lossy());
    assert!(!tree.blocks(&world.ctx(NOW), "cccc333").unwrap());
    assert!(!tree.blocks(&world.ctx(NOW), "0000111").unwrap());
}

#[test]
fn nothing_is_given_up_or_closed_when_the_sessions_cannot_be_read() {
    let mut world = World::behind("sessions-unread");
    world.worktree();
    prw_store::testhelp::TestDb::rename_table(&world.state_dir.db(), "sessions", "sessions_gone")
        .unwrap();
    let mut mocks = Mocks::default();
    mocks.git.expect_rebasing().returning(|_| true);
    mocks.git.expect_rebase_abort().never();
    let state_dir = world.state_dir.clone();
    let pr: PrKey = KEY.parse().unwrap();
    let tree = Worktree {
        state_dir: &state_dir,
        pr: &pr,
        git: &mocks.git,
        branches: &mocks.host,
    };
    let mut ctx = world.ctx(NOW);
    let said = tree.give_up_rebase(&ctx);
    assert!(
        said.starts_with("kept: ") && said.contains("no such table: sessions"),
        "{said}"
    );
    let why = tree
        .unblock(&mut ctx, &mocks.sessions, &mocks.programs)
        .unwrap_err();
    assert!(why.to_string().contains("no such table: sessions"), "{why}");
}

#[test]
fn who_is_on_a_pr_says_when_the_sessions_cannot_be_read() {
    let mut world = World::behind("who-unread");
    TestSessions::damaged_running(&mut world.conn, &"fix-shop-9".parse().unwrap()).unwrap();
    let mocks = Mocks::default();
    let state_dir = world.state_dir.clone();
    let pr: PrKey = KEY.parse().unwrap();
    let tree = Worktree {
        state_dir: &state_dir,
        pr: &pr,
        git: &mocks.git,
        branches: &mocks.host,
    };

    let said = tree.who_is_on(&world.ctx(NOW));

    assert!(
        said.starts_with("PR Watch cannot read its sessions right now: "),
        "{said}"
    );
}

#[test]
fn a_rebase_over_leftover_files_names_the_buttons_the_card_has() {
    let mut world = World::behind("leftovers-named");
    let mut stored = picture("0000111");
    stored.main_diff.behind_main = true;
    world.picture(KEY, stored);
    world.worktree();
    let mut mocks = Mocks::default();
    mocks.checked_out("0000111");
    mocks.git.expect_rebasing_from().returning(|_| None);
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("0000111".parse().unwrap()));
    mocks
        .git
        .expect_files()
        .returning(|_, _| Ok(vec!["b.txt".into()]));
    let state_dir = world.state_dir.clone();
    let pr: PrKey = KEY.parse().unwrap();
    let repo = world.repo();
    let tree = Worktree {
        state_dir: &state_dir,
        pr: &pr,
        git: &mocks.git,
        branches: &mocks.host,
    };
    let mut ctx = world.ctx(NOW);
    let read = ctx.picture(KEY).unwrap();

    tree.ensure(&mut ctx, &repo, &read).unwrap_err();

    let kept = PullRequest::load(&ctx, KEY).unwrap();
    let state = kept.state();
    let kept = kept.into_kept().why;
    let why = prw_pr::call::reason(&kept);
    assert_eq!(state, Pr::YourCall, "{why}");
    assert!(why.starts_with(REBASE_STOPPED), "{why}");
    assert!(why.contains(UNSAVED), "{why}");
    assert!(why.ends_with(&format!(". {LEFTOVERS_ACT}")), "{why}");
    assert!(!why.contains("Throw away"), "{why}");
}
