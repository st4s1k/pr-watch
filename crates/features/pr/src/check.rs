use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use prw_core::notify::Notice;
use prw_types::failure::Failure;
use serde_json::{json, Value};

use crate::engine::{Answer, Waits};
use crate::picture::Picture;

pub trait Check: Send + Sync {
    fn check(&self, progress: &mut dyn FnMut(Progress)) -> Result<Report, Failure>;

    fn offline(&self);
}

pub struct Report {
    pub repos: usize,
    pub calls: usize,
    pub names: usize,
    pub read: Vec<RepoRead>,
    pub unread: Vec<(String, prw_types::PrNumber, String)>,
    pub seen: HashSet<String>,
    pub failed: Vec<(String, String)>,
    pub slow: Vec<(String, String)>,
    pub stuck: Vec<(String, String)>,
    pub worked: Vec<String>,
    pub prs: Vec<(Answer, String)>,
    pub found: Vec<Picture>,
    pub before: HashMap<String, Picture>,
    pub jira: JiraStep,
    pub slack: JiraStep,
    pub main: Vec<Notice>,
    pub gone_servers: Vec<String>,
}

impl Report {
    pub fn json(&self) -> Value {
        json!({
            "repos": self.repos, "calls": self.calls, "names": self.names,
            "failed": self.failed.iter().map(|(repo, why)| json!({"repo": repo, "why": why})).collect::<Vec<_>>(),
            "slow": self.slow.iter().map(|(repo, why)| json!({"repo": repo, "why": why})).collect::<Vec<_>>(),
            "jira": {"state": self.jira.state, "summary": self.jira.summary,
                "lines": self.jira.lines.iter().map(|(text, _)| text).collect::<Vec<_>>()},
            "slack": {"state": self.slack.state, "summary": self.slack.summary,
                "lines": self.slack.lines.iter().map(|(text, _)| text).collect::<Vec<_>>()},
            "prs": self.prs.iter().map(|(answer, ticket)| {
                let mut pr = answer.json();
                pr["ticket"] = json!(ticket);
                pr
            }).collect::<Vec<_>>(),
        })
    }

    pub fn again(&self) -> bool {
        self.prs
            .iter()
            .any(|(answer, _)| answer.waits == Waits::SecondCheck)
    }

    pub fn text(&self) -> String {
        let mut out = String::new();
        for (answer, _) in &self.prs {
            out.push_str(&answer.line());
        }
        for (_, why) in &self.failed {
            let _ = writeln!(out, "{why}");
        }
        out.push_str(&self.summary());
        out
    }

    pub fn summary(&self) -> String {
        format!(
            "check: {} repos, {} PRs, {} calls\n",
            self.repos,
            self.prs.len(),
            self.calls
        )
    }
}

pub enum Progress<'a> {
    JiraStarted,
    Read { repos: &'a [RepoRead] },
    Act { lines: Vec<Said> },
}

pub struct RepoRead {
    pub name: String,
    pub start: i64,
    pub end: i64,
    pub error: Option<String>,
    pub skipped: Option<String>,
    pub network: bool,
    pub prs: usize,
    pub calls: Vec<Call>,
}

#[derive(Clone)]
pub struct Call {
    pub name: String,
    pub start: i64,
    pub end: i64,
    pub tries: u32,
}

pub struct JiraStep {
    pub state: &'static str,
    pub summary: String,
    pub lines: Vec<Said>,
    pub seconds: f64,
}

impl JiraStep {
    pub fn skipped(summary: &str) -> JiraStep {
        JiraStep {
            state: "skipped",
            summary: summary.into(),
            lines: Vec::new(),
            seconds: 0.0,
        }
    }
}

pub type Said = (String, bool);
