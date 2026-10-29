//! prw: PR Watch's own commands, one subcommand each. `libfile` is the first.
mod libfile;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    match args.split_first() {
        Some((command, rest)) if command == "libfile" => libfile::run(rest),
        _ => {
            eprintln!("{}", libfile::USAGE);
            ExitCode::from(2)
        }
    }
}
