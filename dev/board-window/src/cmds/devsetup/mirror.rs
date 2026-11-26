use super::Setup;
use regex::Regex;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const TO_HOST: &str = "github.com";
const SECOND: &str = "https://github.com/";

pub struct Mirror;

impl Mirror {
    fn numbers(tag: &str) -> Vec<u64> {
        tag.split(|c: char| !c.is_ascii_digit())
            .filter(|n| !n.is_empty())
            .map(|n| n.parse().unwrap_or(0))
            .collect()
    }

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

    fn host_of(address: &str) -> String {
        let host = Regex::new(r"^(git@|https://)([^:/]+)[:/].*").expect("a pattern");
        host.captures(address)
            .map_or_else(|| address.to_string(), |c| c[2].to_string())
    }

    fn lines(text: Option<String>) -> Option<Vec<String>> {
        text.map(|t| {
            t.lines()
                .filter(|l| !l.is_empty())
                .map(String::from)
                .collect()
        })
    }

    fn repo_of(address: &str) -> String {
        let rest = Regex::new(r"^(git@|https://)[^:/]+[:/]")
            .expect("a pattern")
            .replace(address, "")
            .into_owned();
        rest.strip_suffix(".git").map(String::from).unwrap_or(rest)
    }

    fn copy(v: &str, from: (&str, &str), to: &str, newest: &str, dir: &Path) -> bool {
        let _ = fs::remove_dir_all(dir);
        let _ = fs::create_dir_all(dir);
        let (from_host, from_repo) = from;
        let notes = dir.join("notes");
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

    fn second_address(repo: &Path) -> Option<String> {
        let pushes = Setup::git(repo, &["remote", "get-url", "--push", "--all", "origin"])?;
        pushes
            .lines()
            .find(|l| l.starts_with(SECOND))
            .map(String::from)
    }

    fn run(tools: &Path, indent: &str) -> i32 {
        let say = |line: &str| println!("{indent}{line}");
        let repo = fs::canonicalize(tools)
            .ok()
            .and_then(|t| t.parent().map(Path::to_path_buf))
            .unwrap_or_default();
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
            say("personal copy: the newest release could not be read");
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

    pub fn main(tools: &Path) -> i32 {
        Self::run(tools, "")
    }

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

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
#[path = "tests/mirror.rs"]
mod tests;
