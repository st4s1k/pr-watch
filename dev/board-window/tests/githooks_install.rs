// `prw-dev run git-hooks` (githooks::install): four links in state/git-hooks to the built dev-git-hook, and the clone's
// core.hooksPath at that folder, an absolute path so every worktree runs the main clone's program.
use prw_dev::githooks::GitHooks;
use std::path::PathBuf;
use std::process::Command;

/// A temp clone with a tools folder (dev/) and, when `built`, a fake program where cargo puts it
fn clone(name: &str, built: bool) -> (PathBuf, PathBuf) {
    let repo = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("install-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&repo);
    let tools = repo.join("dev");
    let release = tools.join("board-window/target/release");
    std::fs::create_dir_all(&release).unwrap();
    if built {
        std::fs::write(release.join("dev-git-hook"), "#!/bin/sh\n").unwrap();
    }
    assert!(Command::new("git")
        .arg("-C")
        .arg(&repo)
        .args(["init", "-q"])
        .status()
        .unwrap()
        .success());
    (repo, tools)
}

fn hooks_path(repo: &PathBuf) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["config", "core.hooksPath"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

#[test]
fn four_links_and_an_absolute_hooks_path_then_nothing_changes() {
    let (repo, tools) = clone("links", true);
    let said = GitHooks::install(&tools).unwrap();
    assert!(said.contains("core.hooksPath"), "{said}");
    let folder = tools.join("state/git-hooks");
    for name in ["commit-msg", "pre-commit", "pre-push", "post-merge"] {
        let target = std::fs::read_link(folder.join(name)).unwrap();
        assert_eq!(
            target,
            tools.join("board-window/target/release/dev-git-hook")
        );
    }
    assert_eq!(hooks_path(&repo), folder.to_str().unwrap());
    assert_eq!(
        GitHooks::install(&tools).unwrap(),
        "git hooks: nothing changed"
    );
    std::fs::remove_dir_all(&repo).unwrap();
}

#[test]
fn a_program_not_built_is_an_error_and_nothing_is_set() {
    let (repo, tools) = clone("none", false);
    assert_eq!(
        GitHooks::install(&tools).unwrap_err().to_string(),
        "dev-git-hook not built: prw-dev run setup board first"
    );
    assert_eq!(hooks_path(&repo), "");
    std::fs::remove_dir_all(&repo).unwrap();
}
