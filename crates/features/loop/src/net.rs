use prw_core::config::Settings;
use prw_core::githost::GitHost;
use prw_types::statedir::StateDir;

use crate::probes::Probes;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    GitHub,
    Claude,
}

impl Place {
    pub fn name(self) -> &'static str {
        match self {
            Place::GitHub => "GitHub",
            Place::Claude => "Claude",
        }
    }

    pub fn text(self) -> String {
        format!("paused: can't reach {}", self.name())
    }

    pub fn cant_reach(self) -> String {
        format!("Can't reach {} · VPN?", self.name())
    }

    pub fn waiting_for(state_dir: &StateDir, probes: &Probes<'_>) -> Option<Self> {
        if probes.probe_github && Self::github_gone(state_dir, probes.account) {
            Some(Self::GitHub)
        } else if probes.logins.claude_gone(state_dir) {
            Some(Self::Claude)
        } else {
            None
        }
    }

    pub(crate) fn watched_hosts(state_dir: &StateDir) -> Vec<String> {
        let repos = Settings::of(state_dir).watched();
        let mut hosts: Vec<String> = repos
            .iter()
            .map(|repo| repo.host_or_default().to_string())
            .collect();
        hosts.sort_unstable();
        hosts.dedup();
        hosts
    }

    pub(crate) fn github_gone(state_dir: &StateDir, account: Option<&dyn GitHost>) -> bool {
        let Some(account) = account else {
            return false;
        };
        let hosts = Self::watched_hosts(state_dir);
        !hosts.is_empty() && hosts.iter().all(|host| account.unreachable(host))
    }

    pub(crate) fn all_servers_gone(state_dir: &StateDir, gone: &[String]) -> bool {
        if gone.is_empty() {
            return false;
        }
        let hosts = Self::watched_hosts(state_dir);
        !hosts.is_empty() && hosts.iter().all(|host| gone.iter().any(|one| one == host))
    }
}

#[cfg(test)]
#[path = "tests/net.rs"]
mod tests;
