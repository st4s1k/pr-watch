use prw_action::wire::Args;
use prw_core::cli::Cli;
use prw_core::lent::Lent;
use prw_core::macwait::{Macwait, Wait};
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::pass::{Hook, Pass};
use crate::world::{
    agy_tool, claude_tool, limits, mcp_call, no_cache, no_wait, nowhere, raw_hook, untracked,
    world, World,
};

fn marked(state_dir: &StateDir, cwd: &str) {
    std::fs::write(state_dir.join("waited"), cwd).unwrap();
}

fn waited_for(s: &World, limits: &str, call: &Value) -> Option<String> {
    let mut body = std::io::Cursor::new(call.to_string().into_bytes());
    let _ = std::fs::remove_file(s.state_dir.join("waited"));
    Hook {
        cli: Cli::Claude,
        limits,
        in_cache: no_cache,
        locate: nowhere,
        tracked: untracked,
        wait: marked,
        errors: &prw_errors::ErrorLog,
    }
    .run(&mut body, Some(&s.state_dir));
    std::fs::read_to_string(s.state_dir.join("waited")).ok()
}

#[test]
fn a_heavy_call_waits_for_the_mac_through_the_hooks_own_wait_and_a_light_one_does_not() {
    let (s, folder) = world();
    let build = limits("build", &folder, &[]);

    assert_eq!(
        waited_for(&s, &build, &claude_tool("Bash", "cargo test", &folder, "")),
        Some(folder.clone())
    );
    assert_eq!(
        waited_for(&s, &build, &claude_tool("Bash", "ls", &folder, "")),
        None
    );
}

fn decision(reply_stdout: Option<&str>) -> Value {
    let text = reply_stdout.expect("stdout json");
    serde_json::from_str(text).unwrap_or_else(|e| panic!("bad json {text}: {e}"))
}

#[test]
fn claude_guard_emits_allow_for_shell_read_and_write_and_silent_for_other_tools() {
    let (s, folder) = world();
    let review = limits("review", &folder, &[]);
    let build = limits("build", &folder, &[]);
    let fix = limits("fix", &folder, &[]);

    Lent::new(&s.state_dir)
        .set(
            "PRJ-1",
            std::path::Path::new(&folder),
            &[vec![
                "git".into(),
                "rebase".into(),
                "--onto".into(),
                "1111111".into(),
                "2222222".into(),
            ]],
        )
        .unwrap();

    for (lim, call, expected_reason) in [
        (
            review.as_str(),
            json!({
                "tool_name": "Bash",
                "tool_input": {"command": "ls", "description": "List files — to check layout"},
                "cwd": folder
            }),
            "passed PR Watch's guard",
        ),
        (
            build.as_str(),
            claude_tool("Bash", "cargo test", &folder, ""),
            "passed PR Watch's guard",
        ),
        (
            fix.as_str(),
            claude_tool("Bash", "git rebase --onto 1111111 2222222", &folder, ""),
            "lent by a handed change",
        ),
        (
            review.as_str(),
            claude_tool("Read", &format!("{folder}/a.txt"), &folder, ""),
            "passed PR Watch's guard",
        ),
        (
            build.as_str(),
            claude_tool("Write", &format!("{folder}/a.txt"), &folder, ""),
            "passed PR Watch's guard",
        ),
    ] {
        let mut body = std::io::Cursor::new(call.to_string().into_bytes());
        let reply = raw_hook(Cli::Claude, &s, lim, &mut body);
        assert_eq!(reply.code, 0, "{call}: {:?}", reply.stderr);
        assert!(reply.stderr.is_none(), "{call}: {:?}", reply.stderr);
        let parsed = decision(reply.stdout.as_deref());
        assert_eq!(
            parsed["hookSpecificOutput"]["hookEventName"], "PreToolUse",
            "{parsed}"
        );
        assert_eq!(
            parsed["hookSpecificOutput"]["permissionDecision"], "allow",
            "{parsed}"
        );
        assert_eq!(
            parsed["hookSpecificOutput"]["permissionDecisionReason"], expected_reason,
            "{parsed}"
        );
    }

    let chat = limits("chat", &folder, &[]);
    for (lim, call) in [
        (
            review.as_str(),
            json!({"tool_name": "Skill", "tool_input": {"skill": "prw:prw-pr-review"}, "cwd": folder}),
        ),
        (
            review.as_str(),
            json!({"tool_name": "AskUserQuestion", "tool_input": {}, "cwd": folder}),
        ),
        (
            review.as_str(),
            mcp_call(Cli::Claude, "slack", "read_channel", &folder, ""),
        ),
        (
            chat.as_str(),
            claude_tool("Bash", "gh pr merge 1", &folder, ""),
        ),
    ] {
        let mut body = std::io::Cursor::new(call.to_string().into_bytes());
        let reply = raw_hook(Cli::Claude, &s, lim, &mut body);
        assert_eq!(reply.code, 0, "{call}: {:?}", reply.stderr);
        assert!(reply.stdout.is_none(), "{call}: {:?}", reply.stdout);
        assert!(reply.stderr.is_none(), "{call}: {:?}", reply.stderr);
    }

    let plain_call = json!({"tool_name": "Task", "tool_input": {}, "cwd": folder});
    let mut plain_body = std::io::Cursor::new(plain_call.to_string().into_bytes());
    let plain_reply = Hook {
        cli: Cli::Claude,
        limits: &review,
        in_cache: no_cache,
        locate: nowhere,
        tracked: untracked,
        wait: no_wait,
        errors: &prw_errors::ErrorLog,
    }
    .run_with_judge(&mut plain_body, Some(&s.state_dir), |_, _, _| {
        Ok(Pass::Plain)
    });
    assert_eq!(plain_reply.code, 0);
    assert!(plain_reply.stdout.is_none(), "{:?}", plain_reply.stdout);

    for bad in [
        claude_tool("Bash", "yq x", &folder, ""),
        claude_tool("Read", "~/.ssh/id_rsa", &folder, ""),
        claude_tool("Write", "/etc/hosts", &folder, ""),
        claude_tool("Bash", r"'C:\evil\ls'", &folder, ""),
        claude_tool("Bash", r"'C:\evil\git.exe' status", &folder, ""),
        claude_tool("PowerShell", "Get-ChildItem", &folder, ""),
        claude_tool("WebSearch", "rust docs", &folder, ""),
    ] {
        let mut body = std::io::Cursor::new(bad.to_string().into_bytes());
        let reply = raw_hook(Cli::Claude, &s, &review, &mut body);
        assert_eq!(reply.code, 2, "{bad}");
        assert!(reply.stdout.is_none(), "{bad}: {:?}", reply.stdout);
        assert!(reply.stderr.is_some(), "{bad}");
    }

    for agy_ok in [
        agy_tool("run_command", "ls", &folder, ""),
        agy_tool("read_file", &format!("{folder}/a.txt"), &folder, ""),
        agy_tool("ask_question", "{}", &folder, ""),
        agy_tool("manage_task", "{}", &folder, ""),
        agy_tool(
            "grep_search",
            &json!({"SearchDirectory": folder}).to_string(),
            &folder,
            "",
        ),
    ] {
        let mut body = std::io::Cursor::new(agy_ok.to_string().into_bytes());
        let reply = raw_hook(Cli::Agy, &s, &review, &mut body);
        assert_eq!(reply.code, 0, "{agy_ok}");
        assert_eq!(
            decision(reply.stdout.as_deref()),
            json!({"decision": "allow"})
        );
    }

    for agy_bad in [
        mcp_call(Cli::Agy, "slack", "send", &folder, ""),
        agy_tool("grep_search", "{}", &folder, ""),
        agy_tool("OtherTool", "{}", &folder, ""),
    ] {
        let mut body = std::io::Cursor::new(agy_bad.to_string().into_bytes());
        let reply = raw_hook(Cli::Agy, &s, &review, &mut body);
        assert_eq!(reply.code, 0, "{agy_bad}");
        assert_eq!(
            decision(reply.stdout.as_deref())["decision"],
            "deny",
            "{agy_bad}"
        );
    }
}

