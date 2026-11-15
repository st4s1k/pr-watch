//! The login check before a write in your name (a merge, a force push, a base change): gh logged in as another account
//! would do it under that name. One place asks it and says the refusal, so every act refuses the same way.

use prw_core::login::{self, Wrong};
use prw_core::statedir::StateDir;
use prw_core::{log, settings::Repo};

use crate::Report;

/// The check of one repo's host for one state folder.
pub struct Login<'a> {
    pub state_dir: &'a StateDir,
    pub repo: &'a Repo,
}

impl Login<'_> {
    /// True when gh posts as you on the repo's host. Otherwise the refusal is in the actions log and, when gh named another
    /// account, in Errors (a login gh could not name is not an error: the health check says when gh is not logged in).
    pub fn confirmed(&self) -> bool {
        let (state_dir, repo) = (self.state_dir, self.repo);
        let Err(wrong) = login::confirm(repo) else {
            return true;
        };
        let line = wrong.line(repo);
        log::action(&line);
        if matches!(wrong, Wrong::Other(_)) {
            let mut error = Report::new("login", "error", &line);
            error.repo = Some(repo.name.clone());
            error.fix_hint = Some("Nothing was written. Log gh in as your account.".into());
            error.send(state_dir);
        }
        false
    }
}
