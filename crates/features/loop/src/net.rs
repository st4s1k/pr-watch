use prw_core::account::Account;
use prw_core::claudenet::ClaudeNet;
use prw_core::config::Settings;
use prw_core::github::Github;
use prw_core::statedir::StateDir;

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

    pub fn waiting_for(state_dir: &StateDir) -> Option<Self> {
        if Self::github_gone(state_dir) {
            Some(Self::GitHub)
        } else if ClaudeNet::new(state_dir).gone() {
            Some(Self::Claude)
        } else {
            None
        }
    }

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
