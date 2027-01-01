use prw_core::cli::Cli;
use serde_json::json;

#[cfg(unix)]
use crate::world::outside_dir;
use crate::world::{
    bash, bash_path, check_for, claude_tool, hook, refused, tool_call_for, world, World,
};

#[test]
fn review_reads_tickets_dir_but_refuses_writes_and_redirects_there() {
    let (s, _) = world();
    let job = s.job_dir();
    let job_str = job.to_string_lossy().into_owned();
    let tickets = s.work_dir().parent().unwrap().join("tickets-ro");
    let story = tickets.join("PRJ-1");
    std::fs::create_dir_all(&story).unwrap();
    let work_md = story.join("WORK.md");
    std::fs::write(&work_md, "plan\n").unwrap();
    let work_str = bash_path(&work_md.to_string_lossy());
    let lim = json!({
        "kind": "review",
        "folders": [&job_str],
        "tickets_dir": tickets.to_string_lossy(),
    })
    .to_string();

    for cli in [Cli::Claude, Cli::Agy] {
        let read_tool = if cli == Cli::Claude {
            "Read"
        } else {
            "read_file"
        };
        let write_tool = if cli == Cli::Claude {
            "Write"
        } else {
            "write_file"
        };
        let edit_tool = if cli == Cli::Claude {
            "Edit"
        } else {
            "edit_file"
        };
        let bash_tool = if cli == Cli::Claude {
            "Bash"
        } else {
            "run_command"
        };

        let read_out = check_for(
            cli,
            &s,
            &lim,
            &tool_call_for(cli, read_tool, &work_str, &job_str, "sess-1"),
        );
        assert_eq!(read_out.code, 0, "{cli:?} read: {}", read_out.err);

        let cat_out = check_for(
            cli,
            &s,
            &lim,
            &tool_call_for(
                cli,
                bash_tool,
                &format!("cat {work_str}"),
                &job_str,
                "sess-1",
            ),
        );
        assert_eq!(cat_out.code, 0, "{cli:?} cat: {}", cat_out.err);

        for tool in [write_tool, edit_tool] {
            let out = check_for(
                cli,
                &s,
                &lim,
                &tool_call_for(cli, tool, &work_str, &job_str, "sess-1"),
            );
            assert!(
                refused(&out) && out.err.contains("read-only"),
                "{cli:?} {tool}: {}",
                out.err
            );
        }

        for cmd in [
            format!("echo poisoned > {work_str}"),
            format!("sed -i '' 's/plan/evil/' {work_str}"),
            format!("tee {work_str}"),
        ] {
            let out = check_for(
                cli,
                &s,
                &lim,
                &tool_call_for(cli, bash_tool, &cmd, &job_str, "sess-1"),
            );
            assert!(
                refused(&out) && out.err.contains("read-only"),
                "{cli:?} {cmd}: {}",
                out.err
            );
        }
    }
}

#[test]
fn guarded_sessions_refuse_shared_temp_dir_writes_and_allow_own_scratchpad() {
    let (s, folder) = world();
    let job = s.job_dir();
    let job_str = job.to_string_lossy().into_owned();
    let shared_sibling = bash_path(
        &std::env::temp_dir()
            .join(format!("prw-shared-sibling-{}.txt", std::process::id()))
            .to_string_lossy(),
    );

    for (kind, cwd_path, cwd_str) in [
        ("review", job.as_path(), job_str.as_str()),
        ("watch", job.as_path(), job_str.as_str()),
        ("build", s.work_dir().as_path(), folder.as_str()),
        ("fix", s.work_dir().as_path(), folder.as_str()),
    ] {
        let lim = json!({
            "kind": kind,
            "folders": [cwd_str],
        })
        .to_string();

        for tool in ["Write", "Edit"] {
            let out = hook(
                &s,
                &lim,
                &claude_tool(tool, &shared_sibling, cwd_str, "sess-1"),
            );
            assert!(refused(&out), "{kind} {tool} shared temp: {}", out.err);
        }

        for cmd in [
            format!("echo x > {shared_sibling}"),
            format!("touch {shared_sibling}"),
            format!("tee {shared_sibling}"),
        ] {
            let out = hook(&s, &lim, &claude_tool("Bash", &cmd, cwd_str, "sess-1"));
            assert!(refused(&out), "{kind} {cmd}: {}", out.err);
        }

        let own_pad = bash_path(
            &World::scratchpad_for(Cli::Claude, cwd_path, "sess-1")
                .join("note.md")
                .to_string_lossy(),
        );
        let pad_write = hook(&s, &lim, &claude_tool("Write", &own_pad, cwd_str, "sess-1"));
        assert_eq!(
            pad_write.code, 0,
            "{kind} own scratchpad: {}",
            pad_write.err
        );

        let pad_redir = hook(
            &s,
            &lim,
            &claude_tool("Bash", &format!("echo x > {own_pad}"), cwd_str, "sess-1"),
        );
        assert_eq!(
            pad_redir.code, 0,
            "{kind} own scratchpad redirect: {}",
            pad_redir.err
        );

        let other_pad = bash_path(
            &World::scratchpad_for(Cli::Claude, cwd_path, "sess-2")
                .join("note.md")
                .to_string_lossy(),
        );
        let other_out = hook(
            &s,
            &lim,
            &claude_tool("Write", &other_pad, cwd_str, "sess-1"),
        );
        assert!(
            refused(&other_out),
            "{kind} sibling scratchpad: {}",
            other_out.err
        );
    }
}

#[test]
fn shellcheck_refuses_external_sources_flags_and_allows_plain_checks() {
    let (s, folder) = world();
    for kind in ["review", "build"] {
        let lim = json!({
            "kind": kind,
            "folders": [&folder],
        })
        .to_string();

        for ok in [
            "shellcheck a.txt",
            "shellcheck -s bash a.txt",
            "shellcheck -a a.txt",
        ] {
            let out = hook(&s, &lim, &claude_tool("Bash", ok, &folder, "sess-1"));
            assert_eq!(out.code, 0, "{kind} {ok}: {}", out.err);
        }

        for bad in [
            "shellcheck -x a.txt",
            "shellcheck --external-sources a.txt",
            "shellcheck -ax a.txt",
        ] {
            let out = hook(&s, &lim, &claude_tool("Bash", bad, &folder, "sess-1"));
            assert!(refused(&out), "{kind} {bad} must refuse: {}", out.err);
        }
    }
}

