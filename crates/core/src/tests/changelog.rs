use super::*;

const INDEX: &str = "# Changelog\n\nTop text.\n\n## Unreleased\n\n### Waiting\n- **Fixed** Not yet.\n\n## 2026-11\n\n\
- [v1.2.0](changelog/v1.2.0.md) · 2026-11-17 · A\n- [v1.1.0](changelog/v1.1.0.md) · 2026-11-01 · B\n\n\
## 2026-09\n\n- [2026-09-26](changelog/2026-09-26.md) · 2026-09-26 · C\n";

fn read(name: &str) -> Option<String> {
    Some(format!(
        "## {name} · 2026-11-17\n\n### Of {name}\n- **Added** Words.\n"
    ))
}

#[test]
fn the_unreleased_section_and_the_linked_files_are_found_in_order() {
    let index = Changelog(INDEX);
    assert_eq!(
        index.unreleased(),
        "## Unreleased\n\n### Waiting\n- **Fixed** Not yet.\n"
    );
    assert_eq!(index.files(), ["v1.2.0", "v1.1.0", "2026-09-26"]);
}

#[test]
fn the_text_is_the_unreleased_section_then_each_file_newest_first() {
    let text = Changelog(INDEX).text(None, read);
    let headings: Vec<&str> = text.lines().filter(|l| l.starts_with("## ")).collect();
    assert_eq!(
        headings,
        [
            "## Unreleased",
            "## v1.2.0 · 2026-11-17",
            "## v1.1.0 · 2026-11-17",
            "## 2026-09-26 · 2026-11-17"
        ]
    );
    assert!(
        !text.contains("Top text"),
        "the index's own words are no section"
    );
}

#[test]
fn the_files_from_the_stop_on_are_left_out_and_a_missing_file_is_skipped() {
    let text = Changelog(INDEX).text(Some("v1.1.0"), |name| {
        (name != "v1.2.0").then(|| format!("## {name}\n"))
    });
    assert!(text.starts_with("## Unreleased"), "{text}");
    assert!(
        !text.contains("v1.1.0") && !text.contains("2026-09-26") && !text.contains("v1.2.0"),
        "{text}"
    );
}

#[test]
fn a_changelog_that_links_no_file_is_its_own_text() {
    let before = "# Changelog\n\n## v1.0.0 · 2026-10-01\n\n### Old\n- **Added** x.\n";
    assert_eq!(
        Changelog(before).text(None, |_| panic!("no file is read")),
        before
    );
}
