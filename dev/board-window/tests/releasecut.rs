use prw_dev::cmds::githubrelease::expected_assets;
use prw_dev::cmds::releasecut::{ReleaseCut, ReleaseCutError};
use std::fs;
use std::path::{Path, PathBuf};

fn temp_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("releasecut-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn fill_expected(dir: &Path, version: &str) {
    for name in expected_assets(version) {
        fs::write(dir.join(name), "content").unwrap();
    }
}

#[test]
fn cuts_small_changelog_by_hand() {
    let before = "\
# Changelog

## Unreleased

### Added feature \\ one

- **Added** First thing.

### Fixed bug two

- **Fixed** Second thing.

## 2026-12

- [v1.1.0](changelog/v1.1.0.md) · 2026-12-01 · Earlier
";
    let cut = ReleaseCut::cut(before, "v1.2.0", "2026-12-22").unwrap();
    assert_eq!(
        cut.changelog,
        "\
# Changelog

## 2026-12

- [v1.2.0](changelog/v1.2.0.md) · 2026-12-22 · Added feature \\ one; Fixed bug two
- [v1.1.0](changelog/v1.1.0.md) · 2026-12-01 · Earlier
"
    );
    assert_eq!(
        cut.release_file,
        "\
## v1.2.0 · 2026-12-22

### Added feature \\ one

- **Added** First thing.

### Fixed bug two

- **Fixed** Second thing.
"
    );
    assert_eq!(
        cut.notes,
        "\
### Added feature \\ one

- **Added** First thing.

### Fixed bug two

- **Fixed** Second thing.
"
    );
}

#[test]
fn rejects_double_space_unreleased_heading() {
    let before = "# Changelog\n\n##  Unreleased\n\n### Thing\n\n- **Added** X.\n";
    let err = ReleaseCut::cut(before, "v1.2.0", "2026-12-22").unwrap_err();
    assert_eq!(err, ReleaseCutError::MissingUnreleased);
    assert_eq!(
        err.to_string(),
        "CHANGELOG.md does not start with a \"## Unreleased\" section: add the changes there"
    );
}

#[test]
fn check_version_refuses_bad_existing_and_older_tags() {
    let bad = ReleaseCut::check_version("1.2.0", &["v1.0.0"], &["v1.0.0"]).unwrap_err();
    assert_eq!(bad, ReleaseCutError::BadVersion("1.2.0".to_string()));
    assert_eq!(bad.to_string(), "1.2.0: a release is named like v1.2.0");

    let empty = ReleaseCut::check_version("", &["v1.0.0"], &["v1.0.0"]).unwrap_err();
    assert_eq!(empty, ReleaseCutError::BadVersion("no version".to_string()));
    assert_eq!(
        empty.to_string(),
        "no version: a release is named like v1.2.0"
    );

    let exists_remote = ReleaseCut::check_version("v1.2.0", &["v1.2.0"], &["v1.1.0"]).unwrap_err();
    assert_eq!(
        exists_remote,
        ReleaseCutError::TagExists("v1.2.0".to_string())
    );
    assert_eq!(exists_remote.to_string(), "v1.2.0 exists already");

    let exists_merged = ReleaseCut::check_version("v1.2.0", &["v1.1.0"], &["v1.2.0"]).unwrap_err();
    assert_eq!(
        exists_merged,
        ReleaseCutError::TagExists("v1.2.0".to_string())
    );

    let older = ReleaseCut::check_version("v1.9.0", &["v1.10.0"], &["v1.8.0"]).unwrap_err();
    assert_eq!(
        older,
        ReleaseCutError::NotNewer {
            version: "v1.9.0".to_string(),
            newest: "v1.10.0".to_string(),
        }
    );
    assert_eq!(
        older.to_string(),
        "v1.9.0 is not newer than v1.10.0, the newest release"
    );
}

#[test]
fn check_version_passes_with_no_release_tags_yet() {
    let empty: [&str; 0] = [];
    assert_eq!(ReleaseCut::check_version("v0.1.0", &empty, &empty), Ok(()));
    assert_eq!(
        ReleaseCut::check_version("v0.1.0", &["draft-1"], &["not-a-tag"]),
        Ok(())
    );
    assert_eq!(
        ReleaseCut::check_version("v1.10.0", &["v1.9.0"], &["v1.8.0"]),
        Ok(())
    );
}

#[test]
fn notes_from_release_drops_heading_and_leading_blank_lines() {
    let text = "## v1.2.0 · 2026-12-22\n\n\n### Title\n\n- **Added** Something.\n";
    assert_eq!(
        ReleaseCut::notes_from_release(text),
        "### Title\n\n- **Added** Something.\n"
    );
}

#[test]
fn upload_files_with_all_eighteen_and_sixteen() {
    let version = "v1.2.0";
    let dir18 = temp_dir("all-18");
    fill_expected(&dir18, version);
    fs::write(dir18.join("pr-watch-v1.2.0.dSYM.zip"), "sym1").unwrap();
    fs::write(dir18.join("ticket-workflow-v1.2.0.dSYM.zip"), "sym2").unwrap();

    let got18 = ReleaseCut::upload_files(&dir18, version).unwrap();
    let names18: Vec<String> = got18
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    let mut want18 = expected_assets(version);
    want18.push("pr-watch-v1.2.0.dSYM.zip".to_string());
    want18.push("ticket-workflow-v1.2.0.dSYM.zip".to_string());
    assert_eq!(names18, want18);
    assert_eq!(names18.len(), 18);

    let dir16 = temp_dir("only-16");
    fill_expected(&dir16, version);
    fs::write(dir16.join("pr-watch-v1.2.0.dSYM.zip"), "").unwrap();
    let got16 = ReleaseCut::upload_files(&dir16, version).unwrap();
    let names16: Vec<String> = got16
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names16, expected_assets(version));
    assert_eq!(names16.len(), 16);
}

#[test]
fn upload_files_refuses_missing_or_empty_required_file() {
    let version = "v1.2.0";
    let dir_missing = temp_dir("missing");
    fill_expected(&dir_missing, version);
    fs::remove_file(dir_missing.join("PR-Watch-Plus-v1.2.0.zip")).unwrap();

    let err = ReleaseCut::upload_files(&dir_missing, version).unwrap_err();
    assert_eq!(
        err,
        ReleaseCutError::MissingFile("PR-Watch-Plus-v1.2.0.zip".to_string())
    );
    assert_eq!(
        err.to_string(),
        "the build made no PR-Watch-Plus-v1.2.0.zip, which the updater looks for"
    );

    let dir_empty = temp_dir("empty");
    fill_expected(&dir_empty, version);
    fs::write(dir_empty.join("ticket-workflow-v1.2.0.sha256"), "").unwrap();

    let err = ReleaseCut::upload_files(&dir_empty, version).unwrap_err();
    assert_eq!(
        err,
        ReleaseCutError::MissingFile("ticket-workflow-v1.2.0.sha256".to_string())
    );
}
