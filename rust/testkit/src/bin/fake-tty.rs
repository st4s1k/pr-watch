//! The fake terminal program, in place of claude where a test needs a session's screen. It says `ready`, then reads
//! lines: `size` answers `size <cols>x<rows>`, `quit` ends it, any other line is appended to the file in
//! `FAKE_TTY_LOG` and answered `got: <line>`. With `FAKE_TTY_ARGS` set, it first appends one JSON line there with
//! how it was started: its `args`, its folder as `cwd` and the `env` that matters to a session.
use std::io::{BufRead, Write};

const ENV: [&str; 5] = [
    "DOCKER_HOST",
    "DOCKER_CONFIG",
    "PATH",
    "GH_HOST",
    "PR_WATCH_BACKGROUND",
];

fn main() {
    if let Some(file) = std::env::var_os("FAKE_TTY_ARGS") {
        let env: serde_json::Map<String, serde_json::Value> = ENV
            .iter()
            .filter_map(|name| Some((name.to_string(), std::env::var(name).ok()?.into())))
            .collect();
        let started = serde_json::json!({
            "args": std::env::args().skip(1).collect::<Vec<_>>(),
            "cwd": std::env::current_dir().ok(),
            "env": env,
        });
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(file)
        {
            let _ = writeln!(file, "{started}");
        }
    }
    println!("ready");
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        match line.as_str() {
            "quit" => return,
            "size" => {
                let (cols, rows) = crossterm::terminal::size().unwrap_or((0, 0));
                println!("size {cols}x{rows}");
            }
            _ => {
                if let Some(log) = std::env::var_os("FAKE_TTY_LOG") {
                    if let Ok(mut file) = std::fs::OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(log)
                    {
                        let _ = writeln!(file, "{line}");
                    }
                }
                println!("got: {line}");
            }
        }
    }
}
