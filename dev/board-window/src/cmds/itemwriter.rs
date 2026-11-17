// `prw-dev item <lane> --confirmed "<their words>" [--size S|M|L|XL] [--mockup <path>] <the words of the item>`: a queue item written by
// a session of its own, on the plan model of the Settings (the maintainer, 2026-11-10 16:20: "I want to be able to see the session
// working, what it's thinking doing etc"). The dev chat hands over five things and writes no item text. The command starts the
// session in a tmux session, pr-watch-item-<id>, that the maintainer can attach to (one line per step: livestream.rs), waits for
// it and prints what it answered: the id, the lane and the place in the queue. The session queues through queue-add.
//
//   item run <id>   the session itself, in this process (the tmux session runs it)
//
// No Confirmed words: refused. No size: M. Model and effort: `prw-dev run settings <lane> --stage plan --size <size>`.
use super::told::Told;
use crate::program::Program;
use crate::control::{RealTmux, Tmux};
use crate::session::pool::Pool;
use crate::session::settingsline::SettingsLine;
use crate::session::cmd::SessionCmd;
use crate::session::{Opts, Settings};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::Duration;

pub const ARGS: &str = "<lane> --confirmed \"<their words>\" [--size S|M|L|XL] [--mockup <path>] <words> | run <id>";
pub const HELP: &str = "a queue item written by a session of its own on the plan model (the maintainer, 2026-11-10 16:20: \"I want to be able to see the session working, what it's thinking doing etc\"). It runs in the tmux session pr-watch-item-<id>; attach to watch it. Prints the item's id, lane and place. No Confirmed words: refused. No size: M.";

const SIZES: [&str; 4] = ["S", "M", "L", "XL"];
const LANES: [&str; 6] = ["app", "bugs", "tests", "tools", "refactor", "later"];
pub const PREFIX: &str = "pr-watch-item-"; // the tmux session's name starts so

/// What the dev chat hands over
#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Request {
    pub lane: String,
    pub size: String,
    pub confirmed: String,
    pub mockup: String,
    pub words: String,
}

/// The call's words as a request; else why not
pub fn parse(args: &[String]) -> anyhow::Result<Request> {
    let (lane, rest) = args.split_first().ok_or_else(|| anyhow::anyhow!("no lane"))?;
    if !LANES.contains(&lane.as_str()) {
        anyhow::bail!("the lane {lane} is none of {}", LANES.join(", "));
    }
    let mut r = Request { lane: lane.clone(), size: "M".into(), confirmed: String::new(), mockup: String::new(), words: String::new() };
    let mut free = vec![];
    let mut it = rest.iter();
    while let Some(a) = it.next() {
        let mut value = |flag: &str| it.next().cloned().ok_or_else(|| anyhow::anyhow!("{flag} wants a value"));
        match a.as_str() {
            "--confirmed" => r.confirmed = value("--confirmed")?,
            "--size" => r.size = value("--size")?,
            "--mockup" => r.mockup = value("--mockup")?,
            word => free.push(word.to_string()),
        }
    }
    if !SIZES.contains(&r.size.as_str()) {
        anyhow::bail!("the size {} is none of {}", r.size, SIZES.join(", "));
    }
    if r.confirmed.trim().is_empty() {
        anyhow::bail!("no Confirmed words: the maintainer's yes comes first");
    }
    r.words = free.join(" ");
    if r.words.trim().is_empty() {
        anyhow::bail!("no words for the item");
    }
    Ok(r)
}

/// The id of the item's session: the first words, joined with dashes
pub fn id_of(words: &str) -> String {
    let id: String = words.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).take(5).collect::<Vec<_>>().join("-").to_lowercase();
    id.chars().take(40).collect::<String>().trim_end_matches('-').to_string()
}

/// The words the settings tool is asked: the lane's plan line for that size
pub fn settings_call(lane: &str, size: &str) -> Vec<String> {
    let env = match lane {
        "app" => "",
        "tests" => "testfix",
        other => other,
    };
    [env, "--stage", "plan", "--size", size, "--says-default"].iter().filter(|w| !w.is_empty()).map(|w| w.to_string()).collect()
}

