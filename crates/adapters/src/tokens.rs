use prw_core::process::Failed;
use prw_core::tokens::Tokens;
use prw_types::statedir::StateDir;

use crate::keychain::Keychain;

pub struct HostTokens {
    state_dir: StateDir,
}

impl HostTokens {
    pub fn new(state_dir: &StateDir) -> HostTokens {
        HostTokens {
            state_dir: state_dir.clone(),
        }
    }
}

impl Tokens for HostTokens {
    fn forget_github(&self, host: &str) -> Result<(), Failed> {
        Keychain::in_dir(&self.state_dir).forget_github(host)
    }

    fn forget_jira(&self) -> Result<(), Failed> {
        Keychain::in_dir(&self.state_dir).forget_jira()
    }

    fn clean_legacy_slack(&self) -> Result<(), Failed> {
        Keychain::in_dir(&self.state_dir).forget_legacy_slack()
    }
}
