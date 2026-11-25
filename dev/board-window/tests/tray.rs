// The menu bar icon's words and presses (tray/menu.rs), from the saved read with the runners and holds set. No icon is made.
mod common;
use common::saved;
use prw_dev::lanehead::LaneHead;
use prw_dev::read::lanes;
use prw_dev::reader::holds::{At, By, Holds, How, Pause, Stop};
use prw_dev::rowstate::LANES;
use prw_dev::tray::menu::{Entry, Look, Press, Shown};
use serde_json::{json, Value};

fn runner(running: bool) -> Value {
    json!({"Ok": {"running": running, "state": if running { "Waiting" } else { "Off" }, "paused": null, "stopped": null, "bugs_wait": 0, "building": null, "ship": null}})
}

fn world(running: bool) -> Value {
    let mut r = saved();
    for lane in LANES {
        r["runners"][lane] = runner(running);
    }
    r["holds"] = json!(Holds::default());
    r
}

fn top_pause(r: &mut Value) {
    let held = Holds {
        pause: Some(Pause {
            by: By::You,
            since: At::Ok("09:00".into()),
            waiting_for: vec![],
        }),
        ..Holds::default()
    };
    r["holds"] = json!(held);
}

#[test]
fn all_running_gives_pause_all_and_stop_all() {
    let s = Shown::of(&world(true));
    assert!(s.runs && !s.all_paused);
    assert_eq!(s.look, Look::Lit);
    let menu = s.entries();
    assert!(
        menu.contains(&Entry::Item(Press::PauseAll, "Pause all", true)),
        "{menu:?}"
    );
    assert!(
        menu.iter().any(|e| matches!(e, Entry::Sub("Stop all", _))),
        "{menu:?}"
    );
    assert!(
        menu.contains(&Entry::Item(Press::Quit, "Stop all and quit", true)),
        "{menu:?}"
    );
    assert!(
        !menu
            .iter()
            .any(|e| matches!(e, Entry::Item(Press::StartAll, ..))),
        "{menu:?}"
    );
}

#[test]
fn all_paused_gives_resume_all() {
    let mut r = world(true);
    top_pause(&mut r);
    let s = Shown::of(&r);
    assert!(s.all_paused);
    assert_eq!(s.look, Look::Paused);
    assert_eq!(Press::ResumeAll.calls(&r), [["resume"]]);
    assert!(s
        .entries()
        .contains(&Entry::Item(Press::ResumeAll, "Resume all", true)));
}

#[test]
fn nothing_running_gives_start_all_and_quit() {
    let mut r = world(false);
    r["holds"] = json!(Holds {
        stop: Some(Stop {
            how: How::Now,
            since: "09:00".into(),
            waits: String::new(),
            ended: "09:01".into()
        }),
        ..Holds::default()
    });
    let s = Shown::of(&r);
    assert!(!s.runs);
    assert_eq!(s.look, Look::Dim);
    let menu = s.entries();
    assert!(
        menu.contains(&Entry::Item(Press::StartAll, "Start all", true)),
        "{menu:?}"
    );
    assert!(
        menu.contains(&Entry::Item(Press::PauseAll, "Pause all", false)),
        "{menu:?}"
    );
    assert!(
        menu.contains(&Entry::Item(Press::Quit, "Quit", true)),
        "{menu:?}"
    );
    assert!(
        !menu.iter().any(|e| matches!(e, Entry::Sub(..))),
        "{menu:?}"
    );
}

#[test]
fn each_press_calls_the_cards_words() {
    let r = world(true);
    assert_eq!(Press::PauseAll.calls(&r), [["pause"]]);
    assert_eq!(Press::StopAfter.calls(&r), [["stop-all", "after"]]);
    assert_eq!(Press::StartAll.calls(&r), [["start"]]);
    assert!(
        Press::Open.calls(&r).is_empty()
            && Press::StopNow.calls(&r).is_empty()
            && Press::Quit.calls(&r).is_empty()
    );
    let mut own = world(true);
    let mut held = Holds::default();
    for lane in LANES {
        held.lanes.insert(lane.into(), Ok("09:00".into()));
    }
    own["holds"] = json!(held);
    let want: Vec<Vec<String>> = LANES
        .iter()
        .map(|l| vec!["resume".to_string(), l.to_string()])
        .collect();
    assert_eq!(Press::ResumeAll.calls(&own), want);
}

#[test]
fn a_row_is_the_lane_heads_words() {
    let r = world(true);
    let bugs = lanes(&r).into_iter().find(|l| l.key == "bugs").unwrap();
    let pill = LaneHead::of(&bugs, &r).pill.unwrap().0;
    assert!(
        Shown::of(&r).rows.contains(&format!("Bugs · {pill}")),
        "{:?}",
        Shown::of(&r).rows
    );
    let mut down = world(true);
    down["runners"]["bugs"] = runner(false);
    assert!(
        Shown::of(&down)
            .rows
            .contains(&"Bugs · Not running".to_string()),
        "{:?}",
        Shown::of(&down).rows
    );
}

#[test]
fn runners_stopped_one_by_one_still_offer_stop_all() {
    let s = Shown::of(&world(false)); // no Stop hold: the loops run, the card says Stop all
    assert!(s.runs);
}
