use prw_core::process::Failed;
use prw_core::programs::MockPrograms;

use super::Tmux;
use crate::world::World;

const IDLE: &[(&str, &str)] = &[("review-1", "done"), ("review-2", "waiting for you")];
const BUSY: &[(&str, &str)] = &[
    ("review-1", "Reading… (12s · esc to interrupt)"),
    ("review-2", "waiting for you"),
];

#[test]
fn a_dry_run_sends_no_kill_server() {
    let mut world = World::new("tmux-dry");
    world.tmux(IDLE, 0);

    let step = Tmux::new(&world.programs).end(true);

    assert_eq!(step.line, "old tmux server: would end (2 sessions)");
    assert_eq!(step.state, None);
}

#[test]
fn a_live_run_ends_an_idle_server_once() {
    let mut world = World::new("tmux-live");
    world.tmux(IDLE, 1);

    let step = Tmux::new(&world.programs).end(false);

    assert_eq!(step.line, "old tmux server: ended (2 sessions)");
    assert_eq!(step.state, Some("ended"));
}

#[test]
fn a_working_session_keeps_the_server() {
    let mut world = World::new("tmux-busy");
    world.tmux(BUSY, 0);

    let step = Tmux::new(&world.programs).end(false);

    assert_eq!(
        step.line,
        "old tmux server: left, review-1 still at work; it ends at prw's next start"
    );
    assert_eq!(step.state, Some("waiting"));
}

#[test]
fn with_no_server_there_is_nothing_to_end() {
    let mut programs = MockPrograms::new();
    programs
        .expect_tmux()
        .times(1)
        .returning(|_| Err(Failed::Said("no server running".into())));

    let step = Tmux::new(&programs).end(false);

    assert_eq!(step.line, "old tmux server: none");
    assert_eq!(step.state, None);
}

#[test]
fn a_refused_kill_server_waits_for_the_next_start() {
    let mut programs = MockPrograms::new();
    programs
        .expect_tmux()
        .returning(|args| match args[0].as_str() {
            "list-sessions" => Ok(String::new()),
            _ => Err(Failed::Said("refused".into())),
        });

    let step = Tmux::new(&programs).end(false);

    assert_eq!(step.line, "old tmux server: not ended; tmux refused");
    assert_eq!(step.state, Some("waiting"));
}
