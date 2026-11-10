//! Starts every program the tests start once, before the first test: the system checks a new program at its first
//! start (macOS: up to 40 s on a loaded Mac), and that wait must not fall inside a test's time limit. It starts each
//! program of its own folder with `--version` in an empty HOME, and ends it at once: the start is the check.
#![allow(clippy::disallowed_methods)] // the test kit runs the fakes and the real programs

use std::env;
use std::fs;
use std::process::{Command, Stdio};

const WARM: [&str; 3] = ["fake-", "prw", "pr-watch-session"];

fn main() {
    let folder = env::current_exe()
        .expect("own path")
        .parent()
        .expect("own folder")
        .to_path_buf();
    let home = env::temp_dir().join(format!("prw-warm-{}", std::process::id()));
    fs::create_dir_all(&home).expect("an empty home");
    let mut started = 0;
    for entry in fs::read_dir(&folder).expect("the target folder").flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_program = entry.path().is_file() && !name.contains('.') && name != "warm-fakes";
        if !is_program || !WARM.iter().any(|start| name.starts_with(start)) {
            continue;
        }
        // spawn returns once the system let the program start: that is the wait this program pays
        if let Ok(mut child) = Command::new(entry.path())
            .arg("--version")
            .env_clear()
            .env("HOME", &home)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            let _ = child.kill();
            let _ = child.wait();
            started += 1;
        }
    }
    let _ = fs::remove_dir_all(&home);
    println!("warmed {started} programs");
}
