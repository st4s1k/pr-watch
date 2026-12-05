use prw_writing::{Check, SkillShape};

fn skills_dir() -> String {
    format!("{}/../../../skills-prw", env!("CARGO_MANIFEST_DIR"))
}

fn skill() -> String {
    let folder = format!("{}/prw-pr-review", skills_dir());
    let mut paths = vec![std::path::PathBuf::from(format!("{folder}/SKILL.md"))];
    let mut references: Vec<_> = std::fs::read_dir(format!("{folder}/references"))
        .expect("the references are readable")
        .map(|entry| entry.expect("a file").path())
        .collect();
    references.sort();
    paths.extend(references);
    paths
        .iter()
        .map(|path| std::fs::read_to_string(path).expect("the skill is readable"))
        .collect::<Vec<_>>()
        .join("\n")
}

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
    let (lines, _) = Check {
        path: "skill",
        text: heading,
    }
    .report();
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

#[test]
fn every_shipped_skill_has_the_shape() {
    let mut faults = Vec::new();
    for folder in std::fs::read_dir(skills_dir()).expect("the skills folder is readable") {
        let path = folder.expect("a folder").path().join("SKILL.md");
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let name = path.display().to_string();
        for fault in (SkillShape {
            path: &name,
            text: &text,
        })
        .faults()
        {
            faults.push(format!("{name}: {fault}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
