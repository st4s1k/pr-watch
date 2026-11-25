// `prw-dev run split-changelog` (src/cmds/splitchangelog.rs): CHANGELOG.md split into changelog/<release>.md, and the index check
// that every line of CHANGELOG.md has its file, every file its line, and a file's first heading is its line's. The check also runs
// on the real repo.
mod common;
use common::Tools;
use prw_dev::cmds::splitchangelog::Split;
use std::fs;

const LOG: &str = "# Changelog

Top text.

## Unreleased

### Waiting
- **Fixed** Not released yet.

## v1.2.0 · 2026-11-17

### One thing
- **Added** A thing.

### Another thing
- **Fixed** Another.

## v1.1.0 · 2026-10-30

### Older
- **Changed** Older one.

## 2026-09-26 · Late in the day
- **Changed** B.

## 2026-09-26 · Early
- **Added** A.

## 2026-09-25 · abc1234 · The day before
- **Added** Z.
";

fn repo_of(name: &str, text: &str) -> Tools {
    let t = Tools::new(name);
    fs::write(t.path().parent().unwrap().join("CHANGELOG.md"), text).unwrap();
    t
}

#[test]
fn an_unreleased_section_two_releases_and_three_dated_sections_give_two_release_files_two_date_files_and_four_lines(
) {
    let t = repo_of("splitlog-all", LOG);
    assert_eq!(
        Split::run(t.path(), &[]).unwrap(),
        "4 files written to changelog/"
    );
    let repo = t.path().parent().unwrap();
    let file = |n: &str| fs::read_to_string(repo.join(format!("changelog/{n}.md"))).unwrap();
    assert_eq!(file("v1.2.0"), "## v1.2.0 · 2026-11-17\n\n### One thing\n- **Added** A thing.\n\n### Another thing\n- **Fixed** Another.\n");
    assert_eq!(
        file("v1.1.0"),
        "## v1.1.0 · 2026-10-30\n\n### Older\n- **Changed** Older one.\n"
    );
    assert_eq!(file("2026-09-26"), "## 2026-09-26 · Late in the day\n- **Changed** B.\n\n## 2026-09-26 · Early\n- **Added** A.\n");
    assert_eq!(
        file("2026-09-25"),
        "## 2026-09-25 · abc1234 · The day before\n- **Added** Z.\n"
    );
    let index = fs::read_to_string(repo.join("CHANGELOG.md")).unwrap();
    let from = index.find("\n## Unreleased\n").unwrap() + 1;
    assert_eq!(
        &index[from..],
        "## Unreleased\n\n### Waiting\n- **Fixed** Not released yet.\n\n## 2026-11\n\n- [v1.2.0](changelog/v1.2.0.md) · 2026-11-17 · One thing; Another thing\n\n## 2026-10\n\n- [v1.1.0](changelog/v1.1.0.md) · 2026-10-30 · Older\n\n## 2026-09\n\n- [2026-09-26](changelog/2026-09-26.md) · 2026-09-26 · Late in the day; Early\n- [2026-09-25](changelog/2026-09-25.md) · 2026-09-25 · The day before\n"
    );
    assert!(index.starts_with("# Changelog\n\nNewest first."));
    assert_eq!(Split::problems(repo), Vec::<String>::new());
}

#[test]
fn the_check_names_a_missing_file_a_file_with_no_line_and_a_heading_that_differs() {
    let t = repo_of("splitlog-check", LOG);
    Split::run(t.path(), &[]).unwrap();
    let repo = t.path().parent().unwrap();
    let folder = repo.join("changelog");
    fs::remove_file(folder.join("v1.1.0.md")).unwrap();
    assert_eq!(
        Split::problems(repo),
        ["CHANGELOG.md: v1.1.0: no file changelog/v1.1.0.md"]
    );
    fs::write(folder.join("v1.1.0.md"), "## v1.1.1 · 2026-10-30\n").unwrap();
    assert_eq!(
        Split::problems(repo),
        ["changelog/v1.1.0.md: its first heading differs from its line in CHANGELOG.md"]
    );
    fs::write(folder.join("v9.9.9.md"), "## v9.9.9 · 2026-11-30\n").unwrap();
    assert!(
        Split::problems(repo).contains(&"changelog/v9.9.9.md: no line in CHANGELOG.md".to_string())
    );
}

#[test]
fn what_cannot_be_split_stays_in_changelog_md_under_unsplit() {
    let text = "# Changelog\n\n## v1.0.0 · 2026-10-01\n\n### One\n- **Added** x.\n\n## v1.0.0 · 2026-10-01\n\n### Again\n- **Added** y.\n\n## Odd heading\nLeft here.\n";
    let t = repo_of("splitlog-unsplit", text);
    let said = Split::run(t.path(), &[]).unwrap();
    assert!(
        said.starts_with("1 files written") && said.contains("6 lines could not be split"),
        "{said}"
    );
    let index = fs::read_to_string(t.path().parent().unwrap().join("CHANGELOG.md")).unwrap();
    let left = index.split("## Unsplit\n").nth(1).expect("an Unsplit part");
    for kept in [
        "## v1.0.0 · 2026-10-01",
        "### Again",
        "## Odd heading",
        "Left here.",
    ] {
        assert!(left.contains(kept), "{kept}: {left}");
    }
}

#[test]
fn a_second_split_is_refused() {
    let t = repo_of("splitlog-twice", LOG);
    Split::run(t.path(), &[]).unwrap();
    assert!(Split::run(t.path(), &[])
        .unwrap_err()
        .to_string()
        .contains("already holds files"));
}

#[test]
fn the_repos_own_index_and_files_agree() {
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    assert!(repo.join("changelog").is_dir(), "the split is done");
    assert_eq!(Split::problems(repo), Vec::<String>::new());
}
