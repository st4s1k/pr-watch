//! Can this computer reach GitHub and Claude? One look per host the repos live on, through gh; Claude's servers only
//! while its login check fails (`claudenet`). Only a failure that says the network is gone pauses the loop; any other
//! failure (a login, a repo) is the check's own to report.

use prw_core::claudenet::ClaudeNet;
use prw_core::config::Settings;
use prw_core::github::Github;
use prw_core::statedir::StateDir;

/// A place this Mac cannot reach: the loop pauses until it answers.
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

    /// The pause's one line.
    pub fn text(self) -> String {
        format!("paused: can't reach {}", self.name())
    }

    /// What the loop waits for: GitHub, else Claude (its login fails and its servers do not answer), else nothing.
    pub fn waiting_for(state_dir: &StateDir) -> Option<Self> {
        if Self::github_gone(state_dir) {
            Some(Self::GitHub)
        } else if ClaudeNet::new(state_dir).gone() {
            Some(Self::Claude)
        } else {
            None
        }
    }

    /// True when a host of the watched repos does not answer.
    fn github_gone(state_dir: &StateDir) -> bool {
        let repos = Settings::of(state_dir).watched();
        let Ok(github) = Github::find() else {
            return false;
        };
        let mut hosts: Vec<&str> = repos.iter().map(|repo| repo.host.as_str()).collect();
        hosts.sort_unstable();
        hosts.dedup();
        hosts.into_iter().any(|host| github.unreachable(host))
    }
}
