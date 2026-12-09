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
