use prw_core::config::Settings;
use prw_pr::pr::Pr;
use serde_json::json;

use crate::world::{picture, Mocks, World, KEY, NOW};

use super::*;

const DAY_BEGAN: i64 = 20_000 * 86_400;

fn auto_rebasing(world: &World) {
    Settings::put(&world.state_dir, &["auto_rebase"], json!({"on": true})).unwrap();
}

fn acted(world: &mut World, mocks: &Mocks, now: i64) {
    let state_dir = world.state_dir.clone();
    Act::each(&mut world.ctx(now), mocks.rebases(&state_dir)).unwrap();
}

fn behind(name: &str, state: Pr) -> World {
    let mut world = World::new(name);
    let mut card = picture("0000111");
    card.main_diff.behind_main = true;
    world.pr(KEY, state, card);
    world.worktree();
    world
}

fn pushes_nothing() -> Mocks {
    let mut mocks = Mocks::default();
    mocks.git.expect_push_leased().never();
    mocks
}

#[test]
fn nothing_is_rebased_outside_the_working_hours_and_inside_it_is() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let mut world = behind("hours", Pr::BehindMain);
    auto_rebasing(&world);
    let hours = json!({"on": true, "from": "08:00", "to": "19:00"});
    Settings::put(&world.state_dir, &["working_hours"], hours).unwrap();

    acted(&mut world, &pushes_nothing(), DAY_BEGAN + 22 * 3600);
    assert_eq!(world.state(KEY), Pr::BehindMain);

    let mut mocks = Mocks::default();
    mocks.rebases_and_lands(None, "Rebased on main");
    acted(&mut world, &mocks, DAY_BEGAN + 10 * 3600);
    assert_eq!(world.state(KEY), Pr::InReview);
}

#[test]
fn auto_rebase_clears_cached_behind_main_and_behind_by() {
    let mut world = World::new("clears-behind");
    let mut card = picture("0000111");
    card.main_diff.behind_main = true;
    card.behind_by = 3;
    world.pr(KEY, Pr::BehindMain, card);
    world.worktree();
    auto_rebasing(&world);
    let mut mocks = Mocks::default();
    mocks.rebases_and_lands(None, "Rebased on main");
    acted(&mut world, &mocks, NOW);
    assert_eq!(world.state(KEY), Pr::InReview);
    let kept = prw_pr::picture::Picture::kept(&world.conn, KEY).unwrap();
    assert!(!kept.main_diff.behind_main);
    assert_eq!(kept.behind_by, 0);
    assert_ne!(kept.head_str(), "0000111");
}

#[test]
fn behind_main_waits_for_its_switch() {
    let mut world = behind("switch-off", Pr::BehindMain);
    let mocks = pushes_nothing();
    acted(&mut world, &mocks, NOW);
    acted(&mut world, &mocks, NOW);
    assert_eq!(world.state(KEY), Pr::BehindMain);
}

#[test]
fn auto_rebase_leaves_a_pr_in_your_call_alone() {
    let mut world = behind("your-call", Pr::YourCall);
    auto_rebasing(&world);
    acted(&mut world, &pushes_nothing(), NOW);
    assert_eq!(world.state(KEY), Pr::YourCall);
}

#[test]
fn auto_rebase_moves_a_pr_whose_parent_squash_merged_onto_main() {
    let mut world = World::new("squashed-check");
    let mut conflicted = picture("0000111");
    conflicted.main_diff.conflicts = true;
    world.pr(KEY, Pr::ConflictsWithMain, conflicted);
    world.worktree();
    auto_rebasing(&world);
    let mut mocks = Mocks::default();
    mocks.rebases_and_lands(Some("aaaa166"), "#166 merged; rebased on main");
    mocks.squash_merged();
    acted(&mut world, &mocks, NOW);
    assert_eq!(world.state(KEY), Pr::InReview);
    assert_eq!(world.sessions(), 0);
}

#[test]
fn a_fixing_pr_behind_main_with_no_session_falls_behind() {
    let mut world = behind("fixing-alone", Pr::Fixing);
    acted(&mut world, &pushes_nothing(), NOW);
    assert_eq!(world.state(KEY), Pr::BehindMain);
}
