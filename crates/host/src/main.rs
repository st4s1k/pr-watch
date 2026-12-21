use std::process::ExitCode;

use prw_action::wire::{split_command, Args};
use prw_adapters::session::host::Host;
use prw_adapters::session::hoststart::HostStart;
use prw_types::statedir::StateDir;

fn main() -> ExitCode {
    prw_adapters::handles::Handles::uninherit_std();
    let raw: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let (head, command) = split_command(&raw);
    let Ok(args) = Args::parse(head) else {
        return ExitCode::from(2);
    };
    let Ok(state_dir) = StateDir::find(args.flag("--state-dir")) else {
        return ExitCode::from(2);
    };
    let start = HostStart {
        id: args.words().first().copied(),
        job: args.flag("--job").unwrap_or_default(),
        ticket: args.flag("--ticket").unwrap_or_default(),
        pr: args.flag("--pr").unwrap_or_default(),
        command,
    };
    Host::new(&state_dir).run(&start)
}
