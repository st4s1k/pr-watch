use super::sessions::Sessions;
use super::state::WatchState;
use crate::control::holds::{Holds, ALL};
use crate::control::id_of;
use crate::control::runners::LoopSessions;
use crate::control::sessionhost::EnvVar;
use crate::control::worker::LaneWorker;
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

    pub fn workers(sessions: &str, panes: &[(String, String)]) -> Vec<Lane> {
        LaneWorker::present(sessions, panes)
            .into_iter()
            .map(|b| Lane {
                key: b.key(),
                name: LaneWorker::kept(LaneWorker::name(b.row.3, b.n)),
                tmux: LaneWorker::kept(LaneWorker::tmux(b.row.4, b.n)),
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

    pub(crate) fn seen(&self, state: &dyn WatchState, lines: &[String]) -> usize {
        let mark = state.lane_mark(self.key, "seen");
        let saved = mark.strip_suffix('\n').unwrap_or(&mark);
        if saved.bytes().all(|b| b.is_ascii_digit()) {
            return saved.parse().unwrap_or(0);
        }
        lines
            .iter()
            .rposition(|line| line == saved)
            .map_or(lines.len(), |at| at + 1)
    }

    pub(crate) fn mark(&self, state: &dyn WatchState, lines: &[String], upto: usize) {
        let last = upto
            .checked_sub(1)
            .and_then(|at| lines.get(at))
            .map_or("0", String::as_str);
        state.set_lane_mark(self.key, "seen", last);
    }

    pub(crate) fn stop_seen(&self, state: &dyn WatchState) -> Option<i64> {
        state.lane_mark(self.key, "stop-seen").trim().parse().ok()
    }

    pub(crate) fn mark_stop(&self, state: &dyn WatchState, at: Option<i64>) {
        state.set_lane_mark(
            self.key,
            "stop-seen",
            &at.map_or_else(String::new, |t| t.to_string()),
        );
    }

    pub(crate) fn paused_by_you(&self, holds: &Holds) -> bool {
        self.left_to_you(
            holds.paused.contains_key(ALL),
            self.pause
                .is_some_and(|lane| holds.paused.contains_key(&id_of(lane))),
        )
    }

    pub(crate) fn start(
        &self,
        state: &dyn WatchState,
        sessions: &dyn Sessions,
        first: &str,
        holds: &Holds,
    ) {
        if !self.runner {
            sessions.start_loop(self.tmux);
            return;
        }
        let id = LoopSessions::key_of(self.tmux);
        let kept = holds.stopped.get(id).cloned();
        sessions.start_runner(self.tmux, first);
        if let Some(stop) = kept {
            state.keep_stop(id, &stop);
        }
    }

    pub(crate) fn restart(&self, state: &dyn WatchState, sessions: &dyn Sessions, first: &str) {
        sessions.kill(self.tmux);
        let holds = state.holds().unwrap_or_default();
        self.start(state, sessions, first, &holds);
    }

    pub(crate) fn env_vars(&self) -> Vec<EnvVar> {
        let Some(LaneWorker { row, n }) = LaneWorker::of_tmux(self.tmux) else {
            return vec![EnvVar::new("LANE", "")];
        };
        let state = if row.0 == "app" { "" } else { row.1 };
        let mut env = vec![EnvVar::new("LANE", state)];
        if n >= 2 {
            env.push(EnvVar::new("WORKER", n.to_string()));
        }
        env
    }
}
