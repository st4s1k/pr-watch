//! A ticket's first PR, on its build session's staged word (`prw pr-staged <KEY>`). The session stages its change in the
//! ticket's folder and writes a commit message file, a title and a description file; PR Watch makes the branch (named
//! after the key) from the base the plan names, commits, pushes the branch and opens the PR, ready for review and never a
//! draft. A session never runs git switch, git commit or git push. A second word opens no second PR. A part of the
//! ticket in another repo (`prw pr-staged <KEY>@<repo>`, `parts.rs`) does the same in its own repo, with no step of its
//! own and its base in `notes-<repo>.md`.
use std::path::{Path, PathBuf};
use std::time::Duration;

use prw_core::gh::{Failed, Gh};
use prw_core::git::{said, Git};
use prw_core::store::Connection;
use prw_core::table::Registry;
use prw_core::{log, paths, settings};

use crate::ticket::Ticket;
use crate::{prs, words, work};

const LIMIT: Duration = Duration::from_secs(60);

/// What the session wrote: the PR's title, the commit message's file and the description's file.
pub struct Given<'a> {
    pub title: &'a str,
    pub message_file: &'a str,
    pub body_file: &'a str,
}

/// The base the plan names, in its `Base:` line (`Base: main, nothing it needs is only in an open PR`); a part names
/// its own in its notes.
fn base_named(state_dir: &Path, key: &str) -> Option<String> {
    let file = match key.split_once('@') {
        Some((_, repo)) => format!("notes-{repo}.md"),
        None => "plan.md".into(),
    };
    let plan = std::fs::read_to_string(paths::ticket_work(state_dir, key).join(file)).ok()?;
    let line = plan
        .lines()
        .find_map(|line| line.trim().strip_prefix("Base:"))?;
    let word = line
        .split(|c: char| c.is_whitespace() || c == ',')
        .find(|word| !word.is_empty())?
        .trim_matches(['`', '"', '\'']);
    Some(word.strip_prefix("origin/").unwrap_or(word).to_string())
}

/// The title with the ticket's key in it: the PR is found for its ticket by the key.
fn titled(key: &str, title: &str) -> String {
    if title.to_lowercase().contains(&key.to_lowercase()) {
        title.trim().to_string()
    } else {
        format!("[{key}] {}", title.trim())
    }
}

fn file(path: &str, what: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(path);
    if path.is_file() {
        Ok(path)
    } else {
        Err(format!("{what} {} is not a file", path.display()))
    }
}

/// The PR already open for `key` in `repo` (any repo when none is given), as `<repo>#<number>`.
pub(crate) fn open_one(conn: &Connection, key: &str, repo: &str) -> Option<String> {
    prs::by_ticket(conn)
        .get(key)?
        .iter()
        .find(|pr| (repo.is_empty() || pr.repo == repo) && pr.open())
        .map(prs::Pr::key)
}

/// The branch is made from the base in the folder, the staged change committed on it: nothing is lost when the base
/// moves the folder's head. A branch made and committed by an earlier word that failed later is taken as it is.
fn commit(
    git: &Git,
    folder: &Path,
    (branch, base): (&str, &str),
    message: &Path,
) -> Result<(), String> {
    let broken = |why| said(why);
    git.run(folder, &["fetch", "--quiet", "origin"])
        .map_err(broken)?;
    let target = format!("origin/{base}");
    let to = git
        .run(folder, &["rev-parse", "--verify", "--quiet", &target])
        .map_err(|_| {
            format!(
                "the base {base} is not on origin: name a branch there in the plan's `Base:` line"
            )
        })?;
    let staged = git.run(folder, &["diff", "--cached", "--quiet"]).is_err();
    let ahead = git
        .run(folder, &["rev-list", "--count", &format!("{target}..HEAD")])
        .map_or(0, |count| count.parse::<u32>().unwrap_or(0));
    if !staged && ahead == 0 {
        return Err(format!(
            "nothing is staged in {}: `git add` the change first",
            folder.display()
        ));
    }
    let on = git
        .run(folder, &["rev-parse", "--abbrev-ref", "HEAD"])
        .unwrap_or_default();
    if on != branch {
        // the staged change goes with the folder to the branch, even when the base is somewhere else than its head
        let head = git.run(folder, &["rev-parse", "HEAD"]).map_err(broken)?;
        let carry = staged && head != to;
        if carry {
            git.run(folder, &["stash", "push", "--quiet"])
                .map_err(broken)?;
        }
        git.run(
            folder,
            &["checkout", "--quiet", "--no-track", "-B", branch, &target],
        )
        .map_err(broken)?;
        if carry {
            git.run(folder, &["stash", "pop", "--quiet", "--index"])
                .map_err(|why| {
                    format!("the staged change does not fit on {base}: {}", said(why))
                })?;
        }
    }
    if staged {
        let message = message.to_string_lossy();
        git.run(folder, &["commit", "--quiet", "-F", &message])
            .map_err(broken)?;
    }
    Ok(())
}

