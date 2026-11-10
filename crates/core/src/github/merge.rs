//! The writes that end a PR's review: its merge, the reviewers asked, a failed run run again.
use super::{Github, GithubPr, Wrote};
use crate::settings::Repo;

impl GithubPr<'_> {
    /// `gh pr merge --<method> --match-head-commit <head>`: GitHub merges only the head that was read, never with
    /// `--admin` and never by its own auto-merge: the repo's rules decide.
    pub fn merge(&self, method: &str, head: &str) -> Wrote {
        let number = self.number.to_string();
        let how = format!("--{method}");
        self.github.write(
            self.repo,
            &[
                "pr",
                "merge",
                &number,
                "-R",
                &self.repo.repo,
                &how,
                "--match-head-commit",
                head,
            ],
        )
    }

    /// The logins asked to review the PR, in one request.
    pub fn request_reviewers(&self, logins: &[&str]) -> Wrote {
        let path = format!(
            "repos/{}/pulls/{}/requested_reviewers",
            self.repo.repo, self.number
        );
        let fields: Vec<String> = logins
            .iter()
            .map(|login| format!("reviewers[]={login}"))
            .collect();
        let mut args = vec!["api", "-X", "POST", &path];
        for field in &fields {
            args.extend(["-f", field]);
        }
        self.github.write(self.repo, &args)
    }
}

impl Github {
    /// The failed jobs of an Actions run, run again.
    pub fn rerun_failed(&self, repo: &Repo, run: &str) -> Wrote {
        self.write(repo, &["run", "rerun", run, "-R", &repo.repo, "--failed"])
    }
}
