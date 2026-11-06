//! The first config.json: what `prw install` writes when there is none, through Settings' own checks: your GitHub
//! host and login (gh's), the repos you name, every other key at its default.
use std::path::Path;

use prw_core::paths;
use prw_settings::{github, save, validate};
use serde_json::json;

/// Write config.json for `host` and `repos`, as gh's login there; Err says what to fix.
pub fn first(state_dir: &Path, host: &str, repos: &[&str]) -> Result<String, String> {
    let me = github::login_of(host).map_err(|why| {
        format!("gh is not signed in to {host} ({why}): run gh auth login --hostname {host}")
    })?;
    let raw = json!({
        "github_host": host,
        "me": me,
        "repos": repos.iter().map(|repo| json!({"repo": repo})).collect::<Vec<_>>(),
    });
    let (errors, clean) = validate(&raw, true);
    if let Some((field, why)) = errors.iter().next() {
        return Err(format!(
            "config.json is not written: {field}: {}",
            why.as_str().unwrap_or("not valid")
        ));
    }
    save::save(state_dir, &clean, true, "prw install")?;
    Ok(format!(
        "config: {} (signed in as {me} on {host}, {} repos)",
        paths::config(state_dir).display(),
        repos.len()
    ))
}
