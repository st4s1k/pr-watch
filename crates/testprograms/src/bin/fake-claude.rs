use std::io::Write;
use std::process::{Command, ExitCode, Stdio};

fn main() -> ExitCode {
    if let Ok(log) = std::env::var("FAKE_CLAUDE_LOG") {
        let folder = std::env::current_dir().unwrap_or_default();
        let call: Vec<String> = std::iter::once(folder.display().to_string())
            .chain(std::env::args().skip(1))
            .collect();
        if let Err(why) = testprograms::LineLog::at(log).append(serde_json::json!(call)) {
            eprintln!("fake claude: the call log is not written: {why}");
            return ExitCode::from(2);
        }
    }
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
            .unwrap_or_else(|why| panic!("prw starts: {why}"));
        if let Some(mut stdin) = child.stdin.take() {
            if let Err(why) = stdin.write_all(input.as_bytes()) {
                if why.kind() != std::io::ErrorKind::BrokenPipe {
                    eprintln!("fake claude: stdin write failed: {why}");
                }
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
    ExitCode::from(u8::try_from(exit).unwrap_or(1))
}
