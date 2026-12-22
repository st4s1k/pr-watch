use prw_dev::cmds::devsetup::board::BoardTools;
use prw_dev::cmds::devsetup::Setup;
use std::fs;

fn clone_with_agents(tag: &str, names: &[&str]) -> Setup {
    let repo = std::env::temp_dir().join(format!("prw-agent-links-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&repo);
    fs::create_dir_all(repo.join("dev/agents")).unwrap();
    for name in names {
        fs::write(repo.join("dev/agents").join(name), "agent").unwrap();
    }
    Setup {
        t: repo.join("dev"),
        work: repo.join("work"),
        repo,
        ran_before: false,
        missing: Vec::new(),
    }
}

#[test]
fn an_agent_file_gets_a_link_in_claude_agents() {
    let s = clone_with_agents("make", &["a.md"]);
    BoardTools::link_agents(&s);
    let link = s.repo.join(".claude/agents/a.md");
    assert_eq!(fs::read_link(&link).unwrap(), s.t.join("agents/a.md"));
    assert_eq!(fs::read_to_string(&link).unwrap(), "agent");
    let _ = fs::remove_dir_all(&s.repo);
}

#[test]
fn a_second_run_changes_nothing() {
    let s = clone_with_agents("twice", &["a.md"]);
    BoardTools::link_agents(&s);
    let link = s.repo.join(".claude/agents/a.md");
    let first = fs::symlink_metadata(&link).unwrap().modified().unwrap();
    BoardTools::link_agents(&s);
    assert_eq!(fs::read_link(&link).unwrap(), s.t.join("agents/a.md"));
    assert_eq!(
        fs::symlink_metadata(&link).unwrap().modified().unwrap(),
        first
    );
    let _ = fs::remove_dir_all(&s.repo);
}

#[test]
fn a_plain_file_in_claude_agents_is_left_alone() {
    let s = clone_with_agents("plain", &["a.md", "b.md"]);
    fs::create_dir_all(s.repo.join(".claude/agents")).unwrap();
    fs::write(s.repo.join(".claude/agents/a.md"), "mine").unwrap();
    BoardTools::link_agents(&s);
    let plain = s.repo.join(".claude/agents/a.md");
    assert!(!plain.is_symlink());
    assert_eq!(fs::read_to_string(&plain).unwrap(), "mine");
    assert!(
        s.repo.join(".claude/agents/b.md").is_symlink(),
        "the other agent is still linked"
    );
    let _ = fs::remove_dir_all(&s.repo);
}

#[test]
fn the_agent_links_go_into_the_clones_git_exclude_once() {
    let s = clone_with_agents("exclude", &["a.md"]);
    BoardTools::link_agents(&s);
    BoardTools::link_agents(&s);
    let text = fs::read_to_string(s.repo.join(".git/info/exclude")).unwrap();
    assert_eq!(
        text.lines().filter(|l| *l == "/.claude/agents/").count(),
        1,
        "{text}"
    );
    let _ = fs::remove_dir_all(&s.repo);
}
