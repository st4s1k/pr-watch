use prw_action::action::Read;
use prw_core::session::Tool;
use prw_reads::github::GitHubRead;
use prw_types::failure::Reply;
use prw_types::statedir::StateDir;

use crate::adapters::Adapters;

pub struct SharedRead<'a> {
    pub state_dir: &'a StateDir,
    pub adapters: &'a Adapters,
    pub tool: Tool,
}

impl SharedRead<'_> {
    pub fn run(
        &self,
        said: &Read,
        pass_head: impl Fn(&str, &str) -> Option<String>,
    ) -> Option<Reply> {
        let github = |name| GitHubRead {
            state_dir: self.state_dir,
            name,
            reads: self.adapters.host_or(),
            branches: self.adapters.host_or(),
            git: self.adapters.git_or(),
            tool: self.tool,
        };
        match *said {
            Read::Pr { repo, n } => Some(github(repo).pr(n)),
            Read::PrDiff { repo, n, from } => {
                Some(github(repo).pr_diff(n, from, pass_head(repo, n).as_deref()))
            }
            Read::PrRange { repo, n, old, new } => Some(github(repo).pr_range(n, old, new)),
            Read::PrFile { repo, n, path } => {
                Some(github(repo).pr_file(n, path, pass_head(repo, n).as_deref()))
            }
            Read::PrSave {
                repo,
                n,
                path,
                file,
            } => Some(github(repo).pr_save(n, path, file, pass_head(repo, n).as_deref())),
            Read::PrGrep { repo, n, pattern } => {
                Some(github(repo).pr_grep(n, pattern, pass_head(repo, n).as_deref()))
            }
            Read::Prs(which) => Some(GitHubRead::prs(
                self.state_dir,
                which.unwrap_or("all"),
                self.adapters.host_or(),
            )),
            Read::Log { repo, path } => Some(github(repo).log(path)),
            Read::Code {
                repo,
                pattern,
                path,
            } => Some(github(repo).code(pattern, path)),
            Read::CodeShow { repo, path } => Some(github(repo).show(path)),
            Read::Job { repo, id, file } => Some(github(repo).job(id, file)),
            Read::List
            | Read::Address(_)
            | Read::Ticket(_)
            | Read::Board(_)
            | Read::Session { .. }
            | Read::Card(_) => None,
        }
    }
}
