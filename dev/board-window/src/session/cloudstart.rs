use crate::ship::process::Process;
use prw_core::cli::runcommand::RunCommand;
use prw_core::cli::Cli;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

const LINES: usize = 3;
const WIDTH: usize = 300;
const SCRIPT: &str = "/usr/bin/script";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StartEnd {
    Exit(i32),
    TimedOut(u64),
}

#[derive(Clone, Debug, PartialEq)]
pub struct CloudStart {
    pub said: String,
    pub ended: StartEnd,
}

impl CloudStart {
    pub fn said(text: &str) -> Self {
        Self {
            said: text.to_string(),
            ended: StartEnd::Exit(0),
        }
    }

    pub fn run(claude: &Path, task: &str, dir: &Path, limit: Duration) -> Self {
        let args = Cli::Claude.provider().command(&RunCommand::Cloud {
            program: claude,
            task,
        });
        if args.is_empty() {
            return Self::said("cloud builds are not supported on this provider");
        }
        let Some((program, rest)) = args.split_first() else {
            return Self::said("cloud builds have no command");
        };
        if claude.components().count() > 1 && !claude.is_file() {
            return Self {
                said: format!("could not run {}: not found", claude.display()),
                ended: StartEnd::Exit(1),
            };
        }
        let mut start = Command::new(SCRIPT);
        start
            .args(["-q", "/dev/null"])
            .arg(program)
            .args(rest)
            .current_dir(dir);
        match Process::output_within(&mut start, limit) {
            Ok(Some(ran)) => Self {
                said: Self::plain(&format!(
                    "{}{}",
                    String::from_utf8_lossy(&ran.stdout),
                    String::from_utf8_lossy(&ran.stderr)
                )),
                ended: StartEnd::Exit(ran.status.code().unwrap_or(-1)),
            },
            Ok(None) => Self {
                said: String::new(),
                ended: StartEnd::TimedOut(limit.as_secs()),
            },
            Err(e) => Self {
                said: format!("could not run {}: {e}", claude.display()),
                ended: StartEnd::Exit(-1),
            },
        }
    }

    pub fn words(&self) -> String {
        let lines: Vec<&str> = self
            .said
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .take(LINES)
            .collect();
        let text: String = lines.join(" / ").chars().take(WIDTH).collect();
        match (text.is_empty(), self.ended) {
            (true, StartEnd::TimedOut(secs)) => format!("timed out after {secs} s, no output"),
            (true, StartEnd::Exit(code)) => format!("the CLI printed nothing, exit {code}"),
            (false, StartEnd::TimedOut(secs)) => format!("{text} (timed out after {secs} s)"),
            (false, StartEnd::Exit(0)) => text,
            (false, StartEnd::Exit(code)) => format!("{text} (exit {code})"),
        }
    }

    pub fn names_app(&self) -> bool {
        self.said.to_lowercase().contains("github app")
    }

    fn plain(raw: &str) -> String {
        let mut out = String::new();
        let mut chars = raw.chars();
        while let Some(c) = chars.next() {
            match c {
                '\u{1b}' => Self::skip_escape(&mut chars),
                '\u{8}' => drop(out.pop()),
                '\n' | '\t' => out.push(c),
                c if c.is_control() => {}
                c => out.push(c),
            }
        }
        out
    }

    fn skip_escape(chars: &mut std::str::Chars) {
        match chars.next() {
            Some('[') => {
                for c in chars.by_ref() {
                    if ('\u{40}'..='\u{7e}').contains(&c) {
                        break;
                    }
                }
            }
            Some(']') => {
                let mut last = ' ';
                for c in chars.by_ref() {
                    if c == '\u{7}' || (last == '\u{1b}' && c == '\\') {
                        break;
                    }
                    last = c;
                }
            }
            Some('(' | ')') => {
                chars.next();
            }
            _ => {}
        }
    }
}
