// `session-window <pid> <label>`: a runner's Claude session followed live in a Ghostty window of its own (the
// devboard's Watch and Session; `prw-dev run follow` shows it). The call is built from the pid's digits and the label's
// plain characters only. Twin of runner/ts/tools/session-window.mjs.
use std::path::Path;
use std::process::Command;

/// The AppleScript that opens the window: `prw-dev run follow <pid> '<label>'`, the built program, so no bash and no
/// build run before the window shows
pub fn script(tools: &Path, pid: &str, label: &str) -> String {
    let pid: String = pid.chars().filter(char::is_ascii_digit).collect();
    let label: String = label.chars().filter(|c| c.is_ascii_alphanumeric() || "_ .-".contains(*c)).collect();
    format!(
        "tell application \"Ghostty\" to new window with configuration {{command:\"{}/board-window/target/release/prw-dev run follow {pid} '{label}'\"}}",
        tools.display()
    )
}

pub fn run(tools: &Path, args: &[String]) -> Result<String, String> {
    let at = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
    let out = Command::new("/usr/bin/osascript").arg("-e").arg(script(tools, at(0), at(1))).output().map_err(|e| e.to_string())?;
    if out.status.success() {
        return Ok(String::new());
    }
    let said = String::from_utf8_lossy(&out.stderr).trim().to_string();
    Err(if said.is_empty() { format!("exit {}", out.status.code().unwrap_or(1)) } else { said })
}