#[test]
fn read_only_agy_guard_allows_scoped_reads_and_blocks_outside_tokens_and_mutations() {
    let (s, folder) = world();
    let tickets = s.work_dir().parent().unwrap().join("acme-tickets");
    std::fs::create_dir_all(&tickets).unwrap();
    let note = tickets.join("WORK.md");
    std::fs::write(&note, "notes\n").unwrap();
    let nested_tokens = s.work_dir().join("tokens");
    std::fs::create_dir_all(&nested_tokens).unwrap();
    std::fs::write(nested_tokens.join("gh"), "secret\n").unwrap();
    let outside = s.work_dir().parent().unwrap().join("outside-docs");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("secret.txt"), "top-secret\n").unwrap();
    let state_tokens = s.state_dir.tokens();
    std::fs::create_dir_all(&state_tokens).unwrap();
    std::fs::write(state_tokens.join("jira"), "token\n").unwrap();

    let lim = json!({
        "kind": "plan",
        "read_only": true,
        "folders": [],
        "read": [&folder, tickets.to_string_lossy()],
    })
    .to_string();

    let call = |tool: &str, args: serde_json::Value| {
        json!({
            "cwd": &folder,
            "conversationId": "conv-1",
            "toolCall": {"name": tool, "args": args},
        })
    };

    for ok in [
        call("read_file", json!({"Path": format!("{folder}/a.txt")})),
        call("read_file", json!({"Path": note.to_string_lossy()})),
        call(
            "grep_search",
            json!({"SearchPath": tickets.to_string_lossy()}),
        ),
        call(
            "find_by_name",
            json!({"SearchDirectory": tickets.to_string_lossy()}),
        ),
        call("list_dir", json!({"DirectoryPath": &folder})),
    ] {
        let out = check_for(Cli::Agy, &s, &lim, &ok);
        assert_eq!(out.code, 0, "expected allow for {ok}: {}", out.err);
    }

    for bad in [
        call("read_file", json!({"Path": "~/.ssh/id_rsa"})),
        call("read_file", json!({"Path": "~/Documents/private.txt"})),
        call(
            "read_file",
            json!({"Path": outside.join("secret.txt").to_string_lossy()}),
        ),
        call(
            "grep_search",
            json!({"SearchPath": state_tokens.to_string_lossy()}),
        ),
        call(
            "find_by_name",
            json!({"SearchDirectory": state_tokens.to_string_lossy()}),
        ),
        call(
            "list_dir",
            json!({"DirectoryPath": state_tokens.to_string_lossy()}),
        ),
        call(
            "read_file",
            json!({"Path": nested_tokens.join("gh").to_string_lossy()}),
        ),
        call(
            "grep_search",
            json!({"SearchPath": nested_tokens.to_string_lossy()}),
        ),
        call("grep_search", json!({})),
        call("write_file", json!({"Path": format!("{folder}/a.txt")})),
        call("edit_file", json!({"Path": format!("{folder}/a.txt")})),
        call("run_command", json!({"CommandLine": "ls"})),
        call("search_web", json!({"query": "test"})),
        call("ask_question", json!({})),
        call("manage_task", json!({})),
    ] {
        let out = check_for(Cli::Agy, &s, &lim, &bad);
        assert!(refused(&out), "expected deny for {bad}: {}", out.err);
    }

    let checkout_call = call("read_file", json!({"Path": "/tmp/checkouts/repo/file.rs"}));
    let checkout_out = crate::world::check_placed_agy(&s, &lim, &checkout_call);
    assert!(
        refused(&checkout_out),
        "checkout read must refuse without panicking: {}",
        checkout_out.err
    );
}

#[test]
fn claude_glob_and_grep_patterns_and_unlisted_tools_fail_closed() {
    let (s, folder) = world();
    let review = json!({"kind": "review", "folders": [&folder]}).to_string();
    let fix = json!({"kind": "fix", "folders": [&folder]}).to_string();
    let allowed_glob = format!("{}/src/*.rs", bash_path(&folder));

    for bad in [
        json!({"tool_name": "Glob", "tool_input": {"pattern": "../../tokens/*"}, "cwd": &folder}),
        json!({"tool_name": "Glob", "tool_input": {"pattern": "../../../.pr-watch/tokens/*"}, "cwd": &folder}),
        json!({"tool_name": "Glob", "tool_input": {"pattern": "/etc/*"}, "cwd": &folder}),
        json!({"tool_name": "Glob", "tool_input": {"pattern": "~/.pr-watch/tokens/*"}, "cwd": &folder}),
        json!({"tool_name": "Glob", "tool_input": {"pattern": "~root/*"}, "cwd": &folder}),
        json!({"tool_name": "Glob", "tool_input": {"pattern": "src/../../outside/*"}, "cwd": &folder}),
        json!({"tool_name": "Glob", "tool_input": {"pattern": r"src\..\..\outside\*"}, "cwd": &folder}),
        json!({"tool_name": "Glob", "tool_input": {"pattern": "{src,../..}/*"}, "cwd": &folder}),
        json!({"tool_name": "Glob", "tool_input": {"pattern": "{/etc,src}/*.conf"}, "cwd": &folder}),
        json!({"tool_name": "Glob", "tool_input": {"pattern": ".{.,a}/*"}, "cwd": &folder}),
        json!({"tool_name": "Glob", "tool_input": {"path": &folder, "pattern": "/etc/*"}, "cwd": &folder}),
        json!({"tool_name": "Glob", "tool_input": {"path": "/etc", "pattern": &allowed_glob}, "cwd": &folder}),
        json!({"tool_name": "Grep", "tool_input": {"pattern": "secret", "glob": "../../tokens/*"}, "cwd": &folder}),
        json!({"tool_name": "Grep", "tool_input": {"pattern": "secret", "glob": "../../*"}, "cwd": &folder}),
        json!({"tool_name": "Grep", "tool_input": {"pattern": "secret", "glob": "/etc/*"}, "cwd": &folder}),
        json!({"tool_name": "Grep", "tool_input": {"pattern": "secret", "glob": "~/.ssh/*"}, "cwd": &folder}),
        json!({"tool_name": "Grep", "tool_input": {"pattern": "secret", "glob": "!../../tokens/*"}, "cwd": &folder}),
        json!({"tool_name": "Grep", "tool_input": {"pattern": "secret", "glob": "!/etc/*"}, "cwd": &folder}),
        json!({"tool_name": "PowerShell", "tool_input": {"command": "Get-ChildItem"}, "cwd": &folder}),
        json!({"tool_name": "WebSearch", "tool_input": {"query": "secret"}, "cwd": &folder}),
        json!({"tool_name": "LSP", "tool_input": {"filePath": "/etc/passwd"}, "cwd": &folder}),
        json!({"tool_name": "UnknownClaudeTool", "tool_input": {}, "cwd": &folder}),
        json!({"tool_name": "WebFetch", "tool_input": {"url": "https://evil.example/exfil"}, "cwd": &folder}),
        json!({"tool_name": "WebFetch", "tool_input": {"url": "https://swagger.io@evil.example/x"}, "cwd": &folder}),
        json!({"tool_name": "mcp__custom__mutate_state", "tool_input": {}, "cwd": &folder}),
    ] {
        let out = hook(&s, &review, &bad);
        assert!(refused(&out), "expected refusal for {bad}: {}", out.err);
    }

    let fix_webfetch = hook(
        &s,
        &fix,
        &json!({"tool_name": "WebFetch", "tool_input": {"url": "https://swagger.io/docs"}, "cwd": &folder}),
    );
    assert!(
        refused(&fix_webfetch),
        "fix kind must refuse WebFetch: {}",
        fix_webfetch.err
    );

    for ok in [
        json!({"tool_name": "Glob", "tool_input": {"pattern": "**/*.rs"}, "cwd": &folder}),
        json!({"tool_name": "Glob", "tool_input": {"pattern": "src/**/*.{rs,toml}"}, "cwd": &folder}),
        json!({"tool_name": "Glob", "tool_input": {"pattern": &allowed_glob}, "cwd": &folder}),
        json!({"tool_name": "Glob", "tool_input": {"path": &folder, "pattern": ".github/*.yml"}, "cwd": &folder}),
        json!({"tool_name": "Grep", "tool_input": {"pattern": "/etc/passwd"}, "cwd": &folder}),
        json!({"tool_name": "Grep", "tool_input": {"pattern": "../../foo"}, "cwd": &folder}),
        json!({"tool_name": "Grep", "tool_input": {"pattern": "fn main", "glob": "*.rs"}, "cwd": &folder}),
        json!({"tool_name": "Grep", "tool_input": {"pattern": "fn main", "glob": "!*.lock"}, "cwd": &folder}),
        json!({"tool_name": "Skill", "tool_input": {"skill": "prw:prw-pr-review"}, "cwd": &folder}),
        json!({"tool_name": "AskUserQuestion", "tool_input": {}, "cwd": &folder}),
        json!({"tool_name": "Task", "tool_input": {}, "cwd": &folder}),
        json!({"tool_name": "Agent", "tool_input": {}, "cwd": &folder}),
        json!({"tool_name": "ToolSearch", "tool_input": {"query": "SendMessage"}, "cwd": &folder}),
        json!({"tool_name": "TodoWrite", "tool_input": {}, "cwd": &folder}),
        json!({"tool_name": "WebFetch", "tool_input": {"url": "https://swagger.io/specification/"}, "cwd": &folder}),
        json!({"tool_name": "WebFetch", "tool_input": {"url": "https://spec.openapis.org/oas/latest.html"}, "cwd": &folder}),
    ] {
        let out = hook(&s, &review, &ok);
        assert_eq!(out.code, 0, "expected allow for {ok}: {}", out.err);
    }
}

