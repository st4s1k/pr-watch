use prw_core::config::Settings;
use prw_core::git::Git;
use prw_core::githost::{GitHost, RunFilter};
use prw_core::session::Tool;
use prw_store::checkouts::Checkouts;
use prw_store::sessionreads::SessionReads;
use prw_types::failure::{usage, Failure};
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;
use std::time::Duration;

use crate::codetext::CodeText;
use crate::openprs::OpenPrs;
use crate::prtext::PrText;
use crate::target::Target;

pub struct GitHubRead<'a> {
    pub state_dir: &'a StateDir,
    pub name: &'a str,
    pub reads: Result<&'a dyn GitHost, &'a str>,
    pub branches: Result<&'a dyn GitHost, &'a str>,
    pub git: Result<&'a dyn Git, &'a str>,
    pub tool: Tool,
}

impl<'a> GitHubRead<'a> {
    pub fn repo(&self) -> Result<Repo, Failure> {
        let (state_dir, name) = (self.state_dir, self.name);
        if !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
            || name.is_empty()
        {
            return Err(usage(format!("{name:?} is not a repo name")));
        }
        let watched = Settings::of(state_dir).watched();
        watched
            .iter()
            .find(|one| one.name.as_str() == name)
            .cloned()
            .ok_or_else(|| {
                let names: Vec<&str> = watched.iter().map(|one| one.name.as_str()).collect();
                usage(format!(
                    "{name} is not one of your repos: {}",
                    names.join(", ")
                ))
            })
    }

    fn text<T>(&self, read: impl FnOnce(&PrText) -> Result<T, Failure>) -> Result<T, Failure> {
        let repo = self.repo()?;
        let reads = self.reads.map_err(usage)?;
        read(&PrText {
            name: self.name,
            repo: &repo,
            reads,
            tool: self.tool,
        })
    }

    fn source(
        &self,
        read: impl FnOnce(&CodeText) -> Result<String, Failure>,
    ) -> Result<String, Failure> {
        let repo = self.repo()?;
        self.source_of(
            &Target {
                repo,
                commit: None,
                watched: true,
            },
            read,
        )
    }

    fn source_of(
        &self,
        target: &Target,
        read: impl FnOnce(&CodeText) -> Result<String, Failure>,
    ) -> Result<String, Failure> {
        let git = self.git.map_err(usage)?;
        let branches = self.branches.map_err(usage)?;
        read(&CodeText {
            repo: &target.repo,
            git,
            checkouts: Checkouts::new(self.state_dir, git, branches),
            commit: target.commit.as_deref(),
            watched: target.watched,
            reads: SessionReads::of(self.state_dir),
        })
    }

    pub fn pr(&self, n: &str) -> Result<(String, Vec<u64>), Failure> {
        self.text(|text| text.pr(n))
    }

    pub fn facts(&self, n: &str) -> Result<String, Failure> {
        self.text(|text| text.facts(n))
    }

    pub fn pr_diff(
        &self,
        n: &str,
        from: Option<&str>,
        at: Option<&str>,
    ) -> Result<String, Failure> {
        let Some(at) = at else {
            return self.text(|text| text.diff(n, from));
        };
        let base = self.text(|text| text.base(n))?;
        let diff = self.source(|code| code.diff_at(n, at, &base))?;
        match from {
            Some(from) => self.text(|text| text.paged(n, from, &diff)),
            None => Ok(diff),
        }
    }

    pub fn checks(
        &self,
        n: &str,
        required: bool,
        watch: bool,
        poll_interval: Duration,
    ) -> Result<String, Failure> {
        self.text(|text| text.checks(n, required, watch, poll_interval))
    }

    pub fn runs(
        &self,
        branch: Option<&str>,
        workflow: Option<&str>,
        head: Option<&str>,
    ) -> Result<String, Failure> {
        let filter = RunFilter {
            branch: branch.map(String::from),
            workflow: workflow.map(String::from),
            head: head.map(String::from),
        };
        self.text(|text| text.runs(&filter))
    }

    pub fn run_jobs(&self, run: &str, attempt: Option<u32>) -> Result<String, Failure> {
        self.text(|text| text.run_jobs(run, attempt))
    }

