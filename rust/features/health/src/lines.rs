//! The checks Health lists whatever their result: `config`, `login:<host>` per host, `repo:<name>` per repo, `state`,
//! `background` while background reviews are wanted, and `updates`. A rule that only speaks when it finds something
//! (sessions, errors, moves) has no line of its own until it is red.
use std::path::Path;

use prw_core::{claudenet, settings};

use crate::Problem;

/// One listed check: its id, its name, what to do when it is red, and a warning if it has one (amber, no problem).
pub struct Line {
    pub id: String,
    pub name: String,
    pub fix: &'static str,
    pub warning: Option<String>,
}

fn line(id: &str, name: &str, fix: &'static str) -> Line {
    Line {
        id: id.into(),
        name: name.into(),
        fix,
        warning: None,
    }
}

/// The lines for the state folder, given what the checks found. A login or repo line is left out when what it
/// stands on failed (no gh, no login on its host): it would say "ok" for something nobody looked at.
pub fn listed(state_dir: &Path, problems: &[Problem]) -> Vec<Line> {
    let found = |id: &str| problems.iter().any(|p| p.id == id);
    let mut lines = vec![line("config", "Config", crate::fix_of("config"))];
    if !problems.iter().any(|p| p.rule() == "gh") {
        let repos = settings::watched(state_dir);
        let mut hosts: Vec<&str> = repos.iter().map(|repo| repo.host_or_default()).collect();
        if hosts.is_empty() {
            hosts.push("github.com");
        }
        hosts.sort_unstable();
        hosts.dedup();
        for host in &hosts {
            lines.push(line(
                &format!("login:{host}"),
                &format!("GitHub login on {host}"),
                crate::fix_of("login"),
            ));
        }
        for repo in &repos {
            if !found(&format!("login:{}", repo.host_or_default())) {
                lines.push(line(
                    &format!("repo:{}", repo.name),
                    &format!("Repo {}", repo.name),
                    crate::fix_of("repo"),
                ));
            }
        }
    }
    lines.push(line("state", "State folder", crate::fix_of("state")));
    if claudenet::wanted(state_dir)
        && settings::setting(state_dir, "auto_review")["background"] != false
    {
        lines.push(line(
            "background",
            "Background reviews",
            crate::fix_of("background"),
        ));
    }
    let mut updates = line("updates", "Updates", "Check for updates looks now.");
    // Only a look that was made and failed is a warning; a copy that is neither the app nor a checkout made none.
    let status = prw_updates::status(state_dir);
    updates.warning = status["error"]
        .as_str()
        .filter(|_| status["checkedAt"].is_string())
        .map(|why| format!("the last look failed: {why}"));
    lines.push(updates);
    lines
}