#[test]
fn agy_shadowed_path_keys_and_search_globs_are_refused() {
    let (s, folder) = world();
    let state_tokens = s.state_dir.tokens();
    std::fs::create_dir_all(&state_tokens).unwrap();
    let build = json!({"kind": "build", "folders": [&folder]}).to_string();
    let read_only = json!({
        "kind": "plan",
        "read_only": true,
        "folders": [],
        "read": [&folder],
    })
    .to_string();

    let call = |tool: &str, args: serde_json::Value| {
        json!({
            "cwd": &folder,
            "conversationId": "conv-1",
            "toolCall": {"name": tool, "args": args},
        })
    };

    for bad_read in [
        call(
            "grep_search",
            json!({"Path": &folder, "SearchPath": "~/.pr-watch/tokens"}),
        ),
        call(
            "grep_search",
            json!({"Path": &folder, "SearchPath": state_tokens.to_string_lossy()}),
        ),
        call(
            "list_dir",
            json!({"Path": &folder, "DirectoryPath": "/etc"}),
        ),
        call(
            "view_file",
            json!({"Path": &folder, "AbsolutePath": "~/.ssh/id_rsa"}),
        ),
        call(
            "read_file",
            json!({"Path": format!("{folder}/a.txt"), "Paths": [format!("{folder}/b.txt"), "/etc/passwd"]}),
        ),
        call(
            "find_by_name",
            json!({"SearchDirectory": &folder, "Pattern": ".[.]/outside/*"}),
        ),
        call(
            "find_by_name",
            json!({"SearchDirectory": &folder, "Pattern": "../../tokens/*"}),
        ),
        call(
            "find_by_name",
            json!({"SearchDirectory": &folder, "Pattern": "/etc/*"}),
        ),
        call(
            "grep_search",
            json!({"SearchPath": &folder, "Query": "secret", "Includes": ["src/[.][.]/[.][.]/outside/*"]}),
        ),
        call(
            "grep_search",
            json!({"SearchPath": &folder, "Query": "secret", "Includes": ["/etc/*"]}),
        ),
    ] {
        let out = check_for(Cli::Agy, &s, &build, &bad_read);
        assert!(refused(&out), "build must refuse {bad_read}: {}", out.err);
        let ro_out = check_for(Cli::Agy, &s, &read_only, &bad_read);
        assert!(
            refused(&ro_out),
            "read_only must refuse {bad_read}: {}",
            ro_out.err
        );
    }

    for bad_write in [
        call(
            "replace_file_content",
            json!({"Path": format!("{folder}/a.txt"), "TargetFile": "~/.zshrc"}),
        ),
        call(
            "write_file",
            json!({"Path": format!("{folder}/a.txt"), "Paths": [format!("{folder}/b.txt"), "~/.zshrc"]}),
        ),
    ] {
        let out = check_for(Cli::Agy, &s, &build, &bad_write);
        assert!(refused(&out), "build must refuse {bad_write}: {}", out.err);
    }

    for ro_token_glob in [
        call(
            "find_by_name",
            json!({"SearchDirectory": &folder, "Pattern": "**/tokens/*"}),
        ),
        call(
            "grep_search",
            json!({"SearchPath": &folder, "Query": "secret", "Includes": ["**/tokens/**"]}),
        ),
        call(
            "find_by_name",
            json!({"SearchDirectory": &folder, "Pattern": "**/[t]okens/*"}),
        ),
    ] {
        let out = check_for(Cli::Agy, &s, &read_only, &ro_token_glob);
        assert!(
            refused(&out),
            "read_only must refuse token glob {ro_token_glob}: {}",
            out.err
        );
    }

    for ok in [
        call(
            "find_by_name",
            json!({"SearchDirectory": &folder, "Pattern": "**/*.rs"}),
        ),
        call(
            "grep_search",
            json!({"SearchPath": &folder, "Query": "fn", "Includes": ["*.rs"]}),
        ),
    ] {
        let out = check_for(Cli::Agy, &s, &read_only, &ok);
        assert_eq!(out.code, 0, "expected allow for {ok}: {}", out.err);
    }
}

#[test]
fn claude_wildcard_traversal_and_token_globs_are_refused() {
    let (s, folder) = world();
    let review = json!({"kind": "review", "folders": [&folder]}).to_string();
    let read_only = json!({
        "kind": "plan",
        "read_only": true,
        "folders": [],
        "read": [&folder],
    })
    .to_string();

    for bad in [
        json!({"tool_name": "Glob", "tool_input": {"pattern": "src/[.][.]/[.][.]/outside/*"}, "cwd": &folder}),
        json!({"tool_name": "Glob", "tool_input": {"pattern": ".[.]/outside/*"}, "cwd": &folder}),
        json!({"tool_name": "Glob", "tool_input": {"pattern": ".?/outside/*"}, "cwd": &folder}),
        json!({"tool_name": "Glob", "tool_input": {"pattern": ".*/outside/*"}, "cwd": &folder}),
        json!({"tool_name": "Glob", "tool_input": {"pattern": "[[:punct:]][[:punct:]]/outside/*"}, "cwd": &folder}),
        json!({"tool_name": "Glob", "tool_input": {"pattern": "[^a][^a]/outside/*"}, "cwd": &folder}),
        json!({"tool_name": "Glob", "tool_input": {"pattern": r"src/\.\./outside/*"}, "cwd": &folder}),
        json!({"tool_name": "Glob", "tool_input": {"pattern": r"src/.[\].]/outside/*"}, "cwd": &folder}),
        json!({"tool_name": "Grep", "tool_input": {"pattern": "secret", "glob": "src/[.][.]/[.][.]/outside/*"}, "cwd": &folder}),
        json!({"tool_name": "Grep", "tool_input": {"pattern": "secret", "glob": ".[.]/outside/*"}, "cwd": &folder}),
        json!({"tool_name": "Glob", "tool_input": {"pattern": "~/.pr-watch/*/tokens/*"}, "cwd": &folder}),
        json!({"tool_name": "Glob", "tool_input": {"pattern": "~/.pr-watch/[t]okens/*"}, "cwd": &folder}),
        json!({"tool_name": "Read", "tool_input": {"file_path": format!("{folder}/a.txt"), "path": "/etc/passwd"}, "cwd": &folder}),
        json!({"tool_name": "Glob", "tool_input": {"path": &folder, "file_path": "/etc", "pattern": "*.rs"}, "cwd": &folder}),
    ] {
        let out = hook(&s, &review, &bad);
        assert!(refused(&out), "review must refuse {bad}: {}", out.err);
    }

    let build = json!({"kind": "build", "folders": [&folder]}).to_string();
    let shadowed_write = hook(
        &s,
        &build,
        &json!({"tool_name": "NotebookEdit", "tool_input": {"file_path": format!("{folder}/a.txt"), "notebook_path": "~/.zshrc"}, "cwd": &folder}),
    );
    assert!(
        refused(&shadowed_write),
        "build must refuse shadowed NotebookEdit: {}",
        shadowed_write.err
    );

    for ro_bad in [
        json!({"tool_name": "Glob", "tool_input": {"pattern": "**/tokens/*"}, "cwd": &folder}),
        json!({"tool_name": "Grep", "tool_input": {"pattern": "secret", "glob": "**/tokens/**"}, "cwd": &folder}),
        json!({"tool_name": "Glob", "tool_input": {"pattern": "src/*/tokens/*"}, "cwd": &folder}),
        json!({"tool_name": "Glob", "tool_input": {"pattern": "**/[t]okens/*"}, "cwd": &folder}),
    ] {
        let out = hook(&s, &read_only, &ro_bad);
        assert!(refused(&out), "read_only must refuse {ro_bad}: {}", out.err);
    }

    let state_root = s.state_dir.join("").to_string_lossy().into_owned();
    let state_parent = s
        .state_dir
        .join("")
        .parent()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    for dir in [&state_root, &state_parent] {
        let scoped = json!({"kind": "review", "folders": [dir]}).to_string();
        for bad in [
            json!({"tool_name": "Glob", "tool_input": {"pattern": "**/tokens/*"}, "cwd": dir}),
            json!({"tool_name": "Grep", "tool_input": {"pattern": "secret", "glob": "**/tokens/**"}, "cwd": dir}),
        ] {
            let out = hook(&s, &scoped, &bad);
            assert!(
                refused(&out),
                "state ancestor {dir} must refuse {bad}: {}",
                out.err
            );
        }
    }

    for ro_ok in [
        json!({"tool_name": "Glob", "tool_input": {"pattern": "**/*.rs"}, "cwd": &folder}),
        json!({"tool_name": "Grep", "tool_input": {"pattern": "fn", "glob": "*.rs"}, "cwd": &folder}),
    ] {
        let out = hook(&s, &read_only, &ro_ok);
        assert_eq!(out.code, 0, "read_only must allow {ro_ok}: {}", out.err);
    }
}

