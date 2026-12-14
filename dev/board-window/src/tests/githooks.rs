use super::*;

#[test]
fn attribution_lines_go_in_any_case_and_the_end_is_trimmed() {
    let text = "Subject\n\nBody\n\nco-AUTHORED-by: x\n  \n\u{1F916} Generated with [Claude Code](u)\nGenerated with Claude Code\n\n";
    assert_eq!(GitHooks::strip_attribution(text), "Subject\n\nBody\n");
    assert_eq!(GitHooks::strip_attribution("only\n"), "only\n");
}

#[test]
fn only_a_push_to_main_counts() {
    assert!(pushes_main("refs/heads/x a refs/heads/main b\n"));
    assert!(!pushes_main(
        "refs/heads/x a refs/heads/queue b\nrefs/heads/main a refs/runner/lock b\n"
    ));
}

#[test]
fn the_parts_come_from_the_live_after_lines_in_order_without_repeats() {
    let real = "Part 1.\n\nLive after prw-dev run setup board githooks. Until it runs, git finds no hook.\n";
    assert_eq!(live_after_parts(real), ["board", "githooks"]);
    assert_eq!(live_after_parts("x\nLive after prw-dev run setup githooks board\nLive after prw-dev run setup board memory"), ["githooks", "board", "memory"]);
    assert_eq!(
        live_after_parts("Live after prw-dev run setup hooks, then more"),
        ["hooks"]
    );
    assert_eq!(live_after_parts("Live after nothing\nlive after prw-dev run setup board\n  see Live after prw-dev run setup x"), Vec::<String>::new());
}

#[test]
fn the_mark_after_a_sentence_end_counts_but_a_quoted_one_does_not() {
    let real = "Part 4 of 6. It adds the clock and the Slack links. The maintainer sees no change yet, because no hook calls the word until part 5. Live after prw-dev run setup ticketboard.\n\nSonar: clean\n";
    assert_eq!(live_after_parts(real), ["ticketboard"]);
    assert_eq!(
        live_after_parts("Done! Live after prw-dev run setup board githooks. More"),
        ["board", "githooks"]
    );
    assert_eq!(
        live_after_parts("Done? Live after prw-dev run setup board"),
        ["board"]
    );
    assert_eq!(
        live_after_parts(
            "see Live after prw-dev run setup x, and Done.Live after prw-dev run setup y"
        ),
        Vec::<String>::new()
    );
}

#[test]
fn a_staged_devboard_file_rustfmt_would_change_is_not_formatted() {
    let root = std::env::temp_dir().join(format!("prw-hook-format-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("dev")).unwrap();
    let git = |args: &[&str]| {
        let mut cmd = Command::new("git");
        cmd.arg("-C").arg(&root).args(args);
        for (name, _) in std::env::vars() {
            if name.starts_with("GIT_") {
                cmd.env_remove(name);
            }
        }
        assert!(cmd.status().unwrap().success());
    };
    let stage = |text: &str| {
        std::fs::write(root.join("dev/a.rs"), text).unwrap();
        git(&["add", "dev/a.rs"]);
    };
    git(&["init", "-q"]);
    stage("fn  a( ) {}\n");
    assert!(!formatted(&root));
    stage("fn a() {}\n");
    assert!(formatted(&root));
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn merge_parts_combines_live_after_and_changed_safe_setup_files() {
    assert_eq!(
        merge_parts(
            "plain commit",
            &["dev/board-window/src/cmds/devsetup/agent.rs"]
        ),
        ["agent"]
    );
    assert_eq!(
        merge_parts(
            "plain commit",
            &[
                "dev/board-window/src/cmds/devsetup/folders.rs",
                "dev/board-window/src/cmds/devsetup/tests/agent.rs",
                "dev/board-window/src/panes.rs",
            ]
        ),
        Vec::<String>::new()
    );
    assert_eq!(
        merge_parts(
            "Live after prw-dev run setup state agent",
            &[
                "dev/board-window/src/cmds/devsetup/agent.rs",
                "dev/board-window/src/cmds/devsetup/hooks.rs",
            ]
        ),
        ["state", "agent", "hooks"]
    );
}
