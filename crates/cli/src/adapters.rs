use std::sync::{Arc, OnceLock};

use prw_adapters::gitcli::GitCli;
use prw_adapters::github::GithubApi;
use prw_adapters::httpprobe::HttpProbe;
use prw_adapters::jira::RestBoard;
use prw_adapters::notify::HostNotifier;
use prw_adapters::programs::HostPrograms;
use prw_adapters::provider::HostProvider;
use prw_adapters::session::sessionhost::SessionHost;
use prw_adapters::slack::RestSlack;
use prw_adapters::systemclock::SystemClock;
use prw_adapters::tokens::HostTokens;
use prw_core::cli::provider::Provider;
use prw_core::cli::providers::Providers;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::here::Here;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::releasefeed::ReleaseFeed;
use prw_core::sessions::Sessions;
use prw_core::slack::Slack;
use prw_core::ticketboard::TicketBoard;
use prw_core::tokens::Tokens;
use prw_core::GitError;
use prw_types::clocks::Clock;
use prw_types::statedir::StateDir;

type GitFinder = Box<dyn Fn() -> Result<GitCli, GitError> + Send + Sync>;

pub struct Adapters {
    state_dir: StateDir,
    github: Arc<GithubApi>,
    git: OnceLock<GitCli>,
    find_git: GitFinder,
    git_why: String,
    sessions: SessionHost,
    programs: HostPrograms,
    provider: Arc<HostProvider>,
    notifier: Arc<HostNotifier>,
    clock: Arc<SystemClock>,
    board: RestBoard,
    slack: RestSlack,
    tokens: HostTokens,
}

impl Adapters {
    pub fn new(state_dir: &StateDir) -> Adapters {
        let dir = state_dir.clone();
        Self::with_finders(state_dir, Box::new(move || GitCli::in_dir(&dir)))
    }

    pub fn init_notices() {
        prw_errors::Report::notices_through(Arc::new(HostNotifier));
        Providers::probe_through(Arc::new(HttpProbe));
    }

    fn with_finders(state_dir: &StateDir, find_git: GitFinder) -> Adapters {
        Providers::probe_through(Arc::new(HttpProbe));
        Adapters {
            state_dir: state_dir.clone(),
            github: Arc::new(GithubApi::in_dir(state_dir)),
            git: OnceLock::new(),
            find_git,
            git_why: GitError::NoGit.to_string(),
            sessions: SessionHost::new(state_dir),
            programs: HostPrograms,
            provider: Arc::new(HostProvider),
            notifier: Arc::new(HostNotifier),
            clock: Arc::new(SystemClock),
            board: RestBoard::new(state_dir),
            slack: RestSlack::in_dir(state_dir),
            tokens: HostTokens::new(state_dir),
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

    pub fn state_dir(&self) -> &StateDir {
        &self.state_dir
    }

    pub fn git(&self) -> Option<&dyn Git> {
        self.git_cli().ok().map(|git| git as &dyn Git)
    }

    pub fn git_or(&self) -> Result<&dyn Git, &str> {
        self.git_cli().map(|git| git as &dyn Git)
    }

    pub fn host(&self) -> Option<&dyn GitHost> {
        Some(&*self.github as &dyn GitHost)
    }

    pub fn host_or(&self) -> Result<&dyn GitHost, &str> {
        Ok(&*self.github as &dyn GitHost)
    }

    pub fn feed(&self) -> Option<&dyn ReleaseFeed> {
        Some(&*self.github as &dyn ReleaseFeed)
    }

    pub fn sessions(&self) -> &dyn Sessions {
        &self.sessions
    }

    pub fn programs(&self) -> &dyn Programs {
        &self.programs
    }

    pub fn claude(&self) -> &dyn Provider {
        &*self.provider
    }

    pub fn watcher_claude(&self) -> Arc<dyn Provider> {
        Arc::clone(&self.provider) as Arc<dyn Provider>
    }

    pub fn notifier(&self) -> &dyn Notifier {
        &*self.notifier
    }

    pub fn board(&self) -> &dyn TicketBoard {
        &self.board
    }

    pub fn slack(&self) -> &dyn Slack {
        &self.slack
    }

    pub fn tokens(&self) -> &dyn Tokens {
        &self.tokens
    }

    pub fn watcher_clock(&self) -> Arc<dyn Clock> {
        Arc::clone(&self.clock) as Arc<dyn Clock>
    }

    pub fn watcher_notifier(&self) -> Arc<dyn Notifier> {
        Arc::clone(&self.notifier) as Arc<dyn Notifier>
    }

    pub fn watcher_host(&self) -> Option<Arc<dyn GitHost>> {
        Some(Arc::clone(&self.github) as Arc<dyn GitHost>)
    }

    pub fn git_tracks(folder: &std::path::Path, name: &str) -> bool {
        GitCli::find().is_ok_and(|git| git.tracks(folder, name))
    }

    pub fn running_version() -> String {
        let git = GitCli::find().ok();
        Here::running_version(git.as_ref().map(|git| git as &dyn Git))
    }
}

#[cfg(test)]
#[path = "tests/adapters.rs"]
mod tests;
