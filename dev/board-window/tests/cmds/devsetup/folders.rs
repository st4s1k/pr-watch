use prw_dev::cmds::devsetup::folders::Folders;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

struct UserRulesWorld {
    root: PathBuf,
    tools: PathBuf,
    home: PathBuf,
    queue: PathBuf,
}

impl UserRulesWorld {
    fn new(name: &str) -> Self {
        let root =
            std::env::temp_dir().join(format!("prw-user-rules-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let tools = root.join("dev");
        let home = root.join("home");
        let queue = root.join("queue");
        fs::create_dir_all(tools.join("memory")).unwrap();
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(queue.join("user-rules")).unwrap();
        fs::write(queue.join("user-claude.md"), "same text\n").unwrap();
        Self {
            root,
            tools,
            home,
            queue,
        }
    }
}

#[test]
fn user_rules_links_missing_rules_and_claude_md() {
    let w = UserRulesWorld::new("missing");
    let lines = Folders::user_rules_at(&w.tools, &w.home, &w.queue);
    assert_eq!(
        fs::read_link(w.home.join(".claude/rules")).unwrap(),
        w.queue.join("user-rules"),
        "{lines:?}"
    );
    assert_eq!(
        fs::read_link(w.home.join(".claude/CLAUDE.md")).unwrap(),
        w.queue.join("user-claude.md"),
        "{lines:?}"
    );
    let _ = fs::remove_dir_all(&w.root);
}

#[test]
fn user_rules_replaces_wrong_links_and_keeps_right_links() {
    let w = UserRulesWorld::new("relink");
    let claude = w.home.join(".claude");
    fs::create_dir_all(&claude).unwrap();
    let elsewhere = w.root.join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    symlink(&elsewhere, claude.join("rules")).unwrap();
    symlink(elsewhere.join("other.md"), claude.join("CLAUDE.md")).unwrap();

    let first = Folders::user_rules_at(&w.tools, &w.home, &w.queue);
    assert_eq!(
        fs::read_link(claude.join("rules")).unwrap(),
        w.queue.join("user-rules"),
        "{first:?}"
    );
    assert_eq!(
        fs::read_link(claude.join("CLAUDE.md")).unwrap(),
        w.queue.join("user-claude.md"),
        "{first:?}"
    );

    let second = Folders::user_rules_at(&w.tools, &w.home, &w.queue);
    assert_eq!(
        fs::read_link(claude.join("rules")).unwrap(),
        w.queue.join("user-rules")
    );
    assert_eq!(
        fs::read_link(claude.join("CLAUDE.md")).unwrap(),
        w.queue.join("user-claude.md")
    );
    assert!(
        second
            .iter()
            .any(|l| l.contains("rules:") && l.contains("user-rules")),
        "{second:?}"
    );
    assert!(
        second
            .iter()
            .any(|l| l.contains("CLAUDE.md:") && l.contains("user-claude.md")),
        "{second:?}"
    );
    let _ = fs::remove_dir_all(&w.root);
}

#[test]
fn user_rules_leaves_real_rules_folder_alone() {
    let w = UserRulesWorld::new("real-dir");
    let rules = w.home.join(".claude/rules");
    fs::create_dir_all(&rules).unwrap();
    fs::write(rules.join("mine.md"), "keep me\n").unwrap();

    let lines = Folders::user_rules_at(&w.tools, &w.home, &w.queue);
    assert!(!rules.is_symlink());
    assert_eq!(
        fs::read_to_string(rules.join("mine.md")).unwrap(),
        "keep me\n"
    );
    assert!(
        lines
            .iter()
            .any(|l| l.contains("rules:") && l.contains("left as it is")),
        "{lines:?}"
    );
    let _ = fs::remove_dir_all(&w.root);
}

#[test]
fn user_rules_replaces_matching_claude_md_and_keeps_differing() {
    let w = UserRulesWorld::new("claude-md");
    let claude_md = w.home.join(".claude/CLAUDE.md");
    fs::create_dir_all(claude_md.parent().unwrap()).unwrap();
    fs::write(&claude_md, "same text\n").unwrap();

    let lines = Folders::user_rules_at(&w.tools, &w.home, &w.queue);
    assert_eq!(
        fs::read_link(&claude_md).unwrap(),
        w.queue.join("user-claude.md"),
        "{lines:?}"
    );

    fs::remove_file(&claude_md).unwrap();
    fs::write(&claude_md, "local edit\n").unwrap();
    let kept = Folders::user_rules_at(&w.tools, &w.home, &w.queue);
    assert!(!claude_md.is_symlink());
    assert_eq!(fs::read_to_string(&claude_md).unwrap(), "local edit\n");
    assert!(
        kept.iter()
            .any(|l| l.contains("CLAUDE.md:") && l.contains("left as it is")),
        "{kept:?}"
    );
    let _ = fs::remove_dir_all(&w.root);
}

#[test]
fn user_rules_reports_oversized_file_and_missing_source_note() {
    let w = UserRulesWorld::new("checks");
    fs::write(w.tools.join("memory/alpha.md"), "note\n").unwrap();
    fs::write(w.tools.join("memory/beta.md"), "note\n").unwrap();
    fs::write(
        w.queue.join("user-rules/good.md"),
        "# Good\n\nSources: dev/memory: alpha, beta (a, b)\n\nshort\n",
    )
    .unwrap();
    fs::write(
        w.queue.join("user-rules/missing.md"),
        "# Missing\n\nSources: dev/memory: alpha, ghost-note (private)\n",
    )
    .unwrap();
    let big = format!("# Big\n\n{}", "x".repeat(4601));
    fs::write(w.queue.join("user-rules/big.md"), big).unwrap();

    let lines = Folders::user_rules_at(&w.tools, &w.home, &w.queue);
    assert!(
        lines
            .iter()
            .any(|l| l.contains("big.md") && l.contains("4600")),
        "{lines:?}"
    );
    assert!(
        lines
            .iter()
            .any(|l| l.contains("missing.md") && l.contains("dev/memory/ghost-note.md")),
        "{lines:?}"
    );
    assert!(!lines.iter().any(|l| l.contains("good.md")), "{lines:?}");
    assert!(
        !lines
            .iter()
            .any(|l| l.contains("alpha.md") || l.contains("beta.md")),
        "{lines:?}"
    );
    let _ = fs::remove_dir_all(&w.root);
}
