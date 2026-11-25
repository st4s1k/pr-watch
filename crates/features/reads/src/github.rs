//! What a chat reads of GitHub and of a repo's code: `read pr`, `read prs`, `read log`, `read code`, `read job`. Each argument is
//! checked as a name, a number or a path inside the repo before anything runs; a bad one exits 2.

use std::path::Path;

use prw_core::checkouts;
use prw_core::config::Settings;
use prw_core::git::{said, Git};
use prw_core::github::Github;
use prw_core::settings::Repo;
use prw_core::statedir::StateDir;
use prw_core::wire::{usage, Failure};
use serde_json::Value;

/// The most lines of a page of a PR's diff, of a log and of a search that are shown.
const DIFF_LINES: usize = 400;
const COMMITS: &str = "30";
const FOUND: usize = 200;

/// The reads of one watched repo: `name` is as the chat typed it, checked before anything runs.
pub struct GitHubRead<'a> {
    pub state_dir: &'a StateDir,
    pub name: &'a str,
}

fn number(text: &str) -> Result<u64, Failure> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return Err(usage(format!("{text:?} is not a PR number")));
    }
    text.parse()
        .map_err(|_| usage(format!("{text:?} is not a PR number")))
}

/// A path inside the repo: relative, no `..`, plain characters.
fn inside(path: &str) -> Result<&str, Failure> {
    let plain = path
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "-_./ @+".contains(c));
    if path.is_empty()
        || path.starts_with(['/', '-'])
        || path.split('/').any(|part| part == "..")
        || !plain
    {
        return Err(usage(format!("{path:?} is not a path inside the repo")));
    }
    Ok(path)
}

fn text(value: &Value, name: &str) -> String {
    value[name].as_str().unwrap_or("").to_string()
}

