use mockall::predicate::eq;
use prw_store::registry::Registry;

use super::{Switch, TIME, TMUX};
use crate::world::World;

const IDLE: &[(&str, &str)] = &[("review-1", "done")];
const BUSY: &[(&str, &str)] = &[("review-1", "Reading… (12s · esc to interrupt)")];

#[test]
fn a_working_session_leaves_the_server_to_wait_for_the_next_start() {
    let mut world = World::new("switch-busy");
    world.old_app();
    world.tmux(BUSY, 0);
    let registry = Registry::default();

    Switch::new(&world.state_dir, &registry, &world.programs, None)
        .run(false)
        .expect("the switch");

    assert_eq!(world.memory(TMUX).as_deref(), Some("waiting"));
}

#[test]
fn the_next_start_ends_a_waiting_server_once_its_sessions_are_idle() {
    let mut world = World::new("switch-waiting");
    world.old_app();
    world.remember(TIME, "2026-10-20T10:00:00Z");
    world.remember(TMUX, "waiting");
    world.tmux(IDLE, 1);
    let registry = Registry::default();
    let switch = Switch::new(&world.state_dir, &registry, &world.programs, None);

    switch.on_start();
    switch.on_start();

    assert_eq!(world.memory(TMUX).as_deref(), Some("ended"));
}

#[test]
fn a_dry_run_ends_nothing_and_keeps_no_memory() {
    let mut world = World::new("switch-dry");
    world.old_app();
    let plist = world.launch_agent();
    world.tmux(IDLE, 0);
    world.programs.expect_launchctl_bootout().times(0);
    let registry = Registry::default();

    Switch::new(&world.state_dir, &registry, &world.programs, None)
        .run(true)
        .expect("a dry run");

    assert!(plist.exists());
    assert!(!world.state_dir.db().exists());
}

#[test]
fn a_plist_that_came_back_is_retired_at_the_next_start() {
    let mut world = World::new("switch-plist");
    world.remember(TIME, "2026-10-20T10:00:00Z");
    let plist = world.launch_agent();
    world
        .programs
        .expect_launchctl_bootout()
        .with(eq(World::target()))
        .times(1)
        .returning(|_| Ok(()));
    let registry = Registry::default();
    let switch = Switch::new(&world.state_dir, &registry, &world.programs, None);

    switch.on_start();
    switch.on_start();

    assert!(!plist.exists());
}
