//! The branches of a repo on origin, as GitHub's GraphQL lists them.
use serde_json::Value;

use super::{Github, Wrote};
use crate::settings::Repo;

const NAMED: &str = "query($owner: String!, $name: String!, $key: String!) { repository(owner: $owner, name: $name) \
    { refs(refPrefix: \"refs/heads/\", query: $key, first: 100) { nodes { name } } } }";
const ALL: &str = "query($owner: String!, $name: String!, $after: String) { repository(owner: $owner, name: $name) \
    { refs(refPrefix: \"refs/heads/\", first: 100, after: $after) { pageInfo { hasNextPage endCursor } nodes { name } } } }";
/// Pages per repo at most: 2000 branches.
const PAGES: usize = 20;

impl Github {
    /// One page of branches: GraphQL's answer for `query` with its `extra` variables after the owner and the name.
    fn refs(&self, repo: &Repo, query: &str, extra: &[(&str, &str)]) -> Result<Value, String> {
        let (owner, name) = repo.repo.split_once('/').unwrap_or(("", &repo.repo));
        let mut fields = vec![
            format!("query={query}"),
            format!("owner={owner}"),
            format!("name={name}"),
        ];
        fields.extend(extra.iter().map(|(name, value)| format!("{name}={value}")));
        let mut args = vec!["api", "graphql"];
        for field in &fields {
            args.extend(["-f", field]);
        }
        let out = self.read(repo, &args)?;
        let page: Value = serde_json::from_str(&out)
            .map_err(|why| format!("GitHub's answer for {} is no JSON: {why}", repo.name))?;
        Ok(page["data"]["repository"]["refs"].clone())
    }

    /// The names of the branches that GitHub's search finds for `key` (the first 100).
    pub fn branches_named(&self, repo: &Repo, key: &str) -> Result<Vec<String>, String> {
        Ok(names(&self.refs(repo, NAMED, &[("key", key)])?))
    }

    /// Every branch name of the repo, `PAGES` pages at most.
    pub fn branches(&self, repo: &Repo) -> Result<Vec<String>, String> {
        let mut found = Vec::new();
        let mut after = String::new();
        for _ in 0..PAGES {
            let extra: Vec<(&str, &str)> = if after.is_empty() {
                vec![]
            } else {
                vec![("after", &after)]
            };
            let refs = self.refs(repo, ALL, &extra)?;
            found.extend(names(&refs));
            let cursor = &refs["pageInfo"]["endCursor"];
            if refs["pageInfo"]["hasNextPage"] != true || !cursor.is_string() {
                break;
            }
            after = cursor.as_str().unwrap_or_default().into();
        }
        Ok(found)
    }

    /// The open PRs on `branch`: based on it or opened from it, by number.
    pub fn open_prs_on(&self, repo: &Repo, branch: &str) -> Result<Vec<String>, String> {
        let owner = repo.repo.split('/').next().unwrap_or_default();
        let quoted = encode(branch, false);
        let mut found = Vec::new();
        for side in [format!("base={quoted}"), format!("head={owner}:{quoted}")] {
            let path = format!("repos/{}/pulls?state=open&{side}&per_page=10", repo.repo);
            let out = self.read(repo, &["api", &path, "--jq", ".[].number"])?;
            found.extend(out.split_whitespace().map(String::from));
        }
        found.sort();
        found.dedup();
        Ok(found)
    }

    /// The branch deleted on GitHub; one gone already is `Already`.
    pub fn delete_branch(&self, repo: &Repo, branch: &str) -> Wrote {
        let path = format!(
            "repos/{}/git/refs/heads/{}",
            repo.repo,
            encode(branch, true)
        );
        match self.write(repo, &["api", "-X", "DELETE", &path]) {
            Wrote::Refused(why) if why.0.to_lowercase().contains(MISSING) => Wrote::Already,
            other => other,
        }
    }
}

/// What GitHub answers when the branch to delete is not there.
const MISSING: &str = "reference does not exist";

/// Percent-encoded for a URL's query (or, with `slashes`, a path that keeps its `/`).
fn encode(text: &str, slashes: bool) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                char::from(byte).to_string()
            }
            b'/' if slashes => "/".into(),
            other => format!("%{other:02X}"),
        })
        .collect()
}

fn names(refs: &Value) -> Vec<String> {
    refs["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|node| node["name"].as_str().map(String::from))
        .collect()
}