fn login(value: &Value) -> String {
    value["author"]["login"]
        .as_str()
        .or_else(|| value["user"]["login"].as_str())
        .unwrap_or("")
        .to_string()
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

    fn head(&self, pr: &Value, n: u64) -> String {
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
        let lines: String = pr["files"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|file| {
                format!(
                    "  {} +{} -{}\n",
                    text(file, "path"),
                    file["additions"].as_i64().unwrap_or(0),
                    file["deletions"].as_i64().unwrap_or(0)
                )
            })
            .collect();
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

    /// `read pr <repo> <n>`: title, state, author, branch, description, changed files with their line counts, the first
    /// 400 lines of the diff (the cut names the word for the rest), each comment, review and thread, and the checks failing on it; open or merged.
    pub fn pr(&self, n: &str) -> Result<String, Failure> {
        let (repo, n) = (self.repo()?, number(n)?);
        let github = Github::find().map_err(|e| usage(e.to_string()))?;
        let on = github.pr(&repo, n);
        let fields = "title,state,author,headRefName,baseRefName,body,files,comments,reviews,statusCheckRollup,url";
        let pr = on.view(fields).map_err(|e| usage(e.to_string()))?;
        let mut out = self.head(&pr, n);
        out.push_str(&format!("\n{}\n", text(&pr, "body").trim()));
        out.push_str(&Self::files(&pr));
        out.push_str(&Self::checks(&pr));
        if let Ok(diff) = on.diff() {
            out.push_str("\ndiff:\n");
            out.push_str(&self.page(&diff, 1, n));
        }
        out.push_str("\ncomments:\n");
        for comment in pr["comments"].as_array().into_iter().flatten() {
            out.push_str(&format!(
                "  {}: {}\n",
                login(comment),
                text(comment, "body").trim()
            ));
        }
        for review in pr["reviews"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|one| !text(one, "body").is_empty())
        {
            out.push_str(&format!(
                "  {} ({}): {}\n",
                login(review),
                text(review, "state"),
                text(review, "body").trim()
            ));
        }
        out.push_str("\nthreads:\n");
        for line in on.line_comments().unwrap_or_default() {
            out.push_str(&format!(
                "  {}:{} {}: {}\n",
                text(&line, "path"),
                line["line"].as_i64().unwrap_or(0),
                login(&line),
                text(&line, "body").trim()
            ));
        }
        Ok(out)
    }

    pub fn facts(&self, n: &str) -> Result<String, Failure> {
        let (repo, n) = (self.repo()?, number(n)?);
        let github = Github::find().map_err(|e| usage(e.to_string()))?;
        let on = github.pr(&repo, n);
        let fields = "title,state,author,headRefName,baseRefName,files,reviews,statusCheckRollup";
        let pr = on.view(fields).map_err(|e| usage(e.to_string()))?;
        let mut out = self.head(&pr, n);
        out.push_str(&Self::files(&pr));
        out.push_str(&Self::checks(&pr));
        out.push_str("\nreviews:\n");
        for review in pr["reviews"].as_array().into_iter().flatten() {
            out.push_str(&format!(
                "  {} ({})\n",
                login(review),
                text(review, "state")
            ));
        }
        out.push_str("\nthreads:\n");
        for line in on.line_comments().unwrap_or_default() {
            out.push_str(&format!(
                "  {}:{} {}\n",
                text(&line, "path"),
                line["line"].as_i64().unwrap_or(0),
                login(&line)
            ));
        }
        Ok(out)
    }

    /// Lines `from` (1-based) on of `diff`, up to a page; the cut says the word for the next page, the end says it is the end.
    fn page(&self, diff: &str, from: usize, n: u64) -> String {
        let name = self.name;
        let lines: Vec<&str> = diff.lines().collect();
        let mut out: String = lines
            .iter()
            .skip(from - 1)
            .take(DIFF_LINES)
            .map(|line| format!("{line}\n"))
            .collect();
        let next = from + DIFF_LINES;
        if lines.len() >= next {
            out.push_str(&format!(
            "[cut at {} of {} lines; read the rest with `prw read pr {name} {n} diff {next}`]\n",
            next - 1,
            lines.len()
        ));
        } else if from > 1 {
            out.push_str(&format!("[end of the diff ({} lines)]\n", lines.len()));
        }
        out
    }

    /// `read pr <repo> <n> diff <from>`: the diff from line `from` on, one page.
    pub fn pr_diff(&self, n: &str, from: &str) -> Result<String, Failure> {
        let (repo, n) = (self.repo()?, number(n)?);
        let from: usize = from
            .parse()
            .ok()
            .filter(|from| *from >= 1)
            .ok_or_else(|| usage(format!("{from:?} is not a line number")))?;
        let diff = Github::find()
            .and_then(|github| github.pr(&repo, n).diff())
            .map_err(|e| usage(e.to_string()))?;
        let lines = diff.lines().count();
        if from > lines {
            return Err(usage(format!("the diff has {lines} lines")));
        }
        Ok(self.page(&diff, from, n))
    }

    /// `read pr <repo> <n> range <old> <new>`: what changed between two heads of the PR, fetched here, so a recheck reads
    /// only the new commits (`git diff <old>..<new>`).
    pub fn pr_range(&self, n: &str, old: &str, new: &str) -> Result<String, Failure> {
        let (repo, n) = (self.repo()?, number(n)?);
        for sha in [old, new] {
            if sha.is_empty() || !sha.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err(usage(format!("{sha:?} is not a commit")));
            }
        }
        let git = Git::find().map_err(usage)?;
        let clone = checkouts::Checkouts::new(self.state_dir)
            .clone_fetch_pr(&git, &repo, n)
            .map_err(usage)?;
        git.run(&clone, &["diff", &format!("{old}..{new}")])
            .map_err(|why| usage(said(why)))
    }

    /// `read pr <repo> <n> file <path>`: one file at the PR's head, fetched here, so a file only the PR has is read.
    pub fn pr_file(&self, n: &str, path: &str) -> Result<String, Failure> {
        let (repo, n, path) = (self.repo()?, number(n)?, inside(path)?);
        let git = Git::find().map_err(usage)?;
        let clone = checkouts::Checkouts::new(self.state_dir)
            .clone_fetch_pr(&git, &repo, n)
            .map_err(usage)?;
        let (_, out) = git
            .read(
                &clone,
                &["show", &format!("refs/remotes/pr/{n}:{path}")],
                &[],
            )
            .map_err(|why| usage(said(why)))?;
        Ok(out)
    }

    /// `read job <repo> <job-id> <file>`: a CI job's log saved to `file` (a rerun gives the same file), then the repo's
    /// full name and the file with its line count, so a log too big to print is read in parts.
    pub fn job(&self, id: &str, file: &str) -> Result<String, Failure> {
        let repo = self.repo()?;
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
            return Err(usage(format!("{id:?} is not a job id")));
        }
        let log = Github::find()
            .and_then(|github| {
                github.read(
                    &repo,
                    &[
                        "api",
                        &format!("repos/{}/actions/jobs/{id}/logs", repo.repo),
                        "--allow-escape-sequences",
                    ],
                )
            })
            .map_err(|e| usage(e.to_string()))?;
        std::fs::write(file, &log).map_err(|e| usage(format!("{file} was not written ({e})")))?;
        Ok(format!(
            "gh -R {}\n{file}: {} lines\n",
            repo.gh_arg(),
            log.lines().count()
        ))
    }

    /// `read prs [all|<repo>]`: the open PRs of a watched repo, or of all of them.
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
        let github = Github::find().map_err(|e| usage(e.to_string()))?;
        let mut out = String::new();
        for one in repos {
            for pr in github.open_prs(&one).map_err(|e| usage(e.to_string()))? {
                out.push_str(&format!(
                    "{} #{} · {} · {} · {}\n",
                    one.name,
                    pr["number"],
                    text(&pr, "title"),
                    login(&pr),
                    text(&pr, "headRefName")
                ));
            }
        }
        Ok(out)
    }

    /// The repo's clone with origin's main fetched, and the repo as settings list it: a log and a search start with its
    /// full name as `gh -R` takes it, so no session guesses it (a review of one repo guessed another's and read the wrong
    /// repo, 2026-11-11).
    fn clone_of(&self) -> Result<(Git, std::path::PathBuf, Repo), Failure> {
        let repo = self.repo()?;
        let git = Git::find().map_err(usage)?;
        let clone = checkouts::Checkouts::new(self.state_dir)
            .clone_fetch(&git, &repo, &["main"])
            .map_err(usage)?;
        Ok((git, clone, repo))
    }

    /// `read log <repo> [<path>]`: the repo's full name, then origin's main, the last 30 commits, fetched first.
    pub fn log(&self, path: Option<&str>) -> Result<String, Failure> {
        let (git, clone, repo) = self.clone_of()?;
        let mut args = vec![
            "log",
            "origin/main",
            "-n",
            COMMITS,
            "--date=short",
            "--format=%h %ad %an %s",
        ];
        if let Some(path) = path {
            args.extend(["--", inside(path)?]);
        }
        git.run(&clone, &args)
            .map(|out| format!("gh -R {}\n{out}\n", repo.gh_arg()))
            .map_err(|why| usage(said(why)))
    }

    /// `read code <repo> <pattern>`: the repo's full name, then a search (an extended regex, `a|b` is either) in its code at main.
    pub fn code(&self, pattern: &str) -> Result<String, Failure> {
        let pattern = pattern_of(pattern)?;
        let (git, clone, repo) = self.clone_of()?;
        let lines = self.grep(&git, &clone, "origin/main", pattern)?;
        Ok(format!("gh -R {}\n{lines}", repo.gh_arg()))
    }

    /// `read pr <repo> <n> grep <pattern>`: a search in the code at the PR's head, fetched here, so a name only the PR
    /// adds is found.
    pub fn pr_grep(&self, n: &str, pattern: &str) -> Result<String, Failure> {
        let (repo, n, pattern) = (self.repo()?, number(n)?, pattern_of(pattern)?);
        let git = Git::find().map_err(usage)?;
        let clone = checkouts::Checkouts::new(self.state_dir)
            .clone_fetch_pr(&git, &repo, n)
            .map_err(usage)?;
        let lines = self.grep(&git, &clone, &format!("refs/remotes/pr/{n}"), pattern)?;
        Ok(format!("gh -R {}\n{lines}", repo.gh_arg()))
    }

    /// `read code <repo> show <path>`: one file there.
    pub fn show(&self, path: &str) -> Result<String, Failure> {
        let path = inside(path)?;
        let (git, clone, _) = self.clone_of()?;
        let (_, out) = git
            .read(&clone, &["show", &format!("origin/main:{path}")], &[])
            .map_err(|why| usage(said(why)))?;
        Ok(out)
    }

    /// The matching lines of `git grep` at `rev`, without the `rev:` prefix, cut at `FOUND`; "no match" when none.
    pub(crate) fn grep(
        &self,
        git: &Git,
        clone: &Path,
        rev: &str,
        pattern: &str,
    ) -> Result<String, Failure> {
        let (_, out) = git
            .read(clone, &["grep", "-n", "-I", "-E", "-e", pattern, rev], &[1])
            .map_err(|why| usage(said(why)))?;
        let prefix = format!("{rev}:");
        let lines: Vec<&str> = out.lines().collect();
        let mut shown: String = lines
            .iter()
            .take(FOUND)
            .map(|line| format!("{}\n", line.strip_prefix(prefix.as_str()).unwrap_or(line)))
            .collect();
        if lines.len() > FOUND {
            shown.push_str(&format!("[cut at {FOUND} of {} matches]\n", lines.len()));
        }
        if shown.is_empty() {
            shown.push_str("no match\n");
        }
        Ok(shown)
    }
}

/// A search pattern: not empty, and not a flag.
fn pattern_of(text: &str) -> Result<&str, Failure> {
    if text.is_empty() || text.starts_with('-') {
        return Err(usage(format!("{text:?} is not a pattern")));
    }
    Ok(text)
}
