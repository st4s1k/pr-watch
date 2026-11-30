use prw_core::branches::MockBranches;
use prw_core::GithubError;

use super::Asked;

fn asked(answer: Result<(Option<String>, String), GithubError>) -> Asked {
    let mut branches = MockBranches::new();
    let mut answer = Some(answer);
    branches
        .expect_release_list_since()
        .withf(|_, _, etag| etag.as_deref() == Some("v1"))
        .returning(move |_, _, _| answer.take().expect("asked once"));
    Asked::of(Some(&branches), "github.com", "acme/pr-watch", Some("v1"))
}

#[test]
fn an_unchanged_or_not_modified_etag_is_unchanged_a_new_one_changed_and_no_gh_unknown() {
    let listed = |etag: &str| Ok((Some(etag.to_string()), "[]".to_string()));
    assert!(matches!(asked(listed("v1")), Asked::Unchanged));
    assert!(matches!(
        asked(Err(GithubError::NotModified("304".into()))),
        Asked::Unchanged
    ));
    assert!(matches!(asked(listed("v2")), Asked::Changed(etag) if etag == "v2"));
    assert!(matches!(
        Asked::of(None, "github.com", "acme/pr-watch", Some("v1")),
        Asked::Unknown
    ));
}
