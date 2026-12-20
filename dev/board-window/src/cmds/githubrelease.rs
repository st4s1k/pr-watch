use crate::error::IoAt;
use crate::github::Github;
use crate::Error;
use reqwest::Method;
use serde_json::{json, Map, Value};
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

const API_TIMEOUT: Duration = Duration::from_mins(1);
const ASSET_TIMEOUT: Duration = Duration::from_mins(15);
const DRAFT_RETRY_DELAYS: [Duration; 4] = [
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(4),
    Duration::from_secs(8),
];
const UPLOAD_RETRY_DELAYS: [Duration; 3] = [
    Duration::from_secs(2),
    Duration::from_secs(4),
    Duration::from_secs(8),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseView {
    pub tag: String,
    pub draft: bool,
    pub assets: Vec<String>,
    pub missing: Vec<String>,
}

pub fn expected_assets(tag: &str) -> Vec<String> {
    vec![
        format!("PR-Watch-{tag}.dmg"),
        format!("PR-Watch-{tag}.dmg.sha256"),
        format!("PR-Watch-{tag}.zip"),
        format!("PR-Watch-{tag}.zip.sha256"),
        format!("PR-Watch-Plus-{tag}.dmg"),
        format!("PR-Watch-Plus-{tag}.dmg.sha256"),
        format!("PR-Watch-Plus-{tag}.zip"),
        format!("PR-Watch-Plus-{tag}.zip.sha256"),
        format!("pr-watch-{tag}"),
        format!("pr-watch-{tag}.sha256"),
        format!("ticket-workflow-{tag}"),
        format!("ticket-workflow-{tag}.sha256"),
        format!("PR-Watch-Dev-{tag}.dmg"),
        format!("PR-Watch-Dev-{tag}.dmg.sha256"),
        format!("PR-Watch-Dev-{tag}.zip"),
        format!("PR-Watch-Dev-{tag}.zip.sha256"),
    ]
}

pub const ARGS: &str = "auth [--host <host>] | view <tag> [--host <host>] [--repo <owner/repo>] | create <tag> [--title <title>] [--notes-file <file>] [--draft] [--prerelease] [--host <host>] [--repo <owner/repo>] | upload <tag> [--clobber] [--host <host>] [--repo <owner/repo>] <file>... | edit <tag> [--draft=true|false] [--prerelease=true|false] [--latest] [--host <host>] [--repo <owner/repo>]";
pub const HELP: &str = "checks the Keychain GitHub token and views, creates, uploads assets to, or edits a GitHub release via the REST API (used by bin/release.sh).";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Repo {
    pub host: String,
    pub slug: String,
}

impl Repo {
    pub fn from_url(address: &str) -> Option<Self> {
        let (raw_host, raw_path) = if let Some((_, rest)) = address.split_once("://") {
            rest.split_once('/')?
        } else if !address.starts_with('/') {
            address.split_once(':')?
        } else {
            return None;
        };
        let host_without_user = raw_host.rsplit_once('@').map_or(raw_host, |(_, h)| h);
        let host = host_without_user
            .split_once(':')
            .map_or(host_without_user, |(h, _)| h);
        let path = raw_path
            .strip_suffix(".git")
            .unwrap_or(raw_path)
            .trim_matches('/');
        let mut parts = path.split('/');
        let owner = parts.next().filter(|s| !s.is_empty())?;
        let name = parts.next().filter(|s| !s.is_empty())?;
        if host.is_empty() || parts.next().is_some() {
            return None;
        }
        Some(Self {
            host: host.to_string(),
            slug: format!("{owner}/{name}"),
        })
    }

    pub fn from_git(dir: &Path) -> Result<Self, Error> {
        let remote = git_stdout(
            dir,
            &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"],
        )
        .and_then(|up| up.split('/').next().map(String::from))
        .unwrap_or_else(|| "origin".to_string());
        let url = git_stdout(dir, &["remote", "get-url", &remote])
            .ok_or_else(|| Error::Failed(format!("cannot read git remote {remote}")))?;
        Self::from_url(&url)
            .ok_or_else(|| Error::Failed(format!("cannot read GitHub host and repo from {url}")))
    }
}

pub struct GithubRelease;

impl GithubRelease {
    pub fn main(args: &[String]) -> i32 {
        match Self::run(args) {
            Ok(said) => {
                if !said.is_empty() {
                    println!("{said}");
                }
                0
            }
            Err(why) => {
                eprintln!("{why}");
                why.exit_code()
            }
        }
    }

    pub fn run(args: &[String]) -> Result<String, Error> {
        let Some((sub, rest)) = args.split_first() else {
            return Err(Error::Usage(format!(
                "usage: prw-dev run github-release {ARGS}"
            )));
        };
        let gh = Github::new();
        match sub.as_str() {
            "auth" => Self::auth(&gh, rest),
            "view" => Self::view(&gh, rest),
            "create" => Self::create(&gh, rest),
            "upload" => Self::upload(&gh, rest),
            "edit" => Self::edit(&gh, rest),
            other => Err(Error::Usage(format!(
                "unknown github-release subcommand {other} (usage: prw-dev run github-release {ARGS})"
            ))),
        }
    }

    fn auth(gh: &Github, args: &[String]) -> Result<String, Error> {
        let mut host: Option<String> = None;
        let mut i = 0;
        while i < args.len() {
            match args[i].as_str() {
                "--host" => {
                    host = Some(take_value(args, &mut i, "--host")?);
                }
                other => {
                    return Err(Error::Usage(format!(
                        "unknown option {other} (usage: prw-dev run github-release auth [--host <host>])"
                    )));
                }
            }
            i += 1;
        }
        let host = host.unwrap_or_else(|| {
            Repo::from_git(Path::new(".")).map_or_else(|_| "github.com".to_string(), |r| r.host)
        });
        if gh.signed_in(&host) {
            Ok(String::new())
        } else {
            Err(Error::Failed(format!(
                "no working GitHub token for {host} in Keychain (pr-watch-github)"
            )))
        }
    }

    pub fn inspect_optional(
        gh: &Github,
        repo: &Repo,
        tag: &str,
    ) -> Result<Option<ReleaseView>, Error> {
        let Some(release) = find_release_optional(gh, repo, tag)? else {
            return Ok(None);
        };
        let draft = release["draft"].as_bool().unwrap_or(false);
        let assets: Vec<String> = release["assets"]
            .as_array()
            .map(|list| {
                list.iter()
                    .filter(|asset| {
                        asset["state"]
                            .as_str()
                            .is_none_or(|state| state == "uploaded")
                    })
                    .filter_map(|asset| asset["name"].as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();
        let missing = expected_assets(tag)
            .into_iter()
            .filter(|name| !assets.iter().any(|present| present == name))
            .collect();
        Ok(Some(ReleaseView {
            tag: tag.to_string(),
            draft,
            assets,
            missing,
        }))
    }

    pub fn inspect(gh: &Github, repo: &Repo, tag: &str) -> Result<ReleaseView, Error> {
        Self::inspect_optional(gh, repo, tag)?
            .ok_or_else(|| Error::Failed(format!("release {tag} not found")))
    }

    fn view(gh: &Github, args: &[String]) -> Result<String, Error> {
        let mut tag: Option<String> = None;
        let mut host: Option<String> = None;
        let mut repo: Option<String> = None;
        let mut i = 0;
        while i < args.len() {
            match args[i].as_str() {
                "--host" => host = Some(take_value(args, &mut i, "--host")?),
                "--repo" => repo = Some(take_value(args, &mut i, "--repo")?),
                other if other.starts_with('-') => {
                    return Err(Error::Usage(format!(
                        "unknown option {other} (usage: prw-dev run github-release view <tag> [--host <host>] [--repo <owner/repo>])"
                    )));
                }
                val => {
                    if tag.is_some() {
                        return Err(Error::Usage(format!(
                            "unexpected argument {val} (usage: prw-dev run github-release view <tag> [--host <host>] [--repo <owner/repo>])"
                        )));
                    }
                    tag = Some(val.to_string());
                }
            }
            i += 1;
        }
        let tag = tag.ok_or_else(|| {
            Error::Usage(
                "usage: prw-dev run github-release view <tag> [--host <host>] [--repo <owner/repo>]"
                    .to_string(),
            )
        })?;
        let target = resolve_repo(host, repo)?;
        let view = Self::inspect(gh, &target, &tag)?;
        let state = if view.draft { "draft" } else { "published" };
        let line = format!("{} {state} ({} files)", view.tag, view.assets.len());
        if view.missing.is_empty() {
            Ok(line)
        } else {
            Ok(format!(
                "{line}, missing {} files: {}",
                view.missing.len(),
                view.missing.join(", ")
            ))
        }
    }

    fn create(gh: &Github, args: &[String]) -> Result<String, Error> {
        let mut tag: Option<String> = None;
        let mut title: Option<String> = None;
        let mut notes_file: Option<String> = None;
        let mut draft = false;
        let mut prerelease = false;
        let mut host: Option<String> = None;
        let mut repo: Option<String> = None;
        let mut i = 0;
        while i < args.len() {
            match args[i].as_str() {
                "--title" => title = Some(take_value(args, &mut i, "--title")?),
                "--notes-file" => notes_file = Some(take_value(args, &mut i, "--notes-file")?),
                "--draft" => draft = true,
                "--prerelease" => prerelease = true,
                "--verify-tag" => {}
                "--host" => host = Some(take_value(args, &mut i, "--host")?),
                "--repo" => repo = Some(take_value(args, &mut i, "--repo")?),
                other if other.starts_with('-') => {
                    return Err(Error::Usage(format!(
                        "unknown option {other} (usage: prw-dev run github-release create <tag> [--title <title>] [--notes-file <file>] [--draft] [--prerelease] [--host <host>] [--repo <owner/repo>])"
                    )));
                }
                val => {
                    if tag.is_some() {
                        return Err(Error::Usage(format!(
                            "unexpected argument {val} (usage: prw-dev run github-release create <tag> ...)"
                        )));
                    }
                    tag = Some(val.to_string());
                }
            }
            i += 1;
        }
        let tag = tag.ok_or_else(|| {
            Error::Usage(
                "usage: prw-dev run github-release create <tag> [--title <title>] [--notes-file <file>] [--draft] [--prerelease] [--host <host>] [--repo <owner/repo>]"
                    .to_string(),
            )
        })?;
        let body = match notes_file {
            Some(path) => fs::read_to_string(&path).at(&path)?,
            None => String::new(),
        };
        let target = resolve_repo(host, repo)?;
        let payload = json!({
            "tag_name": tag,
            "name": title.unwrap_or_else(|| tag.clone()),
            "body": body,
            "draft": draft,
            "prerelease": prerelease,
        });
        let raw = gh.write(
            &target.host,
            Method::POST,
            &format!("repos/{}/releases", target.slug),
            Some(&payload),
            API_TIMEOUT,
        )?;
        let url = serde_json::from_str::<Value>(&raw)
            .ok()
            .and_then(|v| v["html_url"].as_str().map(String::from))
            .unwrap_or_default();
        Ok(url)
    }

    fn upload(gh: &Github, args: &[String]) -> Result<String, Error> {
        let mut tag: Option<String> = None;
        let mut clobber = false;
        let mut host: Option<String> = None;
        let mut repo: Option<String> = None;
        let mut files: Vec<String> = Vec::new();
        let mut i = 0;
        while i < args.len() {
            match args[i].as_str() {
                "--clobber" => clobber = true,
                "--host" => host = Some(take_value(args, &mut i, "--host")?),
                "--repo" => repo = Some(take_value(args, &mut i, "--repo")?),
                other if other.starts_with('-') => {
                    return Err(Error::Usage(format!(
                        "unknown option {other} (usage: prw-dev run github-release upload <tag> [--clobber] [--host <host>] [--repo <owner/repo>] <file>...)"
                    )));
                }
                val => {
                    if tag.is_none() {
                        tag = Some(val.to_string());
                    } else {
                        files.push(val.to_string());
                    }
                }
            }
            i += 1;
        }
        let Some(tag) = tag else {
            return Err(Error::Usage(
                "usage: prw-dev run github-release upload <tag> [--clobber] [--host <host>] [--repo <owner/repo>] <file>..."
                    .to_string(),
            ));
        };
        if files.is_empty() {
            return Err(Error::Usage(
                "usage: prw-dev run github-release upload <tag> [--clobber] [--host <host>] [--repo <owner/repo>] <file>..."
                    .to_string(),
            ));
        }
        let target = resolve_repo(host, repo)?;
        upload_assets_with_sleep(gh, &target, &tag, clobber, &files, std::thread::sleep)?;
        Ok(String::new())
    }

    fn edit(gh: &Github, args: &[String]) -> Result<String, Error> {
        let mut tag: Option<String> = None;
        let mut draft: Option<bool> = None;
        let mut prerelease: Option<bool> = None;
        let mut latest = false;
        let mut host: Option<String> = None;
        let mut repo: Option<String> = None;
        let mut i = 0;
        while i < args.len() {
            match args[i].as_str() {
                "--draft=false" => draft = Some(false),
                "--draft=true" => draft = Some(true),
                "--prerelease=false" => prerelease = Some(false),
                "--prerelease=true" => prerelease = Some(true),
                "--latest" => latest = true,
                "--host" => host = Some(take_value(args, &mut i, "--host")?),
                "--repo" => repo = Some(take_value(args, &mut i, "--repo")?),
                other if other.starts_with('-') => {
                    return Err(Error::Usage(format!(
                        "unknown option {other} (usage: prw-dev run github-release edit <tag> [--draft=true|false] [--prerelease=true|false] [--latest] [--host <host>] [--repo <owner/repo>])"
                    )));
                }
                val => {
                    if tag.is_some() {
                        return Err(Error::Usage(format!(
                            "unexpected argument {val} (usage: prw-dev run github-release edit <tag> ...)"
                        )));
                    }
                    tag = Some(val.to_string());
                }
            }
            i += 1;
        }
        let tag = tag.ok_or_else(|| {
            Error::Usage(
                "usage: prw-dev run github-release edit <tag> [--draft=true|false] [--prerelease=true|false] [--latest] [--host <host>] [--repo <owner/repo>]"
                    .to_string(),
            )
        })?;
        let mut patch = Map::new();
        if let Some(value) = draft {
            patch.insert("draft".to_string(), Value::Bool(value));
        }
        if let Some(value) = prerelease {
            patch.insert("prerelease".to_string(), Value::Bool(value));
        }
        if latest {
            patch.insert("make_latest".to_string(), Value::String("true".to_string()));
        }
        if patch.is_empty() {
            return Err(Error::Usage(
                "usage: prw-dev run github-release edit <tag> [--draft=true|false] [--prerelease=true|false] [--latest]"
                    .to_string(),
            ));
        }
        let target = resolve_repo(host, repo)?;
        let release = find_release(gh, &target, &tag)?;
        let id = release["id"]
            .as_u64()
            .ok_or_else(|| Error::Unread(format!("release {tag} has no id")))?;
        gh.write(
            &target.host,
            Method::PATCH,
            &format!("repos/{}/releases/{id}", target.slug),
            Some(&Value::Object(patch)),
            API_TIMEOUT,
        )?;
        Ok(String::new())
    }
}

fn is_retryable(err: &Error) -> bool {
    let Error::Failed(msg) = err else {
        return false;
    };
    let Some((_, tail)) = msg.rsplit_once(": HTTP ") else {
        return true;
    };
    let digits: String = tail.chars().take_while(char::is_ascii_digit).collect();
    matches!(digits.parse::<u16>().ok(), Some(408 | 429 | 500..=599))
}

fn release_upload_url(release: &Value, tag: &str) -> Result<String, Error> {
    release["upload_url"]
        .as_str()
        .filter(|u| !u.is_empty())
        .map(String::from)
        .ok_or_else(|| Error::Unread(format!("release {tag} has no upload_url")))
}

fn existing_assets(release: &Value) -> Vec<(String, u64)> {
    release["assets"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|asset| {
                    Some((asset["name"].as_str()?.to_string(), asset["id"].as_u64()?))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn delete_matching_assets(
    gh: &Github,
    repo: &Repo,
    existing: &[(String, u64)],
    name: &str,
) -> Result<(), Error> {
    for (existing_name, asset_id) in existing {
        if existing_name == name {
            gh.write(
                &repo.host,
                Method::DELETE,
                &format!("repos/{}/releases/assets/{asset_id}", repo.slug),
                None,
                API_TIMEOUT,
            )?;
        }
    }
    Ok(())
}

pub fn upload_assets_with_sleep<F>(
    gh: &Github,
    repo: &Repo,
    tag: &str,
    clobber: bool,
    files: &[String],
    mut sleep: F,
) -> Result<(), Error>
where
    F: FnMut(Duration),
{
    let release = find_release(gh, repo, tag)?;
    let mut upload_url = release_upload_url(&release, tag)?;
    let mut existing = existing_assets(&release);
    for file in files {
        let path = Path::new(file);
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|n| !n.is_empty())
            .ok_or_else(|| Error::Usage(format!("cannot read file name from {file}")))?;
        let bytes = fs::read(path).at(file)?;
        let mime = content_type_of(name);
        if clobber {
            delete_matching_assets(gh, repo, &existing, name)?;
        }
        let err = match gh.upload_asset(
            &repo.host,
            &upload_url,
            name,
            mime,
            bytes.clone(),
            ASSET_TIMEOUT,
        ) {
            Ok(()) => continue,
            Err(err) => err,
        };
        if !is_retryable(&err) {
            return Err(err);
        }
        let mut last_err = err;
        let mut uploaded = false;
        for delay in UPLOAD_RETRY_DELAYS {
            sleep(delay);
            let retry_res = (|| -> Result<(), Error> {
                let fresh = find_release_once(gh, repo, tag)?;
                upload_url = release_upload_url(&fresh, tag)?;
                existing = existing_assets(&fresh);
                delete_matching_assets(gh, repo, &existing, name)?;
                gh.upload_asset(
                    &repo.host,
                    &upload_url,
                    name,
                    mime,
                    bytes.clone(),
                    ASSET_TIMEOUT,
                )
            })();
            match retry_res {
                Ok(()) => {
                    uploaded = true;
                    break;
                }
                Err(why) => {
                    if !is_retryable(&why) {
                        return Err(why);
                    }
                    last_err = why;
                }
            }
        }
        if !uploaded {
            return Err(last_err);
        }
    }
    Ok(())
}

fn find_release(gh: &Github, repo: &Repo, tag: &str) -> Result<Value, Error> {
    find_release_with_sleep(gh, repo, tag, std::thread::sleep)
}

fn find_release_optional(gh: &Github, repo: &Repo, tag: &str) -> Result<Option<Value>, Error> {
    if let Some(found) = lookup_release_by_tag(gh, repo, tag)? {
        return Ok(Some(found));
    }
    let path = format!("repos/{}/releases?per_page=100", repo.slug);
    gh.find_in_pages(&repo.host, &path, API_TIMEOUT, |item| {
        item["tag_name"].as_str() == Some(tag)
    })
}

fn find_release_once(gh: &Github, repo: &Repo, tag: &str) -> Result<Value, Error> {
    find_release_optional(gh, repo, tag)?
        .ok_or_else(|| Error::Failed(format!("release {tag} not found")))
}

pub fn find_release_with_sleep<F>(
    gh: &Github,
    repo: &Repo,
    tag: &str,
    mut sleep: F,
) -> Result<Value, Error>
where
    F: FnMut(Duration),
{
    if let Some(found) = lookup_release_by_tag(gh, repo, tag)? {
        return Ok(found);
    }
    let path = format!("repos/{}/releases?per_page=100", repo.slug);
    for delay in DRAFT_RETRY_DELAYS
        .into_iter()
        .map(Some)
        .chain(std::iter::once(None))
    {
        if let Some(found) = gh.find_in_pages(&repo.host, &path, API_TIMEOUT, |item| {
            item["tag_name"].as_str() == Some(tag)
        })? {
            return Ok(found);
        }
        if let Some(wait) = delay {
            sleep(wait);
        }
    }
    Err(Error::Failed(format!("release {tag} not found")))
}

fn lookup_release_by_tag(gh: &Github, repo: &Repo, tag: &str) -> Result<Option<Value>, Error> {
    match gh.get_optional(
        &repo.host,
        &format!("repos/{}/releases/tags/{tag}", repo.slug),
        API_TIMEOUT,
    )? {
        Some(raw) => serde_json::from_str::<Value>(&raw)
            .map(Some)
            .map_err(|why| Error::Unread(format!("release {tag}: {why}"))),
        None => Ok(None),
    }
}

pub fn resolve_repo(host: Option<String>, repo: Option<String>) -> Result<Repo, Error> {
    if let Some(slug) = repo {
        let mut parts = slug.split('/');
        let valid = parts.next().is_some_and(|s| !s.is_empty())
            && parts.next().is_some_and(|s| !s.is_empty())
            && parts.next().is_none();
        if !valid {
            return Err(Error::Usage(format!(
                "--repo must be owner/repo, got {slug}"
            )));
        }
        return Ok(Repo {
            host: host.unwrap_or_else(|| "github.com".to_string()),
            slug,
        });
    }
    let mut detected = Repo::from_git(Path::new("."))?;
    if let Some(explicit) = host {
        detected.host = explicit;
    }
    Ok(detected)
}

fn take_value(args: &[String], index: &mut usize, flag: &str) -> Result<String, Error> {
    *index += 1;
    args.get(*index)
        .filter(|v| !v.is_empty())
        .cloned()
        .ok_or_else(|| Error::Usage(format!("{flag} needs a value")))
}

fn content_type_of(name: &str) -> &'static str {
    match Path::new(name).extension().and_then(|e| e.to_str()) {
        Some(ext) if ext.eq_ignore_ascii_case("zip") => "application/zip",
        Some(ext) if ext.eq_ignore_ascii_case("sha256") => "text/plain",
        _ => "application/octet-stream",
    }
}

fn git_stdout(dir: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!text.is_empty()).then_some(text)
}
