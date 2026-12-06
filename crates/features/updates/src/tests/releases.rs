use prw_core::branches::MockBranches;
use serde_json::json;

use super::{Edition, Release};

fn release_entry(tag: &str, assets: &[&str]) -> serde_json::Value {
    let assets: Vec<_> = assets.iter().map(|name| json!({"name": name})).collect();
    json!({
        "tag_name": tag,
        "draft": false,
        "prerelease": false,
        "published_at": "2026-12-06T00:00:00Z",
        "body": "Notes",
        "html_url": format!("https://github.com/acme/pr-watch/releases/tag/{tag}"),
        "assets": assets,
    })
}

#[test]
fn app_edition_picks_app_zip_when_dev_zip_is_present() {
    let entries = [release_entry(
        "v1.0.0",
        &[
            "PR-Watch-v1.0.0.zip",
            "PR-Watch-v1.0.0.zip.sha256",
            "PR-Watch-Dev-v1.0.0.zip",
            "PR-Watch-Dev-v1.0.0.zip.sha256",
        ],
    )];

    let found = Release::updates(&entries, Edition::App);

    assert_eq!(found.len(), 1);
    assert_eq!(found[0].archive, "PR-Watch-v1.0.0.zip");
    assert_eq!(found[0].sha, "PR-Watch-v1.0.0.zip.sha256");
}

#[test]
fn dev_edition_picks_dev_zip_when_both_are_present() {
    let entries = [release_entry(
        "v1.0.0",
        &[
            "PR-Watch-v1.0.0.zip",
            "PR-Watch-v1.0.0.zip.sha256",
            "PR-Watch-Dev-v1.0.0.zip",
            "PR-Watch-Dev-v1.0.0.zip.sha256",
        ],
    )];

    let found = Release::updates(&entries, Edition::Dev);

    assert_eq!(found.len(), 1);
    assert_eq!(found[0].archive, "PR-Watch-Dev-v1.0.0.zip");
    assert_eq!(found[0].sha, "PR-Watch-Dev-v1.0.0.zip.sha256");
}

#[test]
fn each_edition_skips_releases_without_its_own_zip() {
    let app_only = [release_entry(
        "v1.0.0",
        &["PR-Watch-v1.0.0.zip", "PR-Watch-v1.0.0.zip.sha256"],
    )];
    let dev_only = [release_entry(
        "v1.0.0",
        &["PR-Watch-Dev-v1.0.0.zip", "PR-Watch-Dev-v1.0.0.zip.sha256"],
    )];

    assert!(Release::updates(&app_only, Edition::Dev).is_empty());
    assert!(Release::updates(&dev_only, Edition::App).is_empty());
}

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
