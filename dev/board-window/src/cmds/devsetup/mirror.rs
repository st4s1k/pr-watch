use super::Setup;
use crate::github::Github;
use lazy_regex::regex;
use reqwest::Method;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::time::Duration;

const TO_HOST: &str = "github.com";
const SECOND: &str = "https://github.com/";
const API_TIMEOUT: Duration = Duration::from_mins(1);
const ASSET_TIMEOUT: Duration = Duration::from_mins(15);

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
        regex!(r"^(git@|https://)([^:/]+)[:/].*")
            .captures(address)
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
        let rest = regex!(r"^(git@|https://)[^:/]+[:/]")
            .replace(address, "")
            .into_owned();
        rest.strip_suffix(".git").map(String::from).unwrap_or(rest)
    }

    fn list_tags(gh: &Github, host: &str, repo: &str, exclude_drafts: bool) -> Option<Vec<String>> {
        let path = format!("repos/{repo}/releases?per_page=100");
        let items = gh.get_pages(host, &path, API_TIMEOUT).ok()?;
        Some(
            items
                .into_iter()
                .filter(|item| !exclude_drafts || item["draft"].as_bool() != Some(true))
                .filter_map(|item| item["tag_name"].as_str().map(String::from))
                .filter(|tag| !tag.is_empty())
                .collect(),
        )
    }

    fn copy(gh: &Github, v: &str, from: (&str, &str), to: &str, newest: &str) -> bool {
        let (from_host, from_repo) = from;
        let Ok(raw) = gh.get(
            from_host,
            &format!("repos/{from_repo}/releases/tags/{v}"),
            API_TIMEOUT,
        ) else {
            return false;
        };
        let Ok(release) = serde_json::from_str::<Value>(&raw) else {
            return false;
        };
        let body = release["body"].as_str().unwrap_or("");
        let pre = release["prerelease"].as_bool().unwrap_or(false);
        let payload = json!({
            "tag_name": v,
            "name": v,
            "body": body,
            "prerelease": pre,
            "make_latest": if v == newest { "true" } else { "false" },
        });
        let Ok(created_raw) = gh.write(
            TO_HOST,
            Method::POST,
            &format!("repos/{to}/releases"),
            Some(&payload),
            API_TIMEOUT,
        ) else {
            return false;
        };
        let Ok(created) = serde_json::from_str::<Value>(&created_raw) else {
            return false;
        };
        let Some(upload_url) = created["upload_url"].as_str() else {
            return false;
        };
        let mut assets: Vec<&Value> = release["assets"]
            .as_array()
            .map(|list| list.iter().collect())
            .unwrap_or_default();
        assets.sort_by_key(|a| a["name"].as_str().unwrap_or(""));
        for asset in assets {
            let Some(name) = asset["name"].as_str().filter(|n| !n.is_empty()) else {
                continue;
            };
            let Some(url) = asset["url"].as_str().filter(|u| !u.is_empty()) else {
                return false;
            };
            let content_type = asset["content_type"]
                .as_str()
                .unwrap_or("application/octet-stream");
            let Ok(bytes) = gh.get_bytes(from_host, url, "application/octet-stream", ASSET_TIMEOUT)
            else {
                return false;
            };
            if gh
                .upload_asset(
                    TO_HOST,
                    upload_url,
                    name,
                    content_type,
                    bytes,
                    ASSET_TIMEOUT,
                )
                .is_err()
            {
                return false;
            }
        }
        true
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
        if Setup::git_signed(
            tools,
            &repo,
            &["fetch", "-q", "origin", "--tags", "--prune"],
        )
        .is_none()
        {
            say("personal copy: the fetch from origin failed");
            return 1;
        }
        if Setup::git_signed(tools, &repo, &["push", "-q", &to, "--tags"]).is_none() {
            say("personal copy: tags not pushed");
        }
        let Some(there) = Self::lines(Setup::git_signed(
            tools,
            &repo,
            &["ls-remote", "--heads", &to],
        )) else {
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
                &if Setup::git_signed(tools, &repo, &["push", "-q", &to, &spec]).is_some() {
                    format!("personal copy: branch {branch} pushed")
                } else {
                    format!("personal copy: branch {branch} not pushed")
                },
            );
        }
        let gh = Github::new();
        let have = Self::list_tags(&gh, TO_HOST, &to_repo, false);
        let all = Self::list_tags(&gh, &from_host, &from_repo, true);
        let (Some(have), Some(all)) = (have, all) else {
            say("personal copy: the releases could not be listed");
            return 1;
        };
        let lacking = Self::missing(&all, &have);
        if lacking.is_empty() {
            say("personal copy: releases in sync");
            return 0;
        }
        let newest = gh
            .get(
                &from_host,
                &format!("repos/{from_repo}/releases/latest"),
                API_TIMEOUT,
            )
            .ok()
            .and_then(|out| serde_json::from_str::<Value>(&out).ok())
            .and_then(|body| body["tag_name"].as_str().map(String::from));
        let Some(newest) = newest else {
            say("personal copy: the newest release could not be read");
            return 1;
        };
        for v in &lacking {
            if !Self::copy(&gh, v, (&from_host, &from_repo), &to_repo, &newest) {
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

#[cfg(test)]
#[path = "tests/mirror.rs"]
mod tests;