/// The session's task; {TOOLS} is filled at its start
pub fn task(r: &Request, tools: &Path) -> String {
    let t = tools.display();
    let mockup = if r.mockup.is_empty() { String::new() } else { format!(" The maintainer's mockup: {}.", r.mockup) };
    format!(
        "You write one queue item for the pr-watch dev tools, and nobody answers questions: the maintainer settled it already. Lane: {lane}; size: {size}. \
The maintainer's words for it: {words}{mockup} Their yes, for the Confirmed line: {confirmed} \
Steps. 1. Read the last lines of {t}/state/queue.log for the lane. Grep {t}/queue/{{app,bugs,tests,tools,refactor,parked,later}}/ for items with the same words: name the item it folds into, or say none covers it. Never touch the file of an item that is building, ready or in its check. \
2. Write the item in queue-add's form in the file {t}/sessions/item-{id}.item: the first line `**<title>** *(<size> · <kind>)*` (kind: bug, parity, behaviour, feature, docs or polish, never the lane), then Why, What you'll see, What happens by itself and Expected, then a `Follows: DECISIONS <commit or quoted entry title>` line (a bug or refactor needs none) and the Confirmed line on one line. List the titles in DECISIONS.md (its lines starting `- **`), then read the files in decisions/ that your item touches, first. \
3. Run `prw writing check` on the file and fix what it says. \
4. Run `{run} queue-add item-{id} {t}/sessions/item-{id}.item --lane {lane}`, then `{run} overlap <id>`. \
5. Print the id, the lane and the place in the queue. If queue-add ends with \"Fold proposed\", print that word for word with its command and do not run the fold. \
Write no file under {t}/queue/ yourself. End with exactly one last line: READY <id> <lane> <place>, or FAILED <why>.",
        lane = r.lane, size = r.size, words = r.words, confirmed = r.confirmed, id = id_of(&r.words), run = Program::run_line(tools)
    )
}

fn request_file(tools: &Path, id: &str) -> PathBuf {
    tools.join("sessions").join(format!("item-{id}.json"))
}

/// `item run <id>`: the session, in this process; its answer in sessions/item-<id>.answer
fn run(tools: &Path, id: &str) -> Told {
    let Ok(text) = fs::read_to_string(request_file(tools, id)) else { return Told::failed(1, format!("item: no request {id}")) };
    let Ok(r) = serde_json::from_str::<Request>(&text) else { return Told::failed(1, format!("item: request {id} is not readable")) };
    let said_by = SettingsLine::at(tools, &settings_call(&r.lane, &r.size), Pool::Claude);
    let repo = tools.parent().map(Path::to_path_buf).unwrap_or_default();
    let opts = Opts { size: r.size.clone(), settings: Some(Settings::of(&said_by)), ..Opts::default() };
    let end = SessionCmd::start(tools, &repo, &task(&r, tools), "item", opts);
    let line = if end.result.is_empty() { "FAILED no result line".to_string() } else { end.result };
    let _ = fs::write(tools.join("sessions").join(format!("item-{id}.answer")), format!("{line}\n"));
    Told::said(String::new())
}

/// The call: the request kept, the session started in tmux and waited for, its answer printed. `poll`: seconds between looks
pub fn item_on(tools: &Path, tmux: &dyn Tmux, args: &[String], poll: Duration) -> Told {
    let r = match parse(args) {
        Ok(r) => r,
        Err(why) => return Told::failed(1, format!("item: {why}")),
    };
    let id = id_of(&r.words);
    let name = format!("{PREFIX}{id}");
    if tmux.has(&name) {
        return Told::failed(1, format!("item: {name} is already running"));
    }
    let _ = fs::remove_file(tools.join("sessions").join(format!("item-{id}.answer")));
    let wrote = fs::create_dir_all(tools.join("sessions")).and_then(|()| fs::write(request_file(tools, &id), serde_json::to_string(&r).unwrap_or_default()));
    if let Err(why) = wrote {
        return Told::failed(1, format!("item: {why}"));
    }
    tmux.start(&name, &format!("{} item run {id}", Program::run_line(tools)));
    while tmux.has(&name) {
        sleep(poll);
    }
    match fs::read_to_string(tools.join("sessions").join(format!("item-{id}.answer"))) {
        Ok(answer) => Told::said(answer),
        Err(_) => Told::failed(1, format!("item: {name} ended with no answer")),
    }
}

/// `prw-dev run item ...`: what the call said; its exit status (1 refused or no answer)
pub fn main(tools: &Path, args: &[String]) -> i32 {
    match args {
        [word, id] if word == "run" => run(tools, id).print(),
        _ => item_on(tools, &RealTmux, args, Duration::from_secs(3)).print(),
    }
}
