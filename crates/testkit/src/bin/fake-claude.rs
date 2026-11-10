//! The fake claude: plays the script file named as its argument, one line each. `prw <words>` runs `PRW_BIN` with
//! the words; `hook <words> -- <text>` the same, with the text on stdin (a hook's JSON). Every line's exit code is
//! printed as `<code> <line>`; the last line that failed gives this program's exit code.
#![allow(clippy::disallowed_methods)] // the test kit runs the fakes and the real programs
use std::io::Write;
use std::process::{Command, ExitCode, Stdio};

fn main() -> ExitCode {
    let script = std::env::args()
        .nth(1)
        .and_then(|path| std::fs::read_to_string(path).ok())
        .unwrap_or_default();
    let prw = std::env::var("PRW_BIN").unwrap_or_else(|_| "prw".into());
    let mut exit = 0;
    for line in script
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
    {
        let (words, input) = match line.split_once(" -- ") {
            Some((words, input)) => (words, input),
            None => (line, ""),
        };
        let mut words = words.split_whitespace();
        if !matches!(words.next(), Some("prw" | "hook")) {
            eprintln!("fake claude: not a script line: {line}");
            return ExitCode::from(2);
        }
        let mut child = Command::new(&prw)
            .args(words)
            .stdin(Stdio::piped())
            .spawn()
            .expect("prw starts");
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(input.as_bytes());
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
    ExitCode::from(u8::try_from(exit).unwrap_or(1))
}
