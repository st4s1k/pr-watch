#![forbid(unsafe_code)]
use prw_cargo_slot::call::Call;
use prw_cargo_slot::slots::Slots;
use std::ffi::OsString;
use std::os::unix::process::CommandExt;
use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let Some((program, rest)) = args.split_first() else {
        eprintln!("usage: prw-cargo-slot <rustc> [args...]");
        return ExitCode::from(2);
    };
    let mut command = Command::new(program);
    command.args(rest);
    if !(Call { args: rest }).asks() {
        if let Some(slot) = Slots::here().take() {
            command.stdin(slot);
        }
    }
    let why = command.exec();
    eprintln!(
        "prw-cargo-slot: cannot run {}: {why}",
        program.to_string_lossy()
    );
    ExitCode::from(127)
}
