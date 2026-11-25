// The lanes the watchdog watches (the maintainer, 2026-10-08, on a rule limited to unsticking runners: "too narrow of a
// rule"): the five runners, the tests job, the errors loop and the health loop, then the build lanes' builders 2..n. Each
// has its tmux session and its own lines in queue.log. It was devboard/hooks/reader/watchlanes.ts.
use super::WatchWorld;
use crate::control::builder::LaneBuilder;
use crate::control::holds::ALL;
use crate::control::id_of;
use crate::control::runners::LoopSessions;
use crate::reader::doctors::{LANES as ROWS, RUNNERS};
use crate::reader::lanes::watched;

/// One watched lane. `key`: its marks' file (state/lane-<key>.json); `name`: as queue.log names it ("the bug runner"); `runner`:
/// it stops with a word of its own, else it is a loop; `pause`: the state name its own Pause goes by (a runner, the tests job)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lane {
    pub key: &'static str,
    pub name: &'static str,
    pub tmux: &'static str,
    pub runner: bool,
    pub pause: Option<&'static str>,
}

/// A step by hand, which a runner's stop waits for (a pattern for pgrep -f): the program running push, fix or park (the
/// watchdog's own cut is one). Its ship is none: every loop ships with it. A Claude session whose prompt names such a step is none (2026-10-09: a doctor's prompt held the watchdog back while it ran)
pub const HAND: &str = r"^[^ ]*/target/release/prw-dev run (push|fix|park)( |$)";

impl Lane {
    /// Every watched lane, in the order a look takes them
    pub fn all() -> Vec<Lane> {
        let row = |(i, r): (
            usize,
            &(
                &'static str,
                &'static str,
                &'static str,
                &'static str,
                &'static str,
                &'static str,
            ),
        )| Lane {
            key: r.2,
            name: r.3,
            tmux: r.4,
            runner: i < RUNNERS,
            pause: (i <= RUNNERS).then_some(r.1), // the runners, and the tests job after them
        };
        ROWS.iter().enumerate().map(row).collect()
    }

    /// The build lanes' builders 2 up (see `LaneBuilder::present`)
    pub fn builders(sessions: &str, panes: &[(String, String)]) -> Vec<Lane> {
        LaneBuilder::present(sessions, panes)
            .into_iter()
            .map(|b| Lane {
                key: b.key(),
                name: LaneBuilder::kept(LaneBuilder::name(b.row.3, b.n)),
                tmux: LaneBuilder::kept(LaneBuilder::tmux(b.row.4, b.n)),
                runner: true,
                pause: Some(b.row.1),
            })
            .collect()
    }

    /// The lane by its key
    pub fn of(key: &str) -> Option<Lane> {
        Lane::all().into_iter().find(|l| l.key == key)
    }

    /// A lane the watchdog leaves to you: a runner paused by either Pause (`top`: the header's), the tests job by its own only
    /// (under the top one its suite still runs to its end)
    pub fn left_to_you(&self, top: bool, own: bool) -> bool {
        self.pause.is_some() && ((self.runner && top) || own)
    }

    /// Each lane's own lines (its tag taken off), by its key; the health loop writes none
    pub fn lines_by_key(log: &[String]) -> Vec<(&'static str, Vec<String>)> {
        watched(log)
            .into_iter()
            .map(|(key, lines)| (if key == "queue" { "runner" } else { key }, lines))
            .collect()
    }

    /// That lane's lines among `own` (`lines_by_key`'s)
    pub fn lines_of<'a>(own: &'a [(&'static str, Vec<String>)], key: &str) -> &'a [String] {
        own.iter()
            .find(|(k, _)| *k == key)
            .map_or(&[], |(_, lines)| lines.as_slice())
    }

    /// Where to look on in `lines`: just after the saved line, found by its words, so a change to how the lanes are split moves
    /// nothing. Nothing saved is 0; a line no longer there is the end; a count saved by an older watchdog is a count
    pub(crate) fn seen(&self, w: &mut dyn WatchWorld, lines: &[String]) -> usize {
        let mark = w.lane_mark(self.key, "seen");
        let saved = mark.strip_suffix('\n').unwrap_or(&mark);
        if saved.bytes().all(|b| b.is_ascii_digit()) {
            return saved.parse().unwrap_or(0);
        }
        lines
            .iter()
            .rposition(|line| line == saved)
            .map_or(lines.len(), |at| at + 1)
    }

    /// Handled up to `upto` lines: the last of them is saved (its time and words)
    pub(crate) fn mark(&self, w: &mut dyn WatchWorld, lines: &[String], upto: usize) {
        let last = upto
            .checked_sub(1)
            .and_then(|at| lines.get(at))
            .map_or("0", String::as_str);
        w.set_lane_mark(self.key, "seen", last);
    }

    /// A runner paused by you: the header's Pause or its own; the tests job by its own
    pub(crate) fn paused_by_you(&self, w: &mut dyn WatchWorld) -> bool {
        let paused = w.holds().paused;
        self.left_to_you(
            paused.contains_key(ALL),
            self.pause
                .is_some_and(|lane| paused.contains_key(&id_of(lane))),
        )
    }

    /// The lane started again: a runner (a build first, when one was being shipped), else its loop
    pub(crate) fn start(&self, w: &mut dyn WatchWorld, first: &str) {
        if self.runner {
            w.start_runner(self.tmux, first);
        } else {
            w.start_loop(self.tmux);
        }
    }

    /// The lane ended and started again; a runner the maintainer asked to stop after its item still stops after it
    pub(crate) fn restart(&self, w: &mut dyn WatchWorld, first: &str) {
        let id = LoopSessions::key_of(self.tmux);
        let kept = w.holds().stopped.get(id).cloned().filter(|_| self.runner);
        w.kill(self.tmux);
        self.start(w, first);
        if let Some(stop) = kept {
            w.keep_stop(id, &stop);
        }
    }

    /// LANE= of that runner ("" for the feature runner), then BUILDER= for builder 2 up
    pub(crate) fn env(&self) -> String {
        let Some(LaneBuilder { row, n }) = LaneBuilder::of_tmux(self.tmux) else {
            return String::new();
        };
        let state = if row.0 == "app" { "" } else { row.1 };
        if n >= 2 {
            format!("{state} BUILDER={n}")
        } else {
            state.to_string()
        }
    }
}
