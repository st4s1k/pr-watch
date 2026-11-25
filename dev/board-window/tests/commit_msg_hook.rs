// dev-git-hook as commit-msg drops every AI attribution line a commit message can carry: Co-Authored-By, "Generated with
// Claude Code" and Claude Code's "Claude-Session:" link (2026-11-05: two commits reached main with one). Runs the real
// program on the real message of ed18977b8.
use std::os::unix::process::CommandExt;
use std::process::Command;

const BODY: &str = "Export finds a session by its Claude id too\n\nA PR card's closed-session Export sends the Claude id.\n";
const SESSION: &str = "Claude-Session: https://claude.ai/code/session_01XLQTdVZJXnfMCUfvJz29FA\n";

fn through_hook(name: &str, message: &str) -> String {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("commit-msg-hook-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("COMMIT_EDITMSG");
    std::fs::write(&file, message).unwrap();
    let status = Command::new(env!("CARGO_BIN_EXE_dev-git-hook"))
        .arg0("commit-msg")
        .arg(&file)
        .status()
        .unwrap();
    assert!(status.success());
    let out = std::fs::read_to_string(&file).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    out
}

#[test]
fn the_claude_session_line_goes() {
    assert_eq!(through_hook("session", &format!("{BODY}\n{SESSION}")), BODY);
}

#[test]
fn the_claude_session_line_goes_in_any_case() {
    let odd = SESSION.replace("Claude-Session", "claude-SESSION");
    assert_eq!(through_hook("case", &format!("{BODY}\n{odd}")), BODY);
}

#[test]
fn the_other_lines_still_go() {
    let trailers = "Co-Authored-By: Claude <noreply@anthropic.com>\n\
        \u{1F916} Generated with [Claude Code](https://claude.com/claude-code)\n";
    assert_eq!(
        through_hook("others", &format!("{BODY}\n{trailers}{SESSION}")),
        BODY
    );
}

#[test]
fn a_plain_message_stays() {
    assert_eq!(through_hook("plain", BODY), BODY);
}

#[test]
fn blank_lines_with_spaces_at_the_end_go() {
    assert_eq!(through_hook("end", &format!("{BODY}\n  \n\t\n")), BODY);
    let inside = "One\n\nTwo\n";
    assert_eq!(through_hook("inside", inside), inside); // a blank line between lines stays
}
