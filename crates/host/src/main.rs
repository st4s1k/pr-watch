//! PR Watch Session (`pr-watch-session`): one process per session. Everything it does is prw-core's session module;
//! this file is its own binary only so Task Manager and the process list show the right name.
use std::process::ExitCode;

fn main() -> ExitCode {
    let raw: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    prw_core::session::host::run(&raw)
}
