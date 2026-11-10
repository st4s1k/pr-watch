//! The pr-review skill's section heading must not trip the long-dash rule (record 1a05546deded: a long dash in
//! "Triage — head …" tripped rule 13 on every note). The note's first line is built by `end-pass`, and its own test
//! (`crates/features/reviews/src/endpass.rs`) puts it through the same check.
use prw_writing::report;

fn skill() -> String {
    let path = format!(
        "{}/../../../skills-prw/pr-review/SKILL.md",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(path).expect("the skill is readable")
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
