//! The checks Health lists whatever their result: `config`, `login:<host>` per host, `repo:<name>` per repo, `state`,
//! `background` while background reviews are wanted, and `updates`. A rule that only speaks when it finds something
//! (sessions, errors, moves) has no line of its own until it is red.
use prw_core::claudenet::ClaudeNet;
use prw_core::config::Settings;
use prw_core::statedir::StateDir;

use crate::problem::Problem;

/// One listed check: its id, its name, what to do when it is red, and a warning if it has one (amber, no problem).
pub struct Line {
    pub id: String,
    pub name: String,
    pub fix: &'static str,
    pub warning: Option<String>,
}

impl Line {
    fn new(id: &str, name: &str, fix: &'static str) -> Line {
        Line {
            id: id.into(),
            name: name.into(),
            fix,
            warning: None,
        }
    }

    /// The lines for the state folder, given what the checks found. A login or repo line is left out when what it
    /// stands on failed (no gh, no login on its host): it would say "ok" for something nobody looked at.
    pub(crate) fn listed(
        state_dir: &StateDir,
        problems: &[Problem],
        update_warning: crate::health::UpdateWarning,
    ) -> Vec<Line> {
        let found = |id: &str| problems.iter().any(|p| p.id == id);
        let settings = Settings::of(state_dir);
        let mut lines = vec![Line::new(
            "config",
            "Config",
            crate::health::fix_of("config"),
        )];
        if !problems.iter().any(|p| p.rule() == "gh") {
            let repos = settings.watched();
            let mut hosts: Vec<&str> = repos.iter().map(|repo| repo.host_or_default()).collect();
            if hosts.is_empty() {
                hosts.push("github.com");
            }
            hosts.sort_unstable();
            hosts.dedup();
            for host in &hosts {
                lines.push(Line::new(
                    &format!("login:{host}"),
                    &format!("GitHub login on {host}"),
                    crate::health::fix_of("login"),
                ));
            }
            for repo in &repos {
                if !found(&format!("login:{}", repo.host_or_default())) {
                    lines.push(Line::new(
                        &format!("repo:{}", repo.name),
                        &format!("Repo {}", repo.name),
                        crate::health::fix_of("repo"),
                    ));
                }
            }
        }
        lines.push(Line::new(
            "state",
            "State folder",
            crate::health::fix_of("state"),
        ));
        if ClaudeNet::new(state_dir).wanted()
            && settings.setting("auto_review")["background"] != false
        {
            lines.push(Line::new(
                "background",
                "Background reviews",
                crate::health::fix_of("background"),
            ));
        }
        let mut updates = Line::new("updates", "Updates", "Check for updates looks now.");
        updates.warning = update_warning(state_dir);
        lines.push(updates);
        lines
    }
}
