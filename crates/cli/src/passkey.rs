use prw_core::config::Settings;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;

pub struct PassKey<'a> {
    pub state_dir: &'a StateDir,
}

impl PassKey<'_> {
    pub fn of(&self, pr: &PrKey) -> Option<String> {
        let repo = Settings::of(self.state_dir).repo_called(pr.repo())?;
        Some(PrKey::new(repo.name, pr.number()).to_string())
    }
}

#[cfg(test)]
#[path = "tests/passkey.rs"]
mod tests;
