use super::signed_with;
use std::path::Path;

#[test]
fn the_https_retry_asks_prw_for_the_login() {
    assert_eq!(
        signed_with(
            Path::new("/usr/local/bin/prw"),
            &["fetch", "--quiet", "origin"]
        ),
        [
            "-c",
            "credential.helper=",
            "-c",
            "credential.helper=!'/usr/local/bin/prw' git-credential",
            "fetch",
            "--quiet",
            "origin"
        ]
    );
    assert_eq!(
        signed_with(
            Path::new("/Applications/PR Watch's/prw"),
            &["push", "--quiet", "origin"]
        ),
        [
            "-c",
            "credential.helper=",
            "-c",
            "credential.helper=!'/Applications/PR Watch'\\''s/prw' git-credential",
            "push",
            "--quiet",
            "origin"
        ]
    );
}

#[test]
fn amend_with_a_message_rewords_the_commit_and_without_keeps_it() {
    use crate::gitcli::GitCli;
    use prw_core::git::Git;
    let dir = std::env::temp_dir().join(format!("prw-gitcli-{}-amend", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let git = GitCli::find().unwrap();
    let run = |args: &[&str]| git.run(&dir, args).unwrap();
    run(&["init", "--quiet"]);
    run(&["config", "user.email", "a@b.c"]);
    run(&["config", "user.name", "a"]);
    std::fs::write(dir.join("f"), "x").unwrap();
    run(&["add", "f"]);
    run(&["commit", "--quiet", "-m", "Old subject"]);
    assert_eq!(git.message(&dir, "HEAD").unwrap(), "Old subject");
    git.amend(&dir, None).unwrap();
    assert_eq!(git.message(&dir, "HEAD").unwrap(), "Old subject");
    git.amend(&dir, Some("New subject\n\nBody line".into()))
        .unwrap();
    assert_eq!(
        git.message(&dir, "HEAD").unwrap(),
        "New subject\n\nBody line"
    );
    assert_eq!(run(&["rev-list", "--count", "HEAD"]), "1");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn tracked_files_ignores_inherited_git_env() {
    use crate::gitcli::GitCli;
    use prw_core::git::{Files, Git};
    let dir = std::env::temp_dir().join(format!("prw-gitcli-{}-env", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let git = GitCli::find().unwrap();
    let run = |args: &[&str]| git.run(&dir, args).unwrap();
    run(&["init", "--quiet"]);
    run(&["config", "user.email", "a@b.c"]);
    run(&["config", "user.name", "a"]);
    std::fs::write(dir.join("f"), "x").unwrap();
    run(&["add", "f"]);
    run(&["commit", "--quiet", "-m", "Init"]);

    let bare = std::env::temp_dir().join(format!("prw-gitcli-{}-bare", std::process::id()));
    let _ = std::fs::remove_dir_all(&bare);
    std::fs::create_dir_all(&bare).unwrap();
    git.run(&bare, &["init", "--bare", "--quiet"]).unwrap();

    std::env::set_var("GIT_DIR", &bare);
    std::env::remove_var("GIT_WORK_TREE");
    let tracked = git.files(&dir, Files::Tracked);
    let head = git.head(&dir);
    std::env::remove_var("GIT_DIR");
    let _ = std::fs::remove_dir_all(&bare);
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(tracked.unwrap(), Vec::<String>::new());
    assert_eq!(head.unwrap().as_str().len(), 40);
}

#[test]
fn clone_https_clones_a_relative_and_an_absolute_target() {
    use crate::gitcli::GitCli;
    use std::time::Duration;

    let root = std::env::temp_dir().join(format!("prw-gitcli-{}-clone", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let origin = root.join("origin");
    std::fs::create_dir_all(&origin).unwrap();
    let git = GitCli::find().unwrap();
    git.run(&origin, &["init", "--quiet"]).unwrap();
    git.run(&origin, &["config", "user.email", "a@b.c"])
        .unwrap();
    git.run(&origin, &["config", "user.name", "a"]).unwrap();
    std::fs::write(origin.join("f"), "x").unwrap();
    git.run(&origin, &["add", "f"]).unwrap();
    git.run(&origin, &["commit", "--quiet", "-m", "Init"])
        .unwrap();

    std::fs::create_dir_all(root.join("rel/sub")).unwrap();
    std::fs::create_dir_all(root.join("abs")).unwrap();

    let before = std::env::current_dir().unwrap();
    std::env::set_current_dir(&root).unwrap();
    let rel = GitCli::clone_https(
        &origin.to_string_lossy(),
        "rel/sub/orders",
        Duration::from_secs(30),
    );
    let _ = std::env::set_current_dir(&before);
    assert!(rel.is_ok(), "{rel:?}");
    assert!(root.join("rel/sub/orders/.git").is_dir());
    assert!(!root.join("rel/sub/rel").exists());

    GitCli::clone_https(
        &origin.to_string_lossy(),
        &root.join("abs/orders").to_string_lossy(),
        Duration::from_secs(30),
    )
    .unwrap();
    assert!(root.join("abs/orders/.git").is_dir());
    let _ = std::fs::remove_dir_all(&root);
}
