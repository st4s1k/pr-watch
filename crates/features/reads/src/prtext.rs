use prw_core::githost::{Check, Detail, LineComment, RunFilter};
use prw_core::session::Tool;
use prw_types::failure::{usage, Failure};
use prw_types::settings::Repo;
use std::time::Duration;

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
        let mut out = format!(
            "{} #{n} · {}\nstate: {} · author: {} · branch: {} → {}\n",
            self.name, pr.title, pr.summary.state, pr.summary.author, pr.head, pr.summary.base,
        );
        let mut meta = Vec::new();
        if !pr.head_oid.is_empty() {
            meta.push(format!("head: {}", pr.head_oid));
        }
        if !pr.merge_state.is_empty() {
            meta.push(format!("merge: {}", pr.merge_state));
        }
        if pr.draft {
            meta.push("draft".to_string());
        }
        if let Some(merged_at) = &pr.merged_at {
            meta.push(format!("merged: {merged_at}"));
        }
        if !meta.is_empty() {
            out.push_str(&meta.join(" · "));
            out.push('\n');
        }
        if !pr.url.is_empty() {
            out.push_str("url: ");
            out.push_str(&pr.url);
            out.push('\n');
        }
        out
    }

    fn files(pr: &Detail) -> String {
        let lines: String = pr.files.iter().fold(String::new(), |mut out, file| {
            let line = format!("  {} +{} -{}\n", file.path, file.added, file.removed);
            out.push_str(&line);
            out
        });
        let listed = pr.files.len() as u64;
        let cut = if pr.files_counted > listed {
            format!(
                "  [the first {listed} of {} files; the diff has them all]\n",
                pr.files_counted
            )
        } else {
            String::new()
        };
        format!("\nchanged files:\n{lines}{cut}")
    }

    fn failing_checks(pr: &Detail) -> String {
        let failing: Vec<String> = pr
            .checks
            .iter()
            .filter(|check| Check::is_red(&check.conclusion))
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

    fn line_comments(
        &self,
        n: prw_types::PrNumber,
    ) -> Result<Vec<LineComment>, prw_core::HostError> {
        self.reads.line_comments(self.repo, n)
    }

    pub(crate) fn pr(&self, n: &str) -> Result<(String, Vec<u64>), Failure> {
        let n = Arg(n).number()?;
        let pr = self.detail(n)?;
        let lines = self.line_comments(n);
        let mut out = self.head(&pr, n);
        out.push('\n');
        out.push_str(pr.summary.body.trim());
        out.push('\n');
        out.push_str(&Self::files(&pr));
        out.push_str(&Self::failing_checks(&pr));
        out.push_str("\ndiff:\n");
        match self.reads.diff(self.repo, n) {
            Ok(diff) => out.push_str(&self.page(&diff, 1, n)),
            Err(why) => {
                let line = format!(
                    "  the diff was not read: {why}\n  read a changed file with `{} read pr {} {n} file <path>`\n",
                    self.tool.binary(),
                    self.name
                );
                out.push_str(&line);
            }
        }
        out.push_str("\ncomments:\n");
        for comment in &pr.comments {
            let line = format!(
                "  {}{}: {}\n",
                Self::id_prefix(comment.id),
                comment.by,
                comment.body.trim()
            );
            out.push_str(&line);
        }
        let reviews: Vec<_> = pr
            .reviews
            .iter()
            .filter(|one| !one.body.is_empty())
            .collect();
        for review in &reviews {
            let line = format!(
                "  {}{} ({}): {}\n",
                Self::id_prefix(review.id),
                review.by,
                review.state,
                review.body.trim()
            );
            out.push_str(&line);
        }
        out.push_str("\nthreads:\n");
        match &lines {
            Ok(lines) => {
                for line in lines {
                    let entry = format!(
                        "  {}{}:{} {}: {}\n",
                        Self::id_prefix(line.id),
                        line.path,
                        line.line,
                        line.by,
                        line.body.trim()
                    );
                    out.push_str(&entry);
                }
            }
            Err(why) => {
                let line = format!("  the line comments were not read: {why}\n");
                out.push_str(&line);
            }
        }
        let words = pr
            .comments
            .iter()
            .map(|one| one.id)
            .chain(reviews.iter().map(|one| one.id))
            .chain(lines.iter().flatten().map(|line| line.id))
            .collect();
        Ok((out, words))
    }

    pub(crate) fn facts(&self, n: &str) -> Result<String, Failure> {
        let n = Arg(n).number()?;
        let pr = self.detail(n)?;
        let mut out = self.head(&pr, n);
        out.push_str(&Self::files(&pr));
        out.push_str(&Self::failing_checks(&pr));
        out.push_str("\nreviews:\n");
        for review in &pr.reviews {
            let line = format!("  {} ({})\n", review.by, review.state);
            out.push_str(&line);
        }
        out.push_str("\nthreads:\n");
        match self.line_comments(n) {
            Ok(lines) => {
                for line in lines {
                    let entry = format!("  {}:{} {}\n", line.path, line.line, line.by);
                    out.push_str(&entry);
                }
            }
            Err(why) => {
                let line = format!("  the line comments were not read: {why}\n");
                out.push_str(&line);
            }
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
                    out.push_str(line);
                    out.push('\n');
                    out
                });
        let next = from + DIFF_LINES;
        if lines.len() >= next {
            let cut = format!(
                "[cut at {} of {} lines; read the rest with `{} read pr {name} {n} diff {next}`]\n",
                next - 1,
                lines.len(),
                self.tool.binary()
            );
            out.push_str(&cut);
        } else if from > 1 {
            let end = format!("[end of the diff ({} lines)]\n", lines.len());
            out.push_str(&end);
        }
        out
    }

    pub(crate) fn diff(&self, n: &str, from: Option<&str>) -> Result<String, Failure> {
        let number = Arg(n).number()?;
        if let Some(from) = from {
            Self::from(from)?;
        }
        let diff = self
            .reads
            .diff(self.repo, number)
            .map_err(|e| usage(e.to_string()))?;
        match from {
            Some(from) => self.paged(n, from, &diff),
            None => Ok(diff),
        }
    }

    pub(crate) fn checks(
        &self,
        n: &str,
        required: bool,
        watch: bool,
        poll_interval: Duration,
    ) -> Result<String, Failure> {
        let n = Arg(n).number()?;
        let mut pr = self.detail(n)?;
        if watch {
            for _ in 1..20 {
                let pending = pr
                    .checks
                    .iter()
                    .filter(|check| !required || check.required)
                    .any(|check| check.conclusion.is_empty() || is_pending(&check.conclusion));
                if !pending {
                    break;
                }
                if !poll_interval.is_zero() {
                    std::thread::sleep(poll_interval);
                }
                pr = self.detail(n)?;
            }
        }
        let mut out = String::new();
        for check in pr.checks.iter().filter(|check| !required || check.required) {
            let state = if check.conclusion.is_empty() {
                check.status.as_str()
            } else {
                check.conclusion.as_str()
            };
            let req = if check.required { " (required)" } else { "" };
            let url = if check.url.is_empty() {
                String::new()
            } else {
                format!(" · {}", check.url)
            };
            let line = format!("{}: {state}{req}{url}\n", check.name);
            out.push_str(&line);
        }
        if out.is_empty() {
            out.push_str("none\n");
        }
        Ok(out)
    }

    pub(crate) fn runs(&self, filter: &RunFilter) -> Result<String, Failure> {
        let runs = self
            .reads
            .workflow_runs(self.repo, filter)
            .map_err(|e| usage(e.to_string()))?;
        let mut out = String::new();
        for run in runs {
            let result = if run.conclusion.is_empty() {
                run.status.as_str()
            } else {
                run.conclusion.as_str()
            };
            let line = format!(
                "{} · {} · {result} · attempt {} · {} · {} · {}\n",
                run.id, run.name, run.attempt, run.event, run.head_sha, run.base_sha
            );
            out.push_str(&line);
        }
        if out.is_empty() {
            out.push_str("none\n");
        }
        Ok(out)
    }

    pub(crate) fn run_jobs(&self, run: &str, attempt: Option<u32>) -> Result<String, Failure> {
        Self::run_id(run)?;
        let jobs = self
            .reads
            .run_jobs(self.repo, run, attempt)
            .map_err(|e| usage(e.to_string()))?;
        let mut out = String::new();
        for job in jobs {
            let line = format!(
                "{} · {} · {} · attempt {}\n",
                job.id,
                job.name,
                job.result(),
                job.attempt
            );
            out.push_str(&line);
        }
        if out.is_empty() {
            out.push_str("none\n");
        }
        Ok(out)
    }

    pub(crate) fn run_log(&self, run: &str, file: &str) -> Result<String, Failure> {
        Self::run_id(run)?;
        let jobs = self
            .reads
            .run_jobs(self.repo, run, None)
            .map_err(|e| usage(e.to_string()))?;
        if jobs.is_empty() {
            return Err(usage(format!("run {run} has no jobs: no log written")));
        }
        let failed: Vec<_> = jobs
            .iter()
            .filter(|job| {
                matches!(
                    job.conclusion.as_str(),
                    "FAILURE" | "TIMED_OUT" | "failure" | "timed_out"
                )
            })
            .collect();
        if failed.is_empty() {
            let results: Vec<_> = jobs
                .iter()
                .map(|job| format!("{}: {}", job.name, job.result()))
                .collect();
            return Err(usage(format!(
                "run {run} has no failed or timed-out job ({}): no log written",
                results.join(", ")
            )));
        }
        let mut combined = String::new();
        for job in failed {
            let log = self
                .reads
                .job_log(self.repo, &job.id)
                .map_err(|e| usage(e.to_string()))?;
            let header = format!("=== {} ({})\n", job.name, job.id);
            combined.push_str(&header);
            combined.push_str(&log);
            if !log.ends_with('\n') {
                combined.push('\n');
            }
        }
        std::fs::write(file, &combined)
            .map_err(|e| usage(format!("{file} was not written ({e})")))?;
        Ok(format!("{file}: {} lines\n", combined.lines().count()))
    }

    pub(crate) fn comments(&self, n: &str) -> Result<String, Failure> {
        let n = Arg(n).number()?;
        let lines = self
            .reads
            .line_comments(self.repo, n)
            .map_err(|e| usage(format!("the line comments were not read: {e}")))?;
        Ok(Self::format_comments(&lines))
    }

    pub(crate) fn repo_comments(&self, page: u32) -> Result<String, Failure> {
        let lines = self
            .reads
            .repo_comments(self.repo, page)
            .map_err(|e| usage(e.to_string()))?;
        Ok(Self::format_comments(&lines))
    }

    fn id_prefix(id: u64) -> String {
        if id == 0 {
            String::new()
        } else {
            format!("[{id}] ")
        }
    }

    fn format_comments(lines: &[LineComment]) -> String {
        let mut out = String::new();
        for line in lines {
            let body: String = line.body.trim().chars().take(300).collect();
            let entry = format!(
                "{}{}:{} {}: {body}\n",
                Self::id_prefix(line.id),
                line.path,
                line.line,
                line.by
            );
            out.push_str(&entry);
        }
        if out.is_empty() {
            out.push_str("none\n");
        }
        out
    }

    fn run_id(id: &str) -> Result<(), Failure> {
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
            return Err(usage(format!("{id:?} is not a run id")));
        }
        Ok(())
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
            "{}\n{file}: {} lines\n",
            self.repo.gh_arg(),
            log.lines().count()
        ))
    }
}

fn is_pending(state: &str) -> bool {
    matches!(
        state,
        "QUEUED" | "IN_PROGRESS" | "PENDING" | "WAITING" | "REQUESTED" | "EXPECTED"
    )
}

#[cfg(test)]
#[path = "tests/prtext.rs"]
mod tests;
