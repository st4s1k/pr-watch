mod dark;
mod handover;
mod look;
mod pressure;
mod sleep;
mod sonarnet;

use crate::common;
use common::Tools;
use prw_dev::reader::procs::{ps_by, ps_lines};
use prw_dev::reader::watchdog;
use prw_dev::reader::Kept;

#[test]
fn a_ps_that_exits_1_is_red_not_off() {
    let table = ps_by("/usr/bin/false");
    let why = table.as_ref().unwrap_err().to_string();
    assert!(why.starts_with("ps: exit 1"), "{why}");
    let t = Tools::new("watchdog-ps");
    let w = watchdog::read(
        &mut Kept::default(),
        &t.path().join("state"),
        &[],
        &table,
        0,
    );
    assert_eq!(w.running.as_ref().unwrap_err(), &why);
    let (_, tone, words) = prw_dev::watchdog_words(&w);
    assert_eq!(tone, prw_ui::theme::Tone::Red);
    assert!(
        words.starts_with("ps: exit 1") && !words.contains("Off"),
        "{words}"
    );
    assert!(ps_by("/no/such/ps")
        .unwrap_err()
        .to_string()
        .starts_with("ps: "));
}

#[test]
fn the_watchdog_runs_when_its_command_is_in_the_table() {
    let t = Tools::new("watchdog-runs");
    let state = t.path().join("state");
    let on = Ok(ps_lines("  10     1    01:00:05 /x/board-window/target/release/prw-dev run watch\n  11    10       00:30 sleep 5\n"));
    let off = Ok(ps_lines("  11    10       00:30 sleep 5\n"));
    let log = ["2026-10-30 06:40 watchdog: the bug runner stuck at Check".to_string()];
    let w = watchdog::read(&mut Kept::default(), &state, &log, &on, 0);
    assert_eq!(w.running, Ok(true));
    assert_eq!(w.last, "06:40 the bug runner stuck at Check");
    for held in ["tmux new-session -d -s pr-watch-watchdog /usr/sbin/taskpolicy -c utility caffeinate -i /x/board-window/target/release/prw-dev run watch", "claude -p look at prw-dev run watch", "/x/board-window/target/release/prw-dev run watchful"] {
        let only = Ok(ps_lines(&format!("  12     1    01:00:05 {held}\n")));
        assert_eq!(watchdog::read(&mut Kept::default(), &state, &[], &only, 0).running, Ok(false), "{held}");
    }
    assert_eq!((w.doctors, w.full.len()), (0, 0));
    assert_eq!(
        watchdog::read(&mut Kept::default(), &state, &[], &off, 0).running,
        Ok(false)
    );
}
