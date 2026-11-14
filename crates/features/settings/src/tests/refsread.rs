use super::RefRead;

#[test]
fn a_github_remote_becomes_its_web_address() {
    for remote in [
        "git@github.com:o/r.git",
        "https://github.com/o/r.git",
        "https://github.com/o/r",
        "https://user@github.com/o/r/\n",
    ] {
        assert_eq!(
            RefRead::github_web_url(remote).as_deref(),
            Some("https://github.com/o/r"),
            "{remote}"
        );
    }
}

#[test]
fn another_host_or_no_remote_has_no_address() {
    for remote in [
        "git@gitlab.com:o/r.git",
        "https://git.example.com/o/r",
        "",
        "/tmp/o/r",
    ] {
        assert_eq!(RefRead::github_web_url(remote), None, "{remote}");
    }
}
