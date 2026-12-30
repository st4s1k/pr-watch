#![cfg(unix)]

use std::time::Duration;

use prw_adapters::provider::HostProvider;
use prw_core::cli::modelflags::ModelFlags;
use prw_core::cli::provider::Provider;
use prw_core::cli::Cli;
use prw_core::turn::Turn;

#[test]
fn the_sorting_turn_starts_claude_with_telemetry_off() {
    let s = testkit::Sandbox::answering(&serde_json::json!([]));
    s.install("fake-tty", "claude");
    let answer = s.root().join("answer.txt");
    std::fs::write(&answer, r#"{"PRJ-11": {"for": "you"}}"#).unwrap();
    std::env::set_var("FAKE_CLAUDE_ANSWER", &answer);
    let folder = s.root().join("state");
    std::fs::create_dir_all(&folder).unwrap();

    let flags = ModelFlags {
        model: "sonnet".into(),
        effort: "low".into(),
        orchestrator: None,
    };
    let said = HostProvider
        .turn(&Turn {
            cli: Cli::Claude,
            name: "PR Watch · sorting subtasks",
            prompt: "sort PRJ-11",
            folder: &folder,
            reads: &[],
            flags: &flags,
            limit: Duration::from_secs(30),
            no_tools: false,
            use_credits: false,
        })
        .expect("a turn");

    assert!(said.contains("PRJ-11"), "{said}");
    let text = std::fs::read_to_string(s.home().join("claude-starts.jsonl")).unwrap();
    let starts: Vec<serde_json::Value> = text
        .lines()
        .map(|line| serde_json::from_str(line).expect("a start line"))
        .collect();
    assert_eq!(starts.len(), 1, "{starts:?}");
    testkit::assert_quiet_start(&starts[0]);
}

#[test]
fn the_sorting_turn_reads_only_its_state_its_tickets_and_its_two_skill_folders() {
    let s = testkit::Sandbox::answering(&serde_json::json!([]));
    s.install("fake-tty", "claude");
    let args = s.root().join("args.jsonl");
    std::env::set_var("FAKE_TTY_ARGS", &args);
    let folder = s.root().join("state");
    let tickets = s.root().join("acme-tickets");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::create_dir_all(&tickets).unwrap();
    let flags = ModelFlags::default();

    HostProvider
        .turn(&Turn {
            cli: Cli::Claude,
            name: "PR Watch · sorting subtasks",
            prompt: "sort PRJ-11",
            folder: &folder,
            reads: std::slice::from_ref(&tickets),
            flags: &flags,
            limit: Duration::from_secs(30),
            no_tools: false,
            use_credits: false,
        })
        .expect("a turn");

    let start: serde_json::Value =
        serde_json::from_str(std::fs::read_to_string(&args).unwrap().trim()).unwrap();
    let given: Vec<String> = serde_json::from_value(start["args"].clone()).unwrap();
    let after = |flag: &str| -> Vec<&str> {
        given
            .windows(2)
            .filter(|pair| pair[0] == flag)
            .map(|pair| pair[1].as_str())
            .collect()
    };
    let settings: serde_json::Value =
        serde_json::from_str(after("--settings").first().expect("a --settings")).unwrap();
    assert_eq!(
        settings["permissions"]["blockReadsOutsideWorkingDirectories"],
        true
    );
    let denied: Vec<&str> = settings["permissions"]["deny"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(serde_json::Value::as_str)
        .collect();
    assert!(denied.contains(&"Read(**/tokens)"), "{denied:?}");
    assert!(denied.contains(&"Read(**/tokens/**)"), "{denied:?}");
    let skills = s.home().join(".claude").join("skills");
    let folders: Vec<String> = [
        folder.clone(),
        tickets,
        skills.join("ticket-workflow"),
        skills.join("prw-ticket-workflow"),
    ]
    .iter()
    .map(|dir| dir.display().to_string())
    .collect();
    assert_eq!(after("--add-dir"), folders);
    let allowed: Vec<&str> = settings["permissions"]["allow"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(serde_json::Value::as_str)
        .chain(
            given
                .iter()
                .skip_while(|word| *word != "--allowedTools")
                .skip(1)
                .take_while(|word| !word.starts_with("--"))
                .map(String::as_str),
        )
        .collect();
    assert!(allowed.contains(&"Skill"), "{allowed:?}");
    for bare in ["Read", "Glob", "Grep"] {
        assert!(!allowed.contains(&bare), "{bare} in {allowed:?}");
    }
}

#[test]
fn the_agy_sorting_turn_sandboxes_denies_tokens_and_wires_a_read_only_guard_hook() {
    let s = testkit::Sandbox::answering(&serde_json::json!([]));
    let args_log = s.root().join("agy-args.txt");
    let hooks_copy = s.root().join("captured-hooks.json");
    let guard_path_log = s.root().join("guard-dir.txt");
    let script = format!(
        "#!/bin/sh\n\
        : > '{args_log}'\n\
        prev=''\n\
        for arg in \"$@\"; do\n\
          printf '%s\\n' \"$arg\" >> '{args_log}'\n\
          if [ \"$prev\" = '--add-dir' ] && [ -f \"$arg/.agents/hooks.json\" ]; then\n\
            cp \"$arg/.agents/hooks.json\" '{hooks_copy}'\n\
            printf '%s' \"$arg\" > '{guard_path_log}'\n\
          fi\n\
          prev=\"$arg\"\n\
        done\n\
        printf '%s\\n' '{{\"response\":\"{{\\\"PRJ-11\\\":{{\\\"for\\\":\\\"you\\\"}}}}\"}}'\n",
        args_log = args_log.display(),
        hooks_copy = hooks_copy.display(),
        guard_path_log = guard_path_log.display(),
    );
    prw_types::program_file(&s.bin().join("agy"), &script);
    let folder = s.root().join("state");
    let tickets = s.root().join("acme-tickets");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::create_dir_all(&tickets).unwrap();
    let flags = ModelFlags::default();

    let said = HostProvider
        .turn(&Turn {
            cli: Cli::Agy,
            name: "PR Watch · sorting subtasks",
            prompt: "sort PRJ-11",
            folder: &folder,
            reads: std::slice::from_ref(&tickets),
            flags: &flags,
            limit: Duration::from_secs(30),
            no_tools: false,
            use_credits: false,
        })
        .expect("an agy turn");
    assert!(said.contains("PRJ-11"), "{said}");

    let given: Vec<String> = std::fs::read_to_string(&args_log)
        .unwrap()
        .lines()
        .map(String::from)
        .collect();
    assert!(
        given.iter().any(|arg| arg == "--sandbox"),
        "missing --sandbox in {given:?}"
    );
    let after = |flag: &str| -> Vec<&str> {
        given
            .windows(2)
            .filter(|pair| pair[0] == flag)
            .map(|pair| pair[1].as_str())
            .collect()
    };
    let settings: serde_json::Value =
        serde_json::from_str(after("--settings").first().expect("a --settings")).unwrap();
    let denied: Vec<&str> = settings["permissions"]["deny"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(serde_json::Value::as_str)
        .collect();
    for expected in [
        "read_file(**/tokens)",
        "read_file(**/tokens/**)",
        "grep_search(**/tokens*)",
        "find_by_name(**/tokens*)",
        "list_dir(**/tokens*)",
    ] {
        assert!(
            denied.contains(&expected),
            "missing deny {expected} in {denied:?}"
        );
    }

    assert!(
        hooks_copy.is_file(),
        "no --add-dir carried .agents/hooks.json; add-dirs={:?}",
        after("--add-dir")
    );
    let guard_dir = std::fs::read_to_string(&guard_path_log).unwrap();
    assert!(
        !std::path::Path::new(&guard_dir).exists(),
        "guard dir {guard_dir} was not cleaned up"
    );
    let trusted: Vec<&str> = settings["trustedWorkspaces"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(serde_json::Value::as_str)
        .collect();
    assert!(
        trusted.contains(&guard_dir.as_str()),
        "guard dir {guard_dir} missing from trustedWorkspaces {trusted:?}"
    );

    let hooks: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&hooks_copy).unwrap()).unwrap();
    let pre = hooks["prw"]["PreToolUse"]
        .as_array()
        .expect("PreToolUse hooks");
    assert_eq!(pre.len(), 1, "{pre:?}");
    assert_eq!(pre[0]["matcher"], "*");
    let command = pre[0]["hooks"][0]["command"]
        .as_str()
        .expect("guard hook command");
    assert!(command.contains(" guard --cli agy '"), "{command}");
    let (_, rest) = command
        .split_once(" guard --cli agy '")
        .expect("limits payload");
    let raw_limits = rest
        .strip_suffix('\'')
        .expect("closing quote")
        .replace("'\\''", "'");
    let limits: serde_json::Value = serde_json::from_str(&raw_limits).expect("limits json");
    assert_eq!(limits["read_only"], true, "{limits}");
    assert_eq!(limits["folders"], serde_json::json!([]), "{limits}");
    let reads: Vec<&str> = limits["read"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(serde_json::Value::as_str)
        .collect();
    let folder_str = folder.display().to_string();
    let tickets_str = tickets.display().to_string();
    assert!(reads.contains(&folder_str.as_str()), "{reads:?}");
    assert!(reads.contains(&tickets_str.as_str()), "{reads:?}");
    let skills = s.home().join(".claude").join("skills");
    for skill in ["ticket-workflow", "prw-ticket-workflow"] {
        let skill_dir = skills.join(skill).display().to_string();
        assert!(reads.contains(&skill_dir.as_str()), "{reads:?}");
    }

    let _ = std::fs::remove_file(&hooks_copy);
    HostProvider
        .turn(&Turn {
            cli: Cli::Agy,
            name: "PR Watch · sorting subtasks",
            prompt: "sort PRJ-11",
            folder: &folder,
            reads: std::slice::from_ref(&tickets),
            flags: &flags,
            limit: Duration::from_secs(30),
            no_tools: true,
            use_credits: false,
        })
        .expect("zero-tool agy turn");
    assert!(
        !hooks_copy.is_file(),
        "no_tools agy turn must not attach a guard hook folder"
    );
}

fn body<'a>(text: &'a str, function: &str) -> &'a str {
    let from = text
        .find(&format!("fn {function}("))
        .unwrap_or_else(|| panic!("no fn {function}"));
    let rest = &text[from..];
    let to = rest[1..]
        .find("\n    fn ")
        .or_else(|| rest[1..].find("\nfn "))
        .map_or(rest.len(), |at| at + 1);
    &rest[..to]
}

fn sources(root: &std::path::Path) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut walk = vec![root.join("crates")];
    while let Some(dir) = walk.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if path.is_dir() && name != "tests" && name != "target" {
                walk.push(path);
            } else if path.extension().is_some_and(|end| end == "rs") {
                let file = path
                    .strip_prefix(root)
                    .unwrap_or(&path)
                    .display()
                    .to_string();
                found.push((file, std::fs::read_to_string(&path).unwrap_or_default()));
            }
        }
    }
    found
}

