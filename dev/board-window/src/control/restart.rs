// The runners' restart on new files (the tools runner asks for it after it merged runner files): each
// runner that runs stops after its item and starts again as soon as its session ended; the board says "restarts after this item",
// never "stopping" or "stopped". One that does not run stays as it is, and one you stopped after its item stays stopped.
use super::builder::LaneBuilder;
use super::holds::{Holds, Kind, OFF_WHY, WATCHDOG_KEY};
use super::runners::{LoopSessions, ERRORS, HEALTH, MARK, RESTART, TESTS, WATCHDOG};
use super::start::STOPPED;
use super::{lines, World};
use crate::cmds::told::Told;
use crate::program::Program;
use serde_json::json;

/// The stop a restart puts on a runner (held() says: by a rule)
pub(crate) const RESTART_WHY: &str = "a restart on new code";
/// Seconds between two looks at the runners that end
const LOOK: u64 = 3;

/// The restarts in one world
pub(crate) struct Restarts<'a> {
    pub(crate) w: &'a World<'a>,
}

impl Restarts<'_> {
    /// Whether a loop is turned off: its wait says so, or its old `.off-` file is still there
    fn turned_off(&self, key: &str) -> bool {
        let w = self.w;
        Holds::read(&w.dir())
            .waiting
            .get(key)
            .is_some_and(|why| why == OFF_WHY)
            || Kind::Waiting
                .old_names(key, true)
                .iter()
                .any(|n| w.there(n))
    }

    /// The pattern of a doctor session's live in ps: the watchdog's doctor works now
    pub(crate) fn doctor_pattern(tools: &std::path::Path) -> String {
        format!(
            "{} run live [^ ]*-doctor.txt doctor",
            Program::of(tools).display()
        )
    }

    /// The watchdog on the new files at once, unless its doctor works now (it starts again by itself once it sees its code changed)
    /// or you turned it off (unwatch)
    fn watchdog_again(&self) {
        let w = self.w;
        if self.turned_off(WATCHDOG_KEY) {
            return;
        }
        if !(w.running)(&Self::doctor_pattern(w.tools)) {
            w.tmux.kill(WATCHDOG);
        }
        LoopSessions { w }.start_watchdog();
    }

    /// The tests job on the new files too, if it is gone (2026-10-15: v1.172.9 and v1.172.10 had no full test run, the job had ended
    /// at 03:08 and no restart named it); one you turned off (stop-tests) stays off
    fn tests_again(&self) {
        if !self.turned_off("suite") {
            LoopSessions { w: self.w }.start_named(TESTS);
        }
    }

    /// A loop that runs ends and starts on the new files; one that is gone stays gone. The errors loop (2026-11-03: it ran code from
    /// 26 Oct): a triage session that runs ends with it, its batch comes again. The health loop (2026-11-03: its log cleanup never ran)
    fn loop_again(&self, name: &str) {
        let w = self.w;
        if w.tmux.has(name) {
            w.tmux.kill(name);
            LoopSessions { w }.start_named(name);
        }
    }

    /// Each of `names` gets its mark and a stop by a rule, and the wait that starts them again runs (see restart below)
    pub(crate) fn ask_restart(&self, names: &[&str]) {
        let w = self.w;
        for name in names {
            w.touch(&format!("{MARK}{name}"));
            if LaneBuilder::of_tmux(name).is_some() {
                Holds::set(
                    &w.dir(),
                    Kind::Stopped,
                    LoopSessions::key_of(name),
                    &json!({"at": w.stamp(), "why": RESTART_WHY}),
                );
            }
        }
        if names.is_empty() {
            return;
        }
        w.touch(".restarting");
        if w.tmux.has(RESTART) {
            w.tmux.kill(RESTART);
        }
        w.tmux.start(
            RESTART,
            &LoopSessions::retried(&format!(
                "LANE= {} restart-wait",
                Program::run_line(&w.tools)
            )),
        ); // the new build may be half written
    }

    /// The tmux sessions of these runners
    fn names<'a>(rs: &'a [(String, &str)]) -> Vec<&'a str> {
        rs.iter().map(|r| r.0.as_str()).collect()
    }

    /// restart: the watchdog at once (it never waits for a lane: one may be stuck); each runner that runs gets its mark and its stop;
    /// the wait for them runs in its own tmux session, pr-watch-restart (the caller never waits), started again when an earlier
    /// restart's wait still runs: that one runs the earlier files (2026-10-22: the wait of 11:49 knew no tests runner, so the restart
    /// of 12:33 lost it at 12:56); the new one reads every mark. One you stopped after its item (its stop there, no mark of an earlier
    /// restart) gets no mark: it ends and stays stopped (2026-10-09: two runners stopped for the night started again at every tools
    /// ship; the maintainer: "they should've been, I wanted only build to work"). Nothing while stopped by the dev board's Stop
    pub(crate) fn restart(&self) -> Told {
        let w = self.w;
        if w.there(STOPPED) {
            return lines(
                &["stopped by you: start starts everything on the new files".to_string()],
            );
        }
        if w.tmux.has(WATCHDOG) {
            self.watchdog_again();
        }
        self.tests_again();
        self.loop_again(ERRORS);
        self.loop_again(HEALTH);
        let found = LoopSessions { w }.running();
        if found.is_empty() {
            return lines(&["no runner runs: prw-dev run start starts them".to_string()]);
        }
        let stopped = |id: &str| {
            Holds::read(&w.dir()).held(w.there(STOPPED), id).held == "stopped"
                || Kind::Stopped.old_names(id, true).iter().any(|n| w.there(n))
        }; // an old STOP file still counts
        let stays = |r: &(String, &str)| stopped(r.1) && !w.there(&format!("{MARK}{}", r.0));
        let (stay, again): (Vec<_>, Vec<_>) = found.into_iter().partition(stays);
        self.ask_restart(&Self::names(&again));
        let mut said = vec![];
        if !again.is_empty() {
            said.push(format!(
                "restarts after its item: {}",
                Self::names(&again).join(" ")
            ));
        }
        if !stay.is_empty() {
            said.push(format!("stays stopped: {}", Self::names(&stay).join(" ")));
        }
        lines(&[said.join(" · ")])
    }

    /// restart-wait: each marked runner starts again once its session ended; then the watchdog on the new files, unless its doctor works
    /// now
    pub(crate) fn restart_wait(&self) -> Told {
        let w = self.w;
        loop {
            let mut left = false;
            for mark in w.named(MARK) {
                if !w.there(&mark) {
                    continue; // taken away meanwhile by a stop: it stays stopped
                }
                let name = &mark[MARK.len()..];
                if w.tmux.has(name) {
                    left = true;
                    continue;
                }
                let over = LaneBuilder::of_tmux(name).is_some_and(|b| {
                    b.n > LaneBuilder::builders_of(&w.read("sessions.json"), b.row.0)
                }); // fewer builders now: it stays off
                if !over && LaneBuilder::of_tmux(name).is_some() {
                    LoopSessions { w }.start_runner(name, "");
                }
                w.remove(&mark);
            }
            if !left {
                break;
            }
            (w.sleep)(LOOK);
        }
        self.watchdog_again();
        self.tests_again();
        w.remove(".restarting");
        lines(&[])
    }
}
