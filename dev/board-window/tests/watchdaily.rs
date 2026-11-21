// What the watchdog starts by the clock (src/watchdog/daily.rs), on made-up worlds: the groom's model sweep when the code check
// says one is due, not twice and not while the sessions are held, the tick's moves told to the dev chat in one message; the
// docs sweep once a day; the cut of what is left on main once the newest tag is 1 h old. They were
// runner/ts/tests/groomtick.test.mjs, docsweep.test.mjs and the cut's tests of release.test.mjs.
#[path = "common/shipkit.rs"]
mod shipkit;
#[path = "common/watchkit.rs"]
mod watchkit;
use prw_dev::reader::jobclock;
use prw_dev::watchdog::daily::{Daily, DOCS_SWEEP, SWEEP, SYSTEMS};
use prw_dev::watchdog::trouble::CUT;
use shipkit::kit;
use watchkit::*;

const DAY: u64 = jobclock::DAY as u64;
const NEW_YEAR: &str = r#"{"docsweep": {"when": "0 0 1 1 *"}, "release": {"when": "0 0 1 1 *"}, "systems": {"when": "0 0 1 1 *"}}"#; // a time that is never near NOW (15 Jan)
const EVERY_MINUTE: &str = r#"{"docsweep": {"when": "* * * * *"}, "release": {"when": "* * * * *"}, "systems": {"when": "* * * * *"}}"#;

fn groom(said: &str) -> Made {
    Made { groom: said.into(), ..world() }
}

#[test]
fn a_sweep_due_starts_in_its_own_tmux_session_and_queue_log_says_so() {
    for kind in ["daily", "weekly", "refill"] {
        let mut w = groom(&format!("1 flagged, 0 other notes\nsweep due: {kind}"));
        Daily::groom_look(&mut w);
        assert_eq!(w.started, [format!("{SWEEP} /t/board-window/target/release/prw-dev run groom sweep")]);
        assert_eq!(w.said, [format!("watchdog: groom: a {kind} sweep is due, started")]);
    }
}

#[test]
fn nothing_due_or_the_check_silent_starts_nothing() {
    for said in ["", "3 flagged, 0 other notes", "sweep due: yearly", "no sweep due: daily"] {
        let mut w = groom(said);
        Daily::groom_look(&mut w);
        assert_eq!(w.ticks, 1);
        assert!(w.started.is_empty() && w.said.is_empty(), "{said}");
    }
}

#[test]
fn a_sweep_running_already_or_the_sessions_held_is_not_started_again() {
    let mut running = groom("sweep due: daily");
    running.tmux.insert(SWEEP.into());
    Daily::groom_look(&mut running);
    assert!(running.started.is_empty());
    let mut held = Made { held: true, ..groom("sweep due: daily") };
    Daily::groom_look(&mut held);
    assert!(held.started.is_empty());
}

const MOVES: [&str; 3] = ["groom moved: Devtools in Rust: later → queued, its needs are all done", "groom started: pr-watch-refactor: its lane holds 2 items", "groom could not: start-tools: stopped"];

#[test]
fn the_ticks_moves_and_starts_are_told_to_the_dev_chat_in_one_message() {
    let mut w = groom(&[&MOVES[..], &["rust · Other item: needs x: no such item", "1 flagged, 0 other notes"]].concat().join("\n"));
    Daily::groom_look(&mut w);
    assert_eq!(w.told, [MOVES.join("\n")]);
    assert!(w.said.is_empty());
    let mut none = groom("rust · Other item: needs x: no such item\n1 flagged, 0 other notes"); // a tick that moved nothing tells nobody
    Daily::groom_look(&mut none);
    assert!(none.told.is_empty());
}

#[test]
fn an_unreached_dev_chat_is_said_in_queue_log() {
    let mut w = Made { tells: [Some("no tmux session".to_string())].into(), ..groom(MOVES[0]) };
    Daily::groom_look(&mut w);
    assert_eq!(w.said, ["watchdog: groom: pr-watch-dev not reached (no tmux session)"]);
}

