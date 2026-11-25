// Pause and Resume, and "pause here" (twins of runner/ts/control.ts's pause, pauseTests, resume, endForRestart, pauseOthers and
// pauseAt, and of runner/ts/heldflight.ts: what a pause costs the tools build in flight).
use super::holds::{Holds, Kind, ALL};
use super::runners::{LoopSessions, MARK, TESTS};
use super::{id_of, lane_named, lines, refused, tag_of, World};
use crate::cmds::devhome::DevHome;
use crate::cmds::files::{pretty, put_beside, update_record};
use crate::cmds::lanemark::LaneMark;
use crate::cmds::told::Told;
use crate::reader::holds::{iso, JOB_PAUSES};
use crate::reader::settings::{JOBS, TIMERS};
use serde_json::{json, Map, Value};
use std::path::PathBuf;

/// The runners that pause on their own, by state name, and the tests job
const RUNNER_PAUSES: [&str; 5] = ["queue", "bugs", "testfix", "tools", "refactor"];
const PAUSE_LANES: [&str; 6] = ["queue", "bugs", "testfix", "tools", "refactor", "tests"];
/// A runner waiting at its "pause here" line says so with these words (`Nap::pause_here` in loops/nap.rs)
pub(crate) const REACHED: &str = "reached your Pause here";
/// The top Pause and the tools runner's own: what holds the tools build
const TOOLS_HOLDS: [&str; 2] = [ALL, "tools"];

/// The Pauses of one world
pub(crate) struct Pauses<'a> {
    pub(crate) w: &'a World<'a>,
}

