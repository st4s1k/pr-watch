use prw_core::cli::Cli;
use serde_json::json;

use crate::world::{bash_path, check_for, claude_tool, hook, refused, tool_call_for, world, World};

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