#[test]
fn every_start_of_claude_carries_the_guard_hook_or_the_read_block_or_is_a_chat() {
    enum Held {
        ReadBlock,
        GuardOrChat {
            holder: &'static str,
            function: &'static str,
        },
        DevBoardOnly,
    }
    let starts = [
        (
            "crates/adapters/src/provider.rs",
            "message",
            Held::ReadBlock,
        ),
        (
            "crates/adapters/src/provider.rs",
            "claude_turn",
            Held::ReadBlock,
        ),
        (
            "crates/core/src/cli/launch.rs",
            "claude_command",
            Held::GuardOrChat {
                holder: "crates/features/sessions/src/commandline.rs",
                function: "settings_json",
            },
        ),
        (
            "crates/core/src/cli/headless.rs",
            "claude_args",
            Held::DevBoardOnly,
        ),
    ];
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let all = sources(&root);
    let text = |file: &str| {
        &all.iter()
            .find(|(name, _)| name == file)
            .unwrap_or_else(|| panic!("no {file}"))
            .1
    };
    let mut found: Vec<&str> = all
        .iter()
        .flat_map(|(file, text)| text.matches("\"--permission-mode\"").map(|_| file.as_str()))
        .collect();
    found.sort_unstable();
    let mut listed: Vec<&str> = starts.iter().map(|(file, _, _)| *file).collect();
    listed.sort_unstable();
    assert_eq!(found, listed, "a start of Claude is missing from this list");
    for (file, function, held) in &starts {
        let start = body(text(file), function);
        assert!(
            start.contains("\"--permission-mode\""),
            "{file}: {function}"
        );
        match held {
            Held::ReadBlock => assert!(
                start.contains("\"blockReadsOutsideWorkingDirectories\": true"),
                "{file}: {function} has no read block"
            ),
            Held::GuardOrChat { holder, function } => {
                let settings = body(text(holder), function);
                for mark in [
                    "(options.words != Kind::Chat).then(|| self.guard_command(",
                    "Hooks::claude_events(prw, id.as_str(), guard.as_deref())",
                ] {
                    assert!(
                        settings.contains(mark),
                        "{holder}: {function} has no {mark}"
                    );
                }
            }
            Held::DevBoardOnly => {
                let shipped: Vec<&str> = all
                    .iter()
                    .filter(|(name, text)| {
                        !name.starts_with("crates/core/src/cli/")
                            && text.contains("RunCommand::Headless(")
                    })
                    .map(|(name, _)| name.as_str())
                    .collect();
                assert!(shipped.is_empty(), "{shipped:?} start a headless Claude");
            }
        }
    }
}

