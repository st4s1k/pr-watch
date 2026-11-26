use crate::nowindow::NoWindow;
use fancy_regex::{Regex, RegexBuilder};
use serde_json::Value;
use std::io::Read;
use std::sync::LazyLock;

const TOOLS: [&str; 2] = ["Bash", "Monitor"];
const PLACE: &str = r"(?:^|[;&|(){}`\n!]|\$\()";
const LEAD: &str = r"(?:\s*(?:then|do|else|if|while|until|time|nohup|sudo|command|exec|env|xargs|\w+=\S*|-\S+|\d+)(?=\s))*";

static NAMED: LazyLock<Regex> = LazyLock::new(|| ScreenGuard::rx("NSWindow|NSApplication"));
static HEREDOC: LazyLock<Regex> = LazyLock::new(|| {
    ScreenGuard::rx(r#"(?m)((?<!<)<<-?\s*(['"]?)(\w+)\2[^\n]*\n)[\s\S]*?(?:^\t*\3[ \t]*$|\z)"#)
});
static INNER: LazyLock<Regex> = LazyLock::new(|| {
    ScreenGuard::rx(
        r#"(?:\b(?:ba|z)?sh(?:\s+-\w+)*\s+-\w*c|\beval)\s+(?:'([^']*)'|"((?:\\.|[^"\\])*)")"#,
    )
});
static QUOTED: LazyLock<Regex> = LazyLock::new(|| ScreenGuard::rx(r#""(?:\\.|[^"\\])*"|'[^']*'"#));
static COMMENT: LazyLock<Regex> = LazyLock::new(|| ScreenGuard::rx(r"(?m)(^|\s)#.*$"));
static RUNS: LazyLock<Regex> = LazyLock::new(|| {
    ScreenGuard::rx(&format!(
        r"{PLACE}{LEAD}\s*(?:\S*/)?(open|osascript)(?=\s|$)"
    ))
});
static DOCKER: LazyLock<Regex> = LazyLock::new(|| {
    ScreenGuard::rx(&format!(
        r"{PLACE}{LEAD}\s*(?:\S*/)?docker\s+(?:-\S+\s+)*(run|create)(?=\s|$)"
    ))
});
static WINDOW: LazyLock<Regex> = LazyLock::new(|| {
    let words = NoWindow::WORDS.join("|").replace("-", "\\-");
    ScreenGuard::rx(&format!(
        r"{PLACE}{LEAD}\s*(?:\S*/)?prw-dev(?=\s|$)(?!\s+(?:{words})(?=\s|$))"
    ))
});

pub struct ScreenGuard;

impl ScreenGuard {
    fn rx(pattern: &str) -> Regex {
        RegexBuilder::new(pattern)
            .backtrack_limit(usize::MAX)
            .build()
            .expect("a fixed pattern")
    }

    fn commands(command: &str) -> String {
        let no_heredoc = HEREDOC.replace_all(command, "$1");
        let inner = INNER.replace_all(&no_heredoc, |c: &fancy_regex::Captures| {
            format!("; {} ;", c.get(1).or(c.get(2)).map_or("", |m| m.as_str()))
        });
        let no_quotes = QUOTED.replace_all(&inner, "''");
        COMMENT.replace_all(&no_quotes, "$1").into_owned()
    }

    fn runs(command: &str) -> String {
        let words = Self::commands(command);
        let found = RUNS.captures(&words).ok().flatten();
        found
            .and_then(|c| c.get(1))
            .map_or(String::new(), |m| m.as_str().to_string())
    }

    fn refusal(command: &str) -> String {
        if let Ok(Some(named)) = NAMED.find(command) {
            return format!("Refused: this command names {}, which can put a window on the maintainer's screen; \
    a runner session shows nothing there. To read or change code that names it, use the Read, Grep and \
    Edit tools; for a commit message that names it, write the message with the Write tool into your \
    scratchpad, then git commit -F <that file>.", named.as_str());
        }
        let ran = Self::runs(command);
        if !ran.is_empty() {
            return format!("Refused: {ran} can put a window or an app on the maintainer's screen; a runner session shows \
    nothing there. Check pages and pictures through the tools' \
    `prw-dev run mock`, or write the check down as a note for the maintainer.");
        }
        if WINDOW.is_match(&Self::commands(command)).unwrap_or(false) {
            return "Refused: a bare prw-dev, a folder, open or app starts the dev board's window and puts an icon in the Dock; a build session shows nothing there (the maintainer, 2026-11-14). Run a command: `prw-dev run <command>`.".to_string();
        }
        if DOCKER.is_match(&Self::commands(command)).unwrap_or(false) {
            return "Refused: a build session starts no container of its own (the maintainer, 2026-10-31: an unnamed one ran on and \
    was found). Test on Linux only through `prw-dev run linux-test <your build folder>`: it names the container and \
    always removes it.".to_string();
        }
        String::new()
    }

    pub fn guard(hook: &Value) -> String {
        let Some(hook) = hook.as_object() else {
            return String::new();
        };
        let empty = Value::Object(Default::default());
        let input = hook.get("tool_input").unwrap_or(&empty);
        let Some(input) = input.as_object() else {
            return String::new();
        };
        let tool = hook.get("tool_name").map_or(Some("Bash"), Value::as_str);
        match (input.get("command").and_then(Value::as_str), tool) {
            (Some(command), Some(tool)) if !command.is_empty() && TOOLS.contains(&tool) => {
                Self::refusal(command)
            }
            _ => String::new(),
        }
    }

    pub fn main() -> i32 {
        let mut text = String::new();
        let hook = std::io::stdin()
            .read_to_string(&mut text)
            .ok()
            .and_then(|_| serde_json::from_str::<Value>(&text).ok());
        let why = hook.map_or(String::new(), |h| Self::guard(&h));
        if why.is_empty() {
            return 0;
        }
        eprintln!("{why}");
        2
    }
}