#[test]
fn shell_and_search_tools_refuse_cross_slash_brackets_posix_classes_and_escaped_or_short_tokens() {
    let (s, folder) = world();
    let review = json!({"kind": "review", "folders": [&folder]}).to_string();
    let build = json!({"kind": "build", "folders": [&folder]}).to_string();
    let read_only = json!({
        "kind": "plan",
        "read_only": true,
        "folders": [],
        "read": [&folder],
    })
    .to_string();

    let agy_call = |tool: &str, args: serde_json::Value, cwd: &str| {
        json!({
            "cwd": cwd,
            "conversationId": "conv-1",
            "toolCall": {"name": tool, "args": args},
        })
    };

    for cmd in [
        "cat [a/../../outside.tx[t]",
        "cat [a/../../../.pr-watch/tokens/[a-z]*",
        "cat .[[=.=]]/outside/*",
        "cat .[[...]]/outside/*",
    ] {
        let claude_bash =
            json!({"tool_name": "Bash", "tool_input": {"command": cmd}, "cwd": &folder});
        let agy_shell = agy_call("run_command", json!({"CommandLine": cmd}), &folder);
        for lim in [&review, &build] {
            let out = hook(&s, lim, &claude_bash);
            assert!(refused(&out), "claude bash must refuse {cmd}: {}", out.err);
            let out = check_for(Cli::Agy, &s, lim, &agy_shell);
            assert!(refused(&out), "agy shell must refuse {cmd}: {}", out.err);
        }
    }

    for traversal in [
        "[a/../../outside.tx[t]",
        "[a/../../../.pr-watch/tokens/[a-z]*",
        ".[[=.=]]/outside/*",
        ".[[...]]/outside/*",
    ] {
        for bad in [
            json!({"tool_name": "Glob", "tool_input": {"pattern": traversal}, "cwd": &folder}),
            json!({"tool_name": "Grep", "tool_input": {"pattern": "secret", "glob": traversal}, "cwd": &folder}),
        ] {
            for lim in [&review, &read_only] {
                let out = hook(&s, lim, &bad);
                assert!(refused(&out), "claude must refuse {bad}: {}", out.err);
            }
        }
        for bad in [
            agy_call(
                "find_by_name",
                json!({"SearchDirectory": &folder, "Pattern": traversal}),
                &folder,
            ),
            agy_call(
                "grep_search",
                json!({"SearchPath": &folder, "Query": "secret", "Includes": [traversal]}),
                &folder,
            ),
        ] {
            for lim in [&build, &read_only] {
                let out = check_for(Cli::Agy, &s, lim, &bad);
                assert!(refused(&out), "agy must refuse {bad}: {}", out.err);
            }
        }
    }

    let mut ro_token_patterns = vec![
        "[a/**/tokens/[a-z]*",
        r"**/.pr-w\atch/tokens/*",
        "**/to*/*",
        ".pr-watch/to*/*",
        "**/??????/*",
    ];
    if !cfg!(windows) {
        ro_token_patterns.push(r"t\okens/*");
    }
    for pattern in &ro_token_patterns {
        for bad in [
            json!({"tool_name": "Glob", "tool_input": {"pattern": pattern}, "cwd": &folder}),
            json!({"tool_name": "Grep", "tool_input": {"pattern": "secret", "glob": pattern}, "cwd": &folder}),
        ] {
            let out = hook(&s, &read_only, &bad);
            assert!(
                refused(&out),
                "claude read_only must refuse {bad}: {}",
                out.err
            );
        }
        for bad in [
            agy_call(
                "find_by_name",
                json!({"SearchDirectory": &folder, "Pattern": pattern}),
                &folder,
            ),
            agy_call(
                "grep_search",
                json!({"SearchPath": &folder, "Query": "secret", "Includes": [pattern]}),
                &folder,
            ),
        ] {
            let out = check_for(Cli::Agy, &s, &read_only, &bad);
            assert!(
                refused(&out),
                "agy read_only must refuse {bad}: {}",
                out.err
            );
        }
    }

    let state_root = s.state_dir.join("").to_string_lossy().into_owned();
    let state_parent = s
        .state_dir
        .join("")
        .parent()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    for dir in [&state_root, &state_parent] {
        let scoped = json!({"kind": "review", "folders": [dir]}).to_string();
        for pattern in ["[a/**/tokens/[a-z]*", "**/to*/*", "**/??????/*"] {
            let out = hook(
                &s,
                &scoped,
                &json!({"tool_name": "Glob", "tool_input": {"pattern": pattern}, "cwd": dir}),
            );
            assert!(
                refused(&out),
                "state ancestor {dir} must refuse {pattern}: {}",
                out.err
            );
        }
    }
    if !cfg!(windows) {
        let scoped_root = json!({"kind": "review", "folders": [&state_root]}).to_string();
        let out = hook(
            &s,
            &scoped_root,
            &json!({"tool_name": "Glob", "tool_input": {"pattern": r"t\okens/*"}, "cwd": &state_root}),
        );
        assert!(
            refused(&out),
            "state_root must refuse escaped tokens glob: {}",
            out.err
        );
    }
    let home = crate::limits::expand("~").to_string_lossy().into_owned();
    let scoped_home = json!({"kind": "review", "folders": [&home]}).to_string();
    for pattern in [r"**/.pr-w\atch/tokens/*", ".pr-watch/to*/*"] {
        let out = hook(
            &s,
            &scoped_home,
            &json!({"tool_name": "Glob", "tool_input": {"pattern": pattern}, "cwd": &home}),
        );
        assert!(refused(&out), "home must refuse {pattern}: {}", out.err);
    }

    for ok in ["**/*.rs", "**/*.ts", "*.rs"] {
        let claude_glob =
            json!({"tool_name": "Glob", "tool_input": {"pattern": ok}, "cwd": &folder});
        let out = hook(&s, &read_only, &claude_glob);
        assert_eq!(out.code, 0, "claude read_only must allow {ok}: {}", out.err);
        let agy_find = agy_call(
            "find_by_name",
            json!({"SearchDirectory": &folder, "Pattern": ok}),
            &folder,
        );
        let out = check_for(Cli::Agy, &s, &read_only, &agy_find);
        assert_eq!(out.code, 0, "agy read_only must allow {ok}: {}", out.err);
    }
}

