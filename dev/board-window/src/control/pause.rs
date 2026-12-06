use super::holds::{Holds, Kind, ALL};
use super::runners::{LoopSessions, MARK, TESTS};
use super::worker::{tools_flight, LaneWorker};
use super::{id_of, lane_named, lines, refused, tag_of, World};
use crate::cmds::devhome::DevHome;
use crate::cmds::files::{pretty, put_beside, update_record};
use crate::cmds::lanemark::LaneMark;
use crate::cmds::told::Told;
use crate::queue::priority::Priorities;
use crate::queue::Queue;
use crate::reader::holds::{iso, JOB_PAUSES};
use crate::reader::settings::{JOBS, TIMERS};
use crate::whole::Whole;
use num_traits::ToPrimitive;
use serde_json::{json, Map, Value};
use std::path::PathBuf;

pub(crate) const RUNNER_PAUSES: [&str; 5] = ["queue", "bugs", "testfix", "tools", "refactor"];
const PAUSE_LANES: [&str; 6] = ["queue", "bugs", "testfix", "tools", "refactor", "tests"];
pub(crate) const REACHED: &str = "reached your Pause here";
const TOOLS_HOLDS: [&str; 2] = [ALL, "tools"];

pub(crate) struct Pauses<'a> {
    pub(crate) w: &'a World<'a>,
}

