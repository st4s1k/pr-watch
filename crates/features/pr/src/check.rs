//! The check as the others see it: who runs it (`Check`), what it tells as it goes (`Progress`) and what it did
//! (`Report`). The app runs it, and the loop of `prw serve` is handed it.
use std::collections::{HashMap, HashSet};

use prw_core::notify::Notice;
use prw_core::wire::Failure;
use serde_json::{json, Value};

use crate::engine::Answer;
use crate::picture::Picture;

/// The one that checks. The loop of `prw serve` gets it from the app and never builds a check itself.
pub trait Check: Send + Sync {
    /// One check of GitHub, now. `progress` hears each step as it ends.
    fn check(&self, progress: &mut dyn FnMut(Progress)) -> Result<Report, Failure>;

    /// A look found GitHub or Claude out of reach, so no check starts. What needs no network still happens.
    fn offline(&self);
}

/// What one check did.
pub struct Report {
    pub repos: usize,
    pub calls: usize,
    pub secs: f64,
    pub names: usize,
    /// Each repo's read: its time and gh calls.
    pub read: Vec<RepoRead>,
    /// The PRs prw keeps of a repo that failed, with why: they were not read.
    pub unread: Vec<(String, u64, String)>,
    /// The repos prw had read before this check.
    pub seen: HashSet<String>,
    pub failed: Vec<(String, String)>,
    /// Each PR read: its answer and its ticket.
    pub prs: Vec<(Answer, String)>,
    /// Every picture this check read, and the picture of each of those PRs kept before it.
    pub found: Vec<Picture>,
    pub before: HashMap<String, Picture>,
    /// The check's last step: the Jira read and the Jira moves.
    pub jira: JiraStep,
    /// Each repo whose main went red or green again.
    pub main: Vec<Notice>,
}

impl Report {
    pub fn json(&self) -> Value {
        json!({
            "repos": self.repos, "calls": self.calls, "seconds": self.secs, "names": self.names,
            "failed": self.failed.iter().map(|(repo, why)| json!({"repo": repo, "why": why})).collect::<Vec<_>>(),
            "jira": {"state": self.jira.state, "summary": self.jira.summary,
                "lines": self.jira.lines.iter().map(|(text, _)| text).collect::<Vec<_>>()},
            "prs": self.prs.iter().map(|(answer, ticket)| {
                let mut pr = answer.json();
                pr["ticket"] = json!(ticket);
                pr
            }).collect::<Vec<_>>(),
        })
    }

    pub fn text(&self) -> String {
        let mut out = String::new();
        for (answer, _) in &self.prs {
            out.push_str(&answer.line());
        }
        for (_, why) in &self.failed {
            out.push_str(&format!("{why}\n"));
        }
        out.push_str(&self.summary());
        out
    }

    /// The check in one line, as the actions log keeps it.
    pub fn summary(&self) -> String {
        format!(
            "check: {} repos, {} PRs, {} calls, {:.1} s\n",
            self.repos,
            self.prs.len(),
            self.calls,
            self.secs
        )
    }
}

/// A step of the check ended.
pub enum Progress<'a> {
    /// GitHub is read, every repo.
    Read { repos: &'a [RepoRead] },
    /// The cards are written.
    Cards { cards: usize },
    /// The switches acted: one line each.
    Act { lines: Vec<Said> },
}

/// One repo's read: when it ran (wall milliseconds), how it came out and its gh calls.
pub struct RepoRead {
    pub name: String,
    pub start: i64,
    pub end: i64,
    pub error: Option<String>,
    pub prs: usize,
    pub calls: Vec<Call>,
}

/// One gh call: its name and when it ran (wall milliseconds).
#[derive(Clone)]
pub struct Call {
    pub name: String,
    pub start: i64,
    pub end: i64,
    pub tries: u32,
}

/// The check's Jira read, its last step: how it went, for the check's steps.
pub struct JiraStep {
    /// `done`, `failed` or `skipped`.
    pub state: &'static str,
    pub summary: String,
    /// What it did, one line each, and whether it is amber.
    pub lines: Vec<Said>,
    pub seconds: f64,
}

impl JiraStep {
    /// A read that did not run, with why.
    pub fn skipped(summary: &str) -> JiraStep {
        JiraStep {
            state: "skipped",
            summary: summary.into(),
            lines: Vec::new(),
            seconds: 0.0,
        }
    }
}

/// The words, and whether they need a look (amber).
pub type Said = (String, bool);