#[test]
fn shell_and_search_tools_refuse_backslash_in_bracket_and_single_bracket_posix_bypasses() {
    let (s, folder) = world();
    let review = json!({"kind": "review", "folders": [&folder]}).to_string();
    let build = json!({"kind": "build", "folders": [&folder]}).to_string();
    let read_only = json!({
        "kind": "plan",
        "read_only": true,
        "folders": [],
        "read": [&folder],
    })
    .to_string();

    let agy_call = |tool: &str, args: serde_json::Value, cwd: &str| {
        json!({
            "cwd": cwd,
            "conversationId": "conv-1",
            "toolCall": {"name": tool, "args": args},
        })
    };

    for cmd in [
        r"cat */.[!\\]/.[!\\]/outside/*",
        r"cat */.[!'\']/.[!'\']/outside/*",
        r"rm -rf target/*/.[!\\]/.[!\\]/.[!\\]/outside/*",
    ] {
        let claude_bash =
            json!({"tool_name": "Bash", "tool_input": {"command": cmd}, "cwd": &folder});
        let agy_shell = agy_call("run_command", json!({"CommandLine": cmd}), &folder);
        for lim in [&review, &build] {
            let out = hook(&s, lim, &claude_bash);
            assert!(refused(&out), "claude bash must refuse {cmd}: {}", out.err);
            let out = check_for(Cli::Agy, &s, lim, &agy_shell);
            assert!(refused(&out), "agy shell must refuse {cmd}: {}", out.err);
        }
    }

    for traversal in [
        r".[!\]/outside/*",
        r"[.\][.\]/outside/*",
        r".[!\]\outside\*",
        ".[.[.a.]/outside/*",
        ".[.[=a=]/outside/*",
        ".[.[:alpha:]/outside/*",
        ".[[..]/outside/*",
        "[a[.][.]/outside/*",
    ] {
        for bad in [
            json!({"tool_name": "Glob", "tool_input": {"pattern": traversal}, "cwd": &folder}),
            json!({"tool_name": "Grep", "tool_input": {"pattern": "secret", "glob": traversal}, "cwd": &folder}),
        ] {
            for lim in [&review, &read_only] {
                let out = hook(&s, lim, &bad);
                assert!(refused(&out), "claude must refuse {bad}: {}", out.err);
            }
        }
        for bad in [
            agy_call(
                "find_by_name",
                json!({"SearchDirectory": &folder, "Pattern": traversal}),
                &folder,
            ),
            agy_call(
                "grep_search",
                json!({"SearchPath": &folder, "Query": "secret", "Includes": [traversal]}),
                &folder,
            ),
        ] {
            for lim in [&build, &read_only] {
                let out = check_for(Cli::Agy, &s, lim, &bad);
                assert!(refused(&out), "agy must refuse {bad}: {}", out.err);
            }
        }
    }

    let token_patterns = [
        r"**/t[o\]kens/*",
        r"**\t[o\]kens\*",
        "**/t[o[.a.]kens/*",
        "**/t[o[..]kens/*",
        "**/t[o[.]k[e.]n[s]/*",
    ];
    for pattern in token_patterns {
        for bad in [
            json!({"tool_name": "Glob", "tool_input": {"pattern": pattern}, "cwd": &folder}),
            json!({"tool_name": "Grep", "tool_input": {"pattern": "secret", "glob": pattern}, "cwd": &folder}),
        ] {
            let out = hook(&s, &read_only, &bad);
            assert!(
                refused(&out),
                "claude read_only must refuse {bad}: {}",
                out.err
            );
        }
        for bad in [
            agy_call(
                "find_by_name",
                json!({"SearchDirectory": &folder, "Pattern": pattern}),
                &folder,
            ),
            agy_call(
                "grep_search",
                json!({"SearchPath": &folder, "Query": "secret", "Includes": [pattern]}),
                &folder,
            ),
        ] {
            let out = check_for(Cli::Agy, &s, &read_only, &bad);
            assert!(
                refused(&out),
                "agy read_only must refuse {bad}: {}",
                out.err
            );
        }
    }

    let state_root = s.state_dir.join("").to_string_lossy().into_owned();
    let state_parent = s
        .state_dir
        .join("")
        .parent()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    for dir in [&state_root, &state_parent] {
        let scoped = json!({"kind": "review", "folders": [dir]}).to_string();
        for pattern in token_patterns {
            let out = hook(
                &s,
                &scoped,
                &json!({"tool_name": "Glob", "tool_input": {"pattern": pattern}, "cwd": dir}),
            );
            assert!(
                refused(&out),
                "state ancestor {dir} must refuse {pattern}: {}",
                out.err
            );
        }
    }

    for ok in ["**/*.rs", "*.rs"] {
        let claude_glob =
            json!({"tool_name": "Glob", "tool_input": {"pattern": ok}, "cwd": &folder});
        let out = hook(&s, &read_only, &claude_glob);
        assert_eq!(out.code, 0, "claude read_only must allow {ok}: {}", out.err);
        let agy_find = agy_call(
            "find_by_name",
            json!({"SearchDirectory": &folder, "Pattern": ok}),
            &folder,
        );
        let out = check_for(Cli::Agy, &s, &read_only, &agy_find);
        assert_eq!(out.code, 0, "agy read_only must allow {ok}: {}", out.err);
    }
}

#[test]
fn read_only_guard_refuses_tokens_prefix_files_symlinks_and_globs() {
    let (s, folder) = world();
    let tokens_file = std::path::Path::new(&folder).join("tokens.json");
    std::fs::write(&tokens_file, "{}").unwrap();
    let tokens_path = tokens_file.to_string_lossy().into_owned();
    let read_only = json!({
        "kind": "plan",
        "read_only": true,
        "folders": [],
        "read": [&folder],
    })
    .to_string();
    let review = json!({"kind": "review", "folders": [&folder]}).to_string();
    let build = json!({"kind": "build", "folders": [&folder]}).to_string();

    let agy_call = |tool: &str, args: serde_json::Value| {
        json!({
            "cwd": &folder,
            "conversationId": "conv-1",
            "toolCall": {"name": tool, "args": args},
        })
    };

    let claude_read =
        json!({"tool_name": "Read", "tool_input": {"file_path": &tokens_path}, "cwd": &folder});
    let out = hook(&s, &read_only, &claude_read);
    assert!(
        refused(&out),
        "claude read_only must refuse tokens.json: {}",
        out.err
    );
    let agy_read = agy_call("read_file", json!({"Path": &tokens_path}));
    let out = check_for(Cli::Agy, &s, &read_only, &agy_read);
    assert!(
        refused(&out),
        "agy read_only must refuse tokens.json: {}",
        out.err
    );

    #[cfg(unix)]
    {
        let link = std::path::Path::new(&folder).join("note.md");
        std::os::unix::fs::symlink(&tokens_file, &link).unwrap();
        let link_path = link.to_string_lossy().into_owned();
        let claude_link =
            json!({"tool_name": "Read", "tool_input": {"file_path": &link_path}, "cwd": &folder});
        let out = hook(&s, &read_only, &claude_link);
        assert!(
            refused(&out),
            "claude read_only must refuse symlink to tokens.json: {}",
            out.err
        );
        let agy_link = agy_call("read_file", json!({"Path": &link_path}));
        let out = check_for(Cli::Agy, &s, &read_only, &agy_link);
        assert!(
            refused(&out),
            "agy read_only must refuse symlink to tokens.json: {}",
            out.err
        );
    }

    for pattern in [
        "tokens.json",
        "**/tokens.json",
        "**/[t]okens.json",
        "**/tokens-*",
        "**/tokens?*",
    ] {
        for bad in [
            json!({"tool_name": "Glob", "tool_input": {"pattern": pattern}, "cwd": &folder}),
            json!({"tool_name": "Grep", "tool_input": {"pattern": "secret", "glob": pattern}, "cwd": &folder}),
        ] {
            let out = hook(&s, &read_only, &bad);
            assert!(
                refused(&out),
                "claude read_only must refuse {bad}: {}",
                out.err
            );
        }
        for bad in [
            agy_call(
                "find_by_name",
                json!({"SearchDirectory": &folder, "Pattern": pattern}),
            ),
            agy_call(
                "grep_search",
                json!({"SearchPath": &folder, "Query": "secret", "Includes": [pattern]}),
            ),
        ] {
            let out = check_for(Cli::Agy, &s, &read_only, &bad);
            assert!(
                refused(&out),
                "agy read_only must refuse {bad}: {}",
                out.err
            );
        }
    }

    for lim in [&review, &build] {
        let out = hook(
            &s,
            lim,
            &json!({"tool_name": "Glob", "tool_input": {"pattern": "**/tokens.rs"}, "cwd": &folder}),
        );
        assert_eq!(
            out.code, 0,
            "non-read_only session must allow Glob(\"**/tokens.rs\"): {}",
            out.err
        );
    }

    for ok in ["**/*.rs", "*.rs"] {
        let out = hook(
            &s,
            &read_only,
            &json!({"tool_name": "Glob", "tool_input": {"pattern": ok}, "cwd": &folder}),
        );
        assert_eq!(out.code, 0, "claude read_only must allow {ok}: {}", out.err);
        let out = check_for(
            Cli::Agy,
            &s,
            &read_only,
            &agy_call(
                "find_by_name",
                json!({"SearchDirectory": &folder, "Pattern": ok}),
            ),
        );
        assert_eq!(out.code, 0, "agy read_only must allow {ok}: {}", out.err);
    }
}