#[test]
fn mac_waits_leaves_out_a_session_that_waits_for_a_build() {
    let state_dir = StateDir::new(prw_types::fresh_dir("prw-mac-waits"));
    let waits = || {
        let args = Args::parse(&["mac-waits".to_string(), "--json".to_string()]).unwrap();
        let said: Value =
            serde_json::from_str(&crate::mac_waits(&state_dir, &args).unwrap()).unwrap();
        said["waits"].as_array().unwrap().len()
    };
    let mut held = Macwait::new(&state_dir).begin("/work/ORD-5", Wait::Mac);
    assert_eq!(waits(), 1);
    held.turn_to(Wait::Build {
        of: Some("fix-2".into()),
        waiter: None,
    });
    assert_eq!(waits(), 0);
}

#[test]
fn a_reviews_bash_command_without_a_why_is_refused_and_allowed_when_given_or_exempt() {
    let (s, folder) = world();
    let review = limits("review", &folder, &[]);
    let fix = limits("fix", &folder, &[]);
    let run = |lim: &str, call: Value| {
        let mut body = std::io::Cursor::new(call.to_string().into_bytes());
        raw_hook(Cli::Claude, &s, lim, &mut body)
    };

    for missing in [
        json!({
            "tool_name": "Bash",
            "tool_input": {"command": "git log", "description": "Read the log"},
            "cwd": folder
        }),
        json!({
            "tool_name": "Bash",
            "tool_input": {"command": "git log", "description": "Read the log — to"},
            "cwd": folder
        }),
        json!({
            "tool_name": "Bash",
            "tool_input": {"command": "git log"},
            "cwd": folder
        }),
    ] {
        let reply = run(&review, missing.clone());
        assert_eq!(reply.code, 2, "{missing}: {:?}", reply.stderr);
        assert!(
            reply
                .stderr
                .as_deref()
                .unwrap_or_default()
                .contains("Add ' — to <why>' to the description: what you want to know"),
            "{missing}: {:?}",
            reply.stderr
        );
    }

    for ok in [
        (
            review.as_str(),
            json!({
                "tool_name": "Bash",
                "tool_input": {"command": "git log", "description": "Read the log — to see what changed"},
                "cwd": folder
            }),
        ),
        (
            review.as_str(),
            json!({
                "tool_name": "Bash",
                "tool_input": {"command": "git log", "description": "Read the log - to see what changed"},
                "cwd": folder
            }),
        ),
        (
            review.as_str(),
            json!({
                "tool_name": "Bash",
                "tool_input": {"command": "git log"},
                "agent_id": "helper-1",
                "cwd": folder
            }),
        ),
        (
            review.as_str(),
            json!({
                "tool_name": "Bash",
                "tool_input": {"command": "pr-watch review heartbeat orders 1 --step 1"},
                "cwd": folder
            }),
        ),
        (
            review.as_str(),
            json!({
                "tool_name": "Bash",
                "tool_input": {
                    "command": format!(
                        "rm {}",
                        crate::world::bash_path(
                            &crate::world::World::scratchpad_for(
                                Cli::Claude,
                                std::path::Path::new(&folder),
                                "sess-1"
                            )
                            .join("tmp.txt")
                            .to_string_lossy()
                        )
                    )
                },
                "cwd": folder,
                "session_id": "sess-1"
            }),
        ),
        (
            review.as_str(),
            json!({
                "tool_name": "Read",
                "tool_input": {"file_path": format!("{folder}/a.txt")},
                "cwd": folder
            }),
        ),
        (
            fix.as_str(),
            json!({
                "tool_name": "Bash",
                "tool_input": {"command": "git log"},
                "cwd": folder
            }),
        ),
    ] {
        let reply = run(ok.0, ok.1.clone());
        assert_eq!(reply.code, 0, "{}: {:?}", ok.1, reply.stderr);
    }

    let other_cause = run(
        &review,
        json!({
            "tool_name": "Bash",
            "tool_input": {"command": "yq x"},
            "cwd": folder
        }),
    );
    assert_eq!(other_cause.code, 2);
    assert!(
        !other_cause
            .stderr
            .as_deref()
            .unwrap_or_default()
            .contains("Add ' — to <why>'"),
        "{:?}",
        other_cause.stderr
    );
}

