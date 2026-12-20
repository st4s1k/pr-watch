use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use prw_dev::decisionswriting::DecisionsWriting;

fn git(dir: &Path, args: &[&str]) -> Output {
    let mut cmd = Command::new("git");
    cmd.arg("-C").arg(dir).args(args);
    for (name, _) in std::env::vars() {
        if name.starts_with("GIT_") {
            cmd.env_remove(name);
        }
    }
    cmd.env("GIT_AUTHOR_NAME", "x")
        .env("GIT_AUTHOR_EMAIL", "a@b.c")
        .env("GIT_COMMITTER_NAME", "x")
        .env("GIT_COMMITTER_EMAIL", "a@b.c");
    cmd.output().unwrap()
}

fn temp_repo(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("decisions-writing-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q"]);
    std::fs::write(dir.join("README.md"), "init\n").unwrap();
    git(&dir, &["add", "README.md"]);
    git(&dir, &["commit", "-q", "-m", "start", "--no-verify"]);
    dir
}

#[test]
fn only_added_prose_lines_are_checked_and_index_lines_are_skipped() {
    let diff = "--- a/DECISIONS.md\n+++ b/DECISIONS.md\n@@ -3,0 +4,2 @@\n+- **[A title.](decisions/a.md)** — 2026-11-20\n+A plain new line.\n-removed\n@@ -9,0 +10 @@\n+Second hunk.\n";
    assert_eq!(
        DecisionsWriting::added_prose(diff),
        "\nA plain new line.\n\nSecond hunk.\n"
    );
}

#[test]
fn staged_decision_file_with_overlong_sentence_is_flagged_with_file_and_line() {
    let dir = temp_repo("bad");
    std::fs::create_dir_all(dir.join("decisions")).unwrap();
    let long = "This sentence has way too many words in it because it keeps going on and on and on past the twenty five word limit that the writing check enforces.\n";
    let body = format!(
        "---\nname: x\ndate: 2026-12-17\nsection: product\nstate: in force\n---\n\n# A title.\n\n{long}"
    );
    std::fs::write(dir.join("decisions/x.md"), body).unwrap();
    git(&dir, &["add", "decisions/x.md"]);
    let flagged = DecisionsWriting::flagged(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!flagged.is_empty(), "expected flagged output");
    assert!(flagged.contains("decisions/x.md"), "{flagged}");
    assert!(
        flagged.contains("This sentence has way too many"),
        "{flagged}"
    );
}

#[test]
fn staged_decision_file_with_good_text_is_not_flagged() {
    let dir = temp_repo("good");
    std::fs::create_dir_all(dir.join("decisions")).unwrap();
    let body = "---\nname: x\ndate: 2026-12-17\nsection: product\nstate: in force\n---\n\n# Short title.\n\nKeep each line short. Plain words help.\n";
    std::fs::write(dir.join("decisions/x.md"), body).unwrap();
    git(&dir, &["add", "decisions/x.md"]);
    let flagged = DecisionsWriting::flagged(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(flagged.is_empty(), "{flagged}");
}

#[test]
fn staged_decisions_index_line_alone_is_not_flagged() {
    let dir = temp_repo("index");
    let line = "- **[This index title has more than twenty five words in it so it would fail if it were checked as prose by the writing check tool today.](decisions/x.md)** — 2026-12-17\n";
    std::fs::write(dir.join("DECISIONS.md"), line).unwrap();
    git(&dir, &["add", "DECISIONS.md"]);
    let flagged = DecisionsWriting::flagged(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(flagged.is_empty(), "{flagged}");
}
