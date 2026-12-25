mod extra;
mod gatenow;
pub mod holdwords;
pub(crate) mod jobwords;
mod lanerow;
pub mod lines;
mod look;
mod options;
mod runningnow;
pub mod usagewords;

use crate::cmds::devhome::DevHome;
use crate::cmds::usage::World;
use crate::reader::lanes::Stopped;
use crate::reader::releases::newest_release;
use crate::reader::runner::{Runner, State};
use crate::reader::{Kept, Moment};
use crate::slow::{self, Calls};
use crate::snapshot::Snapshot;
use extra::Extra;
use lines::Lines;
use look::Look;
use options::{Options, USAGE};
use runningnow::RunningNow;
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use usagewords::UsageWords;

pub struct Progress {
    at: Moment,
    board: Value,
    more: Extra,
    look: Look,
}

impl Progress {
    pub fn main(args: &[String]) -> i32 {
        if args.first().is_some_and(|a| a == "--help" || a == "-h") {
            println!("{USAGE}");
            return 0;
        }
        let Some((tools, flags)) = args.split_first() else {
            eprintln!("{USAGE}");
            return 2;
        };
        let Some(opts) = Options::parse(flags) else {
            eprintln!("{USAGE}");
            return 2;
        };
        let tools = PathBuf::from(tools);
        let state = DevHome::of(&tools).join("state");
        let at = Moment::now(&tools);
        if !opts.json {
            if let Err(err) = std::fs::create_dir_all(&state) {
                eprintln!("progress: could not create {}: {err}", state.display());
            }
            if let Err(why) = slow::ran(&Calls::of(&tools).fetch, &tools, slow::FETCH_LIMIT) {
                eprintln!("git fetch failed: {why}");
            }
            if crate::session::masters::Masters::of(&state)
                .is_on(crate::reader::sources::Step::Subscription)
            {
                let figures =
                    World::real(&tools).figures_text(at.zoned.timestamp().as_millisecond());
                slow::keep(&tools, ".progress-usage", &figures);
            }
        }
        let seen = Progress::of(&tools, &opts, at);
        for why in &seen.more.bad {
            eprintln!("released: {why}");
        }
        let said = if opts.json {
            seen.json().to_string()
        } else {
            seen.text().join("\n")
        };
        if let Err(err) = writeln!(std::io::stdout(), "{said}") {
            eprintln!("progress: failed to write output: {err}");
        }
        if !opts.peek {
            if let Err(err) = std::fs::create_dir_all(&state) {
                eprintln!("progress: could not create {}: {err}", state.display());
            }
            if let Err(err) = std::fs::write(
                state.join(".progress-seen"),
                seen.at.zoned.strftime("%Y-%m-%dT%H:%M").to_string(),
            ) {
                eprintln!("progress: could not write .progress-seen: {err}");
            }
        }
        0
    }

    fn of(tools: &Path, opts: &Options, mut at: Moment) -> Progress {
        at.log = opts.log.clone().unwrap_or(at.log);
        at.gate = opts.gate.clone().unwrap_or(at.gate);
        at.tests_job = opts.tests_job.clone().unwrap_or(at.tests_job);
        let mut kept = Kept::default();
        at.latest = Some(newest_release(&mut kept, &tools.join("..")));
        let tz = at.zoned.time_zone().clone();
        let mut board = json!({});
        at.overlay(&mut kept, &mut board);
        crate::paceview::PaceView::fill(&mut board, &tz);
        let seen =
            std::fs::read_to_string(DevHome::of(tools).join("state").join(".progress-seen")).ok();
        let look = Look::of(
            seen.as_deref(),
            opts.all,
            opts.since.as_deref(),
            opts.json,
            &at.zoned,
        );
        let log = crate::reader::log::PastLog { path: &at.log }
            .lines(&mut kept, &at.zoned.strftime("%Y-%m-%d").to_string());
        let more = Extra::read(&mut kept, tools, &at, &log, &look, &board);
        Progress {
            at,
            board,
            more,
            look,
        }
    }

