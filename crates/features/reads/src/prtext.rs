use prw_core::githost::{Detail, LineComment};
use prw_core::session::Tool;
use prw_types::failure::{usage, Failure};
use prw_types::settings::Repo;
use std::fmt::Write as _;

use crate::arg::Arg;

const DIFF_LINES: usize = 400;

pub(crate) struct PrText<'a> {
    pub(crate) name: &'a str,
    pub(crate) repo: &'a Repo,
    pub(crate) reads: &'a dyn prw_core::githost::GitHost,
    pub(crate) tool: Tool,
}

impl PrText<'_> {
    fn head(&self, pr: &Detail, n: prw_types::PrNumber) -> String {
        format!(
            "{} #{n} · {}\nstate: {} · author: {} · branch: {} → {}\n",
            self.name, pr.title, pr.summary.state, pr.summary.author, pr.head, pr.summary.base,
        )
    }

    fn files(pr: &Detail) -> String {
        let lines: String = pr.files.iter().fold(String::new(), |mut out, file| {
            let _ = writeln!(out, "  {} +{} -{}", file.path, file.added, file.removed);
            out
        });
        format!("\nchanged files:\n{lines}")
    }

    fn checks(pr: &Detail) -> String {
        let failing: Vec<String> = pr
            .checks
            .iter()
            .filter(|check| {
                matches!(
                    check.conclusion.as_str(),
                    "FAILURE" | "TIMED_OUT" | "CANCELLED" | "ERROR" | "ACTION_REQUIRED"
                )
            })
            .map(|check| format!("  failing: {} ({})", check.name, check.conclusion))
            .collect();
        let lines = if failing.is_empty() {
            "  none failing".to_string()
        } else {
            failing.join("\n")
        };
        format!("\nchecks:\n{lines}\n")
    }

    fn detail(&self, n: prw_types::PrNumber) -> Result<Detail, Failure> {
        self.reads
            .detail(self.repo, n)
            .map_err(|e| usage(e.to_string()))
    }

    fn line_comments(&self, n: prw_types::PrNumber) -> Vec<LineComment> {
        self.reads.line_comments(self.repo, n).unwrap_or_default()
    }

    pub(crate) fn pr(&self, n: &str) -> Result<String, Failure> {
        let n = Arg(n).number()?;
        let pr = self.detail(n)?;
        let mut out = self.head(&pr, n);
        let _ = writeln!(out, "\n{}", pr.summary.body.trim());
        out.push_str(&Self::files(&pr));
        out.push_str(&Self::checks(&pr));
        if let Ok(diff) = self.reads.diff(self.repo, n) {
            out.push_str("\ndiff:\n");
            out.push_str(&self.page(&diff, 1, n));
        }
        out.push_str("\ncomments:\n");
        for comment in &pr.comments {
            let _ = writeln!(out, "  {}: {}", comment.by, comment.body.trim());
        }
        for review in pr.reviews.iter().filter(|one| !one.body.is_empty()) {
            let _ = writeln!(
                out,
                "  {} ({}): {}",
                review.by,
                review.state,
                review.body.trim()
            );
        }
        out.push_str("\nthreads:\n");
        for line in self.line_comments(n) {
            let _ = writeln!(
                out,
                "  {}:{} {}: {}",
                line.path,
                line.line,
                line.by,
                line.body.trim()
            );
        }
        Ok(out)
    }

    pub(crate) fn facts(&self, n: &str) -> Result<String, Failure> {
        let n = Arg(n).number()?;
        let pr = self.detail(n)?;
        let mut out = self.head(&pr, n);
        out.push_str(&Self::files(&pr));
        out.push_str(&Self::checks(&pr));
        out.push_str("\nreviews:\n");
        for review in &pr.reviews {
            let _ = writeln!(out, "  {} ({})", review.by, review.state);
        }
        out.push_str("\nthreads:\n");
        for line in self.line_comments(n) {
            let _ = writeln!(out, "  {}:{} {}", line.path, line.line, line.by);
        }
        Ok(out)
    }

    fn page(&self, diff: &str, from: usize, n: prw_types::PrNumber) -> String {
        let name = self.name;
        let lines: Vec<&str> = diff.lines().collect();
        let mut out: String =
            lines
                .iter()
                .skip(from - 1)
                .take(DIFF_LINES)
                .fold(String::new(), |mut out, line| {
                    let _ = writeln!(out, "{line}");
                    out
                });
        let next = from + DIFF_LINES;
        if lines.len() >= next {
            let _ = writeln!(
                out,
                "[cut at {} of {} lines; read the rest with `{} read pr {name} {n} diff {next}`]",
                next - 1,
                lines.len(),
                self.tool.binary()
            );
        } else if from > 1 {
            let _ = writeln!(out, "[end of the diff ({} lines)]", lines.len());
        }
        out
    }

    pub(crate) fn diff(&self, n: &str, from: &str) -> Result<String, Failure> {
        let number = Arg(n).number()?;
        Self::from(from)?;
        let diff = self
            .reads
            .diff(self.repo, number)
            .map_err(|e| usage(e.to_string()))?;
        self.paged(n, from, &diff)
    }

    pub(crate) fn paged(&self, n: &str, from: &str, diff: &str) -> Result<String, Failure> {
        let (n, from) = (Arg(n).number()?, Self::from(from)?);
        let lines = diff.lines().count();
        if from > lines {
            return Err(usage(format!("the diff has {lines} lines")));
        }
        Ok(self.page(diff, from, n))
    }

    pub(crate) fn base(&self, n: &str) -> Result<String, Failure> {
        let n = Arg(n).number()?;
        self.reads
            .facts(self.repo, n)
            .map(|facts| facts.base)
            .map_err(|e| usage(e.to_string()))
    }

    fn from(from: &str) -> Result<usize, Failure> {
        from.parse()
            .ok()
            .filter(|from| *from >= 1)
            .ok_or_else(|| usage(format!("{from:?} is not a line number")))
    }

    pub(crate) fn job(&self, id: &str, file: &str) -> Result<String, Failure> {
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
            return Err(usage(format!("{id:?} is not a job id")));
        }
        let log = self
            .reads
            .job_log(self.repo, id)
            .map_err(|e| usage(e.to_string()))?;
        std::fs::write(file, &log).map_err(|e| usage(format!("{file} was not written ({e})")))?;
        Ok(format!(
            "gh -R {}\n{file}: {} lines\n",
            self.repo.gh_arg(),
            log.lines().count()
        ))
    }
}

#[cfg(test)]
#[path = "tests/prtext.rs"]
mod tests;
