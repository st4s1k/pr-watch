use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const USER_ID: &str = "777";
const NAME: &str = "Zorblax";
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
    std::fs::write(dir.with_extension("words"), WORDS).unwrap();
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
        .success());
    let log = git(&dir, &["log", "--oneline"]);
    assert_eq!(String::from_utf8_lossy(&log.stdout).lines().count(), 3);
    std::fs::remove_file(dir.with_extension("words")).unwrap();
    let refused = commit("dev/c.txt", "clean\n");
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
    assert!(!git(&dir, &["commit", "-q", "-m", "more"]).status.success());
    git(&dir, &["checkout", "-q", "-b", "queue"]);
    assert!(git(&dir, &["commit", "-q", "-m", "more"]).status.success());
    std::fs::remove_dir_all(&dir).unwrap();
    std::fs::remove_file(dir.with_extension("words")).unwrap();
}

#[test]
fn the_pre_commit_hook_leaves_the_queue_branch_alone_when_a_queue_remote_also_exists() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("strings-queue-remote-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.with_extension("words"), WORDS).unwrap();
    let hooks = dir.join("hooks");
    std::fs::create_dir_all(&hooks).unwrap();
    symlink(env!("CARGO_BIN_EXE_dev-git-hook"), hooks.join("pre-commit")).unwrap();
    git(&dir, &["init", "-q", "-b", "queue"]);
    git(&dir, &["config", "core.hooksPath", hooks.to_str().unwrap()]);
    write(dir.join("old.md"), &format!("asked {NAME} once\n"));
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "old", "--no-verify"]);
    git(&dir, &["update-ref", "refs/remotes/queue/queue", "HEAD"]);
    git(
        &dir,
        &[
            "symbolic-ref",
            "refs/remotes/queue/HEAD",
            "refs/remotes/queue/queue",
        ],
    );
    let abbrev = git(&dir, &["rev-parse", "--abbrev-ref", "HEAD"]);
    assert_eq!(
        String::from_utf8_lossy(&abbrev.stdout).trim(),
        "heads/queue"
    );
    write(dir.join("new.md"), "clean\n");
    git(&dir, &["add", "new.md"]);
    assert!(git(&dir, &["commit", "-q", "-m", "more"]).status.success());
    std::fs::remove_dir_all(&dir).unwrap();
    std::fs::remove_file(dir.with_extension("words")).unwrap();
}

#[test]
fn the_pre_commit_hook_refuses_added_maintainer_quotes_and_strips_memory_meta() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("quotes-hook-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.with_extension("words"), WORDS).unwrap();
    let hooks = dir.join("hooks");
    std::fs::create_dir_all(&hooks).unwrap();
    symlink(env!("CARGO_BIN_EXE_dev-git-hook"), hooks.join("pre-commit")).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    git(&dir, &["config", "core.hooksPath", hooks.to_str().unwrap()]);
    write(
        dir.join("docs/old.md"),
        "The maintainer (2026-01-01): \"legacy quote\".\n\nSecond paragraph.\n",
    );
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "start", "--no-verify"]);

    write(
        dir.join("docs/new.md"),
        "Clean top.\n\nThe maintainer said: \"new quote\".\n",
    );
    git(&dir, &["add", "docs/new.md"]);
    let refused = git(&dir, &["commit", "-q", "-m", "bad"]);
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&refused.stdout),
        String::from_utf8_lossy(&refused.stderr)
    );
    assert!(!refused.status.success(), "{said}");
    assert!(said.contains("docs/new.md:3:"), "{said}");
    assert!(said.contains(prw_dev::quotes::Quotes::GUIDANCE), "{said}");
    git(&dir, &["reset", "-q", "--hard"]);

    write(
        dir.join("docs/old.md"),
        "The maintainer (2026-01-01): \"legacy quote\".\n\nSecond paragraph edited cleanly.\n",
    );
    git(&dir, &["add", "docs/old.md"]);
    assert!(
        git(&dir, &["commit", "-q", "-m", "untouched old quote passes"])
            .status
            .success()
    );

    assert!(git(&dir, &["mv", "docs/old.md", "docs/moved.md"])
        .status
        .success());
    assert!(git(&dir, &["commit", "-q", "-m", "moved file passes"])
        .status
        .success());

    write(
        dir.join("src/sample.rs"),
        "fn f() {\n    let _ = \"the maintainer said: \\\"ok\\\"\";\n}\n",
    );
    git(&dir, &["add", "src/sample.rs"]);
    assert!(git(&dir, &["commit", "-q", "-m", "rust file passes"])
        .status
        .success());

    write(
        dir.join("dev/memory/n.md"),
        "---\nname: n\noriginSessionId: sess-1\nmodified: 2026-12-20T10:00:00Z\n---\n\nBody mentions originSessionId: and modified: safely.\n",
    );
    git(&dir, &["add", "dev/memory/n.md"]);
    assert!(git(&dir, &["commit", "-q", "-m", "memory note"])
        .status
        .success());
    let committed = git(&dir, &["show", "HEAD:dev/memory/n.md"]);
    let committed_text = String::from_utf8_lossy(&committed.stdout);
    assert_eq!(
        committed_text,
        "---\nname: n\n---\n\nBody mentions originSessionId: and modified: safely.\n"
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("dev/memory/n.md")).unwrap(),
        committed_text
    );

    git(&dir, &["checkout", "-q", "-b", "queue"]);
    write(
        dir.join("items/q.md"),
        "The maintainer said: \"confirmed on queue\".\n",
    );
    git(&dir, &["add", "items/q.md"]);
    assert!(git(&dir, &["commit", "-q", "-m", "queue branch passes"])
        .status
        .success());

    std::fs::remove_dir_all(&dir).unwrap();
    std::fs::remove_file(dir.with_extension("words")).unwrap();
}
