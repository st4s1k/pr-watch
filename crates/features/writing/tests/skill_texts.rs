//! What the shipped skills' texts must and must not say.
//!
//! - The pr-review skill's section heading must not trip the long-dash rule (record 1a05546deded: a long dash in
//!   "Triage — head …" tripped rule 13 on every note). The note's first line is built by `end-pass`, and its own test
//!   (`crates/features/reviews/src/endpass.rs`) puts it through the same check.
//! - No skill forbids `find` (record 16d5c5d01349): a session may have no Glob tool, and `find` in Bash is then its
//!   only way to look for a file. The first fix changed one of the three places that said it, and no test held the
//!   other two.
use prw_writing::report;

fn skills_dir() -> String {
    format!("{}/../../../skills-prw", env!("CARGO_MANIFEST_DIR"))
}

fn skill() -> String {
    let path = format!("{}/pr-review/SKILL.md", skills_dir());
    std::fs::read_to_string(path).expect("the skill is readable")
}

/// The text on one line with single spaces: a sentence the file wraps is still found.
fn unwrapped(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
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

#[test]
fn no_skill_forbids_find() {
    let skills = std::fs::read_dir(skills_dir()).expect("the skills folder is readable");
    let mut read = 0;
    for folder in skills {
        let path = folder.expect("a folder").path().join("SKILL.md");
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        read += 1;
        assert!(
            !unwrapped(&text).contains("never `ls` or `find`"),
            "{} forbids `find`",
            path.display()
        );
    }
    assert!(read > 1, "only {read} skills read");
}

#[test]
fn a_review_looks_for_work_md_with_find() {
    let text = unwrapped(&skill());
    assert!(text.contains("`find <tickets_dir>/<service> -name WORK.md`"));
    assert!(text.contains("files found with `find` (or the Glob tool), never `ls`"));
}
