//! The branches on origin that name a ticket's key: someone is on the ticket (a teammate, or you before your PR). Start
//! asks for the one key it starts (`naming`, one call per watched repo); the check lists every branch of every watched
//! repo (`look`, paged) and keeps the ones that name a ticket not done, so a row can say who is on it without a press.
//! A branch names a key when the key stands in it on its own, in any case: "API-12-void" and "feature/api-12" do;
//! "API-120" and "XSBK-12" do not.
use std::path::Path;
use std::time::Duration;

use prw_core::gh::{Failed, Gh};
use prw_core::keep;
use prw_core::settings::{self, Repo};
use prw_core::store::Connection;
use prw_errors::Report;
use serde_json::{json, Value};

use crate::read;

const QUERY: &str = "query($owner: String!, $name: String!, $key: String!) { repository(owner: $owner, name: $name) \
    { refs(refPrefix: \"refs/heads/\", query: $key, first: 100) { nodes { name } } } }";
const LIST: &str = "query($owner: String!, $name: String!, $after: String) { repository(owner: $owner, name: $name) \
    { refs(refPrefix: \"refs/heads/\", first: 100, after: $after) { pageInfo { hasNextPage endCursor } nodes { name } } } }";
const LIMIT: Duration = Duration::from_secs(30);
/// Calls per repo at most: 2000 branches.
const PAGES: usize = 20;
const NOTE: &str = "ticket-branches";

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
#[allow(clippy::disallowed_methods)] // stray until github-owner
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

fn failed(repo: &Repo, failed: Failed) -> String {
    match failed {
        Failed::TimedOut => format!("GitHub did not answer for {}", repo.name),
        Failed::Said(why) => why,
    }
}

/// Every branch name of `repo`, `PAGES` pages at most.
fn all_of(gh: &Gh, repo: &Repo) -> Result<Vec<String>, String> {
    let (owner, name) = repo.repo.split_once('/').unwrap_or(("", &repo.repo));
    let mut found = Vec::new();
    let mut after = String::new();
    for _ in 0..PAGES {
        let mut args = vec![
            "api".to_string(),
            "graphql".into(),
            "-f".into(),
            format!("query={LIST}"),
            "-f".into(),
            format!("owner={owner}"),
            "-f".into(),
            format!("name={name}"),
        ];
        if !after.is_empty() {
            args.extend(["-f".into(), format!("after={after}")]);
        }
        let reply = gh
            .call(&repo.host, &args, LIMIT)
            .map_err(|why| failed(repo, why))?;
        let page: Value = serde_json::from_str(&reply.out)
            .map_err(|why| format!("GitHub's answer for {} is no JSON: {why}", repo.name))?;
        let refs = &page["data"]["repository"]["refs"];
        found.extend(
            refs["nodes"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|node| node["name"].as_str().map(String::from)),
        );
        match refs["pageInfo"]["endCursor"].as_str() {
            Some(cursor) if refs["pageInfo"]["hasNextPage"] == true => after = cursor.into(),
            _ => break,
        }
    }
    Ok(found)
}

/// {key: ["<repo>: <branch>"]} as the last look kept it, none before the first.
pub fn kept(conn: &Connection) -> Value {
    keep::note_get(conn, NOTE, "all")
        .ok()
        .flatten()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_else(|| json!({}))
}

/// The branches kept for `key`, `<repo>: <branch>` each.
pub fn kept_for(conn: &Connection, key: &str) -> Vec<String> {
    kept(conn)[key]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|one| one.as_str().map(String::from))
        .collect()
}

/// `(key, "<repo>: <branch>")` of the branches in `listed` that name one of `keys`.
fn naming_any(repo: &str, listed: &[String], keys: &[&str]) -> Vec<(String, String)> {
    keys.iter()
        .flat_map(|key| {
            listed
                .iter()
                .filter(|branch| names(branch, key))
                .map(|branch| ((*key).to_string(), format!("{repo}: {branch}")))
        })
        .collect()
}

/// `(key, line)` of the branches `before` kept for `repo` under these `keys`: a repo that cannot be read keeps them.
fn had(before: &Value, repo: &str, keys: &[&str]) -> Vec<(String, String)> {
    let prefix = format!("{repo}: ");
    let mut had = Vec::new();
    for (key, list) in before.as_object().into_iter().flatten() {
        let lines = list
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str);
        if keys.contains(&key.as_str()) {
            had.extend(
                lines
                    .filter(|line| line.starts_with(&prefix))
                    .map(|line| (key.clone(), line.to_string())),
            );
        }
    }
    had
}

/// The check's look: every branch of every watched repo that names a ticket of the read that is not done, kept. A repo
/// that cannot be read keeps the branches it had; the line says which.
#[allow(clippy::disallowed_methods)] // stray until github-owner
pub fn look(state_dir: &Path, conn: &mut Connection, data: &Value) -> Vec<String> {
    let keys: Vec<&str> = read::all(data)
        .into_iter()
        .filter(|row| !read::done(row))
        .filter_map(|row| row["key"].as_str())
        .collect();
    let before = kept(conn);
    let mut lines = Vec::new();
    let mut found: serde_json::Map<String, Value> = serde_json::Map::new();
    for repo in settings::watched(state_dir) {
        let listed = Gh::find().and_then(|gh| all_of(&gh, &repo));
        let source = format!("tickets:branches:{}", repo.name);
        let named = match listed {
            Ok(listed) => {
                prw_errors::recovered(state_dir, &source);
                naming_any(&repo.name, &listed, &keys)
            }
            Err(why) => {
                let what = format!("{}: its branches on origin cannot be read", repo.name);
                let mut error = Report::new(&source, "warning", &what);
                error.detail = Some(why.clone());
                error.fix_hint = Some(
                    "The last branches it read are kept; it is tried again at the next check."
                        .into(),
                );
                prw_errors::report(state_dir, &error);
                lines.push(format!("{what}: {why}"));
                had(&before, &repo.name, &keys)
            }
        };
        for (key, line) in named {
            if let Some(list) = found.entry(key).or_insert_with(|| json!([])).as_array_mut() {
                list.push(json!(line));
            }
        }
    }
    if let Err(failure) = keep::note_put(conn, NOTE, "all", &Value::Object(found).to_string()) {
        lines.push(format!(
            "the branches on origin are not kept: {}",
            failure.line
        ));
    }
    lines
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
