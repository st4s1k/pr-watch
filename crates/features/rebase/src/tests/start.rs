use std::path::Path;

use prw_core::git::MockGit;
use prw_pr::lane::DirectCtx;
use prw_types::CommitSha;

use crate::world::{World, KEY, NOW, UPSTREAM};

use super::*;

fn upstream_at(sha: Option<&'static str>) -> MockGit {
    let mut git = MockGit::new();
    git.expect_resolve()
        .returning(move |_, _| sha.and_then(|s| s.parse().ok()));
    git
}

fn keep(world: &mut World, git: &MockGit) -> Result<(), Failure> {
    let folder = Path::new("acme-orders");
    Start::keep_in(
        &DirectCtx::on(&mut world.ctx(NOW)),
        git,
        folder,
        KEY,
        "0000111",
        UPSTREAM,
        None,
    )
}

#[test]
fn the_start_keeps_the_head_with_the_commit_of_its_base() {
    let mut world = World::new("start-kept");
    keep(&mut world, &upstream_at(Some("aaaa111"))).unwrap();
    let kept = Start::read(&world.ctx(NOW), KEY).unwrap().unwrap();
    assert_eq!(
        (kept.head.as_str(), kept.onto.as_str()),
        ("0000111", "aaaa111")
    );
    assert_eq!(kept.base(), Some("main"));
}

#[test]
fn a_base_that_is_not_in_the_checkout_keeps_no_start() {
    let mut world = World::new("start-missing");
    let why = keep(&mut world, &upstream_at(None)).unwrap_err();
    assert_eq!(why.line, format!("no {UPSTREAM} in the checkout"));
    assert_eq!(Start::read(&world.ctx(NOW), KEY).unwrap(), None);
}

#[test]
fn a_start_that_cannot_be_read_is_an_error_and_one_that_does_not_parse_is_none() {
    let mut world = World::new("start-unread");
    world.started();
    world.break_note("rebase-start", KEY);
    assert!(Start::read(&world.ctx(NOW), KEY).is_err());
    world.mend_note("rebase-start", KEY);
    let kept = Start::read(&world.ctx(NOW), KEY).unwrap().unwrap();
    assert_eq!(kept.head, "0000111");
    world.keep_note("rebase-start", KEY, "0000111");
    assert_eq!(Start::read(&world.ctx(NOW), KEY).unwrap(), None);
}

#[test]
fn the_base_moved_when_its_upstream_names_another_commit() {
    let kept = Start {
        head: "0000111".into(),
        onto: "aaaa111".into(),
        upstream: "refs/remotes/origin/ORD-5-the-thing".into(),
    };
    let at = |sha: &str| sha.parse::<CommitSha>().ok();
    assert!(!StartRule::base_moved(at("aaaa111").as_ref(), &kept.onto));
    assert!(StartRule::base_moved(at("bbbb333").as_ref(), &kept.onto));
    assert!(StartRule::base_moved(None, &kept.onto));
    assert_eq!(kept.base(), Some("ORD-5-the-thing"));
}
