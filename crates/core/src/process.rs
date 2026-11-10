//! Running an outside program with a limit: a call that goes past it is killed. The gh and git adapters share it.
#![allow(clippy::disallowed_methods)] // core owns the outside world
use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

const LOOK: Duration = Duration::from_millis(20);

static HALTED: AtomicBool = AtomicBool::new(false);

/// Ends what runs: while halted, every call fails at once and a program that runs is killed. The loop halts a check
/// that ran past its limit, so what it started stops with it, and lets go once the check has unwound.
pub fn halt(on: bool) {
    HALTED.store(on, Ordering::SeqCst);
}

/// True while calls are halted: what runs is the check that was stopped, unwinding.
pub fn is_halted() -> bool {
    HALTED.load(Ordering::SeqCst)
}

/// What a call says when it was stopped with its check (`<name> was stopped: ...`).
pub const STOPPED: &str = "was stopped: its check ran past its limit";

fn halted(name: &str) -> Failed {
    Failed::Said(format!("{name} {STOPPED}"))
}

/// One call's answer and how long it took.
#[derive(Debug)]
pub struct Reply {
    pub out: String,
    pub took: Duration,
}

#[derive(Debug)]
pub enum Failed {
    /// The call went past its limit and was killed.
    TimedOut,
    /// The program said no, or could not run: its last words.
    Said(String),
}

/// What gh says when the network is gone.
const NETWORK: [&str; 11] = [
    "error connecting",
    "dial tcp",
    "no such host",
    "could not resolve",
    "connection refused",
    "connection reset",
    "network is unreachable",
    "i/o timeout",
    "timed out",
    "tls handshake",
    "unable to connect",
];

/// True when a failure's words say the network is gone: a timeout, DNS, a refused or reset connection. A pause, not an
/// error.
pub fn says_network(why: &str) -> bool {
    let why = why.to_lowercase();
    NETWORK.iter().any(|words| why.contains(words))
}

impl Failed {
    /// True when the call failed because the network is gone.
    pub fn is_network(&self) -> bool {
        match self {
            Failed::TimedOut => true,
            Failed::Said(why) => says_network(why),
        }
    }
}

/// Run `command` (its program, arguments and environment set by the adapter), killed after `limit`.
pub fn run(command: Command, name: &str, limit: Duration) -> Result<Reply, Failed> {
    run_with_input(command, name, limit, "")
}

/// `run`, with `input` on the program's stdin.
pub fn run_with_input(
    mut command: Command,
    name: &str,
    limit: Duration,
    input: &str,
) -> Result<Reply, Failed> {
    if is_halted() {
        return Err(halted(name));
    }
    let began = Instant::now();
    let mut child = command
        .stdin(if input.is_empty() {
            Stdio::null()
        } else {
            Stdio::piped()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|why| Failed::Said(format!("{name} cannot run: {why}")))?;
    if let Some(mut stdin) = child.stdin.take() {
        let input = input.to_string();
        thread::spawn(move || std::io::Write::write_all(&mut stdin, input.as_bytes()));
    }
    let out = drain(child.stdout.take());
    let err = drain(child.stderr.take());
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if is_halted() => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(halted(name));
            }
            Ok(None) if began.elapsed() >= limit => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Failed::TimedOut);
            }
            Ok(None) => thread::sleep(LOOK),
            Err(why) => return Err(Failed::Said(format!("{name} cannot be waited for: {why}"))),
        }
    };
    let out = out.join().unwrap_or_default();
    if status.success() {
        return Ok(Reply {
            out,
            took: began.elapsed(),
        });
    }
    let err = err.join().unwrap_or_default();
    Err(Failed::Said(reason(&err, &out, name)))
}

/// Why a program failed: the first non-empty line of its stderr that is not usage (gh prints the error, then usage),
/// then what its answer body says (gh api prints GitHub's JSON `message` and `errors` to stdout on a 4xx).
fn reason(err: &str, out: &str, name: &str) -> String {
    if let Some(refusal) = refusal(err) {
        return refusal;
    }
    let line = err
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("Usage:"))
        .map_or_else(|| format!("{name} failed"), str::to_string);
    match answer_detail(out) {
        Some(detail) => format!("{line}: {detail}"),
        None => line,
    }
}

