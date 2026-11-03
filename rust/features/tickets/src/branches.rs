//! The branches on origin that name a ticket's key: someone is on the ticket (a teammate, or you before your PR). One
//! call to GitHub per watched repo, for the one key asked about. A branch names a key when the key stands in it on its
//! own, in any case: "API-12-void" and "feature/api-12" do; "API-120" and "XSBK-12" do not.
use std::path::Path;
use std::time::Duration;

use prw_core::gh::{Failed, Gh};
use prw_core::settings;
use serde_json::Value;

const QUERY: &str = "query($owner: String!, $name: String!, $key: String!) { repository(owner: $owner, name: $name) \
    { refs(refPrefix: \"refs/heads/\", query: $key, first: 100) { nodes { name } } } }";
const LIMIT: Duration = Duration::from_secs(30);

/// True when `key` stands on its own in `branch`: not inside a longer word or number, in any case.
pub fn names(branch: &str, key: &str) -> bool {
    let (branch, key) = (branch.to_lowercase(), key.to_lowercase());
    let alone = |at: usize| {
        let before = branch[..at].chars().next_back();
        let after = branch[at + key.len()..].chars().next();
        !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
    };
    branch.match_indices(&key).any(|(at, _)| alone(at))
}

/// `<repo>: <branch>` for each branch of the watched repos that names `key`; an error when a repo cannot be asked (the
/// answer is then unknown, not none).
pub fn naming(state_dir: &Path, key: &str) -> Result<Vec<String>, String> {
    let gh = Gh::find()?;
    let mut found = Vec::new();
    for repo in settings::watched(state_dir) {
        let (owner, name) = repo.repo.split_once('/').unwrap_or(("", &repo.repo));
        let args = [
            "api".to_string(),
            "graphql".into(),
            "-f".into(),
            format!("query={QUERY}"),
            "-f".into(),
            format!("owner={owner}"),
            "-f".into(),
            format!("name={name}"),
            "-f".into(),
            format!("key={key}"),
        ];
        let reply = gh
            .call(&repo.host, &args, LIMIT)
            .map_err(|failed| match failed {
                Failed::TimedOut => format!("GitHub did not answer for {}", repo.name),
                Failed::Said(why) => why,
            })?;
        let page: Value = serde_json::from_str(&reply.out)
            .map_err(|why| format!("GitHub's answer for {} is no JSON: {why}", repo.name))?;
        let nodes = page["data"]["repository"]["refs"]["nodes"].as_array();
        found.extend(
            nodes
                .into_iter()
                .flatten()
                .filter_map(|node| node["name"].as_str())
                .filter(|branch| names(branch, key))
                .map(|branch| format!("{}: {branch}", repo.name)),
        );
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::names;

    #[test]
    fn a_key_stands_alone_in_any_case() {
        assert!(names("API-12-void", "API-12"));
        assert!(names("feature/api-12", "API-12"));
        assert!(!names("API-120-void", "API-12"));
        assert!(!names("XSBK-12", "API-12"));
        assert!(names("a-API-120-API-12", "API-12"));
    }
}
