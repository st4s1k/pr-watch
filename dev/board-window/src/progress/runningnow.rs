use super::extra::Extra;
use super::holdwords::HoldWords;
use super::jobwords::JobWords;
use super::lanerow::LaneRow;
use super::lines::{Lines, LINE};
use crate::reader::building::Building;
use crate::reader::errors::Kind;
use crate::reader::flight::{Flight, InFlight};
use crate::reader::queue::QueueRow;
use crate::reader::runner::{Runner, State};
use crate::reader::shipping::StageState;
use crate::reader::stages::{Stage, StageName};
use crate::snapshot::Snapshot;
use serde_json::Value;

const LABEL: usize = 9;
pub(super) const ROOM: usize = LINE - 2 - LABEL;

pub struct RunningNow<'a> {
    r: &'a Value,
    ex: &'a Extra,
    by_you: bool,
}

impl RunningNow<'_> {
    fn ship_words(x: &Stage) -> String {
        let name = x.name.word().to_lowercase();
        match x.state {
            StageState::Done => match name.as_str() {
                "push" => format!("pushed {}", x.value),
                "release" => format!("released {}", x.value),
                _ => x.detail.clone(),
            },
            StageState::Running => format!("{name}: {}, {} {}", x.detail, x.value, x.unit)
                .trim_end()
                .to_string(),
            StageState::Failed => format!("{name} failed: {}", x.detail),
            _ => format!("{name} {}", x.detail),
        }
    }

    fn shipping(f: &Flight, before: &str) -> String {
        let Some(at) = f
            .stages
            .iter()
            .skip(1)
            .find(|x| x.state != StageState::Done)
            .or(f.stages.last())
        else {
            return String::new();
        };
        let eta = if !f.release_eta.is_empty() && at.name != StageName::Release {
            format!(" · release about {}", f.release_eta)
        } else {
            String::new()
        };
        Lines::fit(
            before,
            &f.item,
            &format!(" ({}) · {}{eta}", f.commit, RunningNow::ship_words(at)),
            ROOM,
        )
    }

    fn shipped(item: &str, commit: &str, release: &str) -> String {
        let name = if release.starts_with("with ") {
            "release "
        } else {
            ""
        };
        Lines::fit("", item, &format!(" ({commit}) · {name}{release}"), ROOM)
    }

    fn doing(
        b: Option<&Building>,
        expected: Option<f64>,
        f: Option<&InFlight>,
        waiting: Option<&str>,
    ) -> Vec<String> {
        let mut out = vec![];
        if let Some(b) = b {
            let of = expected
                .filter(|m| *m != 0.0)
                .map_or(String::new(), |m| format!(" of ~{m}"));
            let line = Lines::fit("", &b.item, &format!(" · {}{of} min", b.minutes), ROOM);
            out.push(if b.note.is_empty() {
                line
            } else {
                format!("{line} · {}", b.note)
            });
        }
        match f {
            Some(InFlight::Item(f)) if !f.commit.is_empty() => out.push(RunningNow::shipping(
                f,
                if b.is_some() { "shipping " } else { "" },
            )),
            Some(InFlight::Shipped {
                item,
                commit,
                release,
                ..
            }) => out.push(RunningNow::shipped(item, commit, release)),
            _ => {}
        }
        if let Some(w) = waiting {
            out.push(format!("built, next to ship: {}", Lines::short(w)));
        }
        out
    }

    fn not_applied(&self, lane: &str) -> Vec<String> {
        self.ex
            .not_applied
            .iter()
            .filter(|n| n.lane == lane)
            .map(|n| format!("at {}: {}", n.time.get(11..).unwrap_or(""), n.text))
            .collect()
    }

    fn expected(rows: &[QueueRow]) -> Option<f64> {
        rows.iter().find(|r| r.building).and_then(|r| r.minutes)
    }

    fn flight_of(&self, key: &str) -> Option<InFlight> {
        Snapshot::of(self.r)
            .lane(key)
            .and_then(|l| l.flight.as_ref().ok().cloned())
    }

    fn unknown(what: &str, why: &str) -> Vec<String> {
        vec![format!("unknown {what}: {why}")]
    }

    fn build(&self) -> Vec<String> {
        let (r, ex, by_you) = (self.r, self.ex, self.by_you);
        let runner = match Snapshot::runner_of(r, "queue") {
            Ok(runner) => runner,
            Err(why) => return RunningNow::unknown("the feature runner", &why.to_string()),
        };
        let queue = Snapshot::queue_of(r, "queue");
        let now = RunningNow::doing(
            runner.building.as_ref(),
            RunningNow::expected(&queue.rows),
            self.flight_of("queue").as_ref(),
            ex.waiting_for("queue"),
        );
        let state = if !runner.running {
            if runner.stopped.is_some() {
                "stopped"
            } else {
                "off"
            }
        } else if runner.state == State::Restarting {
            "restarting"
        } else if runner.state == State::Stopping {
            "stopping"
        } else if runner.paused.is_some() {
            "paused"
        } else if !now.is_empty() {
            "building"
        } else {
            "waiting"
        };
        let dog = Snapshot::of(r);
        let dog = dog.watchdog.as_ref();
        let mut more = vec![];
        if let Some(said) = runner
            .stopped
            .as_ref()
            .map(|s| &s.said)
            .filter(|s| !s.is_empty())
        {
            more.push(format!("its session's last words: {said}"));
        }
        if !runner.running && runner.stopped.is_none() && !by_you && !ex.last.is_empty() {
            more.push(format!("last line: {}", ex.last));
        }
        more.extend(
            ex.failing
                .iter()
                .map(|(test, error)| format!("failed: {test}: {error}")),
        );
        more.extend(ex.settled.iter().filter(|l| !l.contains("parked")).cloned());
        more.extend(self.not_applied(""));
        more.extend(ex.watchdog_since.iter().map(|l| format!("watchdog: {l}")));
        match &dog.running {
            Ok(false) if !by_you => {
                more.push("watchdog: not running (start it with prw-dev run start)".into());
            }
            Err(why) => more.push(format!("unknown watchdog: {why}")),
            _ => {}
        }
        let idle = format!(
            "{}{}",
            if queue.rows.is_empty() {
                "waiting for an item"
            } else {
                "between items"
            },
            if ex.last.is_empty() {
                String::new()
            } else {
                format!(" · last: {}", ex.last)
            }
        );
        LaneRow {
            state,
            stopped: runner.stopped.as_ref(),
            paused: runner.paused.as_ref(),
            doing: now,
            count: queue.rows.len(),
            idle: Some(idle),
            more,
        }
        .lines(by_you)
    }

    fn tools(&self) -> Vec<String> {
        let (r, ex) = (self.r, self.ex);
        let runner = match Snapshot::runner_of(r, "tools") {
            Ok(runner) => runner,
            Err(why) => return RunningNow::unknown("the tools runner", &why.to_string()),
        };
        let mut now = vec![];
        let mut more = vec![];
        match &ex.tools_record {
            Ok(Some(f)) => {
                let stage = match f.stage {
                    StageName::Build => "building",
                    StageName::Check => "checking: tests and the type check",
                    StageName::Merge => "waits to land on main",
                    _ => "waits for the clone or the runners' restart",
                };
                now.push(format!(
                    "{} · {stage}{}",
                    Lines::short(&f.item),
                    if f.note.is_empty() {
                        String::new()
                    } else {
                        format!(" · {}", f.note)
                    }
                ));
            }
            Ok(None) => {}
            Err(why) => more.extend(RunningNow::unknown(
                "the tools item in flight",
                &why.to_string(),
            )),
        }
        let count = Snapshot::queue_of(r, "tools").rows.len();
        LaneRow {
            state: LaneRow::state_word(runner.state),
            stopped: runner.stopped.as_ref(),
            paused: None,
            doing: now,
            count,
            idle: None,
            more,
        }
        .lines(self.by_you)
    }

    fn bugs(&self, key: &str, noun: &str) -> Vec<String> {
        let (r, ex) = (self.r, self.ex);
        let runner: Runner = match Snapshot::runner_of(r, key) {
            Ok(runner) => runner,
            Err(why) => {
                return RunningNow::unknown(&format!("the {noun} runner"), &why.to_string())
            }
        };
        let queue = Snapshot::queue_of(r, key);
        let now = RunningNow::doing(
            runner.building.as_ref(),
            RunningNow::expected(&queue.rows),
            self.flight_of(key).as_ref(),
            ex.waiting_for(key),
        );
        let article = if noun.starts_with(|c: char| "AEIOUaeiou".contains(c)) {
            "an"
        } else {
            "a"
        };
        let idle = format!("waiting for {article} {noun} (it looks at main every 5 min)");
        let lane_key = if key == "queue" { "" } else { key };
        LaneRow {
            state: LaneRow::state_word(runner.state),
            stopped: runner.stopped.as_ref(),
            paused: runner.paused.as_ref(),
            doing: now,
            count: queue.rows.len(),
            idle: Some(idle),
            more: self.not_applied(lane_key),
        }
        .lines(self.by_you)
    }

    fn came_back(&self) -> Vec<String> {
        let errors = match Snapshot::errors_of(self.r) {
            Ok(errors) => errors,
            Err(why) => return RunningNow::unknown("errors", &why.to_string()),
        };
        let n = errors.counts.came_back;
        let last = errors
            .rows
            .iter()
            .filter_map(|e| e.outcome.as_ref())
            .find(|o| matches!(o.kind, Ok(Kind::Back)));
        match (n, last) {
            (0, _) | (_, None) => vec![],
            (n, Some(o)) => {
                let after = if o.fixed_in.is_empty() {
                    "its fix"
                } else {
                    &o.fixed_in
                };
                vec![Lines::fit(
                    &format!(
                        "{n} came back this week, {}after {after}: ",
                        if n > 1 { "the last " } else { "" }
                    ),
                    &o.text,
                    "",
                    ROOM,
                )]
            }
        }
    }

    fn row(label: &str, lines: Vec<String>) -> Vec<String> {
        lines
            .into_iter()
            .enumerate()
            .map(|(i, l)| {
                Lines::cut(
                    &format!("  {:<LABEL$}{l}", if i == 0 { label } else { "" }),
                    LINE,
                )
            })
            .collect()
    }

    pub fn lines(r: &Value, ex: &Extra) -> Vec<String> {
        let holds = Snapshot::holds_of(r);
        let now = RunningNow {
            r,
            ex,
            by_you: holds.stop.is_some(),
        };
        let snap = Snapshot::of(r);
        let tests = match snap.tests_job.as_ref() {
            Ok(job) => JobWords(job).lines(),
            Err(why) => RunningNow::unknown("tests job", &why.to_string()),
        };
        let words = HoldWords(&holds);
        [
            RunningNow::row("Stop", words.stop()),
            RunningNow::row("Paused", words.paused()),
            RunningNow::row("Build", now.build()),
            RunningNow::row("Tests", tests),
            RunningNow::row("Tools", now.tools()),
            RunningNow::row("App bugs", now.bugs("bugs", "bug")),
            RunningNow::row("Fixes", now.bugs("testfix", "test")),
            RunningNow::row("Refactor", now.bugs("refactor", "Refactor item")),
            RunningNow::row("Errors", now.came_back()),
        ]
        .concat()
    }
}
