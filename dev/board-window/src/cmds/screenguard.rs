use super::livestream::{AGY_RUN, AGY_SCHEDULE};
use crate::nowindow::NoWindow;
use fancy_regex::{Regex, RegexBuilder};
use serde_json::{json, Value};
use std::io::Read;
use std::sync::LazyLock;

const TOOLS: [&str; 2] = ["Bash", "Monitor"];
const PLACE: &str = r"(?:^|[;&|(){}`\n!]|\$\()";
const LEAD: &str = r"(?:\s*(?:then|do|else|if|while|until|time|nohup|sudo|command|exec|env|xargs|\w+=\S*|-\S+|\d+)(?=\s))*";

static NAMED: LazyLock<Option<Regex>> = LazyLock::new(|| ScreenGuard::rx("NSWindow|NSApplication"));
static HEREDOC: LazyLock<Option<Regex>> = LazyLock::new(|| {
    ScreenGuard::rx(r#"(?m)((?<!<)<<-?\s*(['"]?)(\w+)\2[^\n]*\n)[\s\S]*?(?:^\t*\3[ \t]*$|\z)"#)
});
static INNER: LazyLock<Option<Regex>> = LazyLock::new(|| {
    ScreenGuard::rx(
        r#"(?:\b(?:ba|z)?sh(?:\s+-\w+)*\s+-\w*c|\beval)\s+(?:'([^']*)'|"((?:\\.|[^"\\])*)")"#,
    )
});
static QUOTED: LazyLock<Option<Regex>> =
    LazyLock::new(|| ScreenGuard::rx(r#""(?:\\.|[^"\\])*"|'[^']*'"#));
static COMMENT: LazyLock<Option<Regex>> = LazyLock::new(|| ScreenGuard::rx(r"(?m)(^|\s)#.*$"));
static RUNS: LazyLock<Option<Regex>> = LazyLock::new(|| {
    ScreenGuard::rx(&format!(
        r"{PLACE}{LEAD}\s*(?:\S*/)?(open|osascript)(?=\s|$)"
    ))
});
static DOCKER: LazyLock<Option<Regex>> = LazyLock::new(|| {
    ScreenGuard::rx(&format!(
        r"{PLACE}{LEAD}\s*(?:\S*/)?docker\s+(?:-\S+\s+)*(run|create)(?=\s|$)"
    ))
});
static WINDOW: LazyLock<Option<Regex>> = LazyLock::new(|| {
    let words = NoWindow::WORDS.join("|").replace('-', "\\-");
    ScreenGuard::rx(&format!(
        r"{PLACE}{LEAD}\s*(?:\S*/)?prw-dev(?=\s|$)(?!\s+(?:{words})(?=\s|$))"
    ))
});

pub struct ScreenGuard;

impl ScreenGuard {
    fn rx(pattern: &str) -> Option<Regex> {
        RegexBuilder::new(pattern)
            .backtrack_limit(usize::MAX)
            .build()
            .ok()
    }

    fn commands(command: &str) -> String {
        let no_heredoc = HEREDOC
            .as_ref()
            .map_or(std::borrow::Cow::Borrowed(command), |re| {
                re.replace_all(command, "$1")
            });
        let inner = INNER
            .as_ref()
            .map_or(std::borrow::Cow::Borrowed(no_heredoc.as_ref()), |re| {
                re.replace_all(&no_heredoc, |c: &fancy_regex::Captures| {
                    format!("; {} ;", c.get(1).or(c.get(2)).map_or("", |m| m.as_str()))
                })
            });
        let no_quotes = QUOTED
            .as_ref()
            .map_or(std::borrow::Cow::Borrowed(inner.as_ref()), |re| {
                re.replace_all(&inner, "''")
            });
        COMMENT.as_ref().map_or_else(
            || no_quotes.to_string(),
            |re| re.replace_all(&no_quotes, "$1").into_owned(),
        )
    }

    fn runs(command: &str) -> String {
        let words = Self::commands(command);
        let found = RUNS
            .as_ref()
            .and_then(|re| re.captures(&words).ok().flatten());
        found
            .and_then(|c| c.get(1))
            .map_or(String::new(), |m| m.as_str().to_string())
    }

    fn refusal(command: &str) -> String {
        if let Some(named) = NAMED
            .as_ref()
            .and_then(|re| re.find(command).ok().flatten())
        {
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
        if WINDOW
            .as_ref()
            .is_some_and(|re| re.is_match(&Self::commands(command)).unwrap_or(false))
        {
            return "Refused: a bare prw-dev, a folder, open or app starts the dev board's window and puts an icon in the Dock; a build session shows nothing there (the maintainer, 2026-11-14). Run a command: `prw-dev run <command>`.".to_string();
        }
        if DOCKER
            .as_ref()
            .is_some_and(|re| re.is_match(&Self::commands(command)).unwrap_or(false))
        {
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
        let empty = Value::Object(serde_json::Map::new());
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

    pub fn is_agy_payload(hook: &Value) -> bool {
        hook.as_object().is_some_and(|obj| {
            obj.contains_key("toolCall")
                || obj.contains_key("hookEventName")
                || obj.contains_key("conversationId")
        })
    }

    pub fn guard_agy(hook: &Value) -> String {
        let Some(hook) = hook.as_object() else {
            return "Refused: screenguard could not read the hook payload.".to_string();
        };
        let Some(call) = hook.get("toolCall").and_then(Value::as_object) else {
            return "Refused: screenguard payload is missing toolCall.".to_string();
        };
        let Some(name) = call
            .get("name")
            .and_then(Value::as_str)
            .filter(|name| !name.is_empty())
        else {
            return "Refused: screenguard payload is missing toolCall.name.".to_string();
        };
        if name == AGY_SCHEDULE {
            return "Refused: a runner session sets no timers or schedules.".to_string();
        }
        if name == AGY_RUN {
            let Some(args) = call.get("args").and_then(Value::as_object) else {
                return "Refused: screenguard payload is missing toolCall.args.".to_string();
            };
            let Some(command) = args.get("CommandLine").and_then(Value::as_str) else {
                return "Refused: screenguard payload is missing toolCall.args.CommandLine."
                    .to_string();
            };
            return Self::refusal(command);
        }
        String::new()
    }

    pub fn run_stdin(text: &str, cli_env: Option<&str>) -> (i32, String, String) {
        let parsed = serde_json::from_str::<Value>(text).ok();
        let on_agy = cli_env == Some("agy") || parsed.as_ref().is_some_and(Self::is_agy_payload);
        if on_agy {
            let why = match parsed.as_ref() {
                Some(hook) => Self::guard_agy(hook),
                None => "Refused: screenguard could not parse the hook JSON.".to_string(),
            };
            let out = if why.is_empty() {
                json!({"decision": "allow"}).to_string()
            } else {
                json!({"decision": "deny", "reason": why}).to_string()
            };
            return (0, out, String::new());
        }
        let why = parsed.as_ref().map_or(String::new(), Self::guard);
        if why.is_empty() {
            (0, String::new(), String::new())
        } else {
            (2, String::new(), why)
        }
    }

    pub fn main() -> i32 {
        let mut text = String::new();
        let read = std::io::stdin().read_to_string(&mut text).is_ok();
        let cli = std::env::var("PRW_SCREENGUARD_CLI").ok();
        let (code, out, err) = Self::run_stdin(if read { &text } else { "" }, cli.as_deref());
        if !out.is_empty() {
            println!("{out}");
        }
        if !err.is_empty() {
            eprintln!("{err}");
        }
        code
    }
}
