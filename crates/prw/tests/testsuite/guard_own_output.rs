//! A session reads, with the programs it may run (cat, head, tail, grep, rg), the output Claude Code saved for it:
//! a big tool result in `~/.claude/projects/<project>/<session>/tool-results/` and a background Bash command's output in
//! `claude-<uid>/<project>/<session>/tasks/` under the temp folder, in every kind of session. Another session's folders
//! stay refused, and nothing there is written.
use std::fs;

use serde_json::json;

use crate::common::guardworld::{limits, refused, world, KINDS};

fn tasks(session: &str) -> String {
    format!("/tmp/claude-1000/-proj/{session}/tasks/b1.output")
}

#[test]
fn a_session_reads_its_own_saved_output_with_bash_and_not_a_siblings() {
    let (s, folder) = world();
    let claude = s.home().join(".claude");
    fs::create_dir_all(claude.join("projects/p/s1/tool-results")).expect("its tool-results");
    let own = claude.join("projects/p/s1/tool-results/big.txt");
    let sibling = claude.join("projects/p/s2/tool-results/big.txt");
    for kind in KINDS {
        let limits = limits(kind, &folder, &[]);
        let run = |command: &str| {
            let call = json!({"tool_name": "Bash", "tool_input": {"command": command},
                "cwd": folder, "session_id": "s1"});
            // TMPDIR elsewhere: the sandbox's home is in the temp folder, which every session may use
            s.prw_with(
                &[("TMPDIR", "/var/empty")],
                &call.to_string(),
                &["guard", &limits],
            )
        };
        for command in [
            format!("cat {}", own.display()),
            format!("head -n 5 {}", own.display()),
            format!("grep -n error {}", own.display()),
            format!("rg error {}", own.display()),
            format!("cat {}", tasks("s1")),
            format!("tail -n 20 {}", tasks("s1")),
            format!("grep -c error {}", tasks("s1")),
        ] {
            let said = run(&command);
            assert_eq!(said.code, 0, "{kind}: {command}: {}", said.err);
        }
        for command in [
            format!("cat {}", sibling.display()),
            format!("grep error {}", tasks("s2")),
            format!("cat {}", claude.join("settings.json").display()),
            format!("cat {}", claude.join("projects/p/s1/other.txt").display()),
            "cat /tmp/claude-1000/-proj/s1/other/b1.output".to_string(),
        ] {
            assert!(refused(&run(&command)), "{kind}: {command}");
        }
    }
}

#[test]
fn the_tasks_folder_is_read_by_the_read_tool_too_and_written_by_no_tool() {
    let (s, folder) = world();
    for kind in KINDS {
        let limits = limits(kind, &folder, &[]);
        let tool = |name: &str, session: &str| {
            let call = json!({"tool_name": name, "tool_input": {"file_path": tasks(session)},
                "cwd": folder, "session_id": "s1"});
            s.prw_with(
                &[("TMPDIR", "/var/empty")],
                &call.to_string(),
                &["guard", &limits],
            )
        };
        assert_eq!(tool("Read", "s1").code, 0, "{kind}");
        assert!(refused(&tool("Read", "s2")), "{kind}");
        assert!(refused(&tool("Write", "s1")), "{kind}");
        assert!(refused(&tool("Edit", "s1")), "{kind}");
    }
}
