use super::*;

fn home(name: &str) -> (StateDir, PathBuf) {
    let folder = prw_types::fresh_dir(name);
    std::env::set_var("HOME", &folder);
    std::fs::create_dir(folder.join(".claude")).unwrap();
    (
        StateDir::new(folder.join(StateDir::FOLDER)),
        folder.join(".claude/settings.json"),
    )
}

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
    let (state_dir, file) = home("prw-hook-one-event");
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

#[test]
fn an_empty_entry_of_an_older_release_does_not_keep_the_hook_out() {
    let (state_dir, file) = home("prw-hook-null-add");
    for event in EVENTS {
        let before = json!({"model": "x", "hooks": {event: null}});
        std::fs::write(&file, before.to_string()).unwrap();

        let done = Hook::new(&state_dir).change(false, false).unwrap();

        assert_eq!(done.status, "added", "{before}");
        let after = claude::read_settings(&file).unwrap();
        assert_eq!(after["model"], "x", "{before}");
        for each in EVENTS {
            assert_eq!(Hook::found(&after, each).len(), 1, "{each} in {after}");
        }
    }
}

#[test]
fn an_empty_entry_of_an_older_release_is_taken_out_once() {
    let (state_dir, file) = home("prw-hook-null-remove");
    let hook = Hook::new(&state_dir);
    for event in EVENTS {
        let before = json!({"model": "x", "hooks": {event: null}}).to_string();
        std::fs::write(&file, &before).unwrap();

        assert_eq!(hook.change(true, true).unwrap().status, "would remove");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), before);

        let done = hook.change(true, false).unwrap();
        assert_eq!(done.status, "removed", "{before}");
        assert!(done.backup.is_some(), "{before}");
        let cleaned = std::fs::read_to_string(&file).unwrap();
        assert_eq!(
            claude::read_settings(&file).unwrap(),
            json!({"model": "x"}),
            "{before}"
        );

        assert_eq!(hook.change(true, false).unwrap().status, "absent");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), cleaned);
    }
}

#[test]
fn an_empty_entry_of_an_older_release_goes_and_other_events_stay() {
    let (state_dir, file) = home("prw-hook-null-others");
    let yours = json!({"hooks": [{"type": "command", "command": "mine"}]});
    for event in EVENTS {
        let before = json!({"hooks": {event: null, "Stop": [yours], "PreToolUse": null}});
        std::fs::write(&file, before.to_string()).unwrap();

        Hook::new(&state_dir).change(true, false).unwrap();

        assert_eq!(
            claude::read_settings(&file).unwrap(),
            json!({"hooks": {"Stop": [yours], "PreToolUse": null}}),
            "{before}"
        );
    }
}

#[test]
fn an_entry_that_is_neither_a_list_nor_empty_is_refused_and_stays() {
    let (state_dir, file) = home("prw-hook-misshaped");
    for event in EVENTS {
        for entry in [json!("text"), json!(1), json!({})] {
            let before = json!({"hooks": {event: entry}}).to_string();
            std::fs::write(&file, &before).unwrap();

            for remove in [false, true] {
                let refused = Hook::new(&state_dir).change(remove, false);

                assert!(matches!(refused, Err(HookError::Misshaped(_))), "{before}");
                assert_eq!(std::fs::read_to_string(&file).unwrap(), before);
            }
        }
    }
}

#[test]
fn with_claude_config_dir_set_the_hook_goes_there_and_not_under_home() {
    struct Restore(Option<std::ffi::OsString>, Option<std::ffi::OsString>);
    impl Drop for Restore {
        fn drop(&mut self) {
            match &self.0 {
                Some(v) => std::env::set_var("CLAUDE_CONFIG_DIR", v),
                None => std::env::remove_var("CLAUDE_CONFIG_DIR"),
            }
            match &self.1 {
                Some(v) => std::env::set_var("HOME", v),
                None => std::env::remove_var("HOME"),
            }
        }
    }
    let _restore = Restore(
        std::env::var_os("CLAUDE_CONFIG_DIR"),
        std::env::var_os("HOME"),
    );
    let home = prw_types::fresh_dir("prw-hook-config-dir");
    let custom = home.join("custom-claude");
    std::fs::create_dir_all(&custom).unwrap();
    let state_dir = StateDir::new(home.join(StateDir::FOLDER));
    std::env::set_var("HOME", &home);
    std::env::set_var("CLAUDE_CONFIG_DIR", &custom);

    let done = Hook::new(&state_dir).change(false, false).unwrap();

    assert_eq!(done.status, "added");
    assert_eq!(done.path, custom.join("settings.json"));
    assert!(custom.join("settings.json").is_file());
    assert!(Hook::on());
    assert!(!home.join(".claude").exists());
}
