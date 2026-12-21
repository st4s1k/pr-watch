use prw_core::cli::providers::Providers;
use prw_core::cli::Cli;
use prw_types::statedir::StateDir;

#[cfg_attr(test, mockall::automock)]
pub trait Logins: Send + Sync {
    fn look_again_at_misses(&self);
    fn claude_gone(&self, state_dir: &StateDir) -> bool;
    fn claude_end(&self, state_dir: &StateDir) -> Option<i64>;
}

pub struct LiveLogins;

impl Logins for LiveLogins {
    fn look_again_at_misses(&self) {
        Providers::look_again_at_misses();
    }

    fn claude_gone(&self, state_dir: &StateDir) -> bool {
        Providers::new(state_dir).gone()
    }

    fn claude_end(&self, state_dir: &StateDir) -> Option<i64> {
        let net = Providers::new(state_dir);
        if !net.wanted() || !net.used_clis().contains(&Cli::Claude) {
            return None;
        }
        net.login_for(Cli::Claude).end()
    }
}
