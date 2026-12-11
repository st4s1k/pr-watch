use prw_core::cli::providers::Providers;
use prw_core::config::Settings;
use prw_types::statedir::StateDir;

use crate::problem::Problem;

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

    pub(crate) fn listed(
        state_dir: &StateDir,
        problems: &[Problem],
        update_warning: impl FnOnce(&StateDir) -> Option<String>,
    ) -> Vec<Line> {
        let found = |id: &str| problems.iter().any(|p| p.id == id);
        let settings = Settings::of(state_dir);
        let mut lines = vec![Line::new(
            "config",
            "Config",
            crate::health::fix_of("config"),
        )];
        if !problems.iter().any(|p| p.rule() == "github") {
            let repos = settings.watched();
            let mut hosts: Vec<&str> = repos
                .iter()
                .map(prw_types::settings::Repo::host_or_default)
                .collect();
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
        if Providers::new(state_dir).wanted()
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
