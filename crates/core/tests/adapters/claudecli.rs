#![cfg(unix)]

use prw_core::claudecli::ClaudeCli;
use prw_core::claudelink::ClaudeLink;

#[test]
fn a_message_runs_the_claude_on_the_path_in_its_folder_with_its_prompt_name_and_locked_flags() {
    let s = crate::github::github_owner::sandbox(serde_json::json!([]));
    s.install("fake-claude", "claude");
    let log = s.root().join("claude.log");
    std::env::set_var("FAKE_CLAUDE_LOG", &log);
    let folder = s.root().join("orders");
    std::fs::create_dir_all(&folder).unwrap();

    let said = ClaudeCli.message(&folder, "say SENT", "PR Watch · to orders");

    assert_eq!(said.expect("claude ran").trim(), "");
    let call: Vec<String> =
        serde_json::from_str(std::fs::read_to_string(&log).unwrap().trim()).unwrap();
    assert_eq!(
        call,
        [
            folder
                .canonicalize()
                .unwrap()
                .display()
                .to_string()
                .as_str(),
            "-p",
            "say SENT",
            "--name",
            "PR Watch · to orders",
            "--tools",
            "SendMessage,ToolSearch",
            "--allowedTools",
            "SendMessage",
            "ToolSearch",
            "--permission-mode",
            "dontAsk",
            "--strict-mcp-config",
            "--safe-mode",
        ]
    );
}
