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
