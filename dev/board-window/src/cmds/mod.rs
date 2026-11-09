// The devboard's own commands, in Rust (the item "The devboard's usage figures and its own eight commands run in Rust"):
// what a press runs in the window's own process (run.rs's Shell tries `run` first), and what `prw-dev run <command>`
// runs for run-queue.sh, which forwards these names here so hooks and runners change nothing. Each command is the twin of
// the node tool it replaced and writes the same files under the same locks (runner/ts/records.mjs and the others the
// runners still use). The tools' own new Rust commands live here too (overlap). Any other command is run-queue.sh's, which node runs.
pub mod devsetup;
pub mod endsession;
pub mod files;
pub mod gateset;
pub mod groomcheck;
pub mod lanemark;
pub mod overlap;
pub mod restart;
pub mod setsetting;
pub mod sonar;
pub mod sonarscan;
pub mod switches;
pub mod usage;

use std::path::{Path, PathBuf};
use std::process::Command;

/// Each moved command: its name, its arguments and what it does (the words of `prw-dev run help`)
const HELP: [(&str, &str, &str); 16] = [
    ("gate-set", "<json>", "the usage gate's file written whole: its fields now, the json's fields over them, e.g. '{\"mode\":\"auto\"}'."),
    ("lane-mark", "<lane> <kind> <text>", "the devboard's Mark all seen: that lane's mark of that kind kept in state/lane-<lane>.json."),
    ("endsession", "<pid> <session id|runner> [<pid> <session id|runner> ...]", "the devboard's End and Clean up on its Sessions card: each pid ended only while it is still that session."),
    ("set-setting", "<runner|bugs|testfix|tools|refactor> <part> [value] | <groom|docsweep|doctor|triage> <model|effort|source> <value> | keep-logs-days <7 to 365> | by-size <plan|build> <S|M|L|XL> <effort>", "one runner or job setting changed in state/sessions.json (the devboard's presses run it); workflows takes true or false."),
    ("api-credit", "on|off", "the API credit switch of the devboard's Settings: on puts state/api-key.on and starts the dollar count; off takes the flag away."),
    ("antigravity", "on|off", "the Antigravity master switch of the devboard's Settings: on puts state/antigravity.on and ends a refusal wait; off takes the flag away."),
    ("prw-dev", "[restart] [place]", "the devboard opens (one at a time); restart [x,y,w,h]: builds, then opens a new one at that place (Restart to update)."),
    ("board-window", "[restart] [place]", "an old window's name for prw-dev."),
    ("overlap", "<item id | title start>", "each queued or later item, in any lane, that names a file the item names, with the shared files (the dev chat folds them by hand)."),
    ("groom-check", "[tick | tend | add <title>... | sweep [--now | on | off] | start]", "the queue groom's code checks over every lane, parked and later, no model: its flags the model sweep's short list (nothing dropped, nothing asked). tick: the watchdog's call, at most hourly and on a queue change; tend: later or parked items whose needs are done go back, a down runner whose lane holds an item starts; add: whether just-added items need the model; sweep: the model sweep's task when one is due (--now: the weekly one even when none is; off: no sweep is due until on, the code check and tend go on); start: the devboard's Run, the model sweep now in its own tmux session, none while it runs."),
    ("sonar-up", "", "makes sure the local SonarQube (localhost:9000) is up before a scan, starting its stopped Docker container: exit 0 up, 3 it cannot be (one line says why)."),
    ("sonar-rescan", "[--quiet] [--project <key>] [--dir <path>] [--only <a,b>]", "scans origin/main (or a folder) into the local SonarQube and prints the open Reliability, Security and Maintainability counts and the gate; --quiet: the scan only; exit 3: Docker or the server is down, 1: the scan failed."),
    ("git-hooks", "", "the git hooks installed: dev-git-hook linked as commit-msg, pre-commit, pre-push and post-merge in state/git-hooks, and core.hooksPath set to that folder (dev/setup.sh githooks)."),
    ("setup", "[part]...", "this Mac ready to develop from this clone (dev/setup.sh forwards here): the parts work, state, agent, board, hooks, memory, githooks, rust, mirror, sonar, ci, macos, check, or only those named; changes only what is missing, says what it did; exit 0 ready, 1 something still needed, 2 a wrong call."),
    ("release-mirror", "", "copies each release of the company repo that the personal copy lacks: tags and branches first, then notes and files, oldest first (bin/release.sh runs it through git config prwatch.afterRelease)."),
    ("usage", "[--series | --figures | --gate [POINTS] [--cost C] [--running R] | --session SID.. | --since ISO | --calibrate W F WEEK_RESET WINDOW_RESET]", "no argument: the units used, the week in words, per day, the biggest sessions and the builds' share; --series: the week every 15 minutes as JSON, for the devboard's chart; --figures: the Usage card's numbers as JSON; --gate: before a build, exit 2 and the words why when it waits for room (R: what the builds running still spend, C: this build's cost, both in % of the week); --session: the units of those sessions alone; --since: all use since a moment; --calibrate: what /usage says now, W % of the week, F % of the 5 h window and when each resets."),
];

