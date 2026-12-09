use super::Permissions;
use serde_json::json;

#[test]
fn what_add_answered_is_told_in_a_line() {
    let added = json!({"status": "added", "path": "~/.claude/settings.json", "backup": "~/.claude/settings.json.bak"});
    assert_eq!(
        Permissions::said(&added),
        "Added to ~/.claude/settings.json. The file before: ~/.claude/settings.json.bak."
    );
    assert_eq!(
        Permissions::said(&json!({"status": "added", "path": "~/s.json", "backup": null})),
        "Added to ~/s.json."
    );
    assert_eq!(
        Permissions::said(&json!({"status": "present"})),
        "The rules are already there."
    );
    assert_eq!(
        Permissions::said(&json!({"status": "failed: x", "message": "Not added: x"})),
        "Not added: x"
    );
}

#[test]
fn the_rules_allow_both_tools_whichever_program_asks() {
    let wanted: Vec<String> = [
        prw_core::session::Tool::PrWatch,
        prw_core::session::Tool::TicketWorkflow,
    ]
    .into_iter()
    .map(|tool| {
        let program = prw_core::session::start::tool(tool).unwrap();
        format!("\"Bash({}:*)\"", program.to_string_lossy())
    })
    .collect();

    assert_eq!(Permissions::rules(), wanted);
}