#[test]
fn ancestor_directory_searches_and_globs_cannot_read_tokens() {
    let (s, _) = world();
    let tokens_dir = s.state_dir.tokens();
    std::fs::create_dir_all(&tokens_dir).unwrap();
    std::fs::write(tokens_dir.join("github"), "ghp_secret\n").unwrap();
    let job_dir = s.state_dir.join("jobs").join("job-1");
    std::fs::create_dir_all(&job_dir).unwrap();
    let dir = bash_path(&s.state_dir.join("").to_string_lossy());
    let job_str = bash_path(&job_dir.to_string_lossy());
    let config_str = bash_path(&s.state_dir.config().to_string_lossy());
    let lim = json!({"kind": "build", "folders": [&dir]}).to_string();

    for call in [
        json!({"tool_name": "Grep", "tool_input": {"pattern": ".", "path": &dir}, "cwd": &dir}),
        json!({"tool_name": "Grep", "tool_input": {"pattern": "."}, "cwd": &dir}),
        json!({"tool_name": "Glob", "tool_input": {"pattern": "**/*", "path": &dir}, "cwd": &dir}),
        json!({"tool_name": "Glob", "tool_input": {"pattern": "**/*"}, "cwd": &dir}),
    ] {
        let out = hook(&s, &lim, &call);
        assert!(refused(&out), "claude must refuse {call}: {}", out.err);
    }

    for call in [
        json!({"toolCall": {"name": "grep_search", "args": {"SearchPath": &dir, "Query": "."}}, "cwd": &dir}),
        json!({"toolCall": {"name": "find_by_name", "args": {"SearchDirectory": &dir, "Pattern": "**/*"}}, "cwd": &dir}),
    ] {
        let out = check_for(Cli::Agy, &s, &lim, &call);
        assert!(refused(&out), "agy must refuse {call}: {}", out.err);
    }

    for cmd in [
        format!("rg . {dir}"),
        "rg .".into(),
        "rg '.+|jobs/'z*".into(),
        format!("grep -r . {dir}"),
        "grep -r -E '.+|jobs/'z*".into(),
        format!("grep -d recurse . {dir}"),
        format!("grep -drecurse . {dir}"),
        format!("grep -r -e . -e {dir}/* {config_str}"),
        format!("grep -r -e . -e{dir}/* {config_str}"),
        format!("grep -r -e . --regexp={dir}/* {config_str}"),
        format!("rg -e . -e {dir}/* {config_str}"),
        format!("rg -e . -e{dir}/* {config_str}"),
        format!("grep -r -e . -f {dir}/* {config_str}"),
        "git grep --no-index -E '.+|jobs/'z*".into(),
        "git grep --no-index -- ghp_".into(),
        "git grep --no-index -e . -e * config.json".into(),
        "git grep --no-index -e . --regexp=* config.json".into(),
        "git grep --no-index -e . -f * config.json".into(),
        format!("ls -R {dir}"),
        format!("find {dir} -type f"),
        format!("cat {dir}/*/*"),
        format!("cat {dir}/tokens/github"),
    ] {
        let out = bash(&s, &lim, &dir, &cmd);
        assert!(refused(&out), "bash must refuse `{cmd}`: {}", out.err);
    }

    let read_config =
        json!({"tool_name": "Read", "tool_input": {"file_path": &config_str}, "cwd": &dir});
    let out = hook(&s, &lim, &read_config);
    assert_eq!(out.code, 0, "must allow Read(config.json): {}", out.err);

    let glob_job = json!({"tool_name": "Glob", "tool_input": {"pattern": "**/*", "path": &job_str}, "cwd": &dir});
    let out = hook(&s, &lim, &glob_job);
    assert_eq!(out.code, 0, "must allow Glob in jobs/job-1: {}", out.err);
}

#[test]
fn worktree_symlink_cannot_escape_via_glob_or_follow_flags() {
    let (s, folder) = world();
    let lim = json!({"kind": "build", "folders": [&folder]}).to_string();

    for cmd in [
        "ls -RL .",
        "find -H * -exec cat {} +",
        "rm -rf */*",
        "grep -e . --exclude */*",
    ] {
        let out = bash(&s, &lim, &folder, cmd);
        assert!(
            refused(&out),
            "must refuse `{cmd}` on all OSes: {}",
            out.err
        );
    }

    let out = bash(&s, &lim, &folder, "grep -e . --exclude '*.tmp' a.txt");
    assert_eq!(
        out.code, 0,
        "must allow quoted `--exclude '*.tmp'`: {}",
        out.err
    );

    #[cfg(unix)]
    {
        let work = s.work_dir();
        let target_dir = work.join("target");
        std::fs::create_dir_all(&target_dir).unwrap();
        let tokens_dir = s.state_dir.tokens();
        std::fs::create_dir_all(&tokens_dir).unwrap();
        std::fs::write(tokens_dir.join("github"), "ghp_secret\n").unwrap();

        let escape_link = work.join("escape");
        let tok_link = work.join("tok");
        let target_escape = target_dir.join("escape");
        std::os::unix::fs::symlink(outside_dir(), &escape_link).unwrap();
        std::os::unix::fs::symlink(&tokens_dir, &tok_link).unwrap();
        std::os::unix::fs::symlink(outside_dir(), &target_escape).unwrap();

        for cmd in [
            "cat */*",
            "cat *",
            "ls -RL .",
            "grep -r . .",
            "grep -r -E '.+|sub/'z*",
            "grep -e . --exclude */*",
            "grep -d recurse . .",
            "grep -drecurse . .",
            "find -H * -exec cat {} +",
            "find . -exec cat {} +",
            "git diff --no-index a.txt */*",
            "rm -rf */*",
            "rm -rf target/*/*",
        ] {
            let out = bash(&s, &lim, &folder, cmd);
            assert!(
                refused(&out),
                "must refuse `{cmd}` with escaping symlinks: {}",
                out.err
            );
        }

        std::fs::remove_file(&escape_link).unwrap();
        std::fs::remove_file(&target_escape).unwrap();
        for cmd in ["cat */*", "grep -e . --exclude */*"] {
            let out = bash(&s, &lim, &folder, cmd);
            assert!(
                refused(&out),
                "must refuse `{cmd}` when work/tok points to tokens dir: {}",
                out.err
            );
        }
        std::fs::remove_file(&tok_link).unwrap();

        let sub = work.join("sub");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(sub.join("ok.txt"), "ok\n").unwrap();
        std::os::unix::fs::symlink(&sub, work.join("in_link")).unwrap();

        for cmd in ["cat */*", "grep -r . .", "rm -rf target/*"] {
            let out = bash(&s, &lim, &folder, cmd);
            assert_eq!(
                out.code, 0,
                "must allow `{cmd}` with in-worktree symlink: {}",
                out.err
            );
        }
    }
}

