use crate::common;
use common::saved;
use prw_dev::lanehead::LaneHead;
use prw_dev::reader::holds::{At, By, Holds, How, Pause, Stop};
use prw_dev::rowstate::LANES;
use prw_dev::snapshot::Snapshot;
#[cfg(target_os = "macos")]
use prw_dev::tray::app::AUTOSAVE_NAME;
#[cfg(target_os = "macos")]
use prw_dev::tray::icon::MenuIcon;
use prw_dev::tray::menu::{Entry, Look, Press, Shown};
use serde_json::{json, Value};

#[cfg(not(target_os = "macos"))]
#[test]
fn tray_off_macos_says_the_menu_bar_icon_is_macos_only() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_prw-dev"))
        .arg("tray")
        .output()
        .expect("prw-dev runs");
    let said = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{said}");
    assert!(said.contains("macOS only"), "{said}");
}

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
            why: String::new(),
        }),
        ..Holds::default()
    };
    r["holds"] = json!(held);
}

#[test]
fn all_running_gives_pause_all_and_stop_all() {
    let s = Shown::of(&Snapshot::of(&world(true)));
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
    let snap = Snapshot::of(&r);
    let s = Shown::of(&snap);
    assert!(s.all_paused);
    assert_eq!(s.look, Look::Paused);
    assert_eq!(Press::ResumeAll.calls(&snap), [["resume"]]);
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
    let s = Shown::of(&Snapshot::of(&r));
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
    let r = Snapshot::of(&world(true));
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
    assert_eq!(Press::ResumeAll.calls(&Snapshot::of(&own)), want);
}

#[test]
fn a_row_is_the_lane_heads_words() {
    let r = Snapshot::of(&world(true));
    let bugs = r.lanes.iter().find(|l| l.key == "bugs").unwrap();
    let pill = LaneHead::of(bugs, &r).pill.unwrap().0;
    assert!(
        Shown::of(&r).rows.contains(&format!("App bugs · {pill}")),
        "{:?}",
        Shown::of(&r).rows
    );
    let mut down = world(true);
    down["runners"]["bugs"] = runner(false);
    let down = Snapshot::of(&down);
    assert!(
        Shown::of(&down)
            .rows
            .contains(&"App bugs · Not running".to_string()),
        "{:?}",
        Shown::of(&down).rows
    );
}

#[test]
fn runners_stopped_one_by_one_still_offer_stop_all() {
    let s = Shown::of(&Snapshot::of(&world(false)));
    assert!(s.runs);
}

#[cfg(target_os = "macos")]
#[test]
fn autosave_name_is_a_fixed_non_empty_constant() {
    assert_eq!(AUTOSAVE_NAME, "prw-dev-tray");
}

#[cfg(target_os = "macos")]
#[test]
fn menu_icon_draws_each_look_with_alpha_and_no_colour() {
    let mut max_alpha = [0u8; 3];
    let looks = [Look::Lit, Look::Dim, Look::Paused];
    for (idx, look) in looks.into_iter().enumerate() {
        assert!(MenuIcon::of(look).is_some(), "{look:?}");
        let rgba = MenuIcon::rgba(look).expect("rgba");
        assert_eq!(rgba.len(), 36 * 36 * 4);
        let mut drawn = 0usize;
        for &[r, g, b, a] in rgba.as_chunks::<4>().0 {
            assert_eq!([r, g, b], [0, 0, 0], "{look:?} must be monochrome black");
            if a > 0 {
                drawn += 1;
                max_alpha[idx] = max_alpha[idx].max(a);
            }
        }
        assert!(drawn > 0, "{look:?} drew no pixels");
    }
    assert!(max_alpha[1] < max_alpha[0], "Dim must be fainter than Lit");
    assert_ne!(
        MenuIcon::rgba(Look::Lit),
        MenuIcon::rgba(Look::Paused),
        "Lit and Paused must differ"
    );
}
