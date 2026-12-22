use super::*;

#[test]
fn the_hook_runs_ticket_workflow_whichever_program_writes_it() {
    let state_dir = StateDir::new(std::env::temp_dir().join("prw-hook-program"));

    let command = Hook::new(&state_dir).command().unwrap();

    let program = start::tool(Tool::TicketWorkflow).unwrap();
    assert!(
        command.starts_with(&format!("\"{}\" {MARK} ", program.display())),
        "{command}"
    );
}

#[test]
fn a_hook_of_ours_in_one_event_only_goes_and_leaves_no_empty_field() {
    let folder = prw_types::fresh_dir("prw-hook-one-event");
    std::env::set_var("HOME", &folder);
    std::fs::create_dir(folder.join(".claude")).unwrap();
    let state_dir = StateDir::new(folder.join(StateDir::FOLDER));
    let file = folder.join(".claude/settings.json");
    let ours = json!({"hooks": [{"type": "command", "command": "\"/x/prw\" session-start --watched-only"}]});
    let yours = json!({"hooks": [{"type": "command", "command": "mine"}]});
    let bare = json!({"matcher": "startup"});
    for (event, other) in [
        ("SessionStart", "UserPromptSubmit"),
        ("UserPromptSubmit", "SessionStart"),
    ] {
        for (before, after) in [
            (
                json!({"model": "x", "hooks": {event: [ours], "Stop": [yours]}}),
                json!({"model": "x", "hooks": {"Stop": [yours]}}),
            ),
            (
                json!({"model": "x", "hooks": {event: [ours]}}),
                json!({"model": "x"}),
            ),
            (
                json!({"hooks": {event: [ours], other: [bare]}}),
                json!({"hooks": {other: [bare]}}),
            ),
        ] {
            std::fs::write(&file, before.to_string()).unwrap();

            let done = Hook::new(&state_dir).change(true, false).unwrap();

            assert_eq!(done.status, "removed", "{before}");
            assert_eq!(claude::read_settings(&file).unwrap(), after, "{before}");
        }
    }
}