#[test]
fn a_message_runs_the_claude_on_the_path_in_its_folder_with_its_prompt_name_and_locked_flags() {
    let s = testkit::Sandbox::answering(&serde_json::json!([]));
    s.install("fake-claude", "claude");
    let log = s.root().join("claude.log");
    std::env::set_var("FAKE_CLAUDE_LOG", &log);
    let folder = s.root().join("orders");
    std::fs::create_dir_all(&folder).unwrap();

    let said = HostProvider.message(&folder, "say SENT", "PR Watch · to orders");

    assert_eq!(said.expect("claude ran").trim(), "");
    let call: Vec<String> =
        serde_json::from_str(std::fs::read_to_string(&log).unwrap().trim()).unwrap();
    assert_eq!(
        call,
        [
            prw_types::hostpath::HostPath::canonical(&folder)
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
            "--settings",
            r#"{"permissions":{"blockReadsOutsideWorkingDirectories":true}}"#,
        ]
    );
}

mod plan {
    use prw_adapters::provider::HostProvider;
    use prw_adapters::systemclock::SystemClock;
    use prw_core::cli::provider::Provider;
    use prw_core::plan::Plan;
    use prw_core::PlanError;
    use prw_types::clocks::Clock;
    use testkit::FakeJira;

    const PATH: &str = "/api/oauth/usage";

