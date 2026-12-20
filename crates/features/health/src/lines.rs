use std::collections::HashSet;

use prw_core::cli::loginends::LoginEnds;
use prw_core::cli::providers::Providers;
use prw_core::config::Settings;
use prw_types::clock;
use prw_types::statedir::StateDir;

use crate::local::Local;
use crate::problem::Problem;

const NO_ANSWER_FIX: &str = "PR Watch looks again at its next check. Check again looks now.";
const NOT_REACHED_FIX: &str = "Check your network or VPN, then press Check again.";

pub struct Line {
    pub id: String,
    pub name: String,
    pub fix: String,
    pub warning: Option<String>,
    pub sign_in: Option<String>,
    pub command: Option<String>,
}

impl Line {
    fn new(id: &str, name: &str, fix: impl Into<String>) -> Line {
        Line {
            id: id.into(),
            name: name.into(),
            fix: fix.into(),
            warning: None,
            sign_in: None,
            command: None,
        }
    }

    fn with_unreached(mut self, unreached: &HashSet<String>) -> Line {
        if unreached.contains(&self.id) {
            self.warning = Some("not reached".into());
            self.fix = NOT_REACHED_FIX.into();
        }
        self
    }

    pub(crate) fn listed(
        state_dir: &StateDir,
        problems: &[Problem],
        unreached: &HashSet<String>,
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
                lines.push(
                    Line::new(
                        &format!("login:{host}"),
                        &format!("GitHub login on {host}"),
                        crate::health::fix_of("login"),
                    )
                    .with_unreached(unreached),
                );
            }
            for repo in &repos {
                if !found(&format!("login:{}", repo.host_or_default())) {
                    lines.push(
                        Line::new(
                            &format!("repo:{}", repo.name),
                            &format!("Repo {}", repo.name),
                            crate::health::fix_of("repo"),
                        )
                        .with_unreached(unreached),
                    );
                }
            }
        }
        lines.push(Line::new(
            "state",
            "State folder",
            crate::health::fix_of("state"),
        ));
        let net = Providers::new(state_dir);
        let now = clock::now();
        if net.background_wanted() {
            for cli in net.used_clis() {
                let sign_in_fix = format!("Run {} in a terminal.", cli.sign_in_command_text());
                let mut line = Line::new(
                    Local::background_id(cli),
                    &format!("Background reviews ({})", cli.name()),
                    sign_in_fix.clone(),
                );
                let login = net.login_for(cli);
                if let Some(miss) = &login.no_answer {
                    line.warning = Some(miss.words_with_why());
                    line.fix = NO_ANSWER_FIX.into();
                }
                if let Some(words) = login.end().and_then(|end| LoginEnds::words(end, now)) {
                    line.warning = Some(words);
                    line.fix = sign_in_fix;
                    line.sign_in = Some(cli.word().to_string());
                    line.command = Some(cli.sign_in_command_text());
                }
                lines.push(line);
            }
        }
        let mut updates = Line::new("updates", "Updates", "Check for updates looks now.");
        updates.warning = update_warning(state_dir);
        lines.push(updates);
        lines
    }
}
