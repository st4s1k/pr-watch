//! The branches on origin that name a ticket's key: someone is on the ticket (a teammate, or you before your PR). Start
//! asks for the one key it starts (`naming`, one call per watched repo); the check lists every branch of every watched
//! repo (`look`, paged) and keeps the ones that name a ticket not done, so a row can say who is on it without a press.
//! A branch names a key when the key stands in it on its own, in any case: "API-12-void" and "feature/api-12" do;
//! "API-120" and "XSBK-12" do not.

use crate::Error;
use prw_core::config::Settings;
use prw_core::github::Github;
use prw_core::keep;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_errors::Report;
use serde_json::{json, Value};

use crate::read;

const NOTE: &str = "ticket-branches";

/// The branches on origin of the repos watched in `state_dir`.
pub struct Branches<'a> {
    pub state_dir: &'a StateDir,
}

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

impl Branches<'_> {
    /// `<repo>: <branch>` for each branch of the watched repos that names `key`; an error when a repo cannot be asked (the
    /// answer is then unknown, not none).
    pub fn naming(&self, key: &str) -> Result<Vec<String>, Error> {
        let github = Github::find()?;
        let mut found = Vec::new();
        for repo in Settings::of(self.state_dir).watched() {
            found.extend(
                github
                    .branches_named(&repo, key)
                    .map_err(|why| Error::Refused(format!("{}: {why}", repo.name)))?
                    .iter()
                    .filter(|branch| names(branch, key))
                    .map(|branch| format!("{}: {branch}", repo.name)),
            );
        }
        Ok(found)
    }

    /// {key: ["<repo>: <branch>"]} as the last look kept it, none before the first.
    pub fn kept(conn: &Connection) -> Value {
        keep::Keep::on(conn)
            .note_get(NOTE, "all")
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_else(|| json!({}))
    }

    /// The branches kept for `key`, `<repo>: <branch>` each.
    pub fn kept_for(conn: &Connection, key: &str) -> Vec<String> {
        Self::kept(conn)[key]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|one| one.as_str().map(String::from))
            .collect()
    }

    /// The check's look: every branch of every watched repo that names a ticket of the read that is not done, kept. A repo
    /// that cannot be read keeps the branches it had; the line says which.
    pub fn look(&self, conn: &mut Connection, data: &Value) -> Vec<String> {
        let state_dir = self.state_dir;
        let keys: Vec<&str> = read::all(data)
            .into_iter()
            .filter(|row| !read::done(row))
            .filter_map(|row| row["key"].as_str())
            .collect();
        let before = Self::kept(conn);
        let mut lines = Vec::new();
        let mut found: serde_json::Map<String, Value> = serde_json::Map::new();
        for repo in Settings::of(state_dir).watched() {
            let listed = Github::find().and_then(|github| github.branches(&repo));
            let source = format!("tickets:branches:{}", repo.name);
            let named = match listed {
                Ok(listed) => {
                    prw_errors::Record::recovered(state_dir, &source);
                    naming_any(&repo.name, &listed, &keys)
                }
                Err(why) => {
                    let what = format!("{}: its branches on origin cannot be read", repo.name);
                    let mut error = Report::new(&source, "warning", &what);
                    error.detail = Some(why.to_string());
                    error.fix_hint = Some(
                        "The last branches it read are kept; it is tried again at the next check."
                            .into(),
                    );
                    error.send(state_dir);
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
        if let Err(failure) =
            keep::Keep::on(conn).note_put(NOTE, "all", &Value::Object(found).to_string())
        {
            lines.push(format!(
                "the branches on origin are not kept: {}",
                failure.line
            ));
        }
        lines
    }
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

#[cfg(test)]
#[path = "tests/branches.rs"]
mod tests;
