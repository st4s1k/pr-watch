use super::holds::iso;
use super::kept::{mark, Mark};
use super::Kept;
use crate::error::IoAt;
use crate::Error;
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::process::Command;

thread_local! {
    static RUNS: Cell<usize> = const { Cell::new(0) };
}

pub(crate) fn runs() -> usize {
    RUNS.with(Cell::get)
}

pub struct Commit {
    pub queue: String,
    pub at: jiff::Timestamp,
    pub title: String,
    pub sha: String,
    pub file: String,
}

pub(crate) fn git(repo: &Path, args: &[&str], what: &str) -> Result<String, Error> {
    RUNS.with(|r| r.set(r.get() + 1));
    let out = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .output()
        .at(format!("{what} failed"))?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
    }
    let said = String::from_utf8_lossy(&out.stderr);
    Err(Error::Failed(format!(
        "{what} failed: {}",
        said.lines().next().unwrap_or("no reason given")
    )))
}

fn subject(s: &str) -> Option<(&str, &str)> {
    let (is_part, rest) = s
        .strip_prefix("done: ")
        .map(|r| (false, r))
        .or_else(|| s.strip_prefix("part: ").map(|r| (true, r)))?;
    let named = rest.strip_suffix(')').and_then(|r| r.rsplit_once(" ("));
    let (title, sha) = named
        .filter(|(_, sha)| {
            (7..=40).contains(&sha.len())
                && sha.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        })
        .unwrap_or((rest, ""));
    if title.is_empty() || (is_part && sha.is_empty()) {
        return None;
    }
    Some((title, sha))
}

pub(crate) fn in_lane(path: &str, id: &str) -> bool {
    path.strip_prefix("done/")
        .unwrap_or(path)
        .strip_prefix(id)
        .is_some_and(|r| r.starts_with('/'))
}

fn has_ref(repo: &Path, full_ref: &str) -> bool {
    let Some(dir) = common_dir(repo) else {
        return false;
    };
    if dir.join(full_ref).is_file() {
        return true;
    }
    let needle = format!(" {full_ref}");
    std::fs::read_to_string(dir.join("packed-refs"))
        .is_ok_and(|text| text.lines().any(|line| line.ends_with(&needle)))
}

pub fn queue_commits(kept: &mut Kept, repo: &Path) -> Result<Vec<Commit>, Error> {
    let mut args = vec!["log", "queue"];
    if has_ref(repo, "refs/remotes/queue/queue") {
        args.push("queue/queue");
    } else if has_ref(repo, "refs/remotes/origin/queue") {
        args.push("origin/queue");
    }
    args.extend(["--name-only", "--format=%x00%H%x09%cI%x09%s"]);
    let log = kept_git(kept, repo, QUEUE, &args, "git log of the queue branch")?;
    let mut out = vec![];
    for record in log.split('\0').skip(1) {
        let mut lines = record.lines();
        let mut head = lines.next().unwrap_or("").splitn(3, '\t');
        let (queue, time, said) = (
            head.next().unwrap_or(""),
            head.next().unwrap_or(""),
            head.next().unwrap_or(""),
        );
        let Some((title, sha)) = subject(said) else {
            continue;
        };
        let at = time.parse::<jiff::Timestamp>().map_err(|_| {
            Error::Unread(format!(
                "the time of {sha}'s commit does not read: \"{time}\""
            ))
        })?;
        let file = lines
            .find(|l| {
                std::path::Path::new(l)
                    .extension()
                    .is_some_and(|e| e == "json")
            })
            .unwrap_or("")
            .to_string();
        out.push(Commit {
            queue: queue.to_string(),
            at,
            title: title.to_string(),
            sha: sha.to_string(),
            file,
        });
    }
    Ok(out)
}

pub struct Live {
    pub sha: String,
    pub subject: String,
    pub at: jiff::Timestamp,
}

pub fn live_on_main(
    kept: &mut Kept,
    repo: &Path,
    since: jiff::Timestamp,
) -> Result<Vec<Live>, Error> {
    let since = format!("--since={since}");
    let log = kept_git(
        kept,
        repo,
        MAIN,
        &[
            "log",
            "--first-parent",
            "--format=%H%x09%cI%x09%D%x09%s",
            "origin/main",
            &since,
        ],
        "git log of main",
    )?;
    let mut live = vec![];
    let mut release = false;
    for line in log.lines() {
        let mut part = line.split('\t');
        let (sha, time, refs) = (
            part.next().unwrap_or(""),
            part.next().unwrap_or(""),
            part.next().unwrap_or(""),
        );
        let subject = part.next().unwrap_or("");
        if refs.split(", ").any(|r| {
            r.strip_prefix("tag: v")
                .is_some_and(|t| t.starts_with(|c: char| c.is_ascii_digit()))
        }) {
            release = true;
        }
        if let (Some(at), true, false) = (iso(time), release, sha.is_empty()) {
            live.push(Live {
                sha: sha.to_string(),
                subject: subject.to_string(),
                at,
            });
        }
    }
    Ok(live)
}