impl Pauses<'_> {
    /// A job's name on the board by its hold id ("Errors triage" for `errors`); none for a runner
    fn job_named(id: &str) -> Option<&'static str> {
        let (_, key) = JOB_PAUSES.iter().find(|(hold, _)| *hold == id)?;
        let jobs = JOBS.iter().map(|(k, name, _)| (*k, *name));
        jobs.chain(TIMERS)
            .find(|(k, _)| k == key)
            .map(|(_, name)| name)
    }

    /// The hold ids of the jobs
    fn job_ids() -> impl Iterator<Item = &'static str> {
        JOB_PAUSES.iter().map(|(id, _)| *id)
    }

    /// "the bug runner", "Groom": the name queue.log gives the job of that hold id, else the runner or job of that state name
    fn runner_of(lane: &str) -> &'static str {
        Self::job_named(lane).unwrap_or_else(|| lane_named(lane).map_or("", |l| l.1))
    }

    /// No lane, or one that pauses (the lanes table's runners, the tests job and the jobs): none; else the refusal, exit 2
    fn unknown(lane: &str) -> Option<Told> {
        if lane.is_empty() || PAUSE_LANES.contains(&lane) || Self::job_named(lane).is_some() {
            return None;
        }
        let jobs = Self::job_ids().collect::<Vec<_>>().join(", ");
        Some(refused(format!(
            "nothing called {lane} pauses: {} or {}, or a job: {jobs}",
            PAUSE_LANES[..5].join(", "),
            PAUSE_LANES[5]
        )))
    }

    /// The pids the runners' sessions wrote (sessions/*.pid); with `lane`, only that runner's: the sessions its own Pause holds,
    /// named on the third line of the session's .how
    fn pids(&self, lane: &str) -> Vec<i32> {
        let dir = DevHome::of(&self.w.tools).join("sessions");
        let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
            .map(|d| d.flatten().map(|e| e.path()).collect())
            .unwrap_or_default();
        files.retain(|f| f.extension().is_some_and(|e| e == "pid"));
        files.sort();
        let own = |pid_file: &PathBuf| {
            let how = std::fs::read_to_string(pid_file.with_extension("how")).unwrap_or_default();
            how.lines().nth(2).unwrap_or("").trim() == lane
        };
        files
            .iter()
            .filter(|f| lane.is_empty() || own(f))
            .filter_map(|f| std::fs::read_to_string(f).ok()?.trim().parse().ok())
            .collect()
    }

    /// pause [lane]: the Claude sessions stop now, kept; suites and pushes go on. With a lane that runner's only, the others go on
    /// (the maintainer, 2026-10-09: "pause not stop, is it possible to pause and resume their work, so that they don't start over
    /// again?"). tests: the Tests card's Pause. A job (groom, docsweep, doctor, errors): only its hold is written, so its next start
    /// waits and a session that runs finishes ("I want to be able to pause any job I want", the maintainer, 2026-11-07). Exit 2 for
    /// a lane that is none
    pub(crate) fn pause(&self, lane: &str) -> Told {
        let w = self.w;
        if let Some(no) = Self::unknown(lane) {
            return no;
        }
        Holds::set_text(
            &w.dir(),
            Kind::Paused,
            &if lane.is_empty() {
                ALL.into()
            } else {
                id_of(lane)
            },
            &w.stamp(),
        );
        if lane == "tests" {
            return self.pause_tests();
        }
        if let Some(name) = Self::job_named(lane) {
            w.say(&format!(
                "paused {}, {name} starts no new session until Resume, one that runs finishes",
                w.who()
            ));
            return lines(&[format!("{name} paused")]);
        }
        for pid in self.pids(lane) {
            (w.end)(pid);
        }
        if lane.is_empty() {
            w.say(&format!(
                "paused {}: the Claude sessions stop now and go on at Resume",
                w.who()
            ));
            lines(&["paused".into()])
        } else {
            w.say(&format!(
                "{}paused {}: {}'s Claude session stops now and goes on at Resume",
                tag_of(lane),
                w.who(),
                Self::runner_of(lane)
            ));
            lines(&[format!("{} paused", Self::runner_of(lane))])
        }
    }

    /// The tests job's own Pause: the suite running now ends (its tmux session ended and started again: the job then starts none
    /// until Resume); a job that runs no suite naps on, held at its next look; one that does not run stays so
    fn pause_tests(&self) -> Told {
        let w = self.w;
        w.say(&format!(
            "tests: paused {}: the suite running now ends; at Resume the newest release is tested",
            w.who()
        ));
        let running = serde_json::from_str::<Value>(&w.read("tests-job.json"))
            .ok()
            .and_then(|j| j.get("state")?.as_str().map(|s| s == "running"))
            .unwrap_or(false);
        if running && w.tmux.has(TESTS) {
            w.tmux.kill(TESTS);
            LoopSessions { w }.start_loop(
                TESTS,
                &LoopSessions::tests_command(&w.tools.display().to_string()),
            );
        }
        lines(&["the tests job paused".into()])
    }

    /// When the tools build was held: the earlier of the two Pauses, else none. Read before Resume takes one away
    fn held_start(&self) -> Option<jiff::Timestamp> {
        let paused = Holds::read(&self.w.dir()).paused;
        TOOLS_HOLDS
            .iter()
            .filter_map(|n| iso(paused.get(*n)?))
            .min()
    }

    /// Called after Resume took its Pause away: when no Pause holds the tools any more, the time since `start` is added to
    /// state/tools-flight.json (held.<stage>), so the board's clock for that stage goes on from where it stopped (the maintainer,
    /// 2026-10-17: "build is paused why does it show 1178 min building?")
    fn add_held(&self, start: Option<jiff::Timestamp>) {
        let w = self.w;
        let paused = Holds::read(&w.dir()).paused;
        let Some(start) = start.filter(|_| TOOLS_HOLDS.iter().all(|n| !paused.contains_key(*n)))
        else {
            return;
        };
        let path = w.state("tools-flight.json");
        let Ok(Value::Object(mut record)) = serde_json::from_str(&w.read("tools-flight.json"))
        else {
            return;
        }; // no flight record: nothing to count
        let Some(stage) = record
            .get("stage")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(String::from)
        else {
            return;
        };
        let mut held: Map<String, Value> = record
            .get("held")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let before = held.get(&stage).and_then(Value::as_f64).unwrap_or(0.0);
        let seconds = ((w.now.timestamp().as_millisecond() - start.as_millisecond()) as f64
            / 1000.0)
            .round()
            .max(0.0);
        let total = before + seconds;
        held.insert(
            stage,
            if total.fract() == 0.0 {
                json!(total as i64)
            } else {
                json!(total)
            },
        ); // whole seconds as node writes them
        record.insert("held".into(), Value::Object(held));
        let _ = put_beside(&path, &(pretty(&Value::Object(record)) + "\n"));
    }

    /// resume [lane], of that runner or of the header's Pause; a runner paused on its own stays so until its own Resume. The tests
    /// job's: it looks again within its nap of 2 min. A runner's Resume under the top Pause (the maintainer, 2026-10-27: "it's not
    /// a global pause anymore"): the top Pause ends and every other runner and job is paused on its own. A job's Resume follows
    /// the same rule
    pub(crate) fn resume(&self, lane: &str) -> Told {
        let w = self.w;
        if let Some(no) = Self::unknown(lane) {
            return no;
        }
        let state = w.dir();
        let since = self.held_start(); // the tools build's clock stops at a pause: its time is kept
        let under_top =
            !lane.is_empty() && lane != "tests" && Holds::read(&state).paused.contains_key(ALL);
        if under_top {
            self.pause_others(lane);
        }
        let key = if lane.is_empty() {
            ALL.to_string()
        } else {
            id_of(lane)
        };
        Holds::set_text(&state, Kind::Paused, &key, "");
        if under_top {
            Holds::set_text(&state, Kind::Paused, ALL, "");
        }
        if !lane.is_empty()
            && Holds::read(&state)
                .waiting
                .get(&id_of(lane))
                .is_some_and(|why| why.starts_with(REACHED))
        {
            self.clear_here(lane); // a runner at its Pause here goes on: the line is taken away
            Holds::set_wait(&state, &id_of(lane), "");
        }
        if lane.is_empty() || lane == "tools" {
            self.add_held(since);
        }
        if lane != "tests" {
            self.end_for_restart(lane);
        }
        if lane == "tests" {
            w.say(&format!("tests: resumed {}", w.who()));
            return lines(&[
                "the tests job resumed: it tests the newest release within 2 min".into(),
            ]);
        }
        let who = if lane.is_empty() {
            "every runner"
        } else {
            Self::runner_of(lane)
        };
        w.say(&format!("{}resumed {who}, {}", tag_of(lane), w.who()));
        let paused = Holds::read(&state).paused;
        let holders = PAUSE_LANES.iter().copied().chain(Self::job_ids());
        let still: Vec<&str> = if under_top {
            vec![]
        } else {
            holders
                .filter(|l| *l != lane && paused.contains_key(&id_of(l)))
                .map(Self::runner_of)
                .collect()
        };
        let top = if under_top {
            "; the top line's Pause is over, the other runners and jobs are paused on their own"
        } else {
            ""
        };
        let still = if still.is_empty() {
            String::new()
        } else {
            format!("; still paused on its own: {}", still.join(", "))
        };
        if Self::job_named(lane).is_some() {
            return lines(&[format!("{who} resumed, its next start goes on{top}{still}")]);
        }
        let goes = if lane.is_empty() {
            "resumed (each runner goes".to_string()
        } else {
            format!("{} resumed (it goes", Self::runner_of(lane))
        };
        lines(&[format!(
            "{goes} on once the health check is green{top}{still})"
        )])
    }

    /// A runner resumed whose restart waits (its mark) ends its old loop, so the restart wait starts it on the new code at once: a
    /// paused loop never ends by itself (2026-10-30: a resumed bug runner built on code from 02:30). One still paused stays
    fn end_for_restart(&self, lane: &str) {
        let w = self.w;
        let paused = Holds::read(&w.dir()).paused;
        for (name, id) in (LoopSessions { w }).running() {
            if !lane.is_empty() && id != id_of(lane) {
                continue;
            }
            if w.there(&format!("{MARK}{name}")) && !paused.contains_key(id) {
                w.tmux.kill(&name);
            }
        }
    }

    /// Every runner and job but `lane` paused on its own; the ones already so keep their time. The tests job stays out: the top
    /// Pause never held it
    fn pause_others(&self, lane: &str) {
        let w = self.w;
        let paused = Holds::read(&w.dir()).paused;
        for l in RUNNER_PAUSES
            .iter()
            .copied()
            .chain(Self::job_ids())
            .filter(|l| *l != lane && !paused.contains_key(&id_of(l)))
        {
            Holds::set_text(&w.dir(), Kind::Paused, &id_of(l), &w.stamp());
        }
    }

    /// `lane`'s "pause here" line taken away (its mark, and the file of before)
    fn clear_here(&self, lane: &str) {
        self.mark_here(lane, "");
        self.w.remove(&format!("PAUSE-AT-{lane}"));
    }

    /// The lane's "pause here" mark in its own marks file (state/lane-<lane>.json), the title itself; "" clears it
    fn mark_here(&self, lane: &str, title: &str) {
        let w = self.w;
        let _ = update_record(&w.state(&LaneMark::file_name(&w.dir(), lane)), |marks| {
            marks.insert("pause-here".into(), Value::String(title.into()));
        });
    }

    /// pause-at <lane> [title] (the devboard's ‖ on a queue's row): the lane's runner waits before the item `title`; no title takes
    /// the mark away (its line's ×). The mark is the lane's own, in its marks file. Exit 2 for a lane that is none
    pub(crate) fn at(&self, lane: &str, title: &str) -> Told {
        if !RUNNER_PAUSES.contains(&lane) {
            return refused(format!(
                "no runner {lane}: queue, bugs, testfix, tools or refactor"
            ));
        }
        let title = title.trim();
        if title.is_empty() {
            self.clear_here(lane);
        } else {
            self.mark_here(lane, title);
        }
        let who = Self::runner_of(lane);
        let did = if title.is_empty() {
            format!("pause here taken away for {who}")
        } else {
            format!("pause here set: {who} waits before \"{title}\"")
        };
        self.w
            .say(&format!("{}{did}, {}", tag_of(lane), self.w.who()));
        lines(&[if title.is_empty() {
            format!("{who}: no pause here")
        } else {
            format!("{who} waits before \"{title}\"")
        }])
    }
}
