use jiff::civil::DateTime;
use prw_dev::session::world::claim_answer_file;
use std::fs;
use std::path::{Path, PathBuf};

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("answerfile-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn same_second_and_label_claims_distinct_files() {
    let dir = scratch("distinct");
    let sessions = dir.join("sessions");

    let first = claim_answer_file(&sessions, "20261221-101500", "build");
    let second = claim_answer_file(&sessions, "20261221-101500", "build");
    let third = claim_answer_file(&sessions, "20261221-101500", "build");

    assert!(first.ends_with("20261221-101500-build.txt"), "got {first}");
    assert!(
        second.ends_with("20261221-101500-2-build.txt"),
        "got {second}"
    );
    assert!(
        third.ends_with("20261221-101500-3-build.txt"),
        "got {third}"
    );
    assert_ne!(first, second);
    assert_ne!(second, third);

    for path in [&first, &second, &third] {
        assert!(Path::new(&format!("{path}.how")).exists());
        assert!(!Path::new(path).exists());

        let name = Path::new(path).file_name().unwrap().to_str().unwrap();
        let time = name.get(..15).unwrap();
        assert!(DateTime::strptime("%Y%m%d-%H%M%S", time).is_ok());
        assert!(name.ends_with("-build.txt"));
        assert_eq!(name.rsplit('-').next(), Some("build.txt"));
    }

    let txt_files: Vec<_> = fs::read_dir(&sessions)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().ends_with(".txt"))
        .collect();
    assert!(txt_files.is_empty());
}

#[test]
fn same_second_different_labels_keep_plain_names() {
    let dir = scratch("labels");
    let sessions = dir.join("sessions");

    let build = claim_answer_file(&sessions, "20261221-101500", "build");
    let review = claim_answer_file(&sessions, "20261221-101500", "review");

    assert!(build.ends_with("20261221-101500-build.txt"), "got {build}");
    assert!(
        review.ends_with("20261221-101500-review.txt"),
        "got {review}"
    );
}

#[test]
fn unwritable_folder_returns_plain_name() {
    let dir = scratch("unwritable");
    let blocker = dir.join("not-a-dir");
    fs::write(&blocker, "x").unwrap();
    let sessions = blocker.join("sessions");

    let path = claim_answer_file(&sessions, "20261221-101500", "build");

    assert!(path.ends_with("20261221-101500-build.txt"), "got {path}");
}
