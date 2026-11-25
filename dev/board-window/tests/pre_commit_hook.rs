// The personal and company strings check (prw-dev run strings), as the tools meet it: the pre-commit hook refuses a commit whose
// staged file has one and names the file and the line; a clean commit passes; the user id is one only as a number of its
// own. Found 2026-10-15: nine dev/ files gained such strings and nothing in the tools said so. All in a temp repo with a
// made-up words file (PRW_STRINGS_FILE); the words are put together here, so this file has none.
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const USER_ID: &str = "777"; // a made-up user id, as a number of its own
const NAME: &str = "Zorblax"; // a made-up name from a note
const WORDS: &str = "# made-up words\nzorblax\n(^|[^0-9])777([^0-9]|$)\n";

fn git(dir: &Path, args: &[&str]) -> Output {
    let mut cmd = Command::new("git");
    cmd.arg("-C")
        .arg(dir)
        .args(args)
        .env("HOME", dir)
        .env("PRW_STRINGS_FILE", dir.with_extension("words"));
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

fn write(path: PathBuf, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

#[test]
fn the_pre_commit_hook_refuses_a_staged_name_or_the_user_id_naming_file_and_line_a_clean_commit_passes(
) {
    let dir =
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("strings-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.with_extension("words"), WORDS).unwrap(); // beside the repo, not in it
    let hooks = dir.join("hooks");
    std::fs::create_dir_all(&hooks).unwrap();
    symlink(env!("CARGO_BIN_EXE_dev-git-hook"), hooks.join("pre-commit")).unwrap();
    git(&dir, &["init", "-q"]);
    git(&dir, &["config", "core.hooksPath", hooks.to_str().unwrap()]);
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "start", "--no-verify"]);
    let commit = |path: &str, text: &str| {
        write(dir.join(path), text);
        git(&dir, &["add", path]);
        git(&dir, &["commit", "-q", "-m", "change"])
    };
    assert!(commit("dev/notes/a.md", "nothing here\n").status.success());
    let refused = commit("dev/notes/b.md", &format!("fine\nasked {NAME} today\n"));
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&refused.stdout),
        String::from_utf8_lossy(&refused.stderr)
    );
    assert!(!refused.status.success());
    assert!(said.contains("dev/notes/b.md:2:"), "{said}");
    assert!(
        said.contains("Commit refused: personal or company strings above (prw-dev run strings)."),
        "{said}"
    );
    git(&dir, &["reset", "-q", "--hard"]);
    assert!(!commit("dev/a.txt", &format!("PID = {USER_ID}\n"))
        .status
        .success());
    git(&dir, &["reset", "-q", "--hard"]);
    assert!(commit("dev/b.txt", &format!("N = 1{USER_ID}2\n"))
        .status
        .success()); // inside a longer number it passes
    let log = git(&dir, &["log", "--oneline"]);
    assert_eq!(String::from_utf8_lossy(&log.stdout).lines().count(), 3);
    std::fs::remove_file(dir.with_extension("words")).unwrap();
    let refused = commit("dev/c.txt", "clean\n"); // no words file: the check cannot run, so it fails
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&refused.stdout),
        String::from_utf8_lossy(&refused.stderr)
    );
    assert!(
        !refused.status.success() && said.contains("no words file"),
        "{said}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

// The queue branch's old items name company repos: the check never scanned it (tests/strings.sh cd'd to main's tree); a commit on
// the branch named queue passes with a word in an old file, the same commit on another branch is refused (2026-11-17).
#[test]
fn the_pre_commit_hook_leaves_the_queue_branch_alone_but_refuses_the_same_word_on_another_branch() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("strings-queue-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.with_extension("words"), WORDS).unwrap();
    let hooks = dir.join("hooks");
    std::fs::create_dir_all(&hooks).unwrap();
    symlink(env!("CARGO_BIN_EXE_dev-git-hook"), hooks.join("pre-commit")).unwrap();
    git(&dir, &["init", "-q", "-b", "other"]);
    git(&dir, &["config", "core.hooksPath", hooks.to_str().unwrap()]);
    write(dir.join("old.md"), &format!("asked {NAME} once\n"));
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "old", "--no-verify"]);
    write(dir.join("new.md"), "clean\n");
    git(&dir, &["add", "new.md"]);
    assert!(!git(&dir, &["commit", "-q", "-m", "more"]).status.success()); // another branch: the old word is scanned
    git(&dir, &["checkout", "-q", "-b", "queue"]);
    assert!(git(&dir, &["commit", "-q", "-m", "more"]).status.success()); // the queue branch: not scanned
    std::fs::remove_dir_all(&dir).unwrap();
    std::fs::remove_file(dir.with_extension("words")).unwrap();
}
