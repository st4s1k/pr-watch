use super::with_gh_helper;

#[test]
fn the_https_retry_asks_gh_for_the_login() {
    assert_eq!(
        with_gh_helper(&["fetch", "--quiet", "origin"]),
        [
            "-c",
            "credential.helper=",
            "-c",
            "credential.helper=!gh auth git-credential",
            "fetch",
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
