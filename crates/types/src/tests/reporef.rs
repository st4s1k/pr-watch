use super::*;
use crate::failure::Failure;

#[test]
fn parses_names_and_slugs_into_distinct_variants() {
    let name: RepoRef = "orders".parse().unwrap();
    assert_eq!(name, RepoRef::Name("orders".parse().unwrap()));
    assert_eq!(name.as_str(), "orders");
    assert_eq!(name.short_name(), "orders".parse::<RepoName>().unwrap());
    assert_eq!(name.to_string(), "orders");

    let slug: RepoRef = "acme/orders".parse().unwrap();
    assert_eq!(slug, RepoRef::Slug("acme/orders".parse().unwrap()));
    assert_eq!(slug.as_str(), "acme/orders");
    assert_eq!(slug.short_name(), "orders".parse::<RepoName>().unwrap());
    assert_eq!(slug.to_string(), "acme/orders");

    let from_name = RepoRef::from("api".parse::<RepoName>().unwrap());
    assert_eq!(from_name.as_str(), "api");
    let from_slug = RepoRef::from("acme/api".parse::<RepoSlug>().unwrap());
    assert_eq!(from_slug.short_name().as_str(), "api");
}

#[test]
fn invalid_repo_refs_are_rejected() {
    for raw in [
        "", ".", "..", "a/b/c", "acme/", "/orders", "bad repo", "a#1",
    ] {
        let bad = raw.parse::<RepoRef>().unwrap_err();
        assert_eq!(bad.to_string(), format!("{raw} is not a repo"));
        assert_eq!(Failure::from(bad).code, 1);
    }
}
