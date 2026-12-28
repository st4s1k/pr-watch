use prw_writing::Check;

#[test]
fn outward_text_flags_pr_watch_and_ai_tool_mentions() {
    for (text, phrase) in [
        (
            "Approved this scope on PR Watch before planning.\n",
            "PR Watch",
        ),
        (
            "Synced via ticket-workflow after rebase.\n",
            "ticket-workflow",
        ),
        ("Checked using `pr-watch` locally.\n", "pr-watch"),
        ("Reviewed by Claude before handover.\n", "Claude"),
        ("Built with Claude Code today.\n", "Claude Code"),
        ("Drafted inside Antigravity.\n", "Antigravity"),
        (
            "Co-Authored-By: Helper <helper@example.test>\n",
            "Co-Authored-By",
        ),
    ] {
        let (lines, faults) = Check {
            path: "JIRA-COMMENT.md",
            text,
        }
        .report();
        assert!(faults.text, "{phrase}: {lines:?}");
        assert!(
            lines.iter().any(|line| line.contains(phrase)),
            "expected {phrase} in {lines:?}"
        );
    }
}

#[test]
fn outward_text_allows_normal_engineering_prose() {
    let text = "Fixed retry timeout on order checks.\nClaudette verified staging.\n";
    let (lines, faults) = Check {
        path: "JIRA-COMMENT.md",
        text,
    }
    .report();
    assert!(!faults.any(), "{lines:?}");
}

#[test]
fn skill_and_doc_paths_allow_tool_and_ai_mentions() {
    let text = "PR Watch runs ticket-workflow with Claude Code and Antigravity.\n";
    for path in [
        "SKILL.md",
        "skills-prw/prw-writing-std/references/messages.md",
        "docs/using/guide.md",
        "decisions/some-rule.md",
        "dev/memory/notes.md",
        "dev/agents/dig.md",
        "README.md",
        "CHANGELOG.md",
        "scratch/changelog-entry.md",
    ] {
        let (lines, faults) = Check { path, text }.report();
        assert!(!faults.any(), "{path}: {lines:?}");
    }
}

#[test]
fn outward_text_under_dev_shm_or_user_dev_folder_is_still_checked() {
    let text = "Approved this scope on PR Watch before planning.\n";
    for path in [
        "/dev/shm/prw-sandbox-154030-0/home/JIRA-COMMENT.md",
        "/Users/alice/dev/orders/JIRA-COMMENT.md",
    ] {
        let (lines, faults) = Check { path, text }.report();
        assert!(faults.text, "{path}: {lines:?}");
        assert!(
            lines.iter().any(|line| line.contains("PR Watch")),
            "expected PR Watch in {lines:?}"
        );
    }
}
