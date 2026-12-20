use serde_json::json;

use crate::repos::{find, matches, RepoKey};

#[test]
fn lookup_matches_repo_without_case() {
    let config = json!({"repos": [{"repo": "acme/orders"}]});
    assert!(find(&config, "Acme/Orders").is_some());
    assert_eq!(
        RepoKey::of_entry(&config["repos"][0], &config),
        Some(RepoKey::of("GitHub.com", "Acme/Orders"))
    );
}

#[test]
fn same_repo_on_another_host_stays_apart() {
    let config = json!({"repos": [{"repo": "acme/orders", "host": "git.acme.example"}]});
    let entry = &config["repos"][0];
    assert!(matches(entry, &config, "git.acme.example/acme/orders"));
    assert!(!matches(entry, &config, "github.com/acme/orders"));
    assert_ne!(
        RepoKey::of_entry(entry, &config),
        Some(RepoKey::of("github.com", "acme/orders"))
    );
}