/// The longest a refused push's reason is.
const REFUSAL_LIMIT: usize = 300;

/// What git says when a remote refuses a push: its `To` line and every `!` and `remote:` line, on one line, cut at
/// `REFUSAL_LIMIT` characters; none when the answer holds no such line.
fn refusal(err: &str) -> Option<String> {
    let lines: Vec<&str> = err.lines().map(str::trim).collect();
    let said = |line: &&str| line.starts_with('!') || line.starts_with("remote:");
    if !lines.iter().any(said) {
        return None;
    }
    let kept: Vec<&str> = lines
        .into_iter()
        .filter(|line| line.starts_with("To ") || said(line))
        .collect();
    Some(kept.join(" ").chars().take(REFUSAL_LIMIT).collect())
}

/// GitHub's `message` and `errors` from an answer body, on one line; none when the body is not that.
fn answer_detail(out: &str) -> Option<String> {
    let body: serde_json::Value = serde_json::from_str(out.trim()).ok()?;
    let message = body["message"].as_str().filter(|text| !text.is_empty());
    let errors = body["errors"]
        .as_array()
        .filter(|list| !list.is_empty())
        .map(|list| {
            list.iter()
                .map(|one| one.as_str().map_or_else(|| one.to_string(), str::to_string))
                .collect::<Vec<_>>()
                .join("; ")
        });
    match (message, errors) {
        (Some(message), Some(errors)) => Some(format!("{message} ({errors})")),
        (message, errors) => message.map(str::to_string).or(errors),
    }
}

fn drain(pipe: Option<impl Read + Send + 'static>) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let mut text = String::new();
        if let Some(mut pipe) = pipe {
            let _ = pipe.read_to_string(&mut text);
        }
        text
    })
}

#[cfg(test)]
mod tests {
    use super::{reason, run};
    use std::process::Command;
    use std::time::Duration;

    #[test]
    fn the_reason_is_the_error_line_not_the_blank_line_or_usage_after_it() {
        let err = "unknown flag: --hostname\n\nUsage:  gh release download [<tag>] [flags]\n\nFlags:\n  -D, --dir string\n\n";
        assert_eq!(reason(err, "", "gh"), "unknown flag: --hostname");
    }

    #[test]
    fn a_refused_push_keeps_its_to_line_the_bang_line_and_the_remote_lines_on_one_line() {
        let err = "To https://github.com/acme/orders.git\n ! [remote rejected] HEAD -> feature/ABC-5370 (refusing to allow an OAuth App to update workflow `ci.yml` without `workflow` scope)\nerror: failed to push some refs\nremote: error: GH013\nhint: nothing\n";
        let line = reason(err, "", "git");
        assert!(!line.contains('\n'), "{line}");
        assert!(
            line.starts_with("To https://github.com/acme/orders.git ! [remote rejected] HEAD"),
            "{line}"
        );
        assert!(line.ends_with("remote: error: GH013"), "{line}");
        assert!(
            !line.contains("hint:") && !line.contains("failed to push"),
            "{line}"
        );
    }

    #[test]
    fn a_refused_push_is_cut_at_300_characters() {
        let err = format!("To https://x\n ! [remote rejected] {}\n", "a".repeat(400));
        assert_eq!(reason(&err, "", "git").chars().count(), 300);
    }

    #[test]
    fn a_silent_failure_says_the_program_failed() {
        assert_eq!(reason("\n  \n", "", "gh"), "gh failed");
    }

    #[test]
    fn a_422_answer_body_gives_its_message_and_errors() {
        let mut command = Command::new("sh");
        command.args([
            "-c",
            r#"echo '{"message":"Unprocessable Entity","errors":["Line must be part of the diff","Path is invalid"]}'; echo 'gh: Unprocessable Entity (HTTP 422)' >&2; exit 1"#,
        ]);
        let said = match run(command, "gh", Duration::from_secs(10)) {
            Err(super::Failed::Said(line)) => line,
            other => panic!("expected a refusal, got {other:?}"),
        };
        assert_eq!(
            said,
            "gh: Unprocessable Entity (HTTP 422): Unprocessable Entity (Line must be part of the diff; Path is invalid)"
        );
    }
}
