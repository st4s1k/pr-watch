// /progress as a Rust command (the item "/progress is a Rust command", parts 14 and 15): `prw-dev progress <tools> [flags]`
// prints the lines the TypeScript reader printed, made from the window's own read (reader/), with its own git fetch and usage
// figures each time (the window keeps them on threads), the look kept in state/.progress-seen, and with --json the names the runner's
// health check and error watch read (json.rs); the runners' gate takes the typed read itself (`read`). run-queue.sh progress builds the program and runs it as `prw-dev run progress` (runner/ts/rusttool.mjs).
//   prw-dev progress <tools> [--since ISO|--all] [--peek] [--json] [--tests-job PATH] [--log PATH] [--gate PATH]
// --peek leaves the look as it was; --tests-job, --log and --gate read other files, for a check of a state. A typo says how and
// reads nothing, exit 2.
mod extra;
mod gatewords;
mod holdwords;
pub(crate) mod jobwords;
mod json;
pub(crate) mod lines;
mod running;

use crate::cmds::usage::{figures_text, World};
use crate::reader::{overlay_at, Kept, Moment};
use crate::slow::{self, Calls};
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};

/// What a typo is told
pub const USAGE: &str = "usage: run-queue.sh progress [--since ISO|--all] [--peek] [--json] [--tests-job PATH] [--log PATH] [--gate PATH]";

/// The flags
#[derive(Default, Debug, PartialEq)]
pub struct Options {
    pub peek: bool,
    pub json: bool,
    pub all: bool,
    pub since: Option<String>,
    pub tests_job: Option<PathBuf>,
    pub log: Option<PathBuf>,
    pub gate: Option<PathBuf>,
}

impl Options {
    /// The flags, or none when one is not known (a word that is no flag's value, a flag with no value)
    pub fn parse(args: &[String]) -> Option<Options> {
        let mut o = Options::default();
        let mut it = args.iter();
        while let Some(a) = it.next() {
            match a.as_str() {
                "--peek" => o.peek = true,
                "--json" => o.json = true,
                "--all" => o.all = true,
                "--since" => o.since = Some(it.next()?.clone()),
                "--tests-job" => o.tests_job = Some(it.next()?.into()),
                "--log" => o.log = Some(it.next()?.into()),
                "--gate" => o.gate = Some(it.next()?.into()),
                _ => return None,
            }
        }
        Some(o)
    }
}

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
    let state = tools.join("state");
    // its own fetch and usage figures each time; the window's read keeps them on threads, and --json takes what they kept
    let at = Moment::now(&tools);
    if !opts.json {
        let _ = std::fs::create_dir_all(&state); // the usage figures are kept there
        if let Err(why) = slow::ran(&Calls::of(&tools).fetch, &tools, slow::FETCH_LIMIT) {
            eprintln!("git fetch failed: {why}");
        }
        let figures = figures_text(&World::real(&tools), at.zoned.timestamp().as_millisecond());
        slow::keep(&tools, ".progress-usage", &figures); // the Err of a failed figure comes through the file
    }
    let Seen { at, read, more, look } = see(&tools, &opts, at);
    for why in &more.bad {
        eprintln!("released: {why}");
    }
    let said = if opts.json { json::make(&read, &more).to_string() } else { text(&read, &more, &look, &at).join("\n") };
    let _ = writeln!(std::io::stdout(), "{said}"); // a reader that went away is no panic
    if !opts.peek {
        let _ = std::fs::create_dir_all(&state);
        let _ = std::fs::write(state.join(".progress-seen"), at.zoned.strftime("%Y-%m-%dT%H:%M").to_string());
    }
    0
}

/// What one look at the board read
struct Seen {
    at: Moment,
    read: Value,
    more: extra::Extra,
    look: extra::Look,
}

/// The board read once, from the files `opts` names or state/'s own
fn see(tools: &Path, opts: &Options, mut at: Moment) -> Seen {
    at.log = opts.log.clone().unwrap_or(at.log);
    at.gate = opts.gate.clone().unwrap_or(at.gate);
    at.tests_job = opts.tests_job.clone().unwrap_or(at.tests_job);
    at.latest = Some(crate::reader::testsjob::newest_release(&tools.join("..")));
    let mut kept = Kept::default();
    let mut read = json!({});
    overlay_at(&mut kept, tools, &at, &mut read);
    let seen = std::fs::read_to_string(tools.join("state").join(".progress-seen")).ok();
    let look = extra::look(seen.as_deref(), opts.all, opts.since.as_deref(), opts.json, &at.zoned);
    let log = crate::reader::log::past_lines(&mut kept, &at.log, &at.zoned.strftime("%Y-%m-%d").to_string());
    let more = extra::read(&mut kept, tools, &at, &log, &look, &read);
    Seen { at, read, more, look }
}

/// One look as `--json --peek` takes it: the usage figures the window kept, the look left as it was
fn peek(tools: &Path) -> Seen {
    let opts = Options { json: true, peek: true, ..Options::default() };
    see(tools, &opts, Moment::now(tools))
}

/// What `--json --peek` prints, as a value: the board's data for the health check. Prints and writes nothing
pub fn data(tools: &Path) -> Value {
    let Seen { read, more, .. } = peek(tools);
    json::make(&read, &more)
}

/// The board's typed read of the same look, for the runners' gate (loops/gate.rs). Prints and writes nothing
pub fn read(tools: &Path) -> Value {
    peek(tools).read
}

/// The lines /progress prints
fn text(read: &Value, more: &extra::Extra, look: &extra::Look, at: &Moment) -> Vec<String> {
    let usage = crate::read::usage(read);
    let needs = match &crate::read::waiting(read).needs {
        Ok(needs) => lines::asked(needs),
        Err(why) => vec![format!("  unknown needs: {why}")],
    };
    lines::text(vec![
        vec![format!("PR Watch dev · {}", read["now"].as_str().unwrap_or(""))],
        lines::released(&more.released, &extra::from_words(look, &at.zoned)),
        lines::section("Running now", running::running(read, more)),
        lines::section("Needs your answer", needs),
        lines::section("Usage", gatewords::usage(&usage, at.zoned.time_zone())),
    ])
}
