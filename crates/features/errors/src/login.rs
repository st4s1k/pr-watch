use prw_core::githost::GitHost;
use prw_core::log;
use prw_core::login::Wrong;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;

use crate::Report;

pub struct Login<'a> {
    pub state_dir: &'a StateDir,
    pub repo: &'a Repo,
    pub account: &'a dyn GitHost,
}

impl Login<'_> {
    pub fn confirmed(&self) -> bool {
        let (state_dir, repo) = (self.state_dir, self.repo);
        let Err(wrong) = Wrong::check(self.account, repo) else {
            return true;
        };
        let line = wrong.line(repo);
        log::action(&line);
        if matches!(wrong, Wrong::Other(_)) {
            let mut error = Report::new("login", "error", &line);
            error.repo = Some(repo.name.to_string());
            error.fix_hint = Some(
                "Nothing was written. Sign in to GitHub as your account in Settings › GitHub."
                    .into(),
            );
            error.send(state_dir);
        }
        false
    }
}
