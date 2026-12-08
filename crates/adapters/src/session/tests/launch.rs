use super::*;
use serde_json::json;
use std::os::unix::process::ExitStatusExt;

#[test]
fn an_early_end_says_how_the_program_ended() {
    let status = std::process::ExitStatus::from_raw(256);
    let said = ended_at_once(status, Some(&json!({"how": "Terminated by Hangup"}))).to_string();
    assert!(said.contains("Terminated by Hangup"), "{said}");
    assert!(ended_at_once(status, None)
        .to_string()
        .contains("kept no word"));
}
