use super::Repo;

#[test]
fn gh_takes_the_enterprise_host_before_the_name_but_not_github_com() {
    assert_eq!(
        Repo::at("ghe.acme.test", "acme/orders".parse().unwrap()).gh_arg(),
        "ghe.acme.test/acme/orders"
    );
    assert_eq!(
        Repo::at("github.com", "acme/orders".parse().unwrap()).gh_arg(),
        "acme/orders"
    );
}

#[test]
fn a_file_links_to_its_line_at_the_head_read_with_the_path_encoded() {
    let repo = Repo::at("ghe.acme.test", "acme/orders".parse().unwrap());
    assert_eq!(
        repo.blob_url("abc1234def", "src/a b/c#1.rs", Some(25)),
        "https://ghe.acme.test/acme/orders/blob/abc1234def/src/a%20b/c%231.rs#L25"
    );
    assert_eq!(
        repo.blob_url("abc1234def", "src/main.rs", None),
        "https://ghe.acme.test/acme/orders/blob/abc1234def/src/main.rs",
        "no line, no #L"
    );
    assert_eq!(
        Repo::at("", "acme/orders".parse().unwrap()).blob_url("h", "é.rs", Some(1)),
        "https://github.com/acme/orders/blob/h/%C3%A9.rs#L1"
    );
}
