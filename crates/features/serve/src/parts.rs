use std::sync::Arc;

use prw_core::account::Account;
use prw_core::branches::Branches;
use prw_core::cli::provider::Provider;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::prwrites::PrWrites;
use prw_core::releasefeed::ReleaseFeed;
use prw_core::sessions::Sessions;
use prw_core::ticketboard::TicketBoard;
use prw_fix::Fixes;
use prw_rebase::Rebases;
use prw_types::clocks::Clock;
use prw_types::statedir::StateDir;

pub trait ServeParts: Send + Sync {
    fn git(&self) -> Option<&dyn Git>;
    fn git_or(&self) -> Result<&dyn Git, &str>;
    fn host(&self) -> Option<&dyn GitHost>;
    fn host_or(&self) -> Result<&dyn GitHost, &str>;
    fn feed(&self) -> Option<&dyn ReleaseFeed>;
    fn writes(&self) -> Option<&dyn PrWrites>;
    fn writes_or(&self) -> Result<&dyn PrWrites, &str>;
    fn branches(&self) -> Option<&dyn Branches>;
    fn branches_or(&self) -> Result<&dyn Branches, &str>;
    fn account(&self) -> Option<&dyn Account>;
    fn account_or(&self) -> Result<&dyn Account, &str>;
    fn sessions(&self) -> &dyn Sessions;
    fn programs(&self) -> &dyn Programs;
    fn claude(&self) -> &dyn Provider;
    fn notifier(&self) -> &dyn Notifier;
    fn board(&self) -> &dyn TicketBoard;
    fn watcher_clock(&self) -> Arc<dyn Clock>;
    fn watcher_notifier(&self) -> Arc<dyn Notifier>;
    fn watcher_account(&self) -> Option<Arc<dyn Account>>;

    fn rebases<'a>(
        &'a self,
        state_dir: &'a StateDir,
        jira: Option<&'a dyn TicketBoard>,
    ) -> Result<Rebases<'a>, &'a str> {
        Ok(Rebases {
            state_dir,
            git: self.git_or()?,
            reads: self.host_or()?,
            writes: self.writes_or()?,
            branches: self.branches_or()?,
            account: self.account_or()?,
            sessions: self.sessions(),
            programs: self.programs(),
            claude: self.claude(),
            notifier: self.notifier(),
            jira,
        })
    }

    fn fixes<'a>(
        &'a self,
        state_dir: &'a StateDir,
        jira: Option<&'a dyn TicketBoard>,
    ) -> Result<Fixes<'a>, &'a str> {
        Ok(Fixes {
            state_dir,
            git: self.git_or()?,
            reads: self.host_or()?,
            writes: self.writes_or()?,
            branches: self.branches_or()?,
            account: self.account(),
            sessions: self.sessions(),
            programs: self.programs(),
            claude: self.claude(),
            notifier: self.notifier(),
            jira,
        })
    }
}