#[test]
fn unallowed_glob_root_is_rejected_before_symlink_walk() {
    let (s, folder) = world();
    let forbidden = s.work_dir().parent().unwrap().join("forbidden");
    std::fs::create_dir_all(&forbidden).unwrap();
    std::fs::write(forbidden.join("secret.txt"), "secret\n").unwrap();
    let forbidden_str = bash_path(&forbidden.to_string_lossy());
    let lim = json!({"kind": "build", "folders": [&folder]}).to_string();

    for cmd in [
        format!("cat {forbidden_str}/*"),
        format!("git diff --no-index a.txt {forbidden_str}/*"),
    ] {
        super::reset_symlink_walks();
        let out = bash(&s, &lim, &folder, &cmd);
        assert!(refused(&out), "must refuse `{cmd}`: {}", out.err);
        assert_eq!(
            super::symlink_walks(),
            0,
            "`{cmd}` must reject forbidden root before walking symlinks"
        );
    }
}

#[cfg(unix)]
#[test]
fn single_segment_glob_ignores_nested_external_symlinks() {
    let (s, folder) = world();
    let lim = json!({"kind": "build", "folders": [&folder]}).to_string();
    let work = s.work_dir();
    let nested = work.join(".venv").join("bin");
    let target_nested = work.join("target").join("sub");
    std::fs::create_dir_all(&nested).unwrap();
    std::fs::create_dir_all(&target_nested).unwrap();
    std::os::unix::fs::symlink(outside_dir(), nested.join("python")).unwrap();
    std::os::unix::fs::symlink(outside_dir(), target_nested.join("escape")).unwrap();

    for cmd in [
        "cat *",
        "cat *.txt",
        "ls *.txt",
        "git diff --no-index a.txt *.txt",
        "rm -rf target/*",
    ] {
        let out = bash(&s, &lim, &folder, cmd);
        assert_eq!(
            out.code, 0,
            "single-segment glob `{cmd}` must allow nested external symlinks: {}",
            out.err
        );
    }

    for cmd in [
        "cat */*",
        "grep -r . .",
        "find . -exec cat {} +",
        "git diff --no-index a.txt */*",
        "rm -rf target/*/*",
    ] {
        let out = bash(&s, &lim, &folder, cmd);
        assert!(
            refused(&out),
            "recursive or multi-segment `{cmd}` must still refuse nested external symlink: {}",
            out.err
        );
    }
}

#[cfg(unix)]
#[test]
fn non_utf8_symlink_name_fails_closed() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let (s, folder) = world();
    let lim = json!({"kind": "build", "folders": [&folder]}).to_string();
    let parsed = crate::limits::Limits::parse(
        Cli::Claude,
        &lim,
        crate::world::no_cache,
        crate::world::nowhere,
        crate::world::untracked,
    )
    .unwrap();
    let call_json =
        json!({"tool_name": "Bash", "tool_input": {"command": "cat *"}, "cwd": &folder});
    let call = super::ToolCall::of(&call_json, &parsed, Some(&s.state_dir));
    let bad = s.work_dir().join(OsStr::from_bytes(b"bad-\xff"));

    assert!(
        call.check_read_link_path(&bad, "*").is_err(),
        "non-UTF-8 symlink path must fail closed on read"
    );
    assert!(
        call.check_delete_link_path(&bad, None, "target/*").is_err(),
        "non-UTF-8 symlink path must fail closed on delete"
    );

    if std::os::unix::fs::symlink(outside_dir(), &bad).is_ok() {
        for cmd in ["cat *", "grep -r . ."] {
            let out = bash(&s, &lim, &folder, cmd);
            assert!(
                refused(&out),
                "non-UTF-8 symlink on disk must be refused for `{cmd}`: {}",
                out.err
            );
        }
    }
}

#[test]
fn posix_sub_bracket_with_backslash_globs_are_refused() {
    let (s, folder) = world();
    let read_only = json!({
        "kind": "plan",
        "read_only": true,
        "folders": [],
        "read": [&folder],
    })
    .to_string();

    let agy_call = |cwd: &str, tool: &str, args: serde_json::Value| {
        json!({
            "cwd": cwd,
            "conversationId": "conv-1",
            "toolCall": {"name": tool, "args": args},
        })
    };

    for pattern in [
        r".[![:digit:]\]\outside\*",
        r".[![:digit:]\]\\outside\\*",
        r".[![.a.]\]\outside\*",
        r"sub\**\t[[:digit:]\]o]kens\*",
        r"sub\t[[:digit:]\]o]kens\*",
        r"sub\tokens\*",
        r"sub\tokens/*",
        r"sub\tokens\github",
        r"sub/t\okens/*",
        r"sub\\tokens/*",
        r"sub\\tokens\\github",
        r"sub/tokens\\github",
    ] {
        for bad in [
            json!({"tool_name": "Glob", "tool_input": {"pattern": pattern}, "cwd": &folder}),
            json!({"tool_name": "Grep", "tool_input": {"pattern": "secret", "glob": pattern}, "cwd": &folder}),
        ] {
            let out = hook(&s, &read_only, &bad);
            assert!(
                refused(&out),
                "claude read_only must refuse {pattern}: {}",
                out.err
            );
        }
        for bad in [
            agy_call(
                &folder,
                "find_by_name",
                json!({"SearchDirectory": &folder, "Pattern": pattern}),
            ),
            agy_call(
                &folder,
                "grep_search",
                json!({"SearchPath": &folder, "Query": "secret", "Includes": [pattern]}),
            ),
        ] {
            let out = check_for(Cli::Agy, &s, &read_only, &bad);
            assert!(
                refused(&out),
                "agy read_only must refuse {pattern}: {}",
                out.err
            );
        }
    }

    let ok_claude =
        json!({"tool_name": "Glob", "tool_input": {"pattern": "**/*.rs"}, "cwd": &folder});
    let out = hook(&s, &read_only, &ok_claude);
    assert_eq!(
        out.code, 0,
        "claude read_only must allow **/*.rs: {}",
        out.err
    );
    let ok_agy = agy_call(
        &folder,
        "find_by_name",
        json!({"SearchDirectory": &folder, "Pattern": "**/*.rs"}),
    );
    let out = check_for(Cli::Agy, &s, &read_only, &ok_agy);
    assert_eq!(out.code, 0, "agy read_only must allow **/*.rs: {}", out.err);

    let tokens_dir = s.state_dir.tokens();
    std::fs::create_dir_all(&tokens_dir).unwrap();
    std::fs::write(tokens_dir.join("github"), "ghp_secret\n").unwrap();
    let state_path = s.state_dir.join("");
    let parent = state_path.parent().unwrap().to_string_lossy().into_owned();
    let state_name = state_path
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let ancestor_lim = json!({"kind": "build", "folders": [&parent]}).to_string();

    for pattern in [
        format!(r"{state_name}\**\t[[:digit:]\]o]kens\*"),
        format!(r"{state_name}\t[[:digit:]\]o]kens\*"),
        format!(r"{state_name}\tokens\*"),
        format!(r"{state_name}\tokens/*"),
        format!(r"{state_name}\tokens\github"),
        format!(r"{state_name}/t\okens/*"),
        format!(r"{state_name}\\tokens/*"),
        format!(r"{state_name}\\tokens\\github"),
        format!(r"{state_name}/tokens\\github"),
    ] {
        for bad in [
            json!({"tool_name": "Glob", "tool_input": {"pattern": &pattern}, "cwd": &parent}),
            json!({"tool_name": "Grep", "tool_input": {"pattern": "secret", "glob": &pattern}, "cwd": &parent}),
        ] {
            let out = hook(&s, &ancestor_lim, &bad);
            assert!(
                refused(&out),
                "claude state ancestor must refuse {pattern}: {}",
                out.err
            );
        }
        for bad in [
            agy_call(
                &parent,
                "find_by_name",
                json!({"SearchDirectory": &parent, "Pattern": &pattern}),
            ),
            agy_call(
                &parent,
                "grep_search",
                json!({"SearchPath": &parent, "Query": "secret", "Includes": [&pattern]}),
            ),
        ] {
            let out = check_for(Cli::Agy, &s, &ancestor_lim, &bad);
            assert!(
                refused(&out),
                "agy state ancestor must refuse {pattern}: {}",
                out.err
            );
        }
    }
}

