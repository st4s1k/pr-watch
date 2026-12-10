use std::ops::Deref;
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
use prw_types::clocks::Clock;
use prw_types::statedir::StateDir;

pub struct AppAdapters(Arc<Adapters>);

impl AppAdapters {
    pub fn new(state_dir: &StateDir) -> Self {
        Self(Arc::new(Adapters::new(state_dir)))
    }

    pub fn inner(&self) -> &Adapters {
        &self.0
    }

    pub fn rebases<'a>(
        &'a self,
        jira: Option<&'a dyn TicketBoard>,
    ) -> Result<prw_rebase::Rebases<'a>, &'a str> {
        Ok(prw_rebase::Rebases {
            state_dir: self.state_dir(),
            git: self.git_or()?,
            reads: self.host_or()?,
            writes: self.host_or()?,
            branches: self.host_or()?,
            account: self.host_or()?,
            sessions: self.sessions(),
            programs: self.programs(),
            claude: self.claude(),
            notifier: self.notifier(),
            jira,
        })
    }
}

impl Deref for AppAdapters {
    type Target = Adapters;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl BackendParts for AppAdapters {
    fn git(&self) -> Option<&dyn Git> {
        Adapters::git(self)
    }

    fn git_or(&self) -> Result<&dyn Git, &str> {
        Adapters::git_or(self)
    }

    fn host(&self) -> Option<&dyn GitHost> {
        Adapters::host(self)
    }

    fn host_or(&self) -> Result<&dyn GitHost, &str> {
        Adapters::host_or(self)
    }

    fn feed(&self) -> Option<&dyn ReleaseFeed> {
        Adapters::feed(self)
    }

    fn sessions(&self) -> &dyn Sessions {
        Adapters::sessions(self)
    }

    fn programs(&self) -> &dyn Programs {
        Adapters::programs(self)
    }

    fn claude(&self) -> &dyn Provider {
        Adapters::claude(self)
    }

    fn notifier(&self) -> &dyn Notifier {
        Adapters::notifier(self)
    }

    fn board(&self) -> &dyn TicketBoard {
        Adapters::board(self)
    }

    fn watcher_clock(&self) -> Arc<dyn Clock> {
        Adapters::watcher_clock(self)
    }

    fn watcher_notifier(&self) -> Arc<dyn Notifier> {
        Adapters::watcher_notifier(self)
    }

    fn watcher_host(&self) -> Option<Arc<dyn GitHost>> {
        Adapters::watcher_host(self)
    }
}
