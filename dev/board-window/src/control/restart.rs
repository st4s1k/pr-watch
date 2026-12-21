use super::holds::{Holds, Kind, OFF_WHY, WATCHDOG_KEY};
use super::runners::{LoopSessions, ERRORS, HEALTH, MARK, RESTART, TESTS, WATCHDOG};
use super::start::STOPPED;
use super::worker::LaneWorker;
use super::{lines, World};
use crate::cmds::told::Told;
use crate::loops::passworld::NEW_CODE;
use crate::program::Program;
use serde_json::json;

pub(crate) const RESTART_WHY: &str = "a restart on new code";
const LOOK: u64 = 3;

pub(crate) struct Restarts<'a> {
    pub(crate) w: &'a World<'a>,
}

impl Restarts<'_> {
    fn turned_off(&self, key: &str) -> bool {
        let w = self.w;
        Holds::read(&w.dir())
            .waiting
            .get(key)
            .is_some_and(|why| why == OFF_WHY)
    }

    pub(crate) fn doctor_pattern(tools: &std::path::Path) -> String {
        format!(
            "{} run live [^ ]*-doctor.txt doctor",
            Program::of(tools).display()
        )
    }

    fn watchdog_again(&self) {
        let w = self.w;
        if self.turned_off(WATCHDOG_KEY) {
            return;
        }
        if !(w.running)(&Self::doctor_pattern(w.tools)) {
            w.say(&format!("watchdog: {NEW_CODE}"));
            w.tmux.kill(WATCHDOG);
            w.ends.kill_legacy_tmux(WATCHDOG);
        }
        LoopSessions { w }.start_watchdog();
    }

    fn tests_again(&self) {
        if !self.turned_off("suite") {
            LoopSessions { w: self.w }.start_named(TESTS);
        }
    }

    fn loop_again(&self, name: &str, legacy: &[String]) {
        let w = self.w;
        let in_legacy = legacy.iter().any(|s| s == name);
        if w.tmux.has(name) || in_legacy {
            w.tmux.kill(name);
            if in_legacy {
                w.ends.kill_legacy_tmux(name);
            }
            LoopSessions { w }.start_named(name);
        }
    }

    pub(crate) fn ask_restart(&self, names: &[&str]) {
        let w = self.w;
        for name in names {
            w.touch(&format!("{MARK}{name}"));
            if LaneWorker::of_tmux(name).is_some() {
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
                Program::run_line(w.tools)
            )),
        );
    }

    fn names<'a>(rs: &'a [(String, &str)]) -> Vec<&'a str> {
        rs.iter().map(|r| r.0.as_str()).collect()
    }

    pub(crate) fn restart(&self) -> Told {
        let w = self.w;
        if w.there(STOPPED) {
            return lines(
                &["stopped by you: start starts everything on the new files".to_string()],
            );
        }
        let mut found = match (LoopSessions { w }).listed() {
            Ok(found) => found,
            Err(why) => {
                return lines(&[format!(
                    "could not list the sessions ({why}): nothing restarted, run it again"
                )])
            }
        };
        let legacy = w.ends.legacy_tmux_sessions();
        if w.tmux.has(WATCHDOG) || legacy.iter().any(|s| s == WATCHDOG) {
            self.watchdog_again();
        }
        self.tests_again();
        self.loop_again(ERRORS, &legacy);
        self.loop_again(HEALTH, &legacy);
        for name in &legacy {
            if let Some(worker) = LaneWorker::of_tmux(name) {
                if !found.iter().any(|(existing, _)| existing == name) {
                    found.push((name.clone(), worker.row.0));
                }
            }
        }
        if found.is_empty() {
            return lines(&["no runner runs: prw-dev run start starts them".to_string()]);
        }
        let stopped = |id: &str| Holds::read(&w.dir()).held(w.there(STOPPED), id).held == "stopped";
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

    fn start_ended(&self, name: &str) {
        let w = self.w;
        if let Some(b) = LaneWorker::of_tmux(name) {
            if b.n <= LaneWorker::workers_of(&w.read("sessions.json"), b.row.0) {
                LoopSessions { w }.start_runner(name, "");
            }
        } else if [ERRORS, HEALTH].contains(&name)
            && !w.there(STOPPED)
            && !self.turned_off(LoopSessions::key_of(name))
        {
            LoopSessions { w }.start_named(name);
        }
    }

    fn clear_restart_holds(&self) {
        let w = self.w;
        for (key, stop) in Holds::read(&w.dir()).stopped {
            if !stop.by_you && stop.why == RESTART_WHY {
                Holds::set_text(&w.dir(), Kind::Stopped, &key, "");
            }
        }
    }

    pub(crate) fn restart_wait(&self) -> Told {
        let w = self.w;
        loop {
            let legacy = w.ends.legacy_tmux_sessions();
            let mut left = false;
            for mark in w.named(MARK) {
                if !w.there(&mark) {
                    continue;
                }
                let name = &mark[MARK.len()..];
                if w.tmux.has(name) || legacy.iter().any(|s| s == name) {
                    left = true;
                    continue;
                }
                self.start_ended(name);
                w.remove(&mark);
            }
            if !left {
                break;
            }
            (w.sleep)(LOOK);
        }
        self.clear_restart_holds();
        self.watchdog_again();
        self.tests_again();
        w.drain_legacy_tmux();
        w.remove(".restarting");
        lines(&[])
    }
}
