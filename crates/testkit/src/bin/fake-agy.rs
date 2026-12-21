use std::io::{BufRead, Write};
use std::process::ExitCode;

const DEFAULT_MODELS: &str = "\
gemini-4-neon-high\tGemini 4 Neon (High)\n\
gemini-4-neon-xhigh\tGemini 4 Neon (XHigh)\n\
gemini-4-neon-medium\tGemini 4 Neon (Medium)\n\
gemini-4-neon-low\tGemini 4 Neon (Low)\n\
gemini-4-carbon-high\tGemini 4 Carbon (High)\n\
gemini-4-carbon-medium\tGemini 4 Carbon (Medium)\n\
gemini-4-carbon-low\tGemini 4 Carbon (Low)\n\
gemini-4-hydrogen-high\tGemini 4 Hydrogen (High)\n\
gemini-pro-orchestrator-neon\tOrchestrator (Neon)\n\
gemini-pro-orchestrator\tOrchestrator (Carbon)\n\
claude-opus-5-5-high\tClaude Opus 5.5 (High)\n\
claude-sonnet-5-5-high\tClaude Sonnet 5.5 (High)\n";

const DEFAULT_USAGE: &str = r#"{"command":{"data":{"groups":[{"name":"Gemini Models","description":"Gemini","buckets":[{"id":"gemini-weekly","name":"Weekly","window":"7d","remaining_fraction":0.89,"reset_time":"2026-12-10T00:00:00Z"},{"id":"gemini-5h","name":"5-hour","window":"5h","remaining_fraction":0.93,"reset_time":"2026-12-05T10:00:00Z"}]}]}}}"#;

const ENV: [&str; 5] = [
    "DOCKER_HOST",
    "DOCKER_CONFIG",
    "PATH",
    "GH_HOST",
    "PR_WATCH_BACKGROUND",
];

fn log_agy_call(arguments: &[String]) {
    if let Ok(log) = std::env::var("FAKE_AGY_LOG") {
        let folder = std::env::current_dir().unwrap_or_default();
        let call: Vec<String> = std::iter::once(folder.display().to_string())
            .chain(arguments.iter().cloned())
            .collect();
        let _ = testkit::LineLog::at(log).append(serde_json::json!(call));
    }
}

fn log_tty_args(arguments: &[String]) {
    if let Some(file) = std::env::var_os("FAKE_TTY_ARGS") {
        let env: serde_json::Map<String, serde_json::Value> = ENV
            .iter()
            .filter_map(|name| Some((name.to_string(), std::env::var(name).ok()?.into())))
            .collect();
        let started = serde_json::json!({
            "program": "agy",
            "args": arguments,
            "cwd": std::env::current_dir().ok(),
            "env": env,
        });
        let _ = testkit::LineLog::at(file).append(started);
    }
}

fn logged_out() -> bool {
    std::env::var_os("FAKE_AGY_LOGGED_OUT").is_some_and(|value| !value.is_empty())
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    log_agy_call(&arguments);
    if arguments == ["acp", "--login"] {
        print!("Open this URL to sign in:\r\n");
        print!("https://accounts.google.com/o/oauth2/v2/auth?client_id=test-agy\r\n");
        print!("Paste verification code: ");
        let _ = std::io::stdout().flush();
        let mut line = String::new();
        let _ = std::io::stdin().lock().read_line(&mut line);
        if line.trim_end_matches(['\r', '\n']) == "agy-code-456" {
            print!("Signed in\r\n");
            return ExitCode::SUCCESS;
        }
        print!("Bad code\r\n");
        return ExitCode::from(1);
    }
    if arguments.first().is_some_and(|word| word == "--version") {
        println!("1.5.24");
        return ExitCode::SUCCESS;
    }
    if arguments.first().is_some_and(|word| word == "models") {
        if logged_out() {
            eprintln!("Authentication required. Run agy to sign in.");
            return ExitCode::from(1);
        }
        let text = std::env::var_os("FAKE_AGY_MODELS")
            .and_then(|file| std::fs::read_to_string(file).ok())
            .unwrap_or_else(|| DEFAULT_MODELS.into());
        print!("{text}");
        return ExitCode::SUCCESS;
    }
    if arguments.first().is_some_and(|word| word == "usage") {
        if logged_out() {
            eprintln!("Authentication required. Run agy to sign in.");
            return ExitCode::from(1);
        }
        let text = std::env::var_os("FAKE_AGY_USAGE")
            .and_then(|file| std::fs::read_to_string(file).ok())
            .unwrap_or_else(|| DEFAULT_USAGE.into());
        print!("{text}");
        return ExitCode::SUCCESS;
    }
    log_tty_args(&arguments);
    if arguments.first().is_some_and(|word| word == "-p") {
        let answer =
            std::env::var_os("FAKE_AGY_ANSWER").and_then(|file| std::fs::read_to_string(file).ok());
        print!("{}", answer.unwrap_or_default());
        return ExitCode::SUCCESS;
    }
    if let Ok(path) = std::env::var("FAKE_AGY_SCRIPT") {
        if let Ok(script) = std::fs::read_to_string(path) {
            let code = testkit::Script::run("fake agy", &script);
            if code != 0 {
                return ExitCode::from(u8::try_from(code).unwrap_or(1));
            }
        }
    }
    println!("ready");
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        if line == "quit" {
            return ExitCode::SUCCESS;
        }
        if let Some(log) = std::env::var_os("FAKE_TTY_LOG") {
            let _ = testkit::LineLog::at(log).append(&line);
        }
        println!("got: {line}");
    }
    ExitCode::SUCCESS
}