    fn peek(tools: &Path) -> Progress {
        let opts = Options {
            json: true,
            peek: true,
            ..Options::default()
        };
        Progress::of(tools, &opts, Moment::now(tools))
    }

    pub fn data(tools: &Path) -> Value {
        Progress::peek(tools).json()
    }

    pub fn read(tools: &Path) -> Value {
        Progress::peek(tools).board
    }

    fn text(&self) -> Vec<String> {
        let claude = Snapshot::usage_of(&self.board);
        let pace = Snapshot::pace_of(&self.board);
        let step = crate::sources::Sources::in_use(&Snapshot::settings_of(&self.board));
        let needs = match &Snapshot::waiting_of(&self.board).needs {
            Ok(needs) => Lines::asked(needs),
            Err(why) => vec![format!("  unknown needs: {why}")],
        };
        Lines::text(vec![
            vec![format!(
                "PR Watch dev · {}",
                self.board["now"].as_str().unwrap_or("")
            )],
            Lines::released(&self.more.released, &self.look.said(&self.at.zoned)),
            Lines::section("Running now", RunningNow::lines(&self.board, &self.more)),
            Lines::section("Needs your answer", needs),
            Lines::section("Usage", UsageWords::lines_for(step, &pace, &claude)),
        ])
    }

    fn json(&self) -> Value {
        let feature = self.block("queue");
        json!({
            "runner": feature["runner"],
            "building": feature["building"],
            "queue": feature["queue"],
            "bugs": self.block("bugs"),
            "testfix": self.block("testfix"),
            "refactor": self.block("refactor"),
            "tools": self.tools(),
            "not_applied": self.more.not_applied,
            "cloud_blocked": self.more.cloud_blocked,
            "ci_unavailable": self.more.ci_unavailable,
            "stuck": self.stuck(),
        })
    }

    fn stopped(s: Option<&Stopped>) -> Value {
        s.map_or(
            Value::Null,
            |s| json!({"time": s.time, "item": s.item, "why": s.why, "said": s.said}),
        )
    }

    fn queue(&self, key: &str) -> Value {
        json!({"count": Snapshot::queue_of(&self.board, key).rows.len()})
    }

    fn block(&self, key: &str) -> Value {
        match Snapshot::runner_of(&self.board, key) {
            Ok(Runner {
                running,
                stopped: s,
                building,
                ..
            }) => json!({
                "runner": {"running": running, "stopped": Progress::stopped(s.as_ref())},
                "building": building.map(|b| json!({"item": b.item})),
                "queue": self.queue(key),
            }),
            Err(_) => Value::Null,
        }
    }

    fn tools(&self) -> Value {
        let record = self
            .more
            .tools_record
            .as_ref()
            .ok()
            .and_then(Option::as_ref);
        let runner = Snapshot::runner_of(&self.board, "tools").ok().map(|run| {
            let state = format!("{:?}", run.state).to_lowercase();
            let item = if run.state == State::Building { record.map_or(String::new(), |f| f.item.clone()) } else { String::new() };
            json!({"running": run.running, "state": state, "item": item, "stopped": Progress::stopped(run.stopped.as_ref())})
        });
        json!({
            "queue": self.queue("tools"),
            "runner": runner,
            "flight": record.map(|f| json!({"item": f.item, "stage": f.stage.word().to_lowercase(), "note": f.note})),
        })
    }

    fn stuck(&self) -> Value {
        let r = &self.board;
        let mut rows = r["stuck"].as_array().cloned().unwrap_or_default();
        let off =
            matches!(Snapshot::of(r).watchdog.running, Ok(false)) && !self.more.watchdog_restarting;
        if off
            && Snapshot::runner_of(r, "queue").is_ok_and(|x| x.running)
            && Snapshot::holds_of(r).stop.is_none()
        {
            rows.push(json!({"key": "watchdog-off", "tone": "warning", "what": "the watchdog is not running", "since": ""}));
        }
        Value::Array(rows)
    }
}
