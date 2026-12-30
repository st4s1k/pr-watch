use std::sync::Arc;

use prw_core::cli::provider::Provider;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::releasefeed::ReleaseFeed;
use prw_core::sessions::Sessions;
use prw_core::slack::Slack;
use prw_core::ticketboard::signedout::SignedOut;
use prw_core::ticketboard::TicketBoard;
use prw_core::tokens::Tokens;
use prw_fix::Fixes;
use prw_merge::MergeParts;
use prw_push::PushParts;
use prw_rebase::Rebases;
use prw_reviews::ReviewParts;
use prw_store::registry::Registry;
use prw_tickets::{Sorting, TicketRun};
use prw_types::clocks::Clock;
use prw_types::statedir::StateDir;

pub trait BackendParts: Send + Sync {
    fn git(&self) -> Option<&dyn Git>;
    fn git_or(&self) -> Result<&dyn Git, &str>;
    fn host(&self) -> Option<&dyn GitHost>;
    fn host_or(&self) -> Result<&dyn GitHost, &str>;
    fn feed(&self) -> Option<&dyn ReleaseFeed>;
    fn sessions(&self) -> &dyn Sessions;
    fn programs(&self) -> &dyn Programs;
    fn claude(&self) -> &dyn Provider;
    fn sorting(&self) -> &Sorting;
    fn notifier(&self) -> &dyn Notifier;
    fn board(&self) -> &dyn TicketBoard;
    fn slack(&self) -> Option<&dyn Slack> {
        None
    }
    fn tokens(&self) -> &dyn Tokens;
    fn watcher_clock(&self) -> Arc<dyn Clock>;
    fn watcher_notifier(&self) -> Arc<dyn Notifier>;
    fn watcher_host(&self) -> Option<Arc<dyn GitHost>>;

    fn own_steps(&self, _registry: &mut Registry) {}

    fn ticket_run<'a>(
        &'a self,
        state_dir: &'a StateDir,
        jira: Option<&'a dyn TicketBoard>,
    ) -> TicketRun<'a> {
        TicketRun {
            state_dir,
            sessions: self.sessions(),
            programs: self.programs(),
            claude: self.claude(),
            sorting: self.sorting(),
            notifier: self.notifier(),
            jira,
            git: self.git(),
            branches: self.host(),
            reads: self.host(),
        }
    }

    fn jira(&self) -> Option<&dyn TicketBoard> {
        self.jira_or().ok()
    }

    fn jira_or(&self) -> Result<&dyn TicketBoard, SignedOut> {
        if cfg!(feature = "plus") {
            self.board().ready()
        } else {
            Err(SignedOut::NothingSaved)
        }
    }

    fn pushes(&self) -> prw_push::Act<'_> {
        prw_push::Act {
            parts: self.git().zip(self.host()).map(|(git, host)| PushParts {
                git,
                host,
                sessions: self.sessions(),
                programs: self.programs(),
                resolve_login: true,
            }),
        }
    }

    fn reviews<'a>(&'a self, state_dir: &'a StateDir) -> ReviewParts<'a> {
        ReviewParts {
            state_dir,
            host: self.host(),
            git: self.git(),
            board: self.jira_or(),
            sessions: self.sessions(),
            programs: self.programs(),
            claude: self.claude(),
            notifier: self.notifier(),
            resolve_login: true,
            include_mine: cfg!(feature = "plus"),
        }
    }

    fn merge(&self) -> Option<MergeParts<'_>> {
        self.host().map(|host| MergeParts {
            host,
            git: self.git(),
            sessions: self.sessions(),
            programs: self.programs(),
            claude: self.claude(),
            notifier: self.notifier(),
            jira: self.jira(),
        })
    }

    fn rebases<'a>(&'a self, state_dir: &'a StateDir) -> Result<Rebases<'a>, &'a str> {
        Ok(Rebases {
            state_dir,
            git: self.git_or()?,
            host: self.host_or()?,
            sessions: self.sessions(),
            programs: self.programs(),
            claude: self.claude(),
            notifier: self.notifier(),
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
            host: self.host_or()?,
            resolve_login: self.host().is_some(),
            sessions: self.sessions(),
            programs: self.programs(),
            claude: self.claude(),
            notifier: self.notifier(),
            jira,
        })
    }
}

#[cfg(test)]
pub(crate) struct NoTokens;

#[cfg(test)]
impl Tokens for NoTokens {
    fn forget_github(&self, _host: &str) -> Result<(), prw_core::process::Failed> {
        Ok(())
    }

    fn forget_jira(&self) -> Result<(), prw_core::process::Failed> {
        Ok(())
    }

    fn forget_slack(&self) -> Result<(), prw_core::process::Failed> {
        Ok(())
    }
}