/// Whether `name` is a moved command
pub fn moved(name: &str) -> bool {
    HELP.iter().any(|(n, _, _)| *n == name)
}

/// Runs a moved command with the words after run-queue.sh; none when the command is not one of the moved ones.
/// `board`: the press came from the devboard (queue.log then says "by you, on the board")
pub fn run(tools: &Path, args: &[String], board: bool) -> Option<Result<String, String>> {
    let (name, rest) = args.split_first()?;
    Some(match name.as_str() {
        "gate-set" => gateset::run(tools, rest, board),
        "lane-mark" => lanemark::run(tools, rest),
        "endsession" => endsession::run(rest),
        "set-setting" => setsetting::run(tools, rest, board),
        "api-credit" => switches::api_credit(tools, rest),
        "antigravity" => switches::antigravity(tools, rest),
        "prw-dev" | "board-window" => restart::run(tools, rest),
        "overlap" => overlap::run(tools, rest),
        "groom-check" => groomcheck::run(tools, rest),
        "usage" => usage::run(tools, rest),
        "git-hooks" => crate::githooks::install(tools),
        _ => return None,
    })
}

/// One command's block of the help: the call, then what it does
fn block((name, args, help): &(&str, &str, &str)) -> String {
    format!("prw-dev run {name} {args}\n      {help}")
}

/// The tools folder: PR_WATCH_TOOLS, else the one this program was built in
fn tools_folder() -> Option<PathBuf> {
    std::env::var_os("PR_WATCH_TOOLS").map(PathBuf::from).or_else(|| std::env::current_exe().ok().and_then(|e| crate::bundle::tools_of(&e)))
}

/// `prw-dev run <command> <args>`: a moved command runs here; any other is run-queue.sh's (PRW_DEV_RUN set, so a command
/// handed back is refused, not looped). The exit status: 0 done, 2 a wrong call, 1 failed
pub fn main(args: &[String]) -> i32 {
    let Some(name) = args.first() else {
        println!("{}", HELP.iter().map(block).collect::<Vec<_>>().join("\n"));
        return 2;
    };
    if name == "help" || args.get(1).is_some_and(|a| a == "--help") {
        let shown: Vec<String> = HELP.iter().filter(|(n, _, _)| name == "help" || n == name).map(block).collect();
        println!("{}", shown.join("\n"));
        return 0;
    }
    let handed_back = std::env::var_os("PRW_DEV_RUN").is_some_and(|v| !v.is_empty());
    if !moved(name) && handed_back {
        eprintln!("prw-dev run: no command {name}");
        return 2;
    }
    let Some(tools) = tools_folder() else {
        eprintln!("prw-dev run: no tools folder (set PR_WATCH_TOOLS)");
        return 1;
    };
    match name.as_str() {
        "sonar-up" | "sonar-rescan" => return sonar::main(&tools, args), // they exit 3 when the server cannot be up, which `run` cannot
        "setup" => return devsetup::main(&tools, &args[1..]), // it exits 1 when this Mac still needs something, and 2 on a wrong call
        "release-mirror" => return devsetup::mirror::main(&tools),
        _ => {}
    }
    let board = std::env::var("PRW_BY").is_ok_and(|v| v == "board");
    match run(&tools, args, board) {
        Some(Ok(said)) => {
            if !said.is_empty() {
                println!("{said}");
            }
            0
        }
        Some(Err(why)) => {
            eprintln!("{why}");
            if why.starts_with("usage:") || why.starts_with(usage::gate::WAITS) { 2 } else { 1 } // a build that waits is 2 too
        }
        None => {
            let code = Command::new("bash").arg(tools.join("run-queue.sh")).args(args).env("PRW_DEV_RUN", "1").status();
            code.map_or(1, |s| s.code().unwrap_or(1))
        }
    }
}
