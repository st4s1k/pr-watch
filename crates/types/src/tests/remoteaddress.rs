use crate::remoteaddress::RemoteAddress;

#[test]
fn place_reads_host_and_repo_and_rejects_other_addresses() {
    let cases = [
        (
            "git@github.com:owner/repo.git",
            Some(("github.com", "owner/repo")),
        ),
        (
            "https://ghe.example/owner/repo",
            Some(("ghe.example", "owner/repo")),
        ),
        (
            "ssh://git@ghe.example:2222/owner/repo.git",
            Some(("ghe.example", "owner/repo")),
        ),
        (
            "https://ghe.example/owner/repo.git/",
            Some(("ghe.example", "owner/repo")),
        ),
        ("/some/folder/repo.git", None),
        ("file:///some/folder/repo.git", None),
        ("https://ghe.example/repo", None),
        ("https://ghe.example/a/b/c", None),
    ];
    for (url, expected) in cases {
        let expected = expected.map(|(h, r)| (h.to_string(), r.to_string()));
        assert_eq!(RemoteAddress::place(url), expected, "{url}");
    }
}
