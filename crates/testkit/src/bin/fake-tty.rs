//! The fake terminal program, in place of claude where a test needs a session's screen. It says `ready`, then reads
//! lines: `size` answers `size <cols>x<rows>`, `quit` ends it, any other line is appended to the file in
//! `FAKE_TTY_LOG` and answered `got: <line>`; `paint` draws one line of every color and style a screen has. With `FAKE_TTY_ARGS` set, it first appends one JSON line there with
//! how it was started: its `args`, its folder as `cwd` and the `env` that matters to a session. Started as
//! `claude -p <prompt> ...` (a one-off turn) it answers with the text of the file in `FAKE_CLAUDE_ANSWER` and ends.
//! With `FAKE_TTY_END_WORD` set to prw's path, a hangup (its host closes it) makes it say its end word first, as
//! claude's SessionEnd hook does: `prw event <its session> end`, then one line `said end` in `FAKE_TTY_LOG`.
//! Started with a prompt after its `--settings <json>` pair, it first runs that settings' UserPromptSubmit hook for it,
//! as Claude Code does for a first prompt, unless `FAKE_TTY_HELD` equals its `PR_WATCH_BACKGROUND` (a session): a dialog
//! (the folder's trust) holds that start before any prompt is heard.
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
    hear_first_prompt(&arguments);
    let hangup = end_word_on_hangup();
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
                log_line(&line);
                println!("got: {line}");
            }
        }
    }
    // its terminal is gone: the end word is said before it ends
    if let Some(saying) = hangup {
        let _ = saying.join();
    }
}

/// The first prompt, when the arguments end with one after the `--settings <json>` pair: runs the hook of that settings'
/// `UserPromptSubmit` (`"<prw>" event <id> prompt`) with `{"prompt": <word>}` on its stdin.
#[allow(clippy::disallowed_methods)] // the test kit runs the fakes and the real programs
fn hear_first_prompt(arguments: &[String]) {
    let held = std::env::var("FAKE_TTY_HELD").ok();
    if held.is_some() && held == std::env::var("PR_WATCH_BACKGROUND").ok() {
        return;
    }
    let Some(at) = arguments.iter().position(|word| word == "--settings") else {
        return;
    };
    let (Some(settings), Some(prompt)) = (arguments.get(at + 1), arguments.get(at + 2)) else {
        return;
    };
    let settings: serde_json::Value = serde_json::from_str(settings).unwrap_or_default();
    let hook = settings["hooks"]["UserPromptSubmit"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap_or_default();
    let Some((program, words)) = hook.strip_prefix('"').and_then(|rest| rest.split_once('"'))
    else {
        return;
    };
    let spawned = std::process::Command::new(program)
        .args(words.split_whitespace())
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .spawn();
    if let Ok(mut child) = spawned {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = writeln!(stdin, "{}", serde_json::json!({"prompt": prompt}));
        }
        let _ = child.wait();
    }
}

/// Appends `line` to the file in `FAKE_TTY_LOG`, if one is set.
fn log_line(line: &str) {
    let Some(log) = std::env::var_os("FAKE_TTY_LOG") else {
        return;
    };
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)
    {
        let _ = writeln!(file, "{line}");
    }
}

/// With `FAKE_TTY_END_WORD` set: waits for the hangup in a thread of its own, says the end word, then ends.
#[cfg(unix)]
#[allow(clippy::disallowed_methods)] // the test kit runs the fakes and the real programs
fn end_word_on_hangup() -> Option<std::thread::JoinHandle<()>> {
    use tokio::signal::unix::{signal, SignalKind};
    let prw = std::env::var_os("FAKE_TTY_END_WORD")?;
    let session = std::env::var("PR_WATCH_BACKGROUND").ok()?;
    Some(std::thread::spawn(move || {
        let waits = tokio::runtime::Builder::new_current_thread()
            .enable_io()
            .build()
            .expect("a runtime for the hangup");
        waits.block_on(async {
            signal(SignalKind::hangup())
                .expect("the hangup signal")
                .recv()
                .await;
        });
        let _ = std::process::Command::new(prw)
            .args(["event", &session, "end"])
            // the hook gives its JSON on stdin; none here, and never the terminal
            .stdin(std::process::Stdio::null())
            .status();
        log_line("said end");
        std::process::exit(0);
    }))
}

#[cfg(not(unix))]
fn end_word_on_hangup() -> Option<std::thread::JoinHandle<()>> {
    None
}
