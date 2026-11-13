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
