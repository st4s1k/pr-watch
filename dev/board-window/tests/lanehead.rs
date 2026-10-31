// The lane pill names the step the lane is on (the maintainer, 2026-10-31): "Building · since 05:51", "Checking · cargo",
// "Pushing", "Releasing v1.270.0", and on the Tools lane "Merging" and "Going live", both held. Typed flights; no window opens.
use board_window::lanehead::step;
use board_window::reader::flight::Flight;
use board_window::reader::shipping::StageState::{self, Done, Held, Running, Waits};
use board_window::reader::stages::{Stage, StageName::{self, Build, Check, Live, Merge, Push, Release}};

/// A flight with these stages, named and in these states; the Build began at `since`
fn flight(stages: &[(StageName, StageState)], since: &str) -> Flight {
    let stage = |(name, state): &(StageName, StageState)| Stage::new(*name, *state, "–", "", "", 1.0);
    Flight {
        item: "An item".into(),
        commit: String::new(),
        pushed: None,
        size: None,
        kind: None,
        units: None,
        usual: None,
        stages: stages.iter().map(stage).collect(),
        since: since.into(),
        by: None,
        release_eta: String::new(),
    }
}

/// The four stages of a runner lane, with the step of the one that runs
fn runner(states: [StageState; 4], on: &str) -> Flight {
    let mut f = flight(&[(Build, states[0]), (Check, states[1]), (Push, states[2]), (Release, states[3])], "05:51");
    f.stages.iter_mut().filter(|s| s.state == Running).for_each(|s| s.step = on.into());
    f
}

#[test]
fn building_shows_since() {
    let f = runner([Running, Waits, Waits, Waits], "");
    assert_eq!(step(&f).as_deref(), Some("Building · since 05:51"));
    assert_eq!(step(&Flight { since: String::new(), ..f }).as_deref(), Some("Building"));
}

#[test]
fn a_check_on_cargo() {
    assert_eq!(step(&runner([Done, Running, Waits, Waits], "cargo")).as_deref(), Some("Checking · cargo"));
    assert_eq!(step(&runner([Done, Running, Waits, Waits], "")).as_deref(), Some("Checking"), "between steps");
}

#[test]
fn a_push() {
    assert_eq!(step(&runner([Done, Done, Running, Waits], "")).as_deref(), Some("Pushing"));
}

#[test]
fn a_release() {
    assert_eq!(step(&runner([Done, Done, Done, Running], "v1.270.0")).as_deref(), Some("Releasing v1.270.0"));
}

#[test]
fn the_tools_lane_names_its_held_stages() {
    let tools = |merge, live| flight(&[(Build, Done), (Check, Done), (Merge, merge), (Live, live)], "05:51");
    assert_eq!(step(&tools(Held, Waits)).as_deref(), Some("Merging"));
    assert_eq!(step(&tools(Done, Held)).as_deref(), Some("Going live"));
}

#[test]
fn nothing_running_names_no_step() {
    assert_eq!(step(&runner([Done, Done, Done, Waits], "")), None);
}
