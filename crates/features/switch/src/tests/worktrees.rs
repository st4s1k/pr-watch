use std::fs;
use std::path::PathBuf;

use prw_core::git::{Failed, Files};

use super::Worktrees;
use crate::world::World;

fn planted(world: &World) -> (PathBuf, PathBuf) {
    let clone = world.state_dir.checkouts().join("orders");
    let worktree = world.state_dir.checkouts().join(".dev").join("one");
    fs::create_dir_all(clone.join(".git/worktrees/one")).expect("a clone");
    fs::create_dir_all(&worktree).expect("a worktree");
    let pointer = format!("gitdir: {}\n", clone.join(".git/worktrees/one").display());
    fs::write(worktree.join(".git"), pointer).expect("a .git file");
    (clone, worktree)
}

fn answers(world: &mut World, changed: &'static [&'static str], unpushed: bool) {
    world
        .git
        .expect_files()
        .withf(|_, which| *which == Files::Changed)
        .returning(move |_, _| Ok(changed.iter().map(ToString::to_string).collect()));
    world.git.expect_unpushed().returning(move |_| Ok(unpushed));
}

#[test]
fn a_clean_pushed_worktree_is_removed_once_through_its_clone() {
    let mut world = World::new("worktree-clean");
    let (clone, worktree) = planted(&world);
    answers(&mut world, &[], false);
    world
        .git
        .expect_drop_clean_worktree()
        .withf(move |dir, at| dir == clone && at == worktree)
        .times(1)
        .returning(|_, _| Ok(()));

    let (tally, lines) = Worktrees::new(&world.state_dir, Some(&world.git)).remove(false);

    assert_eq!(tally.deleted, 1);
    assert!(lines.is_empty(), "{lines:?}");
}

#[test]
fn a_worktree_with_a_change_or_an_unpushed_commit_is_kept() {
    for (name, changed, unpushed, why) in [
        ("worktree-changed", &["a.txt"][..], false, "it has a change"),
        (
            "worktree-unpushed",
            &[][..],
            true,
            "it has a commit on no remote branch",
        ),
    ] {
        let mut world = World::new(name);
        let (_, worktree) = planted(&world);
        answers(&mut world, changed, unpushed);
        world.git.expect_drop_clean_worktree().times(0);

        let (tally, lines) = Worktrees::new(&world.state_dir, Some(&world.git)).remove(false);

        assert_eq!(tally.deleted, 0);
        assert_eq!(
            lines,
            [format!("worktree kept, {why}: {}", worktree.display())]
        );
    }
}

#[test]
fn a_dry_run_names_the_worktree_and_removes_nothing() {
    let mut world = World::new("worktree-dry");
    planted(&world);
    answers(&mut world, &[], false);
    world.git.expect_drop_clean_worktree().times(0);

    let (_, lines) = Worktrees::new(&world.state_dir, Some(&world.git)).remove(true);

    assert!(
        lines[0].starts_with("worktree would be removed: "),
        "{lines:?}"
    );
}

#[test]
fn a_removal_git_refuses_keeps_the_worktree_and_says_why() {
    let mut world = World::new("worktree-refused");
    planted(&world);
    answers(&mut world, &[], false);
    world
        .git
        .expect_drop_clean_worktree()
        .returning(|_, _| Err(Failed::Said("it is locked".into())));

    let (tally, lines) = Worktrees::new(&world.state_dir, Some(&world.git)).remove(false);

    assert_eq!(tally.deleted, 0);
    assert!(
        lines[0].starts_with("worktree kept, git would not remove it (it is locked): "),
        "{lines:?}"
    );
}

#[test]
fn with_no_git_every_worktree_is_kept() {
    let world = World::new("worktree-no-git");
    let (_, worktree) = planted(&world);

    let (_, lines) = Worktrees::new(&world.state_dir, None).remove(false);

    assert_eq!(
        lines,
        [format!(
            "worktree kept, git is not installed: PR Watch pushes through it: {}",
            worktree.display()
        )]
    );
}
