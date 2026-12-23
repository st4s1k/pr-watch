use super::Permissions;

#[test]
fn what_add_answered_is_told_in_a_line() {
    assert_eq!(
        Permissions::said_parts(
            "added",
            "~/.claude/settings.json",
            Some("~/.claude/settings.json.bak"),
            "Not added."
        ),
        "Added to ~/.claude/settings.json. The file before: ~/.claude/settings.json.bak."
    );
    assert_eq!(
        Permissions::said_parts("added", "~/s.json", None, "Not added."),
        "Added to ~/s.json."
    );
    assert_eq!(
        Permissions::said_parts("present", "~/.claude/settings.json", None, "Not added."),
        "The rules are already there."
    );
    assert_eq!(
        Permissions::said_parts("failed: x", "~/.claude/settings.json", None, "Not added: x"),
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
        format!("Bash({}:*)", program.to_string_lossy())
    })
    .collect();

    assert_eq!(Permissions::rules(), wanted);
}

#[test]
fn a_rule_shown_for_a_windows_path_reads_back_from_json_as_the_rule() {
    let rule = r"Bash(C:\Users\ann\bin\pr-watch.exe:*)";
    let shown = Permissions::as_json(rule);
    assert_eq!(shown, r#""Bash(C:\\Users\\ann\\bin\\pr-watch.exe:*)""#);
    assert_eq!(serde_json::from_str::<String>(&shown).unwrap(), rule);
}

#[test]
fn with_claude_config_dir_set_permissions_go_there_and_not_under_home() {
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
    let root = prw_types::fresh_dir("prw-perms-config-dir");
    let home = root.join("home");
    let custom = root.join("custom-claude");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&custom).unwrap();
    let state_dir = prw_types::statedir::StateDir::new(home.join(".pr-watch"));
    std::env::set_var("HOME", &home);
    std::env::set_var("CLAUDE_CONFIG_DIR", &custom);

    let words = Permissions::add_typed(&state_dir).unwrap();

    let file = custom.join("settings.json");
    assert!(file.is_file());
    assert!(words.contains(&file.display().to_string()), "{words}");
    assert!(!home.join(".claude").exists());
}