#[test]
fn the_docs_sweep_starts_once_a_day() {
    let mut due = Made { swept: Some(DAY + 60), ..world() };
    assert!(Daily::docs_look(&mut due));
    assert_eq!(due.started, [format!("{DOCS_SWEEP} /t/board-window/target/release/prw-dev run docsweep run")]);
    assert_eq!(due.said, [format!("watchdog: started {DOCS_SWEEP}")]);
    let mut running = Made { swept: None, ..world() };
    running.tmux.insert(DOCS_SWEEP.into());
    assert!(!Daily::docs_look(&mut running));
    assert!(running.started.is_empty());
    let mut never = Made { swept: None, ..world() }; // never swept: it starts, the Features runner stopped or not
    never.alive(&[]);
    assert!(Daily::docs_look(&mut never));
}

#[test]
fn a_pause_holds_the_docs_sweep_and_a_session_that_died_a_minute_ago_is_not_run_again_for_a_day() {
    let mut held = Made { held: true, swept: None, ..world() };
    assert!(!Daily::docs_look(&mut held));
    let mut died = Made { swept: Some(60), ..world() };
    died.set("sessions.json", NEW_YEAR); // its time is New Year, not the minute it died
    assert!(!Daily::docs_look(&mut died));
    assert!(held.started.is_empty() && died.started.is_empty());
}

/// A world where you paused the job with that hold id
fn paused(id: &str, w: Made) -> Made {
    let mut w = w;
    w.holds.paused.insert(id.into(), "2026-11-12T10:00:00".into());
    w
}

#[test]
fn a_paused_groom_runs_no_check_and_no_sweep() {
    let mut w = paused("groom", groom("groom moved: An item: later → queued\nsweep due: daily"));
    Daily::groom_look(&mut w);
    assert_eq!(w.ticks, 0, "the code check does not run");
    assert!(w.started.is_empty() && w.told.is_empty() && w.said.is_empty());
    w.holds.paused.clear();
    Daily::groom_look(&mut w);
    assert_eq!((w.ticks, w.started.len()), (1, 1), "after Resume the look goes on");
    let mut other = paused("docsweep", groom("sweep due: daily"));
    Daily::groom_look(&mut other);
    assert_eq!(other.started.len(), 1, "another job's Pause does not hold the groom");
}

#[test]
fn a_paused_docs_sweep_starts_after_resume() {
    let mut w = paused("docsweep", Made { swept: Some(DAY + 60), ..world() });
    assert!(!Daily::docs_look(&mut w));
    assert!(w.started.is_empty() && w.said.is_empty());
    w.holds.paused.clear();
    assert!(Daily::docs_look(&mut w));
    assert_eq!(w.started.len(), 1);
}

#[test]
fn the_cut_is_due_on_a_feature_or_a_fix_24_h_old_once_the_tag_is_1_h_old() {
    assert!(Daily::cut_due(NOW, NOW - 3600, true, None), "feature, tag 1 h old");
    assert!(!Daily::cut_due(NOW, NOW - 3540, true, None), "tag 59 min old");
    assert!(!Daily::cut_due(NOW, NOW - 3600, false, Some(NOW - 23 * 3600)), "fix 23 h old");
    assert!(Daily::cut_due(NOW, NOW - 3600, false, Some(NOW - 24 * 3600)), "fix 24 h old");
    assert!(!Daily::cut_due(NOW, NOW - 3600, false, None), "no feature and no fix");
    assert!(Daily::cut_due(NOW, 0, true, None), "feature with no tag yet");
}

#[test]
fn the_oldest_fix_is_the_first_commit_after_the_tag_that_changed_a_shipped_file() {
    let log = "\0100\n\ndev/x.rs\n\0200\n\ncrates/a.rs\n\0300\n\nREADME.md\n";
    assert_eq!(Daily::oldest_fix(log), Some(200));
    assert_eq!(Daily::oldest_fix("\0100\n\ndev/x.rs\n\0200\n\ndev/y.rs\n"), None);
}

#[test]
fn main_has_a_release_to_cut_when_an_app_file_changed_and_the_changelog_has_an_unreleased_section_on_top() {
    let unreleased = "# Changelog\n\n## Unreleased\n\n**Fixed**\n\n## v1.2.3\n\n**Added**\n\n- Old.\n";
    let mut w = kit();
    w.shipped_files = vec![];
    w.changelog = unreleased.into();
    assert!(!Daily::app_unreleased(&mut w, "main0"), "dev and tests only");
    w.shipped_files = vec!["dashboard/x.js".into()];
    w.changelog = "## v1.2.3\n".into();
    assert!(!Daily::app_unreleased(&mut w, "main0"), "no section");
    w.changelog = unreleased.into();
    assert!(Daily::app_unreleased(&mut w, "main0"));
}

