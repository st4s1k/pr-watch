//! "Update from branch" (`update_branch`): a git checkout installs the releases in the history of that branch, fetched
//! from its remote; empty, the branch it tracks.
use crate::common;

use common::PRW;
use serde_json::json;
use testkit::Sandbox;

use super::parity_loop_c::git_in;

const LOG: &str =
    "# Changelog\n\n## v1.0.0 · 2026-10-20\n\n### The first\n\n- **Added** It starts.\n";

#[test]
fn a_checkout_updates_from_the_branch_the_setting_names() {
    let s = Sandbox::new(PRW);
    let remote = testkit::git_remote(s.root());
    let seed = s.root().join("seed");
    std::fs::create_dir_all(&seed).unwrap();
    git_in(&seed, &["init", "--quiet", "-b", "main"]);
    git_in(
        &seed,
        &["remote", "add", "origin", remote.to_str().unwrap()],
    );
    std::fs::write(seed.join("CHANGELOG.md"), LOG).unwrap();
    git_in(&seed, &["add", "."]);
    git_in(&seed, &["commit", "--quiet", "-m", "first"]);
    git_in(&seed, &["tag", "v1.0.0"]);
    // v1.1.0 is on the branch `next` only
    git_in(&seed, &["checkout", "--quiet", "-b", "next"]);
    std::fs::write(
        seed.join("CHANGELOG.md"),
        format!(
            "# Changelog\n\n## v1.1.0 · 2026-10-30\n\n### More\n\n- **Added** More.\n\n{}",
            &LOG[13..]
        ),
    )
    .unwrap();
    git_in(&seed, &["commit", "--quiet", "-am", "second"]);
    git_in(&seed, &["tag", "v1.1.0"]);
    git_in(
        &seed,
        &["push", "--quiet", "origin", "main", "next", "--tags"],
    );
    let copy = s.root().join("copy");
    git_in(
        s.root(),
        &[
            "clone",
            "--quiet",
            remote.to_str().unwrap(),
            copy.to_str().unwrap(),
        ],
    );
    let place = copy.to_string_lossy().into_owned();
    let newest = |branch: &str| {
        s.config(&json!({"me": "me", "repos": [], "update_branch": branch}).to_string());
        let looked = s.prw_with(
            &[("PRW_RELEASE_DIR", place.as_str())],
            "",
            &["update", "check", "--json"],
        );
        let said = looked.json();
        assert_eq!(said["ok"], true, "{said}");
        said["update"]["newVersion"].clone()
    };
    assert_eq!(
        newest(""),
        json!("v1.0.0"),
        "it tracks main: v1.1.0 is not in its history"
    );
    assert_eq!(newest("next"), json!("v1.1.0"));
    assert_eq!(
        newest("origin/next"),
        json!("v1.1.0"),
        "the remote may be named"
    );
}
