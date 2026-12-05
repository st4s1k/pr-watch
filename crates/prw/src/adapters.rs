use prw_core::account::Account;
use prw_core::branches::Branches;
use prw_core::claudecli::ClaudeCli;
use prw_core::claudelink::ClaudeLink;
use prw_core::git::Git;
use prw_core::gitcli::GitCli;
use prw_core::github::Github;
use prw_core::jira::{Fail, Jira};
use prw_core::jirarest::JiraRest;
use prw_core::notifier::Notifier;
use prw_core::notify::HostNotifier;
use prw_core::programs::{HostPrograms, Programs};
use prw_core::prreads::PrReads;
use prw_core::prwrites::PrWrites;
use prw_core::session::sessionhost::SessionHost;
use prw_core::sessions::Sessions;
use prw_core::statedir::StateDir;
use prw_core::GitError;

pub struct Adapters {
    state_dir: StateDir,
    github: Result<Github, String>,
    git: Result<GitCli, GitError>,
    git_why: Option<String>,
    sessions: SessionHost,
    programs: HostPrograms,
    claude: ClaudeCli,
    notifier: HostNotifier,
}

impl Adapters {
    pub fn new(state_dir: &StateDir) -> Adapters {
        let github = Github::find().map_err(|why| why.to_string());
        let git = GitCli::find();
        let git_why = git.as_ref().err().map(ToString::to_string);
        Adapters {
            state_dir: state_dir.clone(),
            github,
            git,
            git_why,
            sessions: SessionHost::new(state_dir),
            programs: HostPrograms,
            claude: ClaudeCli,
            notifier: HostNotifier,
        }
    }

    pub fn git(&self) -> Option<&dyn Git> {
        self.git.as_ref().ok().map(|git| git as &dyn Git)
    }

    pub fn git_or(&self) -> Result<&dyn Git, &str> {
        match &self.git {
            Ok(git) => Ok(git),
            Err(_) => Err(self.git_why.as_deref().unwrap_or("git not found")),
        }
    }

    pub fn reads(&self) -> Option<&dyn PrReads> {
        self.github.as_ref().ok().map(|gh| gh as &dyn PrReads)
    }

    pub fn reads_or(&self) -> Result<&dyn PrReads, &str> {
        self.github
            .as_ref()
            .map(|gh| gh as &dyn PrReads)
            .map_err(String::as_str)
    }

    pub fn writes(&self) -> Option<&dyn PrWrites> {
        self.github.as_ref().ok().map(|gh| gh as &dyn PrWrites)
    }

    pub fn writes_or(&self) -> Result<&dyn PrWrites, &str> {
        self.github
            .as_ref()
            .map(|gh| gh as &dyn PrWrites)
            .map_err(String::as_str)
    }

    pub fn branches(&self) -> Option<&dyn Branches> {
        self.github.as_ref().ok().map(|gh| gh as &dyn Branches)
    }

    pub fn branches_or(&self) -> Result<&dyn Branches, &str> {
        self.github
            .as_ref()
            .map(|gh| gh as &dyn Branches)
            .map_err(String::as_str)
    }

    pub fn account(&self) -> Option<&dyn Account> {
        self.github.as_ref().ok().map(|gh| gh as &dyn Account)
    }

    pub fn account_or(&self) -> Result<&dyn Account, &str> {
        self.github
            .as_ref()
            .map(|gh| gh as &dyn Account)
            .map_err(String::as_str)
    }

    pub fn sessions(&self) -> &dyn Sessions {
        &self.sessions
    }

    pub fn programs(&self) -> &dyn Programs {
        &self.programs
    }

    pub fn claude(&self) -> &dyn ClaudeLink {
        &self.claude
    }

    pub fn notifier(&self) -> &dyn Notifier {
        &self.notifier
    }

    pub fn jira(&self) -> Result<Jira, Fail> {
        Jira::open(&self.state_dir)
    }

    pub fn rebases<'a>(
        &'a self,
        jira: Option<&'a dyn JiraRest>,
    ) -> Result<prw_rebase::Rebases<'a>, &'a str> {
        Ok(prw_rebase::Rebases {
            state_dir: &self.state_dir,
            git: self.git_or()?,
            reads: self.reads_or()?,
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
}