    fn at(address: &str) {
        std::env::set_var("PRW_PLAN_ADDRESS", address);
        std::env::set_var("PRW_PLAN_TOKEN", "the-token");
        std::env::set_var("PRW_PLAN_TYPE", "max");
    }

    #[test]
    fn a_plan_read_sends_its_token_and_names_itself_like_claude_code() {
        let answer = r#"{"seven_day": {"utilization": 37, "resets_at": "2026-11-08T00:00:00+00:00"},
            "five_hour": {"utilization": 52, "resets_at": "2026-11-04T14:00:00+00:00"}}"#;
        let fake = FakeJira::start(&[(&format!("GET {PATH}"), answer)]);
        at(&format!("{}{PATH}", fake.url));

        let read = HostProvider.plan();

        assert_eq!(
            read.expect("a plan"),
            Plan {
                week: 37.0,
                week_reset: "2026-11-08T00:00:00+00:00".into(),
                window: Some(52.0),
                window_reset: Some("2026-11-04T14:00:00+00:00".into()),
                kind: Some("max".into()),
            }
        );
        let seen = fake.seen();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].header("authorization"), Some("Bearer the-token"));
        assert!(
            seen[0]
                .header("user-agent")
                .is_some_and(|agent| agent.starts_with("claude-code/")),
            "{seen:?}"
        );
    }

    #[test]
    fn a_plan_read_that_never_answers_ends_at_its_limit() {
        let hang = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        at(&format!("http://{}{PATH}", hang.local_addr().unwrap()));
        std::env::set_var("PRW_PLAN_LIMIT_MS", "700");
        let started = SystemClock.begin();

        let read = HostProvider.plan();

        assert!(matches!(read, Err(PlanError::NoNetwork)), "{read:?}");
        assert!(SystemClock.elapsed(started) < 5.0);
    }

    #[test]
    fn a_plan_answer_that_is_no_json_is_a_changed_answer() {
        let fake = FakeJira::start(&[(&format!("GET {PATH}"), "<html>moved</html>")]);
        at(&format!("{}{PATH}", fake.url));

        let read = HostProvider.plan();

        assert!(matches!(read, Err(PlanError::AnswerChanged)), "{read:?}");
    }
}
