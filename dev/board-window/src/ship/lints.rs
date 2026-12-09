use super::warning::Warning;
use crate::error::IoAt;
use crate::program::{Program, PROGRAM};
use crate::Error;
use std::path::Path;
use std::process::{Command, Stdio};

pub const ARGS: &str = "<workspace folder>...";
pub const HELP: &str = "clippy on each folder that holds a Cargo.toml: every warning fails. The folder . (the repo root) also runs the dev clippy. unwrap and expect under a tests/ folder are not counted. Exit 0 every folder passes, 1 not, 2 a wrong call.";

pub struct Lints;

impl Lints {
    pub const STEP: &'static str = "clippy";
    pub const ARGS: [&'static str; 3] = ["clippy", "--all-targets", "--message-format=json"];
    pub const DEV_STEP: &'static str = "dev clippy";
    pub const DEV_ARGS: [&'static str; 9] = [
        "clippy",
        "-p",
        "prw-window",
        "-p",
        "prw",
        "--all-targets",
        "--features",
        "dev",
        "--message-format=json",
    ];

    pub fn command_line() -> String {
        format!("{{TOOLS}}/{PROGRAM} run lints")
    }

    pub fn verdict(output: &str, passed: bool) -> Vec<String> {
        if !passed {
            return Self::errors(output);
        }
        Warning::all(output)
            .into_iter()
            .map(|w| format!("warning: {} {}:{}", w.lint, w.file, w.line))
            .collect()
    }

    fn errors(output: &str) -> Vec<String> {
        let said: Vec<String> = output
            .lines()
            .filter_map(|line| match Warning::message(line) {
                Some(message) if message["level"] == "error" => message["rendered"]
                    .as_str()
                    .map(|text| text.trim_end().to_string()),
                Some(_) => None,
                None => (!line.starts_with('{')).then(|| line.to_string()),
            })
            .collect();
        if said.is_empty() {
            vec!["cargo clippy failed".to_string()]
        } else {
            said
        }
    }

    fn run(folder: &Path) -> Result<Vec<String>, Error> {
        let mut bad = Self::clippy(folder, &Self::ARGS)?;
        if folder.as_os_str() == "." {
            for line in Self::clippy(folder, &Self::DEV_ARGS)? {
                if !bad.contains(&line) {
                    bad.push(line);
                }
            }
        }
        Ok(bad)
    }

    fn clippy(folder: &Path, args: &[&str]) -> Result<Vec<String>, Error> {
        let ran = Command::new(Program::cargo_of_env())
            .args(args)
            .current_dir(folder)
            .stdin(Stdio::null())
            .stderr(Stdio::inherit())
            .output()
            .at(folder.display().to_string())?;
        let output = String::from_utf8_lossy(&ran.stdout);
        Ok(Self::verdict(&output, ran.status.success()))
    }

    pub fn main(args: &[String]) -> i32 {
        if args.is_empty() || args.iter().any(|word| word.starts_with('-')) {
            eprintln!("usage: prw-dev run lints {ARGS}");
            return 2;
        }
        let mut code = 0;
        for folder in args {
            let bad = Self::run(Path::new(folder)).unwrap_or_else(|why| vec![why.to_string()]);
            if bad.is_empty() {
                println!("lints pass: {folder}");
            } else {
                println!("{}\nlints fail: {folder}", bad.join("\n"));
                code = 1;
            }
        }
        code
    }
}
