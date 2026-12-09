use std::sync::{Arc, OnceLock};

use prw_adapters::gitcli::GitCli;
use prw_adapters::github::GhCli;
use prw_adapters::jira::RestBoard;
use prw_adapters::notify::HostNotifier;
use prw_adapters::programs::HostPrograms;
use prw_adapters::provider::HostProvider;
use prw_adapters::session::sessionhost::SessionHost;
use prw_core::account::Account;
use prw_core::branches::Branches;
use prw_core::cli::provider::Provider;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::here::Here;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::prwrites::PrWrites;
use prw_core::releasefeed::ReleaseFeed;
use prw_core::sessions::Sessions;
use prw_core::systemclock::SystemClock;
use prw_core::ticketboard::TicketBoard;
use prw_core::{GitError, HostError};
use prw_serve::ServeParts;
use prw_types::clocks::Clock;
use prw_types::statedir::StateDir;

type GhFinder = Box<dyn Fn() -> Result<GhCli, HostError> + Send + Sync>;
type GitFinder = Box<dyn Fn() -> Result<GitCli, GitError> + Send + Sync>;

pub struct Adapters {
    state_dir: StateDir,
    github: OnceLock<Arc<GhCli>>,
    find_gh: GhFinder,
    github_why: String,
    git: OnceLock<GitCli>,
    find_git: GitFinder,
    git_why: String,
    sessions: SessionHost,
    programs: HostPrograms,
    provider: HostProvider,
    notifier: Arc<HostNotifier>,
    clock: Arc<SystemClock>,
    board: RestBoard,
}

impl Adapters {
    pub fn new(state_dir: &StateDir) -> Adapters {
        Self::with_finders(state_dir, Box::new(GhCli::find), Box::new(GitCli::find))
    }

    fn with_finders(state_dir: &StateDir, find_gh: GhFinder, find_git: GitFinder) -> Adapters {
        Adapters {
            state_dir: state_dir.clone(),
            github: OnceLock::new(),
            find_gh,
            github_why: HostError::NoProgram.to_string(),
            git: OnceLock::new(),
            find_git,
            git_why: GitError::NoGit.to_string(),
            sessions: SessionHost::new(state_dir),
            programs: HostPrograms,
            provider: HostProvider,
            notifier: Arc::new(HostNotifier),
            clock: Arc::new(SystemClock),
            board: RestBoard::new(state_dir),
        }
    }

    fn github(&self) -> Result<&Arc<GhCli>, &str> {
        if let Some(gh) = self.github.get() {
            return Ok(gh);
        }
        match (self.find_gh)() {
            Ok(gh) => Ok(self.github.get_or_init(|| Arc::new(gh))),
            Err(_) => Err(&self.github_why),
        }
    }

    fn git_cli(&self) -> Result<&GitCli, &str> {
        if let Some(git) = self.git.get() {
            return Ok(git);
        }
        match (self.find_git)() {
            Ok(git) => Ok(self.git.get_or_init(|| git)),
            Err(_) => Err(&self.git_why),
        }
    }

    pub fn git(&self) -> Option<&dyn Git> {
        self.git_cli().ok().map(|git| git as &dyn Git)
    }

    pub fn git_or(&self) -> Result<&dyn Git, &str> {
        self.git_cli().map(|git| git as &dyn Git)
    }

    pub fn host(&self) -> Option<&dyn GitHost> {
        self.github().ok().map(|gh| &**gh as &dyn GitHost)
    }

    pub fn host_or(&self) -> Result<&dyn GitHost, &str> {
        self.github().map(|gh| &**gh as &dyn GitHost)
    }

    pub fn feed(&self) -> Option<&dyn ReleaseFeed> {
        self.github().ok().map(|gh| &**gh as &dyn ReleaseFeed)
    }

    pub fn writes(&self) -> Option<&dyn PrWrites> {
        self.github().ok().map(|gh| &**gh as &dyn PrWrites)
    }

    pub fn writes_or(&self) -> Result<&dyn PrWrites, &str> {
        self.github().map(|gh| &**gh as &dyn PrWrites)
    }

    pub fn branches(&self) -> Option<&dyn Branches> {
        self.github().ok().map(|gh| &**gh as &dyn Branches)
    }

    pub fn branches_or(&self) -> Result<&dyn Branches, &str> {
        self.github().map(|gh| &**gh as &dyn Branches)
    }

    pub fn account(&self) -> Option<&dyn Account> {
        self.github().ok().map(|gh| &**gh as &dyn Account)
    }

    pub fn account_or(&self) -> Result<&dyn Account, &str> {
        self.github().map(|gh| &**gh as &dyn Account)
    }

    pub fn sessions(&self) -> &dyn Sessions {
        &self.sessions
    }

    pub fn programs(&self) -> &dyn Programs {
        &self.programs
    }

    pub fn claude(&self) -> &dyn Provider {
        &self.provider
    }

    pub fn notifier(&self) -> &dyn Notifier {
        &*self.notifier
    }

    pub fn board(&self) -> &dyn TicketBoard {
        &self.board
    }

    pub fn rebases<'a>(
        &'a self,
        jira: Option<&'a dyn TicketBoard>,
    ) -> Result<prw_rebase::Rebases<'a>, &'a str> {
        Ok(prw_rebase::Rebases {
            state_dir: &self.state_dir,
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

    pub fn git_tracks(folder: &std::path::Path, name: &str) -> bool {
        GitCli::find().is_ok_and(|git| git.tracks(folder, name))
    }

    pub fn running_version() -> String {
        let git = GitCli::find().ok();
        Here::running_version(git.as_ref().map(|git| git as &dyn Git))
    }
}

impl ServeParts for Adapters {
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

    fn writes(&self) -> Option<&dyn PrWrites> {
        Adapters::writes(self)
    }

    fn writes_or(&self) -> Result<&dyn PrWrites, &str> {
        Adapters::writes_or(self)
    }

    fn branches(&self) -> Option<&dyn Branches> {
        Adapters::branches(self)
    }

    fn branches_or(&self) -> Result<&dyn Branches, &str> {
        Adapters::branches_or(self)
    }

    fn account(&self) -> Option<&dyn Account> {
        Adapters::account(self)
    }

    fn account_or(&self) -> Result<&dyn Account, &str> {
        Adapters::account_or(self)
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
        Arc::clone(&self.clock) as Arc<dyn Clock>
    }

    fn watcher_notifier(&self) -> Arc<dyn Notifier> {
        Arc::clone(&self.notifier) as Arc<dyn Notifier>
    }

    fn watcher_account(&self) -> Option<Arc<dyn Account>> {
        self.github()
            .ok()
            .map(|gh| Arc::clone(gh) as Arc<dyn Account>)
    }
}

#[cfg(test)]
#[path = "tests/adapters.rs"]
mod tests;
