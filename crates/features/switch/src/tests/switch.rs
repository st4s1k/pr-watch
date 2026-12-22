use std::fs;

use mockall::predicate::eq;
use prw_store::registry::Registry;
use prw_store::store;

use super::{Switch, CARRIED, TIME, TMUX, VERSION};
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

#[test]
fn an_unreadable_old_file_stops_the_switch() {
    let world = World::new("switch-bad-waits");
    fs::write(world.state_dir.join("waits.json"), "{not json").expect("broken waits");
    let registry = Registry::default();

    let why = Switch::new(&world.state_dir, &registry, &world.programs, None)
        .run(false)
        .expect_err("broken waits.json stops the switch");

    assert!(why.to_string().contains("waits.json"), "{why}");
    assert!(world.memory(CARRIED).is_none());
    assert!(world.memory(VERSION).is_none());
    assert!(world.memory(TIME).is_none());
}

#[test]
fn mending_an_old_file_lets_the_switch_finish_and_carry_its_mark() {
    let world = World::new("switch-mended-waits");
    let waits = world.state_dir.join("waits.json");
    fs::write(&waits, "{not json").expect("broken waits");
    let registry = Registry::default();
    let switch = Switch::new(&world.state_dir, &registry, &world.programs, None);

    assert!(switch.run(false).is_err());

    fs::write(
        &waits,
        r#"{"ORD-5": {"who": "Lena", "what": "a question"}}"#,
    )
    .expect("valid waits");
    switch.run(false).expect("mended switch");

    assert!(world.memory(CARRIED).is_some());
    let conn = store::open(&world.state_dir.db()).expect("the database");
    let wait: String = conn
        .rx()
        .query_row(
            "SELECT name FROM serve WHERE name LIKE 'note:wait:%'",
            [],
            |row| row.get(0),
        )
        .expect("the carried wait mark");
    assert_eq!(wait, "note:wait:ORD-5");
}

#[test]
fn another_unreadable_old_file_stops_the_switch_with_its_name() {
    let world = World::new("switch-bad-settle");
    fs::write(world.state_dir.join("settle.json"), "[").expect("broken settle");
    let registry = Registry::default();

    let why = Switch::new(&world.state_dir, &registry, &world.programs, None)
        .run(false)
        .expect_err("broken settle.json stops the switch");

    assert!(why.to_string().contains("settle.json"), "{why}");
}
