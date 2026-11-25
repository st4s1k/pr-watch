// `prw-dev run release-mirror` (it was release-mirror.sh) and the setup part `mirror`: copies each release of the company
// repo that the personal copy (st4s1k/pr-watch, memory git-and-github) lacks: its notes, its DMG and .sha256, oldest first,
// the newest marked Latest. First the tags and branches it lacks (origin pushes to both, but a push that failed only there
// leaves one behind). bin/release.sh runs it after each release (git config prwatch.afterRelease, set by the part
// `mirror`); by hand it catches up. Prints one line per release copied; a failure says which and exits 1.
use super::Setup;
use regex::Regex;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const TO_HOST: &str = "github.com";
const SECOND: &str = "https://github.com/"; // the personal copy's push address starts so

/// The copy of each release to the personal repo, as one type
pub struct Mirror;

impl Mirror {
    /// The number of each part of a tag: v1.10.0 is 1, 10, 0
    fn numbers(tag: &str) -> Vec<u64> {
        tag.split(|c: char| !c.is_ascii_digit())
            .filter(|n| !n.is_empty())
            .map(|n| n.parse().unwrap_or(0))
            .collect()
    }

    /// The tags of `from` that `have` lacks, oldest first by number (v1.9.2 before v1.10.0)
    pub fn missing(from: &[String], have: &[String]) -> Vec<String> {
        let mut lacking: Vec<String> = from
            .iter()
            .filter(|tag| !have.contains(tag))
            .cloned()
            .collect();
        lacking.sort_by(|a, b| {
            Self::numbers(a)
                .cmp(&Self::numbers(b))
                .then_with(|| a.cmp(b))
        });
        lacking
    }

    /// The host of origin's fetch address (git@host:... or https://host/...); another shape stays as it is
    fn host_of(address: &str) -> String {
        let host = Regex::new(r"^(git@|https://)([^:/]+)[:/].*").expect("a pattern");
        host.captures(address)
            .map_or_else(|| address.to_string(), |c| c[2].to_string())
    }

    /// The words of a command's output, one per line
    fn lines(text: Option<String>) -> Option<Vec<String>> {
        text.map(|t| {
            t.lines()
                .filter(|l| !l.is_empty())
                .map(String::from)
                .collect()
        })
    }

    /// `address` without its scheme and host, `.git` and all: `owner/name`; an address of another shape stays as it is
    fn repo_of(address: &str) -> String {
        let rest = Regex::new(r"^(git@|https://)[^:/]+[:/]")
            .expect("a pattern")
            .replace(address, "")
            .into_owned();
        rest.strip_suffix(".git").map(String::from).unwrap_or(rest)
    }

    /// One release copied: its notes, its files, the pre-release mark and whether it is the Latest
    fn copy(v: &str, from: (&str, &str), to: &str, newest: &str, dir: &Path) -> bool {
        let _ = fs::remove_dir_all(dir);
        let _ = fs::create_dir_all(dir);
        let (from_host, from_repo) = from;
        let notes = dir.join("notes");
        // gh's own text, not trimmed: a note that starts with an indented code block keeps its indent
        let body = Command::new("gh")
            .env("GH_HOST", from_host)
            .args([
                "release", "view", v, "-R", from_repo, "--json", "body", "-q", ".body",
            ])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output();
        let Ok(out) = body else { return false };
        if !out.status.success() || fs::write(&notes, out.stdout).is_err() {
            return false;
        }
        let pre = Setup::gh(
            from_host,
            &[
                "release",
                "view",
                v,
                "-R",
                from_repo,
                "--json",
                "isPrerelease",
                "-q",
                ".isPrerelease",
            ],
        )
        .as_deref()
            == Some("true");
        let _ = Command::new("gh")
            .env("GH_HOST", from_host)
            .args(["release", "download", v, "-R", from_repo, "-D"])
            .arg(dir)
            .args(["-p", "*"])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let notes_arg = notes.to_string_lossy().into_owned();
        let mut args: Vec<String> = [
            "release",
            "create",
            v,
            "-R",
            to,
            "--title",
            v,
            "--notes-file",
            &notes_arg,
            "--verify-tag",
        ]
        .map(String::from)
        .to_vec();
        if pre {
            args.push("--prerelease".into());
        }
        args.push(if v == newest {
            "--latest".into()
        } else {
            "--latest=false".into()
        });
        let mut files: Vec<PathBuf> = fs::read_dir(dir)
            .map(|d| {
                d.flatten()
                    .map(|e| e.path())
                    .filter(|p| p.is_file() && *p != notes)
                    .collect()
            })
            .unwrap_or_default();
        files.sort();
        Command::new("gh")
            .env("GH_HOST", TO_HOST)
            .args(&args)
            .args(&files)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }

    /// The personal copy's push address: the first of origin's push addresses on github.com
    fn second_address(repo: &Path) -> Option<String> {
        let pushes = Setup::git(repo, &["remote", "get-url", "--push", "--all", "origin"])?;
        pushes
            .lines()
            .find(|l| l.starts_with(SECOND))
            .map(String::from)
    }