    pub fn run_log(&self, run: &str, file: &str) -> Result<String, Failure> {
        self.text(|text| text.run_log(run, file))
    }

    pub fn comments(&self, n: Option<&str>, page: Option<u32>) -> Result<String, Failure> {
        match n {
            Some(n) => self.text(|text| text.comments(n)),
            None => self.text(|text| text.repo_comments(page.unwrap_or(1))),
        }
    }

    pub fn repo_name(
        state_dir: &'a StateDir,
        name: Option<&'a str>,
        git: Result<&'a dyn Git, &'a str>,
    ) -> Result<String, Failure> {
        if let Some(name) = name {
            let repo = Self {
                state_dir,
                name,
                reads: Err(""),
                branches: Err(""),
                git: Err(""),
                tool: Tool::TicketWorkflow,
            }
            .repo()?;
            return Ok(format!("{}\n", repo.repo));
        }
        let cwd = std::env::current_dir().map_err(|e| usage(e.to_string()))?;
        let git = git.map_err(usage)?;
        let remote = git
            .remote_url(&cwd)
            .ok_or_else(|| usage("no origin remote in current folder"))?;
        let slug = slug_from_remote(&remote)
            .ok_or_else(|| usage(format!("cannot read owner/repo from {remote}")))?;
        Ok(format!("{slug}\n"))
    }

    pub fn job(&self, id: &str, file: &str) -> Result<String, Failure> {
        self.text(|text| text.job(id, file))
    }

    pub fn prs(
        state_dir: &'a StateDir,
        which: &'a str,
        state: Option<&'a str>,
        search: Option<&'a str>,
        branches: Result<&'a dyn GitHost, &'a str>,
    ) -> Result<String, Failure> {
        let repos: Vec<Repo> = if which == "all" {
            Settings::of(state_dir).watched()
        } else {
            vec![Self {
                state_dir,
                name: which,
                reads: Err(""),
                branches,
                git: Err(""),
                tool: Tool::TicketWorkflow,
            }
            .repo()?]
        };
        let branches = branches.map_err(usage)?;
        OpenPrs { branches }.text_for(&repos, state, search)
    }

    pub fn pr_range(&self, n: &str, old: &str, new: &str) -> Result<String, Failure> {
        self.source(|code| code.range(n, old, new))
    }

    pub fn pr_file(&self, n: &str, path: &str, at: Option<&str>) -> Result<String, Failure> {
        self.source(|code| code.file(n, path, at))
    }

    pub fn pr_save(
        &self,
        n: &str,
        path: &str,
        file: &str,
        at: Option<&str>,
    ) -> Result<String, Failure> {
        self.source(|code| code.save(n, path, file, at))
    }

    pub fn pr_grep(&self, n: &str, pattern: &str, at: Option<&str>) -> Result<String, Failure> {
        self.source(|code| code.pr_grep(n, pattern, at))
    }

    pub fn log(&self, path: Option<&str>) -> Result<String, Failure> {
        self.source(|code| code.log(path))
    }

    pub fn code(&self, pattern: &str, path: Option<&str>) -> Result<String, Failure> {
        let target = Target::of(self.state_dir, self.name)?;
        self.source_of(&target, |code| code.code(pattern, path))
    }

    pub fn show(&self, path: &str) -> Result<String, Failure> {
        let target = Target::of(self.state_dir, self.name)?;
        self.source_of(&target, |code| code.show(path))
    }
}

fn slug_from_remote(remote: &str) -> Option<String> {
    let url = remote.trim().trim_end_matches('/').trim_end_matches(".git");
    let (host, repo) = if let Some((_, rest)) = url.split_once("://") {
        let rest = rest.rsplit_once('@').map_or(rest, |(_, after)| after);
        let (host, repo) = rest.split_once('/')?;
        (host.split(':').next()?.to_string(), repo.to_string())
    } else {
        let rest = url.rsplit_once('@').map_or(url, |(_, after)| after);
        let (host, repo) = rest.split_once(':')?;
        (host.to_string(), repo.to_string())
    };
    (repo.split('/').count() == 2
        && !host.is_empty()
        && !host.contains('/')
        && !repo.starts_with('/'))
    .then_some(repo)
}

#[cfg(test)]
#[path = "tests/github.rs"]
mod tests;
