use prw_core::git::Failed;
use prw_core::github::{Why, Wrote};
use prw_core::prkey::PrKey;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;

use crate::world::{picture, Mocks, World, KEY, NOW};

use super::*;

fn draft(name: &str) -> World {
    let base = picture();
    let card = Picture {
        flags: prw_pr::picture::PrFlags {
            draft: true,
            ..base.flags
        },
        ..base
    };
    World::holding(name, Pr::Draft, card)
}

fn pressed_ready(world: &mut World, mocks: &Mocks) -> Said {
    let state_dir = world.state_dir.clone();
    let repo = world.repo();
    let pr: PrKey = KEY.parse().unwrap();
    let fixes = mocks.fixes(&state_dir);
    Press::ready(&mut world.ctx(NOW), fixes, &repo, &pr, "orders #167")
}

#[test]
fn mark_ready_marks_the_pr_ready_once_and_clears_the_draft() {
    let mut world = draft("ready");
    let mut mocks = Mocks::default();
    mocks
        .writes
        .expect_ready()
        .withf(|repo, number| repo.repo == "acme/orders" && *number == 167)
        .times(1)
        .returning(|_, _| Wrote::Done(String::new()));

    let (done, line) = pressed_ready(&mut world, &mocks);

    assert!(done, "{line}");
    assert_eq!(line, "orders #167: marked ready on GitHub");
    assert!(!world.picture().flags.draft);
    assert_ne!(world.state(), Pr::Draft);
}

#[test]
fn a_refused_mark_ready_keeps_the_draft_and_says_why() {
    let mut world = draft("refused");
    let mut mocks = Mocks::default();
    mocks
        .writes
        .expect_ready()
        .times(1)
        .returning(|_, _| Wrote::Refused(Why("you may not".into())));

    let (done, line) = pressed_ready(&mut world, &mocks);

    assert!(!done);
    assert_eq!(line, "orders #167: you may not");
    assert!(world.picture().flags.draft);
    assert_eq!(world.state(), Pr::Draft);
}

fn dirty(name: &str) -> World {
    let world = World::holding(name, Pr::Fixing, picture());
    let pr: PrKey = KEY.parse().unwrap();
    let clone = world.state_dir.checkouts().join(".repos").join("orders");
    std::fs::create_dir_all(clone.join(".git")).unwrap();
    std::fs::create_dir_all(world.state_dir.pr_worktree(&pr).join(".git")).unwrap();
    world
}

fn held_checkout() -> Mocks {
    let mut mocks = Mocks::default();
    mocks.git.expect_fetch().returning(|_, _| Ok(()));
    mocks.git.expect_has_commit().returning(|_, _| true);
    mocks.git.expect_head().returning(|_| Ok("old".into()));
    mocks
}

fn pressed_row(world: &mut World, mocks: &Mocks, how: Tell) -> Said {
    let state_dir = world.state_dir.clone();
    let fixes = mocks.fixes(&state_dir);
    Press::told_row(&mut world.ctx(NOW), fixes, KEY, "orders #167", how)
}

#[test]
fn the_keep_button_that_clashes_says_so_and_starts_no_session() {
    let mut world = dirty("clash");
    let mut mocks = held_checkout();
    mocks.git.expect_stash().returning(|_| Ok(()));
    mocks.git.expect_detach().returning(|_, _| Ok(()));
    mocks
        .git
        .expect_stash_pop()
        .returning(|_| Err(Failed::Said("conflict".into())));
    mocks.git.expect_reset_hard().returning(|_| Ok(()));
    mocks.git.expect_remove_untracked().returning(|_| Ok(()));
    mocks.git.expect_stash_pop_index().returning(|_| Ok(()));

    let (done, line) = pressed_row(&mut world, &mocks, Tell::Keep);

    assert!(!done);
    assert!(
        line.starts_with("orders #167: ") && line.contains("clash"),
        "{line}"
    );
    assert_eq!(world.sessions(), []);
}

#[test]
fn the_throw_away_button_leaves_a_clean_checkout_at_the_head() {
    let mut world = dirty("throw");
    let mut mocks = held_checkout();
    mocks.git.expect_stash_as().returning(|_, _| Ok(()));
    mocks.git.expect_force_detach().returning(|_, _| Ok(()));
    mocks.git.expect_remove_untracked().returning(|_| Ok(()));

    let (done, line) = pressed_row(&mut world, &mocks, Tell::Throw);

    assert!(done, "{line}");
    assert_eq!(
        line,
        "orders #167: unsaved changes thrown away, the checkout is at the PR's head"
    );
    assert_eq!(world.sessions(), []);
}
