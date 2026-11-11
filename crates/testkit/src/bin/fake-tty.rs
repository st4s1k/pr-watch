//! The fake terminal program, in place of claude where a test needs a session's screen. It says `ready`, then reads
//! lines: `size` answers `size <cols>x<rows>`, `quit` ends it, any other line is appended to the file in
//! `FAKE_TTY_LOG` and answered `got: <line>`; `paint` draws one line of every color and style a screen has. With `FAKE_TTY_ARGS` set, it first appends one JSON line there with
//! how it was started: its `args`, its folder as `cwd` and the `env` that matters to a session. Started as
//! `claude -p <prompt> ...` (a one-off turn) it answers with the text of the file in `FAKE_CLAUDE_ANSWER` and ends.
use std::io::{BufRead, Write};

const ENV: [&str; 5] = [
    "DOCKER_HOST",
    "DOCKER_CONFIG",
    "PATH",
    "GH_HOST",
    "PR_WATCH_BACKGROUND",
];

/// One line for each kind of look: the 16 colors, a 256-color and an RGB one, and each style.
const PAINT: &str = "\x1b[31mred\x1b[0m \x1b[92mbright-green\x1b[0m \x1b[44mblue-ground\x1b[0m \x1b[38;5;208morange256\x1b[0m \
\x1b[38;2;1;2;3mrgb\x1b[0m \x1b[48;2;250;240;230mrgb-ground\x1b[0m\r\n\
\x1b[1mbold\x1b[0m \x1b[2mdim\x1b[0m \x1b[3mitalic\x1b[0m \x1b[4munder\x1b[0m \x1b[7minverse\x1b[0m \x1b[1;7;31mred-inverse\x1b[0m\r\n";

/// `claude plugin install|uninstall <name> ...`: the plugin listed in (or taken out of) `~/.claude/plugins/
/// installed_plugins.json`, as Claude Code keeps it; `marketplace add` and the rest just succeed.
fn plugin(arguments: &[String]) {
    let (Some(word), Some(name)) = (arguments.first(), arguments.get(1)) else {
        return;
    };
    let Some(home) = std::env::var_os("HOME") else {
        return;
    };
    let file = std::path::Path::new(&home).join(".claude/plugins/installed_plugins.json");
    let mut kept: serde_json::Value = std::fs::read_to_string(&file)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_else(|| serde_json::json!({"plugins": {}}));
    match word.as_str() {
        "install" => kept["plugins"][name.as_str()] = serde_json::json!([{"scope": "user"}]),
        "uninstall" => {
            kept["plugins"]
                .as_object_mut()
                .map(|plugins| plugins.remove(name.as_str()));
        }
        _ => return,
    }
    let _ = std::fs::create_dir_all(file.parent().unwrap());
    let _ = std::fs::write(&file, kept.to_string());
}

/// Every start, whatever it is for, is one JSON line in `$HOME/claude-starts.jsonl`: its first word and the telemetry
/// variables it got (`null` when unset).
fn log_start(arguments: &[String]) {
    let Some(home) = std::env::var_os("HOME") else {
        return;
    };
    let got: serde_json::Map<String, serde_json::Value> = testkit::QUIET_NAMES
        .iter()
        .map(|name| (name.to_string(), std::env::var(name).ok().into()))
        .collect();
    let line = serde_json::json!({"first": arguments.first(), "env": got});
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(std::path::Path::new(&home).join("claude-starts.jsonl"))
    {
        let _ = writeln!(file, "{line}");
    }
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    log_start(&arguments);
    if arguments.first().is_some_and(|word| word == "plugin") {
        return plugin(&arguments[1..]);
    }
    if arguments.starts_with(&["auth".to_string(), "status".to_string()]) {
        // `claude auth status`: logged in unless FAKE_CLAUDE_LOGGED_OUT is set. Like the real one, it cannot run in a
        // folder that no longer exists.
        if std::env::current_dir().is_err() {
            eprintln!("The current directory no longer exists");
            std::process::exit(1);
        }
        let out = std::env::var_os("FAKE_CLAUDE_LOGGED_OUT").is_some();
        println!("{{\"loggedIn\": {}}}", !out);
        return;
    }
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
    if arguments.first().is_some_and(|word| word == "-p") {
        let answer = std::env::var_os("FAKE_CLAUDE_ANSWER")
            .and_then(|file| std::fs::read_to_string(file).ok());
        print!("{}", answer.unwrap_or_default());
        return;
    }
    println!("ready");
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        match line.as_str() {
            "quit" => return,
            "paint" => print!("{PAINT}"),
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
