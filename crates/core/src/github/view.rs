//! What a chat, a switch or a ticket reads of a PR or a repo: the PR's fields, its diff and its inline comments, the
//! files it changes, the open PRs of a repo.
use serde_json::Value;

use super::{Github, GithubPr};
use crate::settings::Repo;

impl GithubPr<'_> {
    /// `gh pr view --json <fields>`, parsed.
    pub fn view(&self, fields: &str) -> Result<Value, String> {
        let number = self.number.to_string();
        let out = self.github.read(
            self.repo,
            &[
                "pr",
                "view",
                &number,
                "--repo",
                &self.repo.repo,
                "--json",
                fields,
            ],
        )?;
        serde_json::from_str(&out).map_err(|_| "GitHub's answer is not JSON".to_string())
    }

    /// The PR's whole diff.
    pub fn diff(&self) -> Result<String, String> {
        let number = self.number.to_string();
        self.github.read(
            self.repo,
            &["pr", "diff", &number, "--repo", &self.repo.repo],
        )
    }

    /// The inline comments of the PR's review threads, as GitHub's list gives them.
    pub fn line_comments(&self) -> Result<Vec<Value>, String> {
        let path = format!("repos/{}/pulls/{}/comments", self.repo.repo, self.number);
        let out = self.github.read(self.repo, &["api", &path])?;
        serde_json::from_str(&out).map_err(|_| "GitHub's answer is not JSON".to_string())
    }

    /// The name of each file the PR changes.
    pub fn files(&self) -> Result<Vec<String>, String> {
        let path = format!("repos/{}/pulls/{}/files", self.repo.repo, self.number);
        let out = self
            .github
            .read(self.repo, &["api", &path, "--jq", ".[].filename"])?;
        Ok(out.lines().map(String::from).collect())
    }
}

impl Github {
    /// The open PRs of a repo (the first 100): number, title, author and branch, as GitHub's list gives them.
    pub fn open_prs(&self, repo: &Repo) -> Result<Vec<Value>, String> {
        let out = self.read(
            repo,
            &[
                "pr",
                "list",
                "--repo",
                &repo.repo,
                "--state",
                "open",
                "--limit",
                "100",
                "--json",
                "number,title,author,headRefName",
            ],
        )?;
        Ok(serde_json::from_str(&out).unwrap_or_default())
    }

    /// The URL of the open PR on `branch`, when GitHub has one.
    pub fn open_pr_on(&self, repo: &Repo, branch: &str) -> Result<Option<String>, String> {
        let out = self.read(
            repo,
            &[
                "pr",
                "list",
                "--repo",
                &repo.repo,
                "--head",
                branch,
                "--state",
                "open",
                "--json",
                "url",
                "--jq",
                ".[0].url // empty",
            ],
        )?;
        Ok(Some(out.trim().to_string()).filter(|url| !url.is_empty()))
    }

    /// True when `gh search code` finds `name` in the repo's code.
    pub fn code_holds(&self, repo: &Repo, name: &str) -> Result<bool, String> {
        let out = self.read(
            repo,
            &[
                "search", "code", name, "--repo", &repo.repo, "--json", "path", "--limit", "1",
            ],
        )?;
        let found: Value = serde_json::from_str(&out).unwrap_or(Value::Null);
        Ok(found.as_array().is_some_and(|list| !list.is_empty()))
    }

    /// The Actions runs at `head` that failed: their ids.
    pub fn failed_runs(&self, repo: &Repo, head: &str) -> Result<Vec<String>, String> {
        let out = self.read(
            repo,
            &[
                "run",
                "list",
                "-R",
                &repo.repo,
                "--commit",
                head,
                "--status",
                "failure",
                "--json",
                "databaseId",
                "--jq",
                ".[].databaseId",
            ],
        )?;
        Ok(out.split_whitespace().map(String::from).collect())
    }
}
