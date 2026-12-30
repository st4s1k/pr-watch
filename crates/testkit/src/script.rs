use std::io::Write;
use std::process::{Command, Stdio};

pub struct Script;

impl Script {
    pub fn run(who: &str, script: &str) -> i32 {
        let prw = std::env::var("PRW_BIN").unwrap_or_else(|_| "prw".into());
        let mut exit = 0;
        for line in script
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
        {
            let (words, input) = line.split_once(" -- ").unwrap_or((line, ""));
            let mut words = words.split_whitespace();
            if !matches!(words.next(), Some("prw" | "hook")) {
                eprintln!("{who}: not a script line: {line}");
                return 2;
            }
            let Ok(mut child) = Command::new(&prw).args(words).stdin(Stdio::piped()).spawn() else {
                eprintln!("{who}: prw did not start");
                return 2;
            };
            if let Some(mut stdin) = child.stdin.take() {
                match stdin.write_all(input.as_bytes()) {
                    Err(why) if why.kind() != std::io::ErrorKind::BrokenPipe => {
                        eprintln!("{who}: stdin write failed: {why}");
                    }
                    _ => {}
                }
            }
            let code = child
                .wait()
                .ok()
                .and_then(|status| status.code())
                .unwrap_or(-1);
            println!("{code} {line}");
            if code != 0 {
                exit = code;
            }
        }
        exit
    }
}
