use std::process::ExitCode;

use prw_action::wire::{split_command, Args};
use prw_adapters::session::host::Host;
use prw_adapters::session::hoststart::HostStart;

const USAGE: &str =
    "usage: pr-watch-session <id> [--state-dir <dir>] [--job <job>] [--ticket <key>] [--pr <pr>] -- <command> [args...]";

fn main() -> ExitCode {
    prw_adapters::handles::Handles::uninherit_std();
    let raw: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let (head, command) = split_command(&raw);
    if head
        .iter()
        .any(|arg| matches!(arg.as_str(), "--help" | "-h" | "help"))
        && command.is_empty()
    {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    if matches!(
        head.iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .as_slice(),
        ["--version" | "-V" | "version"]
    ) && command.is_empty()
    {
        println!("pr-watch-session {}", Host::version());
        return ExitCode::SUCCESS;
    }
    let args = match Args::parse(head) {
        Ok(args) => args,
        Err(why) => {
            eprintln!("pr-watch-session: {why}");
            return ExitCode::from(2);
        }
    };
    let state_dir = match args.state_dir() {
        Ok(dir) => dir,
        Err(why) => {
            eprintln!("pr-watch-session: {why}");
            return ExitCode::from(2);
        }
    };
    let start = HostStart {
        id: args.words().first().copied(),
        job: args.flag("--job").unwrap_or_default(),
        ticket: args.flag("--ticket").unwrap_or_default(),
        pr: args.flag("--pr").unwrap_or_default(),
        command,
    };
    Host::enable_child_subreaper();
    Host::new(&state_dir).run(&start)
}
