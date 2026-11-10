//! What a chat reads of GitHub and of a repo's code: `read pr`, `read prs`, `read log`, `read code`. Each argument is
//! checked as a name, a number or a path inside the repo before anything runs; a bad one exits 2.
use std::path::Path;
use std::time::Duration;

use prw_core::checkouts;
use prw_core::gh::Gh;
use prw_core::git::{said, Git};
use prw_core::settings::{self, Repo};
use prw_core::wire::{usage, Failure};
use serde_json::Value;

/// The most lines of a page of a PR's diff, of a log and of a search that are shown.
const DIFF_LINES: usize = 400;
const COMMITS: &str = "30";
const FOUND: usize = 200;
const LIMIT: Duration = Duration::from_secs(60);

pub fn repo(state_dir: &Path, name: &str) -> Result<Repo, Failure> {
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
        || name.is_empty()
    {
        return Err(usage(format!("{name:?} is not a repo name")));
    }
    let watched = settings::watched(state_dir);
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

fn number(text: &str) -> Result<&str, Failure> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return Err(usage(format!("{text:?} is not a PR number")));
    }
    Ok(text)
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

fn gh_json(gh: &Gh, repo: &Repo, args: &[&str]) -> Result<String, Failure> {
    let args: Vec<String> = args.iter().map(|one| (*one).to_string()).collect();
    gh.call(repo.host_or_default(), &args, LIMIT)
        .map(|reply| reply.out)
        .map_err(|why| {
            usage(match why {
                prw_core::process::Failed::TimedOut => "GitHub did not answer in time".to_string(),
                prw_core::process::Failed::Said(line) => line,
            })
        })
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

/// `read pr <repo> <n>`: title, state, author, branch, description, changed files with their line counts, the first
/// 400 lines of the diff (the cut names the word for the rest), each comment, review and thread, and the checks failing on it; open or merged.
#[allow(clippy::disallowed_methods)] // stray until github-owner
pub fn pr(state_dir: &Path, name: &str, n: &str) -> Result<String, Failure> {
    let (repo, n) = (repo(state_dir, name)?, number(n)?);
    let gh = Gh::find().map_err(usage)?;
    let full = repo.repo.as_str();
    let fields = "title,state,author,headRefName,baseRefName,body,files,comments,reviews,statusCheckRollup,url";
    let view = gh_json(
        &gh,
        &repo,
        &["pr", "view", n, "--repo", full, "--json", fields],
    )?;
    let pr: Value =
        serde_json::from_str(&view).map_err(|_| usage("GitHub's answer is not JSON"))?;
    let mut out = format!(
        "{} #{n} · {}\nstate: {} · author: {} · branch: {} → {}\n\n{}\n",
        name,
        text(&pr, "title"),
        text(&pr, "state"),
        login(&pr),
        text(&pr, "headRefName"),
        text(&pr, "baseRefName"),
        text(&pr, "body").trim()
    );
    out.push_str("\nchanged files:\n");
    for file in pr["files"].as_array().into_iter().flatten() {
        out.push_str(&format!(
            "  {} +{} -{}\n",
            text(file, "path"),
            file["additions"].as_i64().unwrap_or(0),
            file["deletions"].as_i64().unwrap_or(0)
        ));
    }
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
                "failing: {} ({})",
                text(check, "name"),
                text(check, "conclusion")
            )
        })
        .collect();
    out.push_str(&format!(
        "\nchecks:\n{}\n",
        if failing.is_empty() {
            "  none failing".to_string()
        } else {
            failing
                .iter()
                .map(|one| format!("  {one}"))
                .collect::<Vec<_>>()
                .join("\n")
        }
    ));
    if let Ok(diff) = gh_json(&gh, &repo, &["pr", "diff", n, "--repo", full]) {
        out.push_str("\ndiff:\n");
        out.push_str(&page(&diff, 1, name, n));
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
    let threads = gh_json(
        &gh,
        &repo,
        &["api", &format!("repos/{full}/pulls/{n}/comments")],
    )
    .unwrap_or_default();
    out.push_str("\nthreads:\n");
    for line in serde_json::from_str::<Vec<Value>>(&threads).unwrap_or_default() {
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

/// Lines `from` (1-based) on of `diff`, up to a page; the cut says the word for the next page, the end says it is the end.
fn page(diff: &str, from: usize, name: &str, n: &str) -> String {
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
#[allow(clippy::disallowed_methods)] // stray until github-owner
pub fn pr_diff(state_dir: &Path, name: &str, n: &str, from: &str) -> Result<String, Failure> {
    let (repo, n) = (repo(state_dir, name)?, number(n)?);
    let from: usize = from
        .parse()
        .ok()
        .filter(|from| *from >= 1)
        .ok_or_else(|| usage(format!("{from:?} is not a line number")))?;
    let gh = Gh::find().map_err(usage)?;
    let diff = gh_json(&gh, &repo, &["pr", "diff", n, "--repo", &repo.repo])?;
    let lines = diff.lines().count();
    if from > lines {
        return Err(usage(format!("the diff has {lines} lines")));
    }
    Ok(page(&diff, from, name, n))
}

/// `read pr <repo> <n> range <old> <new>`: what changed between two heads of the PR, fetched here, so a recheck reads
/// only the new commits (`git diff <old>..<new>`).
pub fn pr_range(
    state_dir: &Path,
    name: &str,
    n: &str,
    (old, new): (&str, &str),
) -> Result<String, Failure> {
    let (repo, n) = (repo(state_dir, name)?, number(n)?);
    for sha in [old, new] {
        if sha.is_empty() || !sha.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(usage(format!("{sha:?} is not a commit")));
        }
    }
    let git = Git::find().map_err(usage)?;
    let clone = checkouts::clone_fetch_pr(&git, state_dir, &repo, n).map_err(usage)?;
    git.run(&clone, &["diff", &format!("{old}..{new}")])
        .map_err(|why| usage(said(why)))
}

/// `read pr <repo> <n> file <path>`: one file at the PR's head, fetched here, so a file only the PR has is read.
pub fn pr_file(state_dir: &Path, name: &str, n: &str, path: &str) -> Result<String, Failure> {
    let (repo, n, path) = (repo(state_dir, name)?, number(n)?, inside(path)?);
    let git = Git::find().map_err(usage)?;
    let clone = checkouts::clone_fetch_pr(&git, state_dir, &repo, n).map_err(usage)?;
    let (_, out) = git
        .read(
            &clone,
            &["show", &format!("refs/remotes/pr/{n}:{path}")],
            &[],
        )
        .map_err(|why| usage(said(why)))?;
    Ok(out)
}

/// `read prs [all|<repo>]`: the open PRs of a watched repo, or of all of them.
#[allow(clippy::disallowed_methods)] // stray until github-owner
pub fn prs(state_dir: &Path, which: &str) -> Result<String, Failure> {
    let repos: Vec<Repo> = if which == "all" {
        settings::watched(state_dir)
    } else {
        vec![repo(state_dir, which)?]
    };
    let gh = Gh::find().map_err(usage)?;
    let mut out = String::new();
    for one in repos {
        let listed = gh_json(
            &gh,
            &one,
            &[
                "pr",
                "list",
                "--repo",
                &one.repo,
                "--state",
                "open",
                "--limit",
                "100",
                "--json",
                "number,title,author,headRefName",
            ],
        )?;
        for pr in serde_json::from_str::<Vec<Value>>(&listed).unwrap_or_default() {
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

fn clone_of(state_dir: &Path, name: &str) -> Result<(Git, std::path::PathBuf), Failure> {
    let repo = repo(state_dir, name)?;
    let git = Git::find().map_err(usage)?;
    let clone = checkouts::clone_fetch(&git, state_dir, &repo, &["main"]).map_err(usage)?;
    Ok((git, clone))
}

/// `read log <repo> [<path>]`: origin's main, the last 30 commits, fetched first.
pub fn log(state_dir: &Path, name: &str, path: Option<&str>) -> Result<String, Failure> {
    let (git, clone) = clone_of(state_dir, name)?;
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
        .map(|out| format!("{out}\n"))
        .map_err(|why| usage(said(why)))
}

/// `read code <repo> <pattern>`: a search in the repo's code at main.
pub fn code(state_dir: &Path, name: &str, pattern: &str) -> Result<String, Failure> {
    if pattern.is_empty() || pattern.starts_with('-') {
        return Err(usage(format!("{pattern:?} is not a pattern")));
    }
    let (git, clone) = clone_of(state_dir, name)?;
    let (_, out) = git
        .read(
            &clone,
            &["grep", "-n", "-I", "-e", pattern, "origin/main"],
            &[1],
        )
        .map_err(|why| usage(said(why)))?;
    let lines: Vec<&str> = out.lines().collect();
    let mut shown: String = lines
        .iter()
        .take(FOUND)
        .map(|line| format!("{}\n", line.strip_prefix("origin/main:").unwrap_or(line)))
        .collect();
    if lines.len() > FOUND {
        shown.push_str(&format!("[cut at {FOUND} of {} matches]\n", lines.len()));
    }
    Ok(if shown.is_empty() {
        "no match\n".into()
    } else {
        shown
    })
}

/// `read code <repo> show <path>`: one file there.
pub fn show(state_dir: &Path, name: &str, path: &str) -> Result<String, Failure> {
    let path = inside(path)?;
    let (git, clone) = clone_of(state_dir, name)?;
    let (_, out) = git
        .read(&clone, &["show", &format!("origin/main:{path}")], &[])
        .map_err(|why| usage(said(why)))?;
    Ok(out)
}
