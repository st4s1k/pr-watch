use prw_core::checkouts::Checkouts;
use prw_core::config::Settings;
use prw_core::gitcli::GitCli;
use prw_core::github::Github;
use prw_core::settings::Repo;
use prw_core::statedir::StateDir;
use prw_core::wire::{usage, Failure};

use crate::codetext::CodeText;
use crate::openprs::OpenPrs;
use crate::prtext::PrText;

pub struct GitHubRead<'a> {
    pub state_dir: &'a StateDir,
    pub name: &'a str,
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
            .find(|one| one.name == name)
            .cloned()
            .ok_or_else(|| {
                let names: Vec<&str> = watched.iter().map(|one| one.name.as_str()).collect();
                usage(format!(
                    "{name} is not one of your repos: {}",
                    names.join(", ")
                ))
            })
    }

    fn github() -> Result<Github, Failure> {
        Github::find().map_err(usage)
    }

    fn text(
        &self,
        read: impl FnOnce(&PrText) -> Result<String, Failure>,
    ) -> Result<String, Failure> {
        let repo = self.repo()?;
        let github = Self::github()?;
        read(&PrText {
            name: self.name,
            repo: &repo,
            reads: &github,
        })
    }

    fn source(
        &self,
        read: impl FnOnce(&CodeText) -> Result<String, Failure>,
    ) -> Result<String, Failure> {
        let repo = self.repo()?;
        let git = GitCli::find().map_err(usage)?;
        let github = Self::github()?;
        read(&CodeText {
            repo: &repo,
            git: &git,
            checkouts: Checkouts::new(self.state_dir, &git, &github),
        })
    }

    pub fn pr(&self, n: &str) -> Result<String, Failure> {
        self.text(|text| text.pr(n))
    }

    pub fn facts(&self, n: &str) -> Result<String, Failure> {
        self.text(|text| text.facts(n))
    }

    pub fn pr_diff(&self, n: &str, from: &str) -> Result<String, Failure> {
        self.text(|text| text.diff(n, from))
    }

    pub fn job(&self, id: &str, file: &str) -> Result<String, Failure> {
        self.text(|text| text.job(id, file))
    }

    pub fn prs(state_dir: &'a StateDir, which: &'a str) -> Result<String, Failure> {
        let repos: Vec<Repo> = if which == "all" {
            Settings::of(state_dir).watched()
        } else {
            vec![Self {
                state_dir,
                name: which,
            }
            .repo()?]
        };
        let github = Self::github()?;
        OpenPrs { branches: &github }.text(&repos)
    }

    pub fn pr_range(&self, n: &str, old: &str, new: &str) -> Result<String, Failure> {
        self.source(|code| code.range(n, old, new))
    }

    pub fn pr_file(&self, n: &str, path: &str, at: Option<&str>) -> Result<String, Failure> {
        self.source(|code| code.file(n, path, at))
    }

    pub fn pr_save(&self, n: &str, path: &str, file: &str) -> Result<String, Failure> {
        self.source(|code| code.save(n, path, file))
    }

    pub fn pr_grep(&self, n: &str, pattern: &str, at: Option<&str>) -> Result<String, Failure> {
        self.source(|code| code.pr_grep(n, pattern, at))
    }

    pub fn log(&self, path: Option<&str>) -> Result<String, Failure> {
        self.source(|code| code.log(path))
    }

    pub fn code(&self, pattern: &str, path: Option<&str>) -> Result<String, Failure> {
        self.source(|code| code.code(pattern, path))
    }

    pub fn show(&self, path: &str) -> Result<String, Failure> {
        self.source(|code| code.show(path))
    }
}

#[cfg(test)]
#[path = "tests/github.rs"]
mod tests;
