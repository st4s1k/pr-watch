use crate::nowindow::NoWindow;
use fancy_regex::{Regex, RegexBuilder};
use prw_core::cli::call::Call;
use prw_core::cli::guardverdict::GuardVerdict;
use prw_core::cli::tools::Tools;
use prw_core::cli::Cli;
use serde_json::Value;
use std::io::Read;
use std::sync::LazyLock;

const PLACE: &str = r"(?:^|[;&|(){}`\n!]|\$\()";
const LEAD: &str = r"(?:\s*(?:then|do|else|if|while|until|time|timeout|nohup|sudo|command|exec|env|xargs|\w+=\S*|-\S+|\d+)(?=\s))*";
const DETACH_LEAD: &str = r"(?:\s*(?:then|do|else|if|while|until|time|timeout|sudo|command|exec|env|xargs|\w+=\S*|-\S+|\d+)(?=\s))*";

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
static DETACH: LazyLock<Option<Regex>> = LazyLock::new(|| {
    ScreenGuard::rx(&format!(
        r"{PLACE}{DETACH_LEAD}\s*(?:\S*/)?(?:nohup|disown|setsid)(?=\s|$)|(?<![&><])&(?![&>])"
    ))
});
static POLL_LOOP: LazyLock<Option<Regex>> = LazyLock::new(|| {
    ScreenGuard::rx(&format!(
        r"(?s){PLACE}\s*(?:while|until)\b(?:(?!{PLACE}\s*done\b).)*?(?:\S*/)?sleep\b"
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

    fn runs(words: &str) -> String {
        let found = RUNS
            .as_ref()
            .and_then(|re| re.captures(words).ok().flatten());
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
        let words = Self::commands(command);
        let ran = Self::runs(&words);
        if !ran.is_empty() {
            return format!("Refused: {ran} can put a window or an app on the maintainer's screen; a runner session shows \
    nothing there. Render pictures headless with egui_kittest (dev/skills/egui/SKILL.md), or write the check down as a note for the maintainer.");
        }
        if WINDOW
            .as_ref()
            .is_some_and(|re| re.is_match(&words).unwrap_or(false))
        {
            return "Refused: a bare prw-dev, a folder, open or app starts the dev board's window and puts an icon in the Dock; a build session shows nothing there (the maintainer, 2026-11-14). Run a command: `prw-dev run <command>`.".to_string();
        }
        if DOCKER
            .as_ref()
            .is_some_and(|re| re.is_match(&words).unwrap_or(false))
        {
            return "Refused: a build session starts no container of its own (the maintainer, 2026-10-31: an unnamed one ran on and \
    was found). Test on Linux only through `prw-dev run linux-test <your build folder>`: it names the container and \
    always removes it.".to_string();
        }
        if DETACH
            .as_ref()
            .is_some_and(|re| re.is_match(&words).unwrap_or(false))
        {
            return "Refused: a runner session runs no detached background commands (nohup, disown, setsid, or trailing &). \
    Run foreground bounded checks, or stop and report why you could not check.".to_string();
        }
        if POLL_LOOP
            .as_ref()
            .is_some_and(|re| re.is_match(&words).unwrap_or(false))
        {
            return "Refused: a runner session runs no while/until polling loops with sleep. \
    Run foreground bounded checks, or stop and report why you could not check."
                .to_string();
        }
        String::new()
    }

    pub fn guard(hook: &Value) -> String {
        Self::guard_for(Cli::Claude, hook)
    }

    pub fn is_agy_payload(hook: &Value) -> bool {
        Cli::Agy.provider().read_hook(hook).detected
    }

    pub fn guard_agy(hook: &Value) -> String {
        Self::guard_for(Cli::Agy, hook)
    }

    pub fn guard_for(cli: Cli, hook: &Value) -> String {
        if !hook.is_object() {
            return if cli == Cli::Agy {
                "Refused: screenguard could not read the hook payload.".to_string()
            } else {
                String::new()
            };
        }
        let parsed = Tools::parse(cli, hook);
        if cli == Cli::Agy && parsed.name.is_empty() {
            return "Refused: screenguard payload is missing tool call.".to_string();
        }
        match parsed.call {
            Call::KeptOff if cli == Cli::Agy && parsed.name == "schedule" => {
                "Refused: a runner session sets no timers or schedules.".to_string()
            }
            Call::Shell(command) => {
                if command.is_empty() {
                    if cli == Cli::Agy {
                        "Refused: screenguard payload is missing shell command.".to_string()
                    } else {
                        String::new()
                    }
                } else {
                    Self::refusal(&command)
                }
            }
            _ => String::new(),
        }
    }

    pub fn run_stdin(text: &str, cli_env: Option<&str>) -> (i32, String, String) {
        let parsed = serde_json::from_str::<Value>(text).ok();
        let cli = cli_env
            .and_then(Cli::parse)
            .or_else(|| parsed.as_ref().map(Cli::of_payload))
            .unwrap_or(Cli::Claude);
        let why = match parsed.as_ref() {
            Some(hook) => Self::guard_for(cli, hook),
            None if cli == Cli::Agy => {
                "Refused: screenguard could not parse the hook JSON.".to_string()
            }
            None => String::new(),
        };
        let outcome = if why.is_empty() {
            Ok(Ok(GuardVerdict::Plain))
        } else {
            Ok(Ok(GuardVerdict::Deny(why)))
        };
        let reply = cli.provider().guard_reply(outcome);
        (
            i32::from(reply.code),
            reply.stdout.unwrap_or_default(),
            reply.stderr.unwrap_or_default(),
        )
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
