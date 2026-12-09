use prw_core::prreads::PrReads;
use prw_types::failure::{usage, Failure};
use prw_types::settings::Repo;
use serde_json::Value;
use std::fmt::Write as _;

use crate::arg::Arg;

const DIFF_LINES: usize = 400;

pub(crate) fn text(value: &Value, name: &str) -> String {
    value[name].as_str().unwrap_or("").to_string()
}

pub(crate) fn login(value: &Value) -> String {
    value["author"]["login"]
        .as_str()
        .or_else(|| value["user"]["login"].as_str())
        .unwrap_or("")
        .to_string()
}

pub(crate) struct PrText<'a> {
    pub(crate) name: &'a str,
    pub(crate) repo: &'a Repo,
    pub(crate) reads: &'a dyn PrReads,
}

impl PrText<'_> {
    fn head(&self, pr: &Value, n: prw_types::PrNumber) -> String {
        format!(
            "{} #{n} · {}\nstate: {} · author: {} · branch: {} → {}\n",
            self.name,
            text(pr, "title"),
            text(pr, "state"),
            login(pr),
            text(pr, "headRefName"),
            text(pr, "baseRefName"),
        )
    }

    fn files(pr: &Value) -> String {
        let lines: String =
            pr["files"]
                .as_array()
                .into_iter()
                .flatten()
                .fold(String::new(), |mut out, file| {
                    let _ = writeln!(
                        out,
                        "  {} +{} -{}",
                        text(file, "path"),
                        file["additions"].as_i64().unwrap_or(0),
                        file["deletions"].as_i64().unwrap_or(0)
                    );
                    out
                });
        format!("\nchanged files:\n{lines}")
    }

    fn checks(pr: &Value) -> String {
        let failing: Vec<String> = pr["statusCheckRollup"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|check| {
                [
                    "FAILURE",
                    "TIMED_OUT",
                    "CANCELLED",
                    "ERROR",
                    "ACTION_REQUIRED",
                ]
                .contains(&check["conclusion"].as_str().unwrap_or(""))
            })
            .map(|check| {
                format!(
                    "  failing: {} ({})",
                    text(check, "name"),
                    text(check, "conclusion")
                )
            })
            .collect();
        let lines = if failing.is_empty() {
            "  none failing".to_string()
        } else {
            failing.join("\n")
        };
        format!("\nchecks:\n{lines}\n")
    }

    pub(crate) fn pr(&self, n: &str) -> Result<String, Failure> {
        let n = Arg(n).number()?;
        let fields = "title,state,author,headRefName,baseRefName,body,files,comments,reviews,statusCheckRollup,url";
        let pr = self
            .reads
            .view(self.repo, n, fields)
            .map_err(|e| usage(e.to_string()))?;
        let mut out = self.head(&pr, n);
        let _ = writeln!(out, "\n{}", text(&pr, "body").trim());
        out.push_str(&Self::files(&pr));
        out.push_str(&Self::checks(&pr));
        if let Ok(diff) = self.reads.diff(self.repo, n) {
            out.push_str("\ndiff:\n");
            out.push_str(&self.page(&diff, 1, n));
        }
        out.push_str("\ncomments:\n");
        for comment in pr["comments"].as_array().into_iter().flatten() {
            let _ = writeln!(
                out,
                "  {}: {}",
                login(comment),
                text(comment, "body").trim()
            );
        }
        for review in pr["reviews"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|one| !text(one, "body").is_empty())
        {
            let _ = writeln!(
                out,
                "  {} ({}): {}",
                login(review),
                text(review, "state"),
                text(review, "body").trim()
            );
        }
        out.push_str("\nthreads:\n");
        for line in self.reads.line_comments(self.repo, n).unwrap_or_default() {
            let _ = writeln!(
                out,
                "  {}:{} {}: {}",
                text(&line, "path"),
                line["line"].as_i64().unwrap_or(0),
                login(&line),
                text(&line, "body").trim()
            );
        }
        Ok(out)
    }

    pub(crate) fn facts(&self, n: &str) -> Result<String, Failure> {
        let n = Arg(n).number()?;
        let fields = "title,state,author,headRefName,baseRefName,files,reviews,statusCheckRollup";
        let pr = self
            .reads
            .view(self.repo, n, fields)
            .map_err(|e| usage(e.to_string()))?;
        let mut out = self.head(&pr, n);
        out.push_str(&Self::files(&pr));
        out.push_str(&Self::checks(&pr));
        out.push_str("\nreviews:\n");
        for review in pr["reviews"].as_array().into_iter().flatten() {
            let _ = writeln!(out, "  {} ({})", login(review), text(review, "state"));
        }
        out.push_str("\nthreads:\n");
        for line in self.reads.line_comments(self.repo, n).unwrap_or_default() {
            let _ = writeln!(
                out,
                "  {}:{} {}",
                text(&line, "path"),
                line["line"].as_i64().unwrap_or(0),
                login(&line)
            );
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
                "[cut at {} of {} lines; read the rest with `prw read pr {name} {n} diff {next}`]",
                next - 1,
                lines.len()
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
