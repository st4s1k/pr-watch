//! The pr-review skill tells a session to write its triage note's heading word for word: the check must not refuse it
//! (record 1a05546deded: a long dash in "Triage — head …" tripped rule 13 on every note).
use prw_writing::report;

fn skill() -> String {
    let path = format!(
        "{}/../../../skills-prw/pr-review/SKILL.md",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(path).expect("the skill is readable")
}

/// Each heading the skill gives: from "**Triage" to the closing backtick (an escaped one belongs to the text) or the
/// line's end.
fn headings(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|l| {
            let l = l.replace("\\`", "\u{1}");
            let from = l.find("**Triage")?;
            let rest = &l[from..];
            Some(rest[..rest.find('`').unwrap_or(rest.len())].replace('\u{1}', "`"))
        })
        .collect()
}

#[test]
fn every_triage_heading_the_skill_prescribes_passes_the_long_dash_rule() {
    let found = headings(&skill());
    assert!(
        found.len() >= 4,
        "the skill shows its heading in several places: {found:?}"
    );
    for line in found {
        let (lines, _) = report("skill", &line);
        let dash: Vec<_> = lines.iter().filter(|l| l.contains("unslop 13")).collect();
        assert!(dash.is_empty(), "{line}: {dash:?}");
    }
}

#[test]
fn the_skills_section_heading_passes_the_long_dash_rule() {
    let text = skill();
    let heading = text
        .lines()
        .find(|l| l.starts_with("## 6. Triage"))
        .expect("section 6");
    let (lines, _) = report("skill", heading);
    assert!(
        !lines.iter().any(|l| l.contains("unslop 13")),
        "{heading}: {lines:?}"
    );
}
