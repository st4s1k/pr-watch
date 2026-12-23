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

#[test]
fn own_in_merge_keeps_only_lines_added_against_both_parents() {
    let to_head = "\
diff --git a/decisions/x.md b/decisions/x.md
--- a/decisions/x.md
+++ b/decisions/x.md
@@ -1,0 +2,2 @@
+Line A.
+Line B.
diff --git a/decisions/y.md b/decisions/y.md
--- a/decisions/y.md
+++ b/decisions/y.md
@@ -1,0 +2 @@
+Line C.
";
    let to_other = "\
diff --git a/decisions/x.md b/decisions/x.md
--- a/decisions/x.md
+++ b/decisions/x.md
@@ -1,0 +2 @@
+Line B.
";
    let own = DecisionsWriting::own_in_merge(to_head, to_other);
    let plus_lines: Vec<&str> = own
        .lines()
        .filter(|line| line.starts_with('+') && !line.starts_with("+++"))
        .collect();
    assert_eq!(plus_lines, vec!["+Line B."]);
    let by_file = DecisionsWriting::added_by_file(&own);
    assert_eq!(by_file.len(), 1);
    assert_eq!(by_file[0].path, "decisions/x.md");
    assert_eq!(by_file[0].prose.trim(), "Line B.");
}

fn decision_doc(text: &str) -> String {
    format!(
        "---\nname: x\ndate: 2026-12-17\nsection: product\nstate: in force\n---\n\n# A title.\n\n{text}"
    )
}

fn setup_merge_with_bad_main_decision(name: &str) -> PathBuf {
    let dir = temp_repo(name);
    git(&dir, &["branch", "-M", "main"]);
    git(&dir, &["checkout", "-q", "-b", "side"]);
    std::fs::create_dir_all(dir.join("decisions")).unwrap();
    std::fs::write(
        dir.join("decisions/mine.md"),
        decision_doc("Keep each line short. Plain words help.\n"),
    )
    .unwrap();
    git(&dir, &["add", "decisions/mine.md"]);
    git(&dir, &["commit", "-q", "-m", "side", "--no-verify"]);

    git(&dir, &["checkout", "-q", "main"]);
    std::fs::create_dir_all(dir.join("decisions")).unwrap();
    let long = "This sentence has way too many words in it because it keeps going on and on and on past the twenty five word limit that the writing check enforces.\n";
    std::fs::write(dir.join("decisions/theirs.md"), decision_doc(long)).unwrap();
    git(&dir, &["add", "decisions/theirs.md"]);
    git(&dir, &["commit", "-q", "-m", "main", "--no-verify"]);

    git(&dir, &["checkout", "-q", "side"]);
    let merged = git(&dir, &["merge", "main", "--no-commit", "--no-ff"]);
    assert!(merged.status.success(), "{merged:?}");
    dir
}

#[test]
fn merge_commit_does_not_flag_decision_lines_brought_by_main() {
    let dir = setup_merge_with_bad_main_decision("merge-main");
    let flagged = DecisionsWriting::flagged(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(flagged.is_empty(), "{flagged}");
}

#[test]
fn merge_commit_still_flags_decision_lines_added_by_merger() {
    let dir = setup_merge_with_bad_main_decision("merge-own");
    let long = "This sentence has way too many words in it because it keeps going on and on and on past the twenty five word limit that the writing check enforces.\n";
    std::fs::write(dir.join("decisions/mine.md"), decision_doc(long)).unwrap();
    git(&dir, &["add", "decisions/mine.md"]);
    let flagged = DecisionsWriting::flagged(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(flagged.contains("decisions/mine.md"), "{flagged}");
    assert!(
        flagged.contains("This sentence has way too many"),
        "{flagged}"
    );
    assert!(!flagged.contains("decisions/theirs.md"), "{flagged}");
}
