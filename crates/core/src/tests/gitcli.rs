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
    use crate::git::Git;
    use crate::gitcli::GitCli;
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
