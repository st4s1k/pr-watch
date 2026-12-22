use std::fs;
use std::process::ExitCode;

use serde_json::Value;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(log) = std::env::var_os("FAKE_LAUNCHCTL_LOG") {
        testprograms::LineLog::at(log)
            .append(Value::from(args.clone()))
            .unwrap_or_else(|why| panic!("the call log is written: {why}"));
    }
    if args.first().map(String::as_str) != Some("bootout") {
        return ExitCode::SUCCESS;
    }
    let loaded = std::env::var_os("FAKE_LAUNCHCTL_LOADED").unwrap_or_default();
    if fs::remove_file(loaded).is_ok() {
        return ExitCode::SUCCESS;
    }
    eprintln!("Boot-out failed: 3: No such process");
    ExitCode::from(3)
}
