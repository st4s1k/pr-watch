use super::WatchWorld;
use crate::control::builder::LaneBuilder;
use crate::control::holds::ALL;
use crate::control::id_of;
use crate::control::runners::LoopSessions;
use crate::reader::doctors::{LANES as ROWS, RUNNERS};
use crate::reader::lanes::watched;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lane {
    pub key: &'static str,
    pub name: &'static str,
    pub tmux: &'static str,
    pub runner: bool,
    pub pause: Option<&'static str>,
}

pub const HAND: &str = r"^[^ ]*/target/release/prw-dev run (push|fix|park)( |$)";

impl Lane {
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
            pause: (i <= RUNNERS).then_some(r.1),
        };
        ROWS.iter().enumerate().map(row).collect()
    }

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

    pub fn of(key: &str) -> Option<Lane> {
        Lane::all().into_iter().find(|l| l.key == key)
    }

    pub fn left_to_you(&self, top: bool, own: bool) -> bool {
        self.pause.is_some() && ((self.runner && top) || own)
    }

    pub fn lines_by_key(log: &[String]) -> Vec<(&'static str, Vec<String>)> {
        watched(log)
            .into_iter()
            .map(|(key, lines)| (if key == "queue" { "runner" } else { key }, lines))
            .collect()
    }

    pub fn lines_of<'a>(own: &'a [(&'static str, Vec<String>)], key: &str) -> &'a [String] {
        own.iter()
            .find(|(k, _)| *k == key)
            .map_or(&[], |(_, lines)| lines.as_slice())
    }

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

    pub(crate) fn mark(&self, w: &mut dyn WatchWorld, lines: &[String], upto: usize) {
        let last = upto
            .checked_sub(1)
            .and_then(|at| lines.get(at))
            .map_or("0", String::as_str);
        w.set_lane_mark(self.key, "seen", last);
    }

    pub(crate) fn paused_by_you(&self, w: &mut dyn WatchWorld) -> bool {
        let paused = w.holds().paused;
        self.left_to_you(
            paused.contains_key(ALL),
            self.pause
                .is_some_and(|lane| paused.contains_key(&id_of(lane))),
        )
    }

    pub(crate) fn start(&self, w: &mut dyn WatchWorld, first: &str) {
        if self.runner {
            w.start_runner(self.tmux, first);
        } else {
            w.start_loop(self.tmux);
        }
    }

    pub(crate) fn restart(&self, w: &mut dyn WatchWorld, first: &str) {
        let id = LoopSessions::key_of(self.tmux);
        let kept = w.holds().stopped.get(id).cloned().filter(|_| self.runner);
        w.kill(self.tmux);
        self.start(w, first);
        if let Some(stop) = kept {
            w.keep_stop(id, &stop);
        }
    }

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