impl Pauses<'_> {
    fn job_named(id: &str) -> Option<&'static str> {
        let (_, key) = JOB_PAUSES.iter().find(|(hold, _)| *hold == id)?;
        let jobs = JOBS.iter().map(|(k, name, _)| (*k, *name));
        jobs.chain(TIMERS)
            .find(|(k, _)| k == key)
            .map(|(_, name)| name)
    }

    fn job_ids() -> impl Iterator<Item = &'static str> {
        JOB_PAUSES.iter().map(|(id, _)| *id)
    }

    fn runner_of(lane: &str) -> &'static str {
        Self::job_named(lane).unwrap_or_else(|| lane_named(lane).map_or("", |l| l.1))
    }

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

    fn pids(&self, lane: &str) -> Vec<i32> {
        let dir = DevHome::of(self.w.tools).join("sessions");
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

    fn with_why(line: String, why: &str) -> String {
        let why = why.trim();
        if why.is_empty() {
            line
        } else {
            format!("{line} · {why}")
        }
    }

    pub(crate) fn pause(&self, lane: &str, why: &str) -> Told {
        let w = self.w;
        if let Some(no) = Self::unknown(lane) {
            return no;
        }
        let why = why.trim();
        Holds::set(
            &w.dir(),
            Kind::Paused,
            &if lane.is_empty() {
                ALL.into()
            } else {
                id_of(lane)
            },
            &json!({"at": w.stamp(), "why": why}),
        );
        if lane == "tests" {
            return self.pause_tests(why);
        }
        if let Some(name) = Self::job_named(lane) {
            w.say(&Self::with_why(
                format!(
                    "paused {}, {name} starts no new session until Resume, one that runs finishes",
                    w.who()
                ),
                why,
            ));
            return lines(&[format!("{name} paused")]);
        }
        for pid in self.pids(lane) {
            (w.end)(pid);
        }
        if lane.is_empty() {
            w.say(&Self::with_why(
                format!(
                    "paused {}: the sessions stop now and go on at Resume",
                    w.who()
                ),
                why,
            ));
            lines(&["paused".into()])
        } else {
            w.say(&Self::with_why(
                format!(
                    "{}paused {}: {}'s session stops now and goes on at Resume",
                    tag_of(lane),
                    w.who(),
                    Self::runner_of(lane)
                ),
                why,
            ));
            lines(&[format!("{} paused", Self::runner_of(lane))])
        }
    }

    fn pause_tests(&self, why: &str) -> Told {
        let w = self.w;
        w.say(&Self::with_why(
            format!(
                "tests: paused {}: the suite running now ends; at Resume the newest release is tested",
                w.who()
            ),
            why,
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

    fn held_start(&self) -> Option<jiff::Timestamp> {
        let paused = Holds::read(&self.w.dir()).paused;
        TOOLS_HOLDS
            .iter()
            .filter_map(|n| iso(&paused.get(*n)?.at))
            .min()
    }

    fn add_held(&self, start: Option<jiff::Timestamp>) {
        let w = self.w;
        let paused = Holds::read(&w.dir()).paused;
        let Some(start) = start.filter(|_| TOOLS_HOLDS.iter().all(|n| !paused.contains_key(*n)))
        else {
            return;
        };
        for n in 1..=LaneWorker::workers_of(&w.read("sessions.json"), "tools") {
            self.add_held_to(start, &tools_flight(n));
        }
    }

    fn add_held_to(&self, start: jiff::Timestamp, file: &str) {
        let w = self.w;
        let path = w.state(file);
        let Ok(Value::Object(mut record)) = serde_json::from_str(&w.read(file)) else {
            return;
        };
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
        let seconds = ((w.now.timestamp().as_millisecond() - start.as_millisecond())
            .to_f64()
            .unwrap_or_default()
            / 1000.0)
            .round()
            .max(0.0);
        let total = before + seconds;
        held.insert(
            stage,
            if total.fract() == 0.0 {
                json!(Whole::of(total))
            } else {
                json!(total)
            },
        );
        record.insert("held".into(), Value::Object(held));
        let _ = put_beside(&path, &(pretty(&Value::Object(record)) + "\n"));
    }

    pub(crate) fn resume(&self, lane: &str) -> Told {
        let w = self.w;
        if let Some(no) = Self::unknown(lane) {
            return no;
        }
        let state = w.dir();
        let since = self.held_start();
        let top_why = Holds::read(&state).paused.get(ALL).map(|p| p.why.clone());
        let under_top = !lane.is_empty() && lane != "tests" && top_why.is_some();
        if let Some(why) = top_why.filter(|_| under_top) {
            self.pause_others(lane, &why);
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
            self.clear_here(lane);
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

    fn pause_others(&self, lane: &str, why: &str) {
        let w = self.w;
        let paused = Holds::read(&w.dir()).paused;
        for l in RUNNER_PAUSES
            .iter()
            .copied()
            .chain(Self::job_ids())
            .filter(|l| *l != lane && !paused.contains_key(&id_of(l)))
        {
            Holds::set(
                &w.dir(),
                Kind::Paused,
                &id_of(l),
                &json!({"at": w.stamp(), "why": why}),
            );
        }
    }

    fn clear_here(&self, lane: &str) {
        self.mark_here(lane, "", "");
        self.w.remove(&format!("PAUSE-AT-{lane}"));
    }

    fn mark_here(&self, lane: &str, title: &str, why: &str) {
        let w = self.w;
        let value = if title.is_empty() {
            Value::String(String::new())
        } else {
            json!({"at": title, "why": why.trim()})
        };
        let _ = update_record(&w.state(&LaneMark::file_name(&w.dir(), lane)), |marks| {
            marks.insert("pause-here".into(), value);
        });
    }

    pub(crate) fn at(&self, lane: &str, title: &str, why: &str) -> Told {
        if !RUNNER_PAUSES.contains(&lane) {
            return refused(format!(
                "no runner {lane}: queue, bugs, testfix, tools or refactor"
            ));
        }
        let asked = title.trim();
        let why = why.trim();
        let title = if asked.is_empty() {
            self.clear_here(lane);
            String::new()
        } else {
            let Some(row) = Priorities::lane_of(lane) else {
                return refused(format!("no runner {lane}"));
            };
            let q = Queue::at(self.w.tools);
            let hit = match Priorities::of(&q).resolve(row, asked) {
                Ok(hit) => hit,
                Err(why) => return why,
            };
            self.mark_here(lane, &hit.name, why);
            hit.title
        };
        let who = Self::runner_of(lane);
        let did = if title.is_empty() {
            format!("pause here taken away for {who}")
        } else {
            format!("pause here set: {who} waits before \"{title}\"")
        };
        let line = format!("{}{did}, {}", tag_of(lane), self.w.who());
        self.w.say(&if title.is_empty() {
            line
        } else {
            Self::with_why(line, why)
        });
        lines(&[if title.is_empty() {
            format!("{who}: no pause here")
        } else {
            format!("{who} waits before \"{title}\"")
        }])
    }
}
