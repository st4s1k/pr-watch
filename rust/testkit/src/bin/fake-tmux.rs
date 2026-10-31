//! The fake tmux: writes its arguments as one JSON line at the end of `FAKE_TMUX_LOG`. The file `FAKE_TMUX_SESSIONS`
//! is its one server: a line per session, `<name><TAB><what its screen shows>`; no file, no server. `list-sessions`
//! prints the names, `capture-pane` the screen of the session `-t` names, `kill-server` takes the file away.
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::process::ExitCode;

use serde_json::Value;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(log) = std::env::var_os("FAKE_TMUX_LOG") {
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(log) {
            let _ = file.write_all(format!("{}\n", Value::from(args.clone())).as_bytes());
        }
    }
    let file = std::env::var_os("FAKE_TMUX_SESSIONS").unwrap_or_default();
    let Ok(sessions) = fs::read_to_string(&file) else {
        eprintln!("no server running on /tmp/fake-tmux");
        return ExitCode::from(1);
    };
    let rows: Vec<(&str, &str)> = sessions
        .lines()
        .map(|line| line.split_once('\t').unwrap_or((line, "")))
        .collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words
        .iter()
        .find(|word| !word.starts_with('-') && **word != "pr-watch")
    {
        Some(&"list-sessions") => rows.iter().for_each(|(name, _)| println!("{name}")),
        Some(&"capture-pane") => {
            let target = words
                .iter()
                .skip_while(|word| **word != "-t")
                .nth(1)
                .map_or("", |name| {
                    name.trim_start_matches('=').trim_end_matches(':')
                });
            rows.iter()
                .filter(|(name, _)| *name == target)
                .for_each(|(_, screen)| println!("{screen}"));
        }
        Some(&"kill-server") => {
            let _ = fs::remove_file(&file);
        }
        _ => {}
    }
    ExitCode::SUCCESS
}