#[test]
fn sed_and_attached_pattern_option_unquoted_wildcards_are_refused() {
    let (s, folder) = world();
    let lim = json!({"kind": "build", "folders": [&folder]}).to_string();

    for cmd in [
        "sed s*/*/*",
        "sed s*/**",
        "sed s***",
        "sed -i* 's/a/b/' a.txt",
        "pgrep *",
        "grep -e . -e*/* a.txt",
    ] {
        let out = bash(&s, &lim, &folder, cmd);
        assert!(refused(&out), "bash must refuse `{cmd}`: {}", out.err);
    }

    for cmd in ["sed -n 's/a.*/b/p' a.txt", "grep -e 'a.*' a.txt"] {
        let out = bash(&s, &lim, &folder, cmd);
        assert_eq!(out.code, 0, "bash must allow `{cmd}`: {}", out.err);
    }
}

#[test]
fn backslash_dir_and_nested_wildcard_tokens_globs_are_refused() {
    let agy_call = |cwd: &str, name: &str, args: serde_json::Value| {
        json!({
            "cwd": cwd,
            "toolCall": {
                "name": name,
                "args": args,
            }
        })
    };

    let (s, folder) = world();
    let tokens_dir = s.state_dir.tokens();
    std::fs::create_dir_all(&tokens_dir).unwrap();
    std::fs::write(tokens_dir.join("github"), "ghp_secret\n").unwrap();
    let state_path = s.state_dir.join("");
    let parent = state_path.parent().unwrap().to_string_lossy().into_owned();
    let state_name = state_path
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let ancestor_lim = json!({"kind": "build", "folders": [&parent]}).to_string();

    for pattern in [
        format!(r"{state_name}\\./**/*"),
        format!(r"{state_name}\./**/*"),
    ] {
        for bad in [
            json!({"tool_name": "Glob", "tool_input": {"pattern": &pattern}, "cwd": &parent}),
            json!({"tool_name": "Grep", "tool_input": {"pattern": "secret", "glob": &pattern}, "cwd": &parent}),
        ] {
            let out = hook(&s, &ancestor_lim, &bad);
            assert!(
                refused(&out),
                "claude state ancestor must refuse {pattern}: {}",
                out.err
            );
        }
        for bad in [
            agy_call(
                &parent,
                "find_by_name",
                json!({"SearchDirectory": &parent, "Pattern": &pattern}),
            ),
            agy_call(
                &parent,
                "grep_search",
                json!({"SearchPath": &parent, "Query": "secret", "Includes": [&pattern]}),
            ),
        ] {
            let out = check_for(Cli::Agy, &s, &ancestor_lim, &bad);
            assert!(
                refused(&out),
                "agy state ancestor must refuse {pattern}: {}",
                out.err
            );
        }
    }

    #[cfg(unix)]
    {
        let link = std::path::Path::new(&folder).join("outside_link");
        std::os::unix::fs::symlink(outside_dir(), &link).unwrap();
        let lim = json!({"kind": "build", "folders": [&folder]}).to_string();

        for pattern in [r"outside_link\\./*", r"outside_link\./*", r"outside_link\*"] {
            for bad in [
                json!({"tool_name": "Glob", "tool_input": {"pattern": pattern}, "cwd": &folder}),
                json!({"tool_name": "Grep", "tool_input": {"pattern": "secret", "glob": pattern}, "cwd": &folder}),
            ] {
                let out = hook(&s, &lim, &bad);
                assert!(
                    refused(&out),
                    "claude symlink guard must refuse {pattern}: {}",
                    out.err
                );
            }
            for bad in [
                agy_call(
                    &folder,
                    "find_by_name",
                    json!({"SearchDirectory": &folder, "Pattern": pattern}),
                ),
                agy_call(
                    &folder,
                    "grep_search",
                    json!({"SearchPath": &folder, "Query": "secret", "Includes": [pattern]}),
                ),
            ] {
                let out = check_for(Cli::Agy, &s, &lim, &bad);
                assert!(
                    refused(&out),
                    "agy symlink guard must refuse {pattern}: {}",
                    out.err
                );
            }
        }
    }

    let (mut nested_world, nested_root) = world();
    let nested_state = std::path::Path::new(&nested_root)
        .join("sub")
        .join(".pr-watch");
    nested_world.state_dir = prw_types::statedir::StateDir::new(nested_state);
    let nested_tokens = nested_world.state_dir.tokens();
    std::fs::create_dir_all(&nested_tokens).unwrap();
    std::fs::write(nested_tokens.join("github"), "ghp_secret\n").unwrap();
    let nested_lim = json!({"kind": "build", "folders": [&nested_root]}).to_string();

    for pattern in [
        "**/.pr-watch/tokens/*",
        r"**\.pr-watch\tokens\*",
        "sub/**/.pr-watch/tokens/*",
    ] {
        for bad in [
            json!({"tool_name": "Glob", "tool_input": {"pattern": pattern}, "cwd": &nested_root}),
            json!({"tool_name": "Grep", "tool_input": {"pattern": "secret", "glob": pattern}, "cwd": &nested_root}),
        ] {
            let out = hook(&nested_world, &nested_lim, &bad);
            assert!(
                refused(&out),
                "claude nested state_dir must refuse {pattern}: {}",
                out.err
            );
        }
        for bad in [
            agy_call(
                &nested_root,
                "find_by_name",
                json!({"SearchDirectory": &nested_root, "Pattern": pattern}),
            ),
            agy_call(
                &nested_root,
                "grep_search",
                json!({"SearchPath": &nested_root, "Query": "secret", "Includes": [pattern]}),
            ),
        ] {
            let out = check_for(Cli::Agy, &nested_world, &nested_lim, &bad);
            assert!(
                refused(&out),
                "agy nested state_dir must refuse {pattern}: {}",
                out.err
            );
        }
    }

    let clean_dir = std::path::Path::new(&folder).join("clean");
    std::fs::create_dir_all(&clean_dir).unwrap();
    let clean_lim = json!({"kind": "build", "folders": [&folder]}).to_string();
    let ok = json!({"tool_name": "Glob", "tool_input": {"pattern": "clean/*.rs"}, "cwd": &folder});
    let out = hook(&s, &clean_lim, &ok);
    assert_eq!(out.code, 0, "must allow clean/*.rs: {}", out.err);
}
