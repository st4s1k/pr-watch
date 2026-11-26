use std::io::{BufRead, Write};

const ENV: [&str; 5] = [
    "DOCKER_HOST",
    "DOCKER_CONFIG",
    "PATH",
    "GH_HOST",
    "PR_WATCH_BACKGROUND",
];

const PAINT: &str = "\x1b[31mred\x1b[0m \x1b[92mbright-green\x1b[0m \x1b[44mblue-ground\x1b[0m \x1b[38;5;208morange256\x1b[0m \
\x1b[38;2;1;2;3mrgb\x1b[0m \x1b[48;2;250;240;230mrgb-ground\x1b[0m\r\n\
\x1b[1mbold\x1b[0m \x1b[2mdim\x1b[0m \x1b[3mitalic\x1b[0m \x1b[4munder\x1b[0m \x1b[7minverse\x1b[0m \x1b[1;7;31mred-inverse\x1b[0m\r\n";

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
    if arguments.starts_with(&["auth".to_string(), "status".to_string()]) {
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
    if let Some(saying) = hangup {
        let _ = saying.join();
    }
}

#[allow(clippy::disallowed_methods)]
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

#[cfg(unix)]
#[allow(clippy::disallowed_methods)]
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