/// `gh pr create` for the branch, ready for review: the PR's address.
#[allow(clippy::disallowed_methods)] // stray until github-owner
fn create(
    watched: &settings::Repo,
    (branch, base): (&str, &str),
    title: &str,
    body: &Path,
) -> Result<String, String> {
    let gh = Gh::find()?;
    let args: Vec<String> = [
        "pr",
        "create",
        "--repo",
        &watched.repo,
        "--base",
        base,
        "--head",
        branch,
        "--title",
        title,
        "--body-file",
        &body.to_string_lossy(),
    ]
    .map(String::from)
    .to_vec();
    let reply = gh
        .call(&watched.host, &args, LIMIT)
        .map_err(|failed| match failed {
            Failed::TimedOut => "GitHub did not answer: say the word again".to_string(),
            Failed::Said(why) => why,
        })?;
    Ok(reply
        .out
        .lines()
        .last()
        .unwrap_or_default()
        .trim()
        .to_string())
}

/// The address of the open PR on `branch` that GitHub has, when the check has not shown it yet.
#[allow(clippy::disallowed_methods)] // stray until github-owner
fn listed(watched: &settings::Repo, branch: &str) -> Result<Option<String>, String> {
    let gh = Gh::find()?;
    let args: Vec<String> = [
        "pr",
        "list",
        "--repo",
        &watched.repo,
        "--head",
        branch,
        "--state",
        "open",
        "--json",
        "url",
        "--jq",
        ".[0].url // empty",
    ]
    .map(String::from)
    .to_vec();
    let reply = gh
        .call(&watched.host, &args, LIMIT)
        .map_err(|failed| match failed {
            Failed::TimedOut => "GitHub did not answer: say the word again".to_string(),
            Failed::Said(why) => why,
        })?;
    Ok(Some(reply.out.trim().to_string()).filter(|url| !url.is_empty()))
}

/// The first PR of `key` (a ticket, or a part `<KEY>@<repo>`), opened: its address. Where the PR is open already it
/// opens none.
pub fn open(
    state_dir: &Path,
    reg: &Registry,
    conn: &mut Connection,
    (key, session): (&str, &str),
    given: &Given,
    now: i64,
) -> Result<String, String> {
    let ticket = paths::ticket_of(key);
    let part = ticket != key;
    let step = Ticket::of(conn, ticket).kept_state().map(String::from);
    let Some(here) = work::work_of(conn, key).filter(|here| !here.repo.is_empty()) else {
        return Err(format!(
            "{key} has no repo and no folder yet: nothing to open a PR from"
        ));
    };
    let open = open_one(conn, ticket, &here.repo);
    // a PR really open is what a second word meets; a ticket on pr with none (its step said before the PR) gets it
    if let Some(pr) = open {
        if part || step.as_deref() == Some("pr") {
            return Ok(format!("{key}: {pr} is open, no second PR"));
        }
    }
    if !part {
        match step.as_deref() {
            Some("pr" | "test") => {}
            other => {
                return Err(format!(
                    "{key} is in {}: say `prw step {key} test` first",
                    other.unwrap_or("no step")
                ))
            }
        }
    }
    if given.title.trim().is_empty() {
        return Err("the PR needs a title: --title \"<summary>\"".into());
    }
    let (message, body) = (
        file(given.message_file, "the commit message")?,
        file(given.body_file, "the description")?,
    );
    let watched = settings::repo(state_dir, &here.repo)
        .ok_or_else(|| format!("{} is not one of your repos", here.repo))?;
    // on pr with no PR in the table: the PR of an earlier word may be there before the check shows it
    if step.as_deref() == Some("pr") {
        if let Some(url) = listed(&watched, paths::ticket_of(key))? {
            return Ok(format!("{key}: {url} is open, no second PR"));
        }
    }
    let folder = PathBuf::from(&here.folder);
    if !folder.join(".git").exists() {
        return Err(format!(
            "{} is no worktree of {}",
            folder.display(),
            here.repo
        ));
    }
    let git = Git::find()?;
    let base = base_named(state_dir, key).unwrap_or_else(|| {
        git.run(
            &folder,
            &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"],
        )
        .map(|head| head.trim_start_matches("origin/").to_string())
        .unwrap_or_else(|_| "main".into())
    });
    let branch = ticket.to_string();
    commit(&git, &folder, (&branch, &base), &message)?;
    git.run(
        &folder,
        &[
            "push",
            "--quiet",
            "-u",
            "origin",
            &format!("{branch}:{branch}"),
        ],
    )
    .map_err(|why| {
        format!(
            "the push of {branch} failed, say the word again: {}",
            said(why)
        )
    })?;
    let address = create(
        &watched,
        (&branch, &base),
        &titled(ticket, given.title),
        &body,
    )?;
    // the PR's own fix session works in a worktree of its own: this one lets go of the branch
    let _ = git.run(&folder, &["checkout", "--quiet", "--detach"]);
    if !part && step.as_deref() != Some("pr") {
        words::reached(reg, conn, session, (key, "pr"), now)?;
    }
    log::action(&format!("tickets: {key}: PR opened {address}"));
    Ok(format!("{key}: PR opened {address}"))
}