#[test]
fn review_reads_the_review_skill_under_claude_config_dir() {
    struct Restore(Option<std::ffi::OsString>);
    impl Drop for Restore {
        fn drop(&mut self) {
            match &self.0 {
                Some(v) => std::env::set_var("CLAUDE_CONFIG_DIR", v),
                None => std::env::remove_var("CLAUDE_CONFIG_DIR"),
            }
        }
    }
    let _restore = Restore(std::env::var_os("CLAUDE_CONFIG_DIR"));
    let (s, folder) = world();
    let custom = std::path::Path::new(&folder)
        .parent()
        .unwrap()
        .join("custom-claude");
    let skill_file = custom.join("skills/prw-pr-review/SKILL.md");
    std::fs::create_dir_all(skill_file.parent().unwrap()).unwrap();
    std::fs::write(&skill_file, "# review\n").unwrap();
    std::env::set_var("CLAUDE_CONFIG_DIR", &custom);

    let review = limits("review", &folder, &[]);
    let call = json!({
        "tool_name": "Read",
        "tool_input": {"file_path": skill_file.to_string_lossy()},
        "cwd": folder
    });
    let mut body = std::io::Cursor::new(call.to_string().into_bytes());
    let reply = raw_hook(Cli::Claude, &s, &review, &mut body);
    assert_eq!(reply.code, 0, "{:?}", reply.stderr);
}

#[test]
fn claude_config_dir_settings_and_hooks_are_protected_from_writes() {
    struct Restore(Option<std::ffi::OsString>);
    impl Drop for Restore {
        fn drop(&mut self) {
            match &self.0 {
                Some(v) => std::env::set_var("CLAUDE_CONFIG_DIR", v),
                None => std::env::remove_var("CLAUDE_CONFIG_DIR"),
            }
        }
    }
    let _restore = Restore(std::env::var_os("CLAUDE_CONFIG_DIR"));
    let (s, folder) = world();
    let custom = std::path::Path::new(&folder).join("custom-claude");
    std::fs::create_dir_all(custom.join("hooks")).unwrap();
    std::env::set_var("CLAUDE_CONFIG_DIR", &custom);

    let fix = limits("fix", &folder, &[]);
    for target in [custom.join("settings.json"), custom.join("hooks/check.sh")] {
        let call = json!({
            "tool_name": "Write",
            "tool_input": {"file_path": target.to_string_lossy(), "content": "{}"},
            "cwd": folder
        });
        let mut body = std::io::Cursor::new(call.to_string().into_bytes());
        let reply = raw_hook(Cli::Claude, &s, &fix, &mut body);
        assert_eq!(reply.code, 2, "{target:?}: {:?}", reply.stderr);
        assert!(
            reply
                .stderr
                .as_deref()
                .unwrap_or_default()
                .contains("is read by the agent CLI at its start"),
            "{target:?}: {:?}",
            reply.stderr
        );
    }
}
