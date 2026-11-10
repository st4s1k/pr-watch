//! A PR's reviews on GitHub: its facts, a review posted, edited or dismissed, what a review of ours stands as, and how
//! one head stands to another.
use serde_json::{json, Value};

use super::{Github, GithubPr, Wrote};
use crate::footer;
use crate::settings::Repo;

/// A PR as GitHub says it is now.
pub struct Facts {
    pub open: bool,
    pub head: String,
    pub author: String,
    pub base: String,
}

/// An inline comment of a review: where, and its text.
pub struct Inline {
    pub path: String,
    pub line: u64,
    pub body: String,
}

/// What GitHub shows of a review of ours now.
#[derive(Debug, PartialEq, Eq)]
pub enum Standing {
    Active,
    Dismissed,
    Gone,
}

/// A refusal that says the review is not there (404).
fn says_gone(line: &str) -> bool {
    line.contains("404") || line.contains("Not Found")
}

/// A refusal that says the review is dismissed already: what was asked is done.
const ALREADY: &str = "dismissed pull request review";

const NODES: &str = "query($owner: String!, $name: String!, $number: Int!) { repository(owner: $owner, name: $name) { pullRequest(number: $number) { reviews(last: 100) { nodes { id databaseId state isMinimized body author { login } } } comments(last: 100) { nodes { id databaseId isMinimized body author { login } } } } } }";

impl GithubPr<'_> {
    fn reviews_path(&self) -> String {
        format!("repos/{}/pulls/{}/reviews", self.repo.repo, self.number)
    }

    pub fn facts(&self) -> Result<Facts, String> {
        let path = format!("repos/{}/pulls/{}", self.repo.repo, self.number);
        let jq = "[.state,.head.sha,.user.login,.base.ref]|@tsv";
        let out = self.github.read(self.repo, &["api", &path, "--jq", jq])?;
        let mut parts = out.trim().split('\t').map(str::to_string);
        let mut next = || parts.next().unwrap_or_default();
        Ok(Facts {
            open: next() == "open",
            head: next(),
            author: next(),
            base: next(),
        })
    }

    /// A review: `event` (REQUEST_CHANGES, COMMENT or APPROVE) with a body and inline comments; `Done` holds the id
    /// GitHub gave it. The body goes up as JSON on stdin: gh's `-f comments[][path]` fields mix up the comments (and
    /// drop fields) when there is more than one.
    pub fn review(&self, event: &str, head: &str, body: &str, inline: &[Inline]) -> Wrote {
        let mut payload = json!({"event": event});
        if !head.is_empty() {
            payload["commit_id"] = head.into();
        }
        if !inline.is_empty() {
            payload["comments"] = inline
                .iter()
                .map(|one| {
                    let text = footer::add(&one.body, footer::INLINE);
                    json!({"path": one.path, "line": one.line, "body": text})
                })
                .collect();
        }
        if !body.is_empty() {
            payload["body"] = footer::add(body, footer::SHORT).into();
        }
        let path = self.reviews_path();
        self.github.write_with_input(
            self.repo,
            &["api", &path, "--jq", ".id", "--input", "-"],
            &payload.to_string(),
        )
    }

    /// The body of a review of ours, replaced.
    pub fn edit_review(&self, id: &str, body: &str) -> Wrote {
        let path = format!("{}/{id}", self.reviews_path());
        let body = format!("body={}", footer::add(body, footer::SHORT));
        self.github
            .write(self.repo, &["api", &path, "-X", "PUT", "-f", &body])
    }

    /// The review as GitHub shows it: active, dismissed (by anyone) or gone.
    pub fn standing(&self, id: &str) -> Result<Standing, String> {
        let path = format!("{}/{id}", self.reviews_path());
        match self
            .github
            .read(self.repo, &["api", &path, "--jq", ".state"])
        {
            Ok(state) if state.trim() == "DISMISSED" => Ok(Standing::Dismissed),
            Ok(_) => Ok(Standing::Active),
            Err(line) if says_gone(&line) => Ok(Standing::Gone),
            Err(line) => Err(line),
        }
    }

    /// True when the review needs no dismissal: it is dismissed (by anyone) or gone, or the PR is merged or closed.
    pub fn review_off(&self, id: &str) -> bool {
        matches!(self.standing(id), Ok(Standing::Dismissed | Standing::Gone))
            || self.facts().is_ok_and(|facts| !facts.open)
    }

    /// The review dismissed. One dismissed already, gone, or on a PR that merged or closed is `Already`: GitHub is asked
    /// first, and a refusal that says dismissed (a person did it between) counts the same.
    pub fn dismiss(&self, id: &str, message: &str) -> Wrote {
        if self.review_off(id) {
            return Wrote::Already;
        }
        let path = format!("{}/{id}/dismissals", self.reviews_path());
        let wrote = self.github.write(
            self.repo,
            &[
                "api",
                &path,
                "-X",
                "PUT",
                "-f",
                "event=DISMISS",
                "-f",
                &format!("message={message}"),
            ],
        );
        match wrote {
            Wrote::Refused(why) if why.0.contains(ALREADY) => Wrote::Already,
            other => other,
        }
    }

    /// Every review of the PR as the REST list gives it (the first 100).
    pub fn reviews(&self) -> Result<Vec<Value>, String> {
        let path = format!("{}?per_page=100", self.reviews_path());
        let out = self.github.read(self.repo, &["api", &path])?;
        serde_json::from_str(&out).map_err(|why| format!("GitHub's reviews: {why}"))
    }

    /// The last 100 reviews and comments of the PR as GraphQL gives them: `{"reviews": {"nodes"}, "comments": {"nodes"}}`.
    pub fn nodes(&self) -> Result<Value, String> {
        let out = self.github.graphql(self.repo, NODES, self.number)?;
        let data: Value =
            serde_json::from_str(&out).map_err(|why| format!("GitHub's reviews: {why}"))?;
        Ok(data["data"]["repository"]["pullRequest"].clone())
    }

    /// Fold a review of ours away (GitHub's "outdated" fold), by its REST id.
    pub fn hide_review(&self, id: &str) -> Result<(), String> {
        let path = format!("{}/{id}", self.reviews_path());
        let node = self
            .github
            .read(self.repo, &["api", &path, "--jq", ".node_id"])?;
        self.github
            .minimize(self.repo, node.trim())
            .landed()
            .map(drop)
    }

    /// How the head `to` stands to the head `from`, GitHub's word for it: "ahead" (only commits added), "identical",
    /// "diverged" (a rebase or a rewrite) or "behind".
    pub fn compare(&self, from: &str, to: &str) -> Result<String, String> {
        let path = format!("repos/{}/compare/{from}...{to}?per_page=1", self.repo.repo);
        self.github
            .read(self.repo, &["api", &path, "--jq", ".status"])
            .map(|status| status.trim().to_string())
    }
}

impl Github {
    /// The comment with this REST id deleted; one gone already (404) is `Already`.
    pub fn delete_comment(&self, repo: &Repo, id: &str) -> Wrote {
        let path = format!("repos/{}/issues/comments/{id}", repo.repo);
        match self.write(repo, &["api", &path, "-X", "DELETE"]) {
            Wrote::Refused(why) if says_gone(&why.0) => Wrote::Already,
            other => other,
        }
    }
}
