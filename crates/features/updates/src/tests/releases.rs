use prw_core::branches::MockBranches;
use serde_json::json;

use super::Release;

#[test]
fn a_list_with_no_full_release_reads_the_latest_too() {
    let mut branches = MockBranches::new();
    branches
        .expect_release_list()
        .returning(|_, _| Ok(json!([{"tag_name": "v1.1.0", "prerelease": true}]).to_string()));
    branches
        .expect_latest_release()
        .returning(|_, _| Ok(json!({"tag_name": "v1.0.0"}).to_string()));

    let listed = Release::list(&branches, "github.com", "acme/pr-watch").expect("a list");

    let tags: Vec<_> = listed.iter().map(|one| &one["tag_name"]).collect();
    assert_eq!(tags, ["v1.1.0", "v1.0.0"]);
}