#[test]
fn the_docs_sweep_waits_for_its_time() {
    let mut w = Made { swept: Some(60), ..world() };
    w.set("sessions.json", NEW_YEAR);
    assert!(!Daily::docs_look(&mut w), "a sweep a minute ago, the next time is New Year");
    w.set("sessions.json", EVERY_MINUTE);
    assert!(Daily::docs_look(&mut w), "a time of the line passed since it began");
    let mut off = Made { swept: None, ..world() };
    off.set("sessions.json", r#"{"docsweep": {"when": ""}}"#);
    assert!(!Daily::docs_look(&mut off), "an empty line is Off, even for a sweep that never ran");
    assert!(off.started.is_empty());
}

/// A world with a release to cut, the newest tag 2 h old, and the cut last tried 3 days ago
fn to_cut() -> Made {
    let mut w = Made { tag_at: NOW - 7200, unreleased: true, ..world() };
    w.set(".release-kind", "minor\n");
    w.set(".watchdog-cut", &format!("{}\n", NOW - 3 * DAY as i64));
    w
}

#[test]
fn a_paused_release_cut_waits_for_resume() {
    let mut w = paused("release", to_cut());
    Daily::cut_left(&mut w);
    assert!(w.started.is_empty() && w.said.is_empty());
    w.holds.paused.clear();
    Daily::cut_left(&mut w);
    assert_eq!(w.started.len(), 1, "after Resume the cut starts");
    assert!(w.started[0].starts_with(CUT), "{:?}", w.started);
}

#[test]
fn a_cut_that_would_wait_starts_nothing_and_says_nothing() {
    let mut w = Made { cut_waits: Some("  release waits for 1 bug queued at the last release".into()), ..to_cut() };
    Daily::cut_left(&mut w);
    assert!(w.started.is_empty() && w.said.is_empty());
    w.cut_waits = None;
    Daily::cut_left(&mut w);
    assert_eq!(w.started.len(), 1);
    assert!(w.started[0].starts_with(CUT), "{:?}", w.started);
}

#[test]
fn a_cut_tried_within_the_hour_is_not_started_again_and_no_line_holds_it() {
    let mut w = to_cut();
    w.set(".watchdog-cut", &format!("{}\n", NOW - 5)); // tried 5 s ago
    Daily::cut_left(&mut w);
    assert!(w.started.is_empty(), "within the 1 h floor");
    let mut off = to_cut();
    off.set("sessions.json", r#"{"release": {"when": ""}}"#);
    Daily::cut_left(&mut off);
    assert_eq!(off.started.len(), 1, "no cron line holds the cut");
}

#[test]
fn a_paused_finder_starts_nothing() {
    let mut w = paused("finder", world());
    w.set(".watchdog-finder", &format!("{}\n", NOW - 3 * DAY as i64));
    Daily::finder_due(&mut w);
    assert!(w.started.is_empty());
    w.holds.paused.clear();
    Daily::finder_due(&mut w);
    assert_eq!(w.started.len(), 1);
}

#[test]
fn a_paused_systems_check_waits_for_resume() {
    let mut w = paused("systems", world());
    w.set(".watchdog-systems", &format!("{}\n", NOW - 3 * DAY as i64));
    Daily::systems_due(&mut w);
    assert!(w.started.is_empty());
    w.holds.paused.clear();
    Daily::systems_due(&mut w);
    assert_eq!(w.started.len(), 1);
    assert!(w.started[0].starts_with(SYSTEMS) && w.started[0].ends_with("systems-day"), "{:?}", w.started);
}

#[test]
fn the_systems_check_runs_at_its_time() {
    let mut w = world(); // it started just now: the next 18:40 is after NOW
    w.set("sessions.json", NEW_YEAR);
    Daily::systems_due(&mut w);
    assert!(w.started.is_empty(), "not its time");
    let mut due = world();
    due.set(".watchdog-systems", &format!("{}\n", NOW - 3 * DAY as i64));
    Daily::systems_due(&mut due);
    assert_eq!(due.started.len(), 1, "three days passed: the default 18:40 came by");
    assert_eq!(due.file(".watchdog-systems"), format!("{NOW}\n"), "the start is kept");
    let mut off = world();
    off.set(".watchdog-systems", "0\n");
    off.set("sessions.json", r#"{"systems": {"when": ""}}"#);
    Daily::systems_due(&mut off);
    assert!(off.started.is_empty(), "Off");
}
