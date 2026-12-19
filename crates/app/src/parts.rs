use std::sync::Arc;

use prw_backend::BackendParts;
use prw_cli::adapters::Adapters;
use prw_core::cli::provider::Provider;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::releasefeed::ReleaseFeed;
use prw_core::sessions::Sessions;
use prw_core::ticketboard::TicketBoard;
use prw_core::tokens::Tokens;
use prw_types::clocks::Clock;
use prw_types::statedir::StateDir;

pub struct AppParts(Arc<Adapters>);

impl AppParts {
    pub fn new(state_dir: &StateDir) -> Arc<Self> {
        Arc::new(Self(Arc::new(Adapters::new(state_dir))))
    }
}

impl BackendParts for AppParts {
    fn git(&self) -> Option<&dyn Git> {
        self.0.git()
    }

    fn git_or(&self) -> Result<&dyn Git, &str> {
        self.0.git_or()
    }

    fn host(&self) -> Option<&dyn GitHost> {
        self.0.host()
    }

    fn host_or(&self) -> Result<&dyn GitHost, &str> {
        self.0.host_or()
    }

    fn feed(&self) -> Option<&dyn ReleaseFeed> {
        self.0.feed()
    }

    fn sessions(&self) -> &dyn Sessions {
        self.0.sessions()
    }

    fn programs(&self) -> &dyn Programs {
        self.0.programs()
    }

    fn claude(&self) -> &dyn Provider {
        self.0.claude()
    }

    fn notifier(&self) -> &dyn Notifier {
        self.0.notifier()
    }

    fn board(&self) -> &dyn TicketBoard {
        self.0.board()
    }

    fn tokens(&self) -> &dyn Tokens {
        self.0.tokens()
    }

    fn watcher_clock(&self) -> Arc<dyn Clock> {
        self.0.watcher_clock()
    }

    fn watcher_notifier(&self) -> Arc<dyn Notifier> {
        self.0.watcher_notifier()
    }

    fn watcher_host(&self) -> Option<Arc<dyn GitHost>> {
        self.0.watcher_host()
    }

    #[cfg(feature = "dev")]
    fn own_steps(&self, registry: &mut prw_store::registry::Registry) {
        registry.add_step(prw_store::check::Place::After, |round| {
            if let Some(dev) = crate::devchat::DevChatApi::for_tools(round.state_dir) {
                dev.sweep(round.now);
            }
        });
    }
}
