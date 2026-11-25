// /progress as a Rust command (the item "/progress is a Rust command", parts 14 and 15): `prw-dev progress <tools> [flags]`
// prints the lines the TypeScript reader printed, made from the window's own read (reader/), with its own git fetch and usage
// figures each time (the window keeps them on threads), the look kept in state/.progress-seen, and with --json the names the runner's
// health check and error watch read (`Progress::json`); the runners' gate takes the typed read itself (`read`). The command is `prw-dev run progress`.
//   prw-dev progress <tools> [--since ISO|--all] [--peek] [--json] [--tests-job PATH] [--log PATH] [--gate PATH]
// --peek leaves the look as it was; --tests-job, --log and --gate read other files, for a check of a state. A typo says how and
// reads nothing, exit 2.
mod extra;
mod gatenow;
mod holdwords;
pub(crate) mod jobwords;
mod lanerow;
pub(crate) mod lines;
mod look;
mod options;
mod runningnow;
mod usagewords;

use crate::cmds::devhome::DevHome;
use crate::cmds::usage::World;
use crate::read;
use crate::reader::lanes::Stopped;
use crate::reader::runner::{Runner, State};
use crate::reader::{Kept, Moment};
use crate::slow::{self, Calls};
use extra::Extra;
use lines::Lines;
use look::Look;
use options::{Options, USAGE};
use runningnow::RunningNow;
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use usagewords::UsageWords;

/// What one look at the board read
pub struct Progress {
    at: Moment,
    board: Value,
    more: Extra,
    look: Look,
}

impl Progress {
    /// Runs the command: `args` is the tools folder and the flags. The exit code
    pub fn main(args: &[String]) -> i32 {
        if args.first().is_some_and(|a| a == "--help" || a == "-h") {
            println!("{USAGE}"); // before any folder is made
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
        // its own fetch and usage figures each time; the window's read keeps them on threads, and --json takes what they kept
        let at = Moment::now(&tools);
        if !opts.json {
            let _ = std::fs::create_dir_all(&state); // the usage figures are kept there
            if let Err(why) = slow::ran(&Calls::of(&tools).fetch, &tools, slow::FETCH_LIMIT) {
                eprintln!("git fetch failed: {why}");
            }
            let figures = World::real(&tools).figures_text(at.zoned.timestamp().as_millisecond());
            slow::keep(&tools, ".progress-usage", &figures); // the Err of a failed figure comes through the file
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
        let _ = writeln!(std::io::stdout(), "{said}"); // a reader that went away is no panic
        if !opts.peek {
            let _ = std::fs::create_dir_all(&state);
            let _ = std::fs::write(
                state.join(".progress-seen"),
                seen.at.zoned.strftime("%Y-%m-%dT%H:%M").to_string(),
            );
        }
        0
    }

    /// The board read once, from the files `opts` names or state/'s own
    fn of(tools: &Path, opts: &Options, mut at: Moment) -> Progress {
        at.log = opts.log.clone().unwrap_or(at.log);
        at.gate = opts.gate.clone().unwrap_or(at.gate);
        at.tests_job = opts.tests_job.clone().unwrap_or(at.tests_job);
        at.latest = Some(crate::reader::testsjob::newest_release(&tools.join("..")));
        let mut kept = Kept::default();
        let mut board = json!({});
        at.overlay(&mut kept, &mut board);
        let seen =
            std::fs::read_to_string(DevHome::of(&tools).join("state").join(".progress-seen")).ok();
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

    /// One look as `--json --peek` takes it: the usage figures the window kept, the look left as it was
    fn peek(tools: &Path) -> Progress {
        let opts = Options {
            json: true,
            peek: true,
            ..Options::default()
        };
        Progress::of(tools, &opts, Moment::now(tools))
    }

    /// What `--json --peek` prints, as a value: the board's data for the health check. Prints and writes nothing
    pub fn data(tools: &Path) -> Value {
        Progress::peek(tools).json()
    }

    /// The board's typed read of the same look, for the runners' gate (loops/gate.rs). Prints and writes nothing
    pub fn read(tools: &Path) -> Value {
        Progress::peek(tools).board
    }

    /// The lines /progress prints
    fn text(&self) -> Vec<String> {
        let usage = read::usage(&self.board);
        let needs = match &read::waiting(&self.board).needs {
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
            Lines::section(
                "Usage",
                UsageWords::lines(&usage, self.at.zoned.time_zone()),
            ),
        ])
    }

    /// The data the error watch and the health check take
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
            "stuck": self.stuck(),
        })
    }

    fn stopped(s: &Option<Stopped>) -> Value {
        s.as_ref().map_or(
            Value::Null,
            |s| json!({"time": s.time, "item": s.item, "why": s.why, "said": s.said}),
        )
    }

    /// A lane's list: how many items it holds
    fn queue(&self, key: &str) -> Value {
        json!({"count": read::queue(&self.board, key).rows.len()})
    }

    /// A runner's block: whether it runs, why it stopped, what it builds; null for a runner that could not be read
    fn block(&self, key: &str) -> Value {
        match read::runner(&self.board, key) {
            Ok(Runner {
                running,
                stopped: s,
                building,
                ..
            }) => json!({
                "runner": {"running": running, "stopped": Progress::stopped(&s)},
                "building": building.map(|b| json!({"item": b.item})),
                "queue": self.queue(key),
            }),
            Err(_) => Value::Null,
        }
    }

    /// The tools runner's block: its queue, its runner (running, state, the item it builds) and its item in flight (its stage)
    fn tools(&self) -> Value {
        let record = self
            .more
            .tools_record
            .as_ref()
            .ok()
            .and_then(Option::as_ref);
        let runner = read::runner(&self.board, "tools").ok().map(|run| {
            let state = format!("{:?}", run.state).to_lowercase();
            let item = if run.state == State::Building { record.map_or(String::new(), |f| f.item.clone()) } else { String::new() };
            json!({"running": run.running, "state": state, "item": item, "stopped": Progress::stopped(&run.stopped)})
        });
        json!({
            "queue": self.queue("tools"),
            "runner": runner,
            "flight": record.map(|f| json!({"item": f.item, "stage": f.stage.word().to_lowercase(), "note": f.note})),
        })
    }

    /// What is stuck: the window's rows, and the watchdog off while the runner runs and nobody pressed Stop (Status says it itself in
    /// the window; the runners' error watch hears it here)
    fn stuck(&self) -> Value {
        let r = &self.board;
        let mut rows = r["stuck"].as_array().cloned().unwrap_or_default();
        let off = matches!(read::watchdog(r).running, Ok(false));
        if off && read::runner(r, "queue").is_ok_and(|x| x.running) && read::holds(r).stop.is_none()
        {
            rows.push(json!({"key": "watchdog-off", "tone": "warning", "what": "the watchdog is not running", "since": ""}));
        }
        Value::Array(rows)
    }
}