    /// The release copy, every line `indent` spaces in; 0 done, 1 failed
    fn run(tools: &Path, indent: &str) -> i32 {
        let say = |line: &str| println!("{indent}{line}");
        let repo = fs::canonicalize(tools)
            .ok()
            .and_then(|t| t.parent().map(Path::to_path_buf))
            .unwrap_or_default();
        // both read from origin: its fetch address is the company repo, a second push address on github.com the personal copy;
        // a checkout without one (a test sandbox, another Mac) copies nothing
        let Some(from) = Setup::git(&repo, &["remote", "get-url", "origin"]) else {
            say("personal copy: origin has no address");
            return 1;
        };
        let Some(to) = Self::second_address(&repo) else {
            say("personal copy: none in origin's push addresses");
            return 0;
        };
        let (from_host, from_repo) = (Self::host_of(&from), Self::repo_of(&from));
        let to_repo = Self::repo_of(&to);
        // the refs first: a push that failed only on github.com leaves a tag or a branch behind there (2026-10-29: tags
        // v1.209.3 and v1.263.4, one tools branch), and a release needs its tag (the maintainer: "make sure personal github is
        // synced and releases are up to date there", "and I want it to be automated on release")
        if Setup::git(&repo, &["fetch", "-q", "origin", "--tags", "--prune"]).is_none() {
            say("personal copy: the fetch from origin failed");
            return 1;
        }
        if Setup::git(&repo, &["push", "-q", &to, "--tags"]).is_none() {
            say("personal copy: tags not pushed");
        }
        let Some(there) = Self::lines(Setup::git(&repo, &["ls-remote", "--heads", &to])) else {
            say("personal copy: the branches there could not be read");
            return 1;
        };
        let there: Vec<String> = there
            .iter()
            .map(|l| {
                l.rsplit_once("refs/heads/")
                    .map_or(l.clone(), |(_, b)| b.to_string())
            })
            .collect();
        for branch in Self::lines(Setup::git(
            &repo,
            &[
                "for-each-ref",
                "refs/remotes/origin",
                "--format=%(refname:lstrip=3)",
            ],
        ))
        .unwrap_or_default()
        .iter()
        .filter(|b| *b != "HEAD")
        {
            if there.contains(branch) {
                continue;
            }
            let spec = format!("refs/remotes/origin/{branch}:refs/heads/{branch}");
            say(
                &if Setup::git(&repo, &["push", "-q", &to, &spec]).is_some() {
                    format!("personal copy: branch {branch} pushed")
                } else {
                    format!("personal copy: branch {branch} not pushed")
                },
            );
        }
        let have = Self::lines(Setup::gh(
            TO_HOST,
            &[
                "release",
                "list",
                "-R",
                &to_repo,
                "-L",
                "5000",
                "--json",
                "tagName",
                "-q",
                ".[].tagName",
            ],
        ));
        let all = Self::lines(Setup::gh(
            &from_host,
            &[
                "release",
                "list",
                "-R",
                &from_repo,
                "-L",
                "5000",
                "--exclude-drafts",
                "--json",
                "tagName",
                "-q",
                ".[].tagName",
            ],
        ));
        let (Some(have), Some(all)) = (have, all) else {
            say("personal copy: the releases could not be listed");
            return 1;
        };
        let lacking = Self::missing(&all, &have);
        if lacking.is_empty() {
            say("personal copy: releases in sync");
            return 0;
        }
        let Some(newest) = Setup::gh(
            &from_host,
            &[
                "release", "view", "-R", &from_repo, "--json", "tagName", "-q", ".tagName",
            ],
        ) else {
            say("personal copy: the newest release could not be read"); // else the wrong one would stay Latest
            return 1;
        };
        let scratch = Scratch(
            std::env::temp_dir().join(format!("prw-release-mirror-{}", std::process::id())),
        );
        for v in &lacking {
            if !Self::copy(v, (&from_host, &from_repo), &to_repo, &newest, &scratch.0) {
                say(&format!("personal copy: {v} not copied"));
                return 1;
            }
            say(&format!("personal copy: {v} copied"));
        }
        0
    }

    /// `prw-dev run release-mirror`
    pub fn main(tools: &Path) -> i32 {
        Self::run(tools, "")
    }

    /// The part `mirror`: the config that has bin/release.sh run the copy after each release, then a catch-up
    pub fn part(s: &mut Setup) {
        println!("Personal copy, prwatch.afterRelease");
        let step = format!(
            "'{}' run release-mirror",
            crate::program::Program::of(&s.t).display()
        );
        if Self::second_address(&s.repo).is_none() {
            s.say("origin has no second push address on github.com: nothing to set");
        } else if Setup::git(&s.repo, &["config", "--get", "prwatch.afterRelease"]).as_deref()
            == Some(step.as_str())
        {
            s.say(&step);
        } else if Setup::git(&s.repo, &["config", "prwatch.afterRelease", &step]).is_some() {
            s.say(format!("{step} (set); catching up:"));
            Self::run(&s.t, "    ");
        } else {
            s.say("the config could not be set: run git config prwatch.afterRelease, see docs/development/dev-tools.md");
        }
    }
}

/// A temp folder for the downloads, gone on every way out
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
#[path = "tests/mirror.rs"]
mod tests;
