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
fn the_rules_allow_only_narrow_read_only_subcommands_for_both_tools() {
    let rules = Permissions::rules();

    let pr_watch = prw_core::session::start::tool(prw_core::session::Tool::PrWatch)
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let ticket_workflow = prw_core::session::start::tool(prw_core::session::Tool::TicketWorkflow)
        .unwrap()
        .to_string_lossy()
        .into_owned();

    assert!(
        rules.contains(&format!("Bash({pr_watch} read:*)")),
        "{rules:?}"
    );
    assert!(
        rules.contains(&format!("Bash({ticket_workflow} read:*)")),
        "{rules:?}"
    );
    assert!(
        rules.contains(&format!("Bash({ticket_workflow} cards:*)")),
        "{rules:?}"
    );
    assert!(!rules.contains(&format!("Bash({pr_watch}:*)")), "{rules:?}");
    assert!(
        !rules.contains(&format!("Bash({ticket_workflow}:*)")),
        "{rules:?}"
    );

    let forbidden = [
        "host",
        "git-credential",
        "merge",
        "send",
        "jira",
        "pr-edit",
        "review",
        "comment-delete",
        "install",
        "uninstall",
    ];
    for rule in &rules {
        for exe in [&pr_watch, &ticket_workflow] {
            assert_ne!(rule, &format!("Bash({exe}:*)"));
            for word in forbidden {
                assert!(
                    !rule.starts_with(&format!("Bash({exe} {word}")),
                    "forbidden rule {rule}"
                );
            }
        }
    }
}

#[test]
fn sync_strips_legacy_wildcards_and_keeps_unrelated_rules() {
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
    let root = prw_types::fresh_dir("prw-perms-strip-legacy");
    let home = root.join("home");
    let custom = root.join("custom-claude");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&custom).unwrap();
    let state_dir = prw_types::statedir::StateDir::new(home.join(".pr-watch"));
    std::env::set_var("HOME", &home);
    std::env::set_var("CLAUDE_CONFIG_DIR", &custom);

    let pr_watch = prw_core::session::start::tool(prw_core::session::Tool::PrWatch)
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let ticket_workflow = prw_core::session::start::tool(prw_core::session::Tool::TicketWorkflow)
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let file = custom.join("settings.json");
    let legacy = serde_json::json!({
        "permissions": {
            "allow": [
                "Bash(ls:*)",
                format!("Bash({pr_watch}:*)"),
                format!("Bash({ticket_workflow}:*)"),
                "Bash(pr-watch:*)",
                "Bash(ticket-workflow:*)",
                "Bash(/Applications/PR Watch.app/Contents/MacOS/pr-watch:*)"
            ]
        }
    });
    std::fs::write(&file, legacy.to_string()).unwrap();

    Permissions::add_typed(&state_dir).unwrap();

    let saved: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let allow: Vec<&str> = saved["permissions"]["allow"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(serde_json::Value::as_str)
        .collect();
    assert!(allow.contains(&"Bash(ls:*)"), "{allow:?}");
    for expected in Permissions::rules() {
        assert!(
            allow.contains(&expected.as_str()),
            "missing {expected} in {allow:?}"
        );
    }
    for removed in [
        format!("Bash({pr_watch}:*)"),
        format!("Bash({ticket_workflow}:*)"),
        "Bash(pr-watch:*)".to_string(),
        "Bash(ticket-workflow:*)".to_string(),
        "Bash(/Applications/PR Watch.app/Contents/MacOS/pr-watch:*)".to_string(),
    ] {
        assert!(
            !allow.contains(&removed.as_str()),
            "legacy rule left: {removed}"
        );
    }

    let again = Permissions::add_typed(&state_dir).unwrap();
    assert_eq!(again, "The rules are already there.");

    let mut with_stale = Permissions::rules();
    with_stale.push(format!("Bash({pr_watch}:*)"));
    std::fs::write(
        &file,
        serde_json::json!({"permissions": {"allow": with_stale}}).to_string(),
    )
    .unwrap();
    let cleaned = Permissions::add_typed(&state_dir).unwrap();
    assert_ne!(cleaned, "The rules are already there.");
    let after: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let after_allow: Vec<&str> = after["permissions"]["allow"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(serde_json::Value::as_str)
        .collect();
    assert!(!after_allow.contains(&format!("Bash({pr_watch}:*)").as_str()));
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
