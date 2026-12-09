#![allow(clippy::disallowed_methods)]

use prw_core::git::Failed;
use prw_core::here::Here;
use prw_core::log;

use super::Apply;
use crate::world::{World, NEWEST};
use crate::How;

fn apply<'a>(world: &'a World, here: &'a Here) -> Apply<'a> {
    Apply {
        state_dir: &world.state_dir,
        how: How::Update,
        here,
        git: Some(&world.git),
        feed: Some(&world.feed),
        programs: &world.programs,
        notifier: &world.notifier,
    }
}

#[test]
fn a_checkout_with_local_changes_is_not_updated() {
    let mut world = World::new("changes");
    let here = world.checkout();
    world.one_release_behind(&["file.txt"]);
    world.git.expect_merge_ff().times(0);

    let said = apply(&world, &here).run();

    assert_eq!(said["ok"], false);
    let message = said["message"].as_str().expect("a message");
    assert!(
        message.contains("Uncommitted changes: commit or stash them first."),
        "{message}"
    );
    assert!(message.contains("file.txt"), "{message}");
}

#[test]
fn a_clean_checkout_behind_is_fast_forwarded_once_to_the_newest_release() {
    let mut world = World::new("forward");
    let here = world.checkout();
    world.one_release_behind(&[]);
    world
        .git
        .expect_merge_ff()
        .withf(|_, target| target == NEWEST)
        .times(1)
        .returning(|_, _| Ok(()));

    let (said, lines) = log::captured(|| apply(&world, &here).run());

    assert_eq!(
        (&said["updated"], &said["to"]),
        (&true.into(), &"v1.1.0".into())
    );
    let updated = lines
        .iter()
        .filter(|line| line.contains("update v1.0.0 -> v1.1.0"));
    assert_eq!(updated.count(), 1, "{lines:?}");
}

#[test]
fn a_fast_forward_git_refuses_says_not_updated() {
    let mut world = World::new("refused");
    let here = world.checkout();
    world.one_release_behind(&[]);
    world
        .git
        .expect_merge_ff()
        .returning(|_, _| Err(Failed::Said("Not possible to fast-forward".into())));

    let said = apply(&world, &here).run();

    assert_eq!(said["ok"], false);
    assert_eq!(said["message"], "not updated: Not possible to fast-forward");
}

fn ran(command: &str) -> std::io::Result<std::process::Child> {
    std::process::Command::new(command).spawn()
}

#[test]
fn the_new_app_merges_the_skills_after_the_swap() {
    let mut world = World::new("new-app-skills");
    let here = world.app("github.com/acme/pr-watch");
    let state = world.state_dir.to_string_lossy().into_owned();
    world
        .programs
        .expect_prw()
        .withf(move |tool, args| {
            *tool == prw_core::session::Tool::TicketWorkflow
                && args == ["update", "skills", "--state-dir", state.as_str()]
        })
        .times(1)
        .returning(|_, _| ran("true"));

    let said = apply(&world, &here).skills_by_new_app("v1.1.0");

    assert_eq!(said, "skills: merged by v1.1.0");
}

#[test]
fn a_new_app_that_cannot_merge_the_skills_says_not_merged() {
    let mut world = World::new("new-app-skills-fail");
    let here = world.app("github.com/acme/pr-watch");
    world.programs.expect_prw().returning(|_, _| ran("false"));

    let said = apply(&world, &here).skills_by_new_app("v1.1.0");

    assert!(said.starts_with("skills: not merged by v1.1.0"), "{said}");
}
