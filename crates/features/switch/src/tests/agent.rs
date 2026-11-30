use mockall::predicate::eq;
use prw_core::process::Failed;

use super::Agent;
use crate::world::World;

#[test]
fn retiring_boots_the_agent_out_once_and_removes_its_plist() {
    let mut world = World::new("agent-out");
    let plist = world.launch_agent();
    world
        .programs
        .expect_launchctl_bootout()
        .with(eq(World::target()))
        .times(1)
        .returning(|_| Ok(()));

    let line = Agent::new(&world.state_dir, &world.programs).retire(false);

    assert_eq!(line, "LaunchAgent: booted out, its plist removed");
    assert!(!plist.exists());
}

#[test]
fn an_agent_that_is_not_loaded_still_loses_its_plist() {
    let mut world = World::new("agent-unloaded");
    let plist = world.launch_agent();
    world
        .programs
        .expect_launchctl_bootout()
        .returning(|_| Err(Failed::Said("Boot-out failed: 3: No such process".into())));

    Agent::new(&world.state_dir, &world.programs).retire(false);

    assert!(!plist.exists());
}

#[test]
fn a_refused_bootout_keeps_the_plist_and_says_why() {
    let mut world = World::new("agent-refused");
    let plist = world.launch_agent();
    world
        .programs
        .expect_launchctl_bootout()
        .returning(|_| Err(Failed::Said("not permitted".into())));

    let line = Agent::new(&world.state_dir, &world.programs).retire(false);

    assert_eq!(
        line,
        "LaunchAgent: not booted out (not permitted); its plist stays"
    );
    assert!(plist.exists());
}

#[test]
fn a_bootout_that_does_not_answer_keeps_the_plist() {
    let mut world = World::new("agent-silent");
    let plist = world.launch_agent();
    world
        .programs
        .expect_launchctl_bootout()
        .returning(|_| Err(Failed::TimedOut));

    let line = Agent::new(&world.state_dir, &world.programs).retire(false);

    assert!(line.contains("launchctl did not answer"), "{line}");
    assert!(plist.exists());
}

#[test]
fn a_dry_run_or_no_plist_boots_nothing_out() {
    let mut world = World::new("agent-dry");
    world.programs.expect_launchctl_bootout().times(0);
    let agent = Agent::new(&world.state_dir, &world.programs);
    assert_eq!(agent.retire(false), "LaunchAgent: absent");

    let plist = world.launch_agent();
    let line = agent.retire(true);

    assert!(
        line.starts_with("LaunchAgent: would be booted out"),
        "{line}"
    );
    assert!(plist.exists());
}