fn sonar_word(message: &str) -> Option<String> {
    let whole = |c: char| c.is_alphanumeric() || c == '_';
    message.lines().find_map(|line| {
        let rest = line.strip_prefix("Sonar: ")?;
        let first: String = rest.chars().take_while(|c| whole(*c)).collect();
        let after = rest[first.len()..].strip_prefix(" fixed");
        match first.as_str() {
            "clean" | "skipped" => Some(first),
            n if !n.is_empty()
                && n.bytes().all(|b| b.is_ascii_digit())
                && after.is_some_and(|a| !a.starts_with(whole)) =>
            {
                Some(format!("{n} fixed"))
            }
            _ => None,
        }
    })
}

pub fn sonar_words(
    kept: &mut Kept,
    repo: &Path,
    shas: &[&str],
) -> Result<Vec<(String, String)>, Error> {
    let mut args = vec![
        "log",
        "--no-walk=unsorted",
        "--ignore-missing",
        "-s",
        "--format=%x00%H%n%B",
    ];
    args.extend(shas);
    let log = kept_git(kept, repo, MAIN, &args, "git log for the Sonar words")?;
    let mut words = vec![];
    for record in log.split('\0').skip(1) {
        let (full, message) = record.split_once('\n').unwrap_or((record, ""));
        let Some(word) = sonar_word(message) else {
            continue;
        };
        words.extend(
            shas.iter()
                .filter(|s| full.starts_with(**s))
                .map(|s| (s.to_string(), word.clone())),
        );
    }
    Ok(words)
}

fn common_dir(repo: &Path) -> Option<PathBuf> {
    let dot = repo.join(".git");
    if dot.is_dir() {
        return Some(dot);
    }
    let text = std::fs::read_to_string(&dot).ok()?;
    let dir = repo.join(
        text.lines()
            .find_map(|l| l.strip_prefix("gitdir: "))?
            .trim(),
    );
    Some(match std::fs::read_to_string(dir.join("commondir")) {
        Ok(common) => dir.join(common.trim()),
        Err(_) => dir,
    })
}

pub(crate) const QUEUE: &[&str] = &[
    "refs/heads/queue",
    "refs/remotes/queue/queue",
    "refs/remotes/origin/queue",
    "packed-refs",
];
pub(crate) const MAIN: &[&str] = &["refs/remotes/origin/main", "packed-refs", "refs/tags"];

fn refs_stamp(repo: &Path, paths: &[&str]) -> Option<Vec<Mark>> {
    let dir = common_dir(repo)?;
    Some(paths.iter().map(|p| mark(&dir.join(p))).collect())
}

pub(crate) fn kept_git(
    kept: &mut Kept,
    repo: &Path,
    reads: &[&str],
    args: &[&str],
    what: &str,
) -> Result<String, Error> {
    let Some(stamp) = refs_stamp(repo, reads) else {
        return git(repo, args, what);
    };
    let key: Vec<String> = std::iter::once(repo.to_string_lossy().into_owned())
        .chain(args.iter().map(std::string::ToString::to_string))
        .collect();
    if let Some((was, text)) = kept.said.get(&key) {
        if *was == stamp {
            return Ok(text.clone());
        }
    }
    let text = git(repo, args, what)?;
    if kept.said.len() > 64 {
        kept.said.clear();
    }
    kept.said.insert(key, (stamp, text.clone()));
    Ok(text)
}

pub(crate) fn commit_git(
    kept: &mut Kept,
    repo: &Path,
    args: &[&str],
    what: &str,
) -> Result<String, Error> {
    let key = format!("{} {}", repo.display(), args.join(" "));
    if let Some(Some(text)) = kept.shown.get(&key) {
        return Ok(text.clone());
    }
    let text = git(repo, args, what)?;
    kept.shown.insert(key, Some(text.clone()));
    Ok(text)
}

pub(crate) fn subject_of(
    kept: &mut Kept,
    repo: &Path,
    sha: &str,
    what: &str,
) -> Result<String, Error> {
    commit_git(kept, repo, &["log", "-1", "--format=%s", sha], what)
}

pub(crate) fn shown_at(kept: &mut Kept, repo: &Path, at: &str, path: &str) -> Option<String> {
    let key = format!("{at}:{path}");
    if !kept.shown.contains_key(&key) {
        let text = git(repo, &["show", &key], "git show").ok();
        kept.shown.insert(key.clone(), text);
    }
    kept.shown[&key].clone()
}
