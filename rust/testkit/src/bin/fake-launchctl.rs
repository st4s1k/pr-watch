//! The fake launchctl: writes its arguments as one JSON line at the end of `FAKE_LAUNCHCTL_LOG`. `bootout` ends well
//! while the file `FAKE_LAUNCHCTL_LOADED` names exists (it takes the file away: the job is not loaded any more), else
//! says the job is not there and exits 3, as launchd does. Every other word ends well and does nothing.
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::process::ExitCode;

use serde_json::Value;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(log) = std::env::var_os("FAKE_LAUNCHCTL_LOG") {
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(log) {
            let _ = file.write_all(format!("{}\n", Value::from(args.clone())).as_bytes());
        }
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
