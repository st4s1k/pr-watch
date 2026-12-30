use prw_core::cli::modelflags::ModelFlags;

use super::*;

#[test]
fn agy_turn_args_pass_json_timeout_no_slash_and_read_only_settings() {
    let flags = ModelFlags {
        model: "gemini-4-neon".into(),
        effort: String::new(),
        orchestrator: Some(json!({"enabled": true, "executorModel": "gemini-4-neon"})),
    };
    let turn = Turn {
        cli: Cli::Agy,
        name: "PR Watch · sorting subtasks",
        prompt: "sort PRJ-11",
        folder: Path::new("/work/state"),
        reads: &[],
        flags: &flags,
        limit: Duration::from_secs(90),
        no_tools: false,
        use_credits: false,
    };
    let guard = AgyGuardDir::create(&[]).unwrap();
    let args = agy_args(&turn, Some(guard.path())).unwrap();
    let guard_str = guard.path().display().to_string();
    assert!(args.windows(2).any(|w| w == ["-p", "sort PRJ-11"]));
    assert!(args.windows(2).any(|w| w == ["--output-format", "json"]));
    assert!(args.windows(2).any(|w| w == ["--print-timeout", "90s"]));
    assert!(args.contains(&"--disable-slash-commands".to_string()));
    assert!(args.contains(&"--sandbox".to_string()));
    assert!(args
        .windows(2)
        .any(|w| w == ["--add-dir", guard_str.as_str()]));
    assert!(args.windows(2).any(|w| w == ["--model", "gemini-4-neon"]));
    assert!(!args.contains(&"--effort".to_string()));
    let pos = args.iter().position(|a| a == "--settings").unwrap();
    let settings: Value = serde_json::from_str(&args[pos + 1]).unwrap();
    let trusted: Vec<&str> = settings["trustedWorkspaces"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert_eq!(trusted.first().copied(), Some("/work/state"));
    assert!(trusted.contains(&guard_str.as_str()), "{trusted:?}");
    assert_eq!(settings["permissions"]["deny"], json!(AGY_READ_ONLY_DENY));
    assert_eq!(settings["orchestrator"]["enabled"], true);
    assert_eq!(settings["useG1Credits"], json!(false));
}

#[test]
fn agy_turn_includes_reads_and_skills_and_claude_read_rule_formats_per_os() {
    let flags = ModelFlags::default();
    let read_dir = PathBuf::from("/work/tickets/PRJ-1");
    let turn = Turn {
        cli: Cli::Agy,
        name: "PR Watch · sorting subtasks",
        prompt: "sort PRJ-1",
        folder: Path::new("/work/state"),
        reads: std::slice::from_ref(&read_dir),
        flags: &flags,
        limit: Duration::from_secs(90),
        no_tools: false,
        use_credits: false,
    };
    let guard = AgyGuardDir::create(&[]).unwrap();
    let args = agy_args(&turn, Some(guard.path())).unwrap();
    let pos = args.iter().position(|a| a == "--settings").unwrap();
    let settings: Value = serde_json::from_str(&args[pos + 1]).unwrap();
    let trusted: Vec<&str> = settings["trustedWorkspaces"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let add_dirs: Vec<&str> = args
        .windows(2)
        .filter(|pair| pair[0] == "--add-dir")
        .map(|pair| pair[1].as_str())
        .collect();
    assert!(trusted.contains(&"/work/state"), "{trusted:?}");
    assert!(trusted.contains(&"/work/tickets/PRJ-1"), "{trusted:?}");
    assert!(add_dirs.contains(&"/work/tickets/PRJ-1"), "{add_dirs:?}");
    if let Some(skills) = prw_core::claude::skills_folder() {
        for skill in SKILLS {
            let expected = skills.join(skill).display().to_string();
            assert!(
                trusted.contains(&expected.as_str()),
                "missing {expected} in {trusted:?}"
            );
            assert!(
                add_dirs.contains(&expected.as_str()),
                "missing {expected} in {add_dirs:?}"
            );
        }
    }

    assert_eq!(
        read_rule(Path::new("/Users/ann/repo")),
        "Read(/Users/ann/repo/**)"
    );
    assert_eq!(
        read_rule(Path::new("/Users/ann/repo/")),
        "Read(/Users/ann/repo/**)"
    );
    assert_eq!(
        read_rule(Path::new(r"C:\Users\ann\repo")),
        "Read(C:/Users/ann/repo/**)"
    );
    assert_eq!(
        read_rule(Path::new(r"\\?\C:\Users\ann\repo")),
        "Read(C:/Users/ann/repo/**)"
    );
}

#[test]
fn zero_tool_turn_passes_empty_tools_for_claude_and_deny_all_for_agy() {
    let flags = ModelFlags::default();
    let claude_turn = Turn {
        cli: Cli::Claude,
        name: "learned-rules",
        prompt: "classify",
        folder: Path::new("/work/state"),
        reads: &[],
        flags: &flags,
        limit: Duration::from_secs(60),
        no_tools: true,
        use_credits: false,
    };
    let (tools, folders, allow) = HostProvider::claude_scope(&claude_turn);
    assert_eq!(tools, "");
    assert_eq!(folders, Vec::<PathBuf>::new());
    assert_eq!(allow, Vec::<String>::new());

    let agy_turn = Turn {
        cli: Cli::Agy,
        ..claude_turn
    };
    let args = agy_args(&agy_turn, None).unwrap();
    let pos = args.iter().position(|a| a == "--settings").unwrap();
    let settings: Value = serde_json::from_str(&args[pos + 1]).unwrap();
    assert!(settings.get("trustedWorkspaces").is_none());
    assert_eq!(settings["permissions"]["deny"], json!(["*"]));
    assert_eq!(settings["useG1Credits"], json!(false));

    let agy_credits_zero_tool = Turn {
        use_credits: true,
        ..agy_turn
    };
    let args = agy_args(&agy_credits_zero_tool, None).unwrap();
    let pos = args.iter().position(|a| a == "--settings").unwrap();
    let settings: Value = serde_json::from_str(&args[pos + 1]).unwrap();
    assert_eq!(settings["useG1Credits"], json!(true));
    assert_eq!(settings["permissions"]["deny"], json!(["*"]));

    let agy_credits_tools = Turn {
        no_tools: false,
        ..agy_credits_zero_tool
    };
    let guard = AgyGuardDir::create(&[]).unwrap();
    let args = agy_args(&agy_credits_tools, Some(guard.path())).unwrap();
    let pos = args.iter().position(|a| a == "--settings").unwrap();
    let settings: Value = serde_json::from_str(&args[pos + 1]).unwrap();
    assert_eq!(settings["useG1Credits"], json!(true));
    assert_eq!(settings["permissions"]["deny"], json!(AGY_READ_ONLY_DENY));
}

#[test]
fn agy_response_reads_the_json_response_field_or_falls_back_to_raw() {
    assert_eq!(
        agy_response(r#"{"response":"{\"PRJ-11\": {\"for\": \"you\"}}"}"#),
        r#"{"PRJ-11": {"for": "you"}}"#
    );
    assert_eq!(agy_response("plain text"), "plain text");
}

#[test]
fn agy_read_only_turn_denies_write_network_mcp_and_tokens() {
    let flags = ModelFlags::default();
    let turn = Turn {
        cli: Cli::Agy,
        name: "PR Watch · sorting subtasks",
        prompt: "sort PRJ-11",
        folder: Path::new("/work/scratch"),
        reads: &[PathBuf::from("/work/tickets/PRJ-1")],
        flags: &flags,
        limit: Duration::from_secs(90),
        no_tools: false,
        use_credits: false,
    };
    let guard = AgyGuardDir::create(&[]).unwrap();
    let args = agy_args(&turn, Some(guard.path())).unwrap();
    let pos = args.iter().position(|a| a == "--settings").unwrap();
    let settings: Value = serde_json::from_str(&args[pos + 1]).unwrap();
    let denies: Vec<&str> = settings["permissions"]["deny"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    for expected in [
        "command(*)",
        "write_file",
        "edit_file",
        "search_web",
        "mcp_*",
        "call_mcp_tool",
        "read_file(**/tokens)",
        "read_file(**/tokens*)",
        "read_file(**/tokens/**)",
        "view_file(**/tokens*)",
        "view_file(**/tokens/**)",
        "grep_search(**/tokens*)",
        "grep_search(**/tokens/**)",
        "find_by_name(**/tokens*)",
        "find_by_name(**/tokens/**)",
        "list_dir(**/tokens*)",
        "list_dir(**/tokens/**)",
    ] {
        assert!(
            denies.contains(&expected),
            "missing deny {expected} in {denies:?}"
        );
    }
}

#[test]
fn agy_args_refuses_missing_or_unverified_guard_dir() {
    let dir = testkit::Sandbox::answering(&json!([]));
    let flags = ModelFlags::default();
    let turn = Turn {
        cli: Cli::Agy,
        name: "PR Watch · sorting subtasks",
        prompt: "sort PRJ-11",
        folder: dir.root(),
        reads: &[],
        flags: &flags,
        limit: Duration::from_secs(90),
        no_tools: false,
        use_credits: false,
    };

    assert!(
        agy_args(&turn, None).is_err(),
        "tool-enabled agy turn must refuse missing guard_dir"
    );
    assert!(
        agy_args(&turn, Some(&dir.root().join("missing-guard"))).is_err(),
        "tool-enabled agy turn must refuse non-existent guard_dir"
    );

    let regular_file = dir.root().join("not-a-dir");
    std::fs::write(&regular_file, b"{}").unwrap();
    assert!(
        agy_args(&turn, Some(&regular_file)).is_err(),
        "tool-enabled agy turn must refuse regular file guard_dir"
    );

    let missing_hooks = AgyGuardDir::create_at(dir.root().join("missing-hooks"), &[]).unwrap();
    std::fs::remove_file(missing_hooks.path().join(".agents").join("hooks.json")).unwrap();
    assert!(
        agy_args(&turn, Some(missing_hooks.path())).is_err(),
        "tool-enabled agy turn must refuse missing .agents/hooks.json"
    );

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        let target = dir.root().join("real-target");
        let link = dir.root().join("guard-link");
        std::fs::create_dir_all(&target).unwrap();
        std::os::unix::fs::symlink(&target, &link).unwrap();
        assert!(
            agy_args(&turn, Some(&link)).is_err(),
            "tool-enabled agy turn must refuse symlinked guard_dir"
        );

        let permissive_dir =
            AgyGuardDir::create_at(dir.root().join("permissive-dir"), &[]).unwrap();
        std::fs::set_permissions(
            permissive_dir.path(),
            std::fs::Permissions::from_mode(0o0777),
        )
        .unwrap();
        assert!(
            agy_args(&turn, Some(permissive_dir.path())).is_err(),
            "tool-enabled agy turn must refuse 0o777 guard_dir"
        );
        std::fs::set_permissions(
            permissive_dir.path(),
            std::fs::Permissions::from_mode(0o700),
        )
        .unwrap();

        let symlink_hooks = AgyGuardDir::create_at(dir.root().join("symlink-hooks"), &[]).unwrap();
        let hooks_path = symlink_hooks.path().join(".agents").join("hooks.json");
        let real_hooks = dir.root().join("other-hooks.json");
        std::fs::write(&real_hooks, b"{}").unwrap();
        std::fs::remove_file(&hooks_path).unwrap();
        std::os::unix::fs::symlink(&real_hooks, &hooks_path).unwrap();
        assert!(
            agy_args(&turn, Some(symlink_hooks.path())).is_err(),
            "tool-enabled agy turn must refuse symlinked .agents/hooks.json"
        );

        let permissive_hooks =
            AgyGuardDir::create_at(dir.root().join("permissive-hooks"), &[]).unwrap();
        std::fs::set_permissions(
            permissive_hooks.path().join(".agents").join("hooks.json"),
            std::fs::Permissions::from_mode(0o0644),
        )
        .unwrap();
        assert!(
            agy_args(&turn, Some(permissive_hooks.path())).is_err(),
            "tool-enabled agy turn must refuse 0o644 .agents/hooks.json"
        );
    }

    let valid = AgyGuardDir::create_at(dir.root().join("valid-guard"), &[]).unwrap();
    let args = agy_args(&turn, Some(valid.path())).expect("valid guard_dir accepted");
    let valid_str = valid.path().display().to_string();
    assert!(args
        .windows(2)
        .any(|pair| pair == ["--add-dir", valid_str.as_str()]));
}

#[cfg(target_os = "macos")]
fn stand_in(dir: &std::path::Path, body: &str) -> String {
    let path = dir.join("security");
    prw_types::program_file(&path, &format!("#!/bin/sh\n{body}\n"));
    path.to_str().unwrap().to_string()
}

#[cfg(target_os = "macos")]
#[test]
fn on_macos_the_login_is_read_through_the_security_command() {
    let dir = std::env::temp_dir().join(format!("prw-security-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let ok = stand_in(
        &dir,
        r#"[ "$*" = "find-generic-password -s Claude Code-credentials -w" ] && echo '{"claudeAiOauth": {"accessToken": "t1", "subscriptionType": "max"}}'"#,
    );
    let raw = security_item(&ok, Duration::from_secs(60)).unwrap();
    assert_eq!(token_in(&raw).as_deref(), Some("t1"));
    assert_eq!(kind_in(&raw).as_deref(), Some("max"));
    let failing = stand_in(&dir, "exit 44");
    assert_eq!(security_item(&failing, Duration::from_secs(60)), None);
    assert_eq!(
        security_item("/nonexistent/security", Duration::from_secs(60)),
        None
    );
    let waiting = stand_in(&dir, "sleep 30");
    let at = Instant::now();
    assert_eq!(security_item(&waiting, Duration::from_millis(300)), None);
    assert!(at.elapsed() < Duration::from_secs(20), "ended at its limit");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn the_plan_type_is_the_logins_subscription_type() {
    let login = r#"{"claudeAiOauth": {"accessToken": "t", "subscriptionType": "max"}}"#;
    assert_eq!(kind_in(login).as_deref(), Some("max"));
    assert_eq!(kind_in("a-bare-token"), None);
    assert_eq!(kind_in(r#"{"claudeAiOauth": {"accessToken": "t"}}"#), None);
    let tiered = |tier: &str| {
        kind_in(&format!(
            r#"{{"claudeAiOauth": {{"subscriptionType": "max", "rateLimitTier": "{tier}"}}}}"#
        ))
    };
    assert_eq!(tiered("default_claude_max_20x").as_deref(), Some("ultra"));
    assert_eq!(tiered("default_claude_max_5x").as_deref(), Some("max"));
    assert_eq!(tiered("default_claude_max").as_deref(), Some("max"));
    assert_eq!(tiered("").as_deref(), Some("max"));
}

fn answering(status: &'static str, headers: &'static str) -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        use std::io::{Read, Write};
        for stream in listener.incoming().flatten() {
            let mut stream = stream;
            let _request = stream.read(&mut [0; 2048]);
            let answer = format!(
                "HTTP/1.1 {status}\r\n{headers}Content-Length: 0\r\nConnection: close\r\n\r\n"
            );
            stream.write_all(answer.as_bytes()).ok();
        }
    });
    address
}

#[test]
fn a_retry_after_in_seconds_or_as_a_date_is_the_time_to_wait_until() {
    assert_eq!(retry_after("120", 1_000), Some(1_120));
    assert_eq!(
        retry_after("Wed, 21 Oct 2015 07:28:00 GMT", 1_000),
        Some(1_445_412_480)
    );
    assert_eq!(retry_after("soon", 1_000), None);
}

#[test]
fn a_429_keeps_its_wait_between_five_minutes_and_two_hours() {
    std::env::set_var("PRW_NOW", "2026-12-02T10:00:00Z");
    let now = clock::now();
    let until = |headers| {
        std::env::set_var(
            "PRW_PLAN_ADDRESS",
            answering("429 Too Many Requests", headers),
        );
        match read() {
            Err(PlanError::Limited { until }) => until,
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(until("Retry-After: 1200\r\n"), Some(now + 1200));
    assert_eq!(until("Retry-After: 100000\r\n"), Some(now + LONGEST_WAIT));
    assert_eq!(until("Retry-After: 1\r\n"), Some(now + SHORTEST_WAIT));
    assert_eq!(until(""), None);
    assert_eq!(PlanError::Limited { until: None }.to_string(), "HTTP 429");
}

#[test]
fn oauth_usage_does_not_follow_redirects() {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    let target = TcpListener::bind("127.0.0.1:0").unwrap();
    let target_addr = target.local_addr().unwrap();
    let target_hits = Arc::new(AtomicUsize::new(0));
    let hits_in = Arc::clone(&target_hits);
    std::thread::spawn(move || {
        for mut stream in target.incoming().flatten() {
            hits_in.fetch_add(1, Ordering::SeqCst);
            let _ = stream.read(&mut [0; 2048]);
            let body = r#"{"five_hour":{"utilization":10.0,"resets_at":"2026-12-02T15:00:00Z"},"seven_day":{"utilization":20.0,"resets_at":"2026-12-09T10:00:00Z"}}"#;
            let reply = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(reply.as_bytes());
        }
    });

    let redirect = TcpListener::bind("127.0.0.1:0").unwrap();
    let redirect_url = format!("http://{}", redirect.local_addr().unwrap());
    let location = format!("http://{target_addr}/usage");
    std::thread::spawn(move || {
        for mut stream in redirect.incoming().flatten() {
            let _ = stream.read(&mut [0; 2048]);
            let reply = format!(
                "HTTP/1.1 302 Found\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            );
            let _ = stream.write_all(reply.as_bytes());
        }
    });

    std::env::set_var("PRW_PLAN_ADDRESS", redirect_url);
    std::env::set_var("PRW_PLAN_TOKEN", "secret-bearer");
    let got = read();
    std::env::remove_var("PRW_PLAN_ADDRESS");
    std::env::remove_var("PRW_PLAN_TOKEN");
    assert!(matches!(got, Err(PlanError::Http(302))), "{got:?}");
    assert_eq!(target_hits.load(Ordering::SeqCst), 0);
}

#[test]
fn oauth_usage_refuses_non_loopback_http() {
    std::env::set_var("PRW_PLAN_ADDRESS", "http://192.0.2.1:81/usage");
    std::env::set_var("PRW_PLAN_LIMIT_MS", "2000");
    let started = Instant::now();
    let got = read();
    let elapsed = started.elapsed();
    std::env::remove_var("PRW_PLAN_ADDRESS");
    std::env::remove_var("PRW_PLAN_LIMIT_MS");
    assert!(matches!(got, Err(PlanError::NoNetwork)), "{got:?}");
    assert!(elapsed < Duration::from_millis(500), "took {elapsed:?}");
}

#[test]
fn oauth_usage_rejects_oversize_response_body() {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let handle = std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let _ = stream.read(&mut [0; 2048]);
            let json = r#"{"five_hour":{"utilization":10.0,"resets_at":"2026-12-02T15:00:00Z"},"seven_day":{"utilization":20.0,"resets_at":"2026-12-09T10:00:00Z"}}"#;
            let pad = " ".repeat(1_200_000);
            let total = pad.len() + json.len();
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {total}\r\nConnection: close\r\n\r\n"
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(pad.as_bytes());
            let _ = stream.write_all(json.as_bytes());
        }
    });

    std::env::set_var("PRW_PLAN_ADDRESS", url);
    let got = read();
    std::env::remove_var("PRW_PLAN_ADDRESS");
    let _ = handle.join();
    assert!(matches!(got, Err(PlanError::AnswerChanged)), "{got:?}");
}

#[test]
fn oauth_usage_marks_payment_or_inactive_subscription_as_subscription_ended() {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    let serve = |status: &'static str, body: &'static str| -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let _ = stream.read(&mut [0; 2048]);
                let reply = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(reply.as_bytes());
            }
        });
        url
    };

    std::env::set_var(
        "PRW_PLAN_ADDRESS",
        serve(
            "403 Forbidden",
            r#"{"error":{"message":"Your Claude subscription has ended"}}"#,
        ),
    );
    std::env::set_var("PRW_PLAN_TOKEN", "tok");
    let ended = read();
    assert!(
        matches!(ended, Err(PlanError::SubscriptionEnded(_))),
        "{ended:?}"
    );

    std::env::set_var("PRW_PLAN_ADDRESS", serve("402 Payment Required", "{}"));
    let pay = read();
    assert!(
        matches!(pay, Err(PlanError::SubscriptionEnded(_))),
        "{pay:?}"
    );

    std::env::remove_var("PRW_PLAN_ADDRESS");
    std::env::remove_var("PRW_PLAN_TOKEN");
}
