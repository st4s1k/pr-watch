use std::sync::Arc;

use prw_backend::{BackendParts, Sorting};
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

pub struct AppParts {
    adapters: Arc<Adapters>,
    sorting: Sorting,
}

impl AppParts {
    pub fn new(state_dir: &StateDir) -> Arc<Self> {
        let adapters = Adapters::new(state_dir);
        Arc::new(Self {
            sorting: Sorting::new(adapters.watcher_claude()),
            adapters: Arc::new(adapters),
        })
    }
}

impl BackendParts for AppParts {
    fn git(&self) -> Option<&dyn Git> {
        self.adapters.git()
    }

    fn git_or(&self) -> Result<&dyn Git, &str> {
        self.adapters.git_or()
    }

    fn host(&self) -> Option<&dyn GitHost> {
        self.adapters.host()
    }

    fn host_or(&self) -> Result<&dyn GitHost, &str> {
        self.adapters.host_or()
    }

    fn feed(&self) -> Option<&dyn ReleaseFeed> {
        self.adapters.feed()
    }

    fn sessions(&self) -> &dyn Sessions {
        self.adapters.sessions()
    }

    fn programs(&self) -> &dyn Programs {
        self.adapters.programs()
    }

    fn claude(&self) -> &dyn Provider {
        self.adapters.claude()
    }

    fn sorting(&self) -> &Sorting {
        &self.sorting
    }

    fn notifier(&self) -> &dyn Notifier {
        self.adapters.notifier()
    }

    fn board(&self) -> &dyn TicketBoard {
        self.adapters.board()
    }

    fn tokens(&self) -> &dyn Tokens {
        self.adapters.tokens()
    }

    fn watcher_clock(&self) -> Arc<dyn Clock> {
        self.adapters.watcher_clock()
    }

    fn watcher_notifier(&self) -> Arc<dyn Notifier> {
        self.adapters.watcher_notifier()
    }

    fn watcher_host(&self) -> Option<Arc<dyn GitHost>> {
        self.adapters.watcher_host()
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
