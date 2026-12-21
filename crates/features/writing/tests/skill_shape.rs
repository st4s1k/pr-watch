use prw_writing::SkillShape;

fn faults(text: &str) -> Vec<String> {
    SkillShape {
        path: "x/SKILL.md",
        text,
    }
    .faults()
}

const SMALL: &str =
    "---\nname: a\ndescription: b\nmetadata:\n  version: 1\nallowed-tools: Bash\n---\n# A\n";

#[test]
fn a_skill_over_500_lines_fails() {
    let text = format!("{SMALL}{}", "filler\n".repeat(600));
    assert!(faults(&text).iter().any(|f| f.contains("lines")));
}

#[test]
fn a_skill_over_24_kb_fails() {
    let text = format!("{SMALL}{}", "filler".repeat(24 * 1024));
    assert!(faults(&text).iter().any(|f| f.contains("bytes")));
}

#[test]
fn a_when_to_use_key_fails() {
    let text = "---\nname: a\ndescription: b\nwhen_to_use: c\n---\n";
    assert!(faults(text).iter().any(|f| f.contains("when_to_use")));
}

#[test]
fn a_load_time_command_fails() {
    let text = format!("{SMALL}!`date`\n");
    assert!(faults(&text).iter().any(|f| f.contains("load time")));
}

#[test]
fn a_small_skill_with_the_four_keys_passes() {
    assert_eq!(faults(SMALL), Vec::<String>::new());
}

#[test]
fn is_skill_recognizes_windows_and_unix_skill_paths() {
    assert!(SkillShape::is_skill(
        r"C:\Users\dev\.claude\skills\demo\SKILL.md"
    ));
    assert!(SkillShape::is_skill(
        "/Users/dev/.claude/skills/demo/SKILL.md"
    ));
    assert!(!SkillShape::is_skill(r"C:\Users\dev\README.md"));
}
