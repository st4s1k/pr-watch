//! The review skills Start watching installs.
use crate::Error;
use prw_core::statedir::StateDir;
use prw_install::skills::{self, Skills};

pub struct ReviewSkills<'a> {
    pub state_dir: &'a StateDir,
}

impl ReviewSkills<'_> {
    /// The review skills, as `prw install --skills` installs them.
    pub fn install(&self) -> Result<String, Error> {
        let ask = skills::Ask {
            force: false,
            dry: false,
            review: true,
            extras: &[],
        };
        Skills::new(self.state_dir).install(&ask)?;
        Ok("Review skills installed".into())
    }
}
