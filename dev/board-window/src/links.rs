use crate::reader::donegit::git;
use regex::Regex;
use std::path::Path;
use std::sync::LazyLock;

static SCP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[A-Za-z0-9_.-]+@([A-Za-z0-9_.-]+):([^/].*)$").expect("a fixed pattern")
});
static URL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:ssh|https?|git)://(?:[^@/]+@)?([A-Za-z0-9_.-]+)(?::\d+)?/(.+)$")
        .expect("a fixed pattern")
});
static OWNER_REPO: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[^/\s]+/[^/\s]+$").expect("a fixed pattern"));

pub struct Links;

impl Links {
    fn enc(part: &str) -> String {
        part.bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                    (b as char).to_string()
                }
                _ => format!("%{b:02X}"),
            })
            .collect()
    }

    pub fn release(web: &str, tag: &str) -> Option<String> {
        (!web.is_empty() && !tag.is_empty())
            .then(|| format!("{web}/releases/tag/{}", Self::enc(tag)))
    }

    pub fn commit(web: &str, sha: &str) -> Option<String> {
        let hex = (4..=40).contains(&sha.len())
            && sha.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        (!web.is_empty() && hex).then(|| format!("{web}/commit/{sha}"))
    }

    pub fn file(path: &str) -> Option<String> {
        path.starts_with('/').then(|| {
            format!(
                "file://{}",
                path.split('/').map(Self::enc).collect::<Vec<_>>().join("/")
            )
        })
    }

    pub fn page(url: &str) -> Option<String> {
        (url.starts_with("http://") || url.starts_with("https://")).then(|| url.to_string())
    }

    pub fn named(words: &str, url: Option<String>) -> Option<(String, String)> {
        url.map(|u| (words.to_string(), u))
    }

    pub fn web_of(origin: &str) -> String {
        let url = origin.trim();
        let url = url.strip_suffix('/').unwrap_or(url);
        let url = url.strip_suffix(".git").unwrap_or(url);
        let Some(m) = SCP.captures(url).or_else(|| URL.captures(url)) else {
            return String::new();
        };
        if OWNER_REPO.is_match(&m[2]) {
            format!("https://{}/{}", &m[1], &m[2])
        } else {
            String::new()
        }
    }

    pub fn web(repo: &Path) -> String {
        git(repo, &["remote", "get-url", "origin"], "git remote")
            .map_or(String::new(), |origin| Self::web_of(&origin))
    }
}

#[cfg(test)]
#[path = "tests/links.rs"]
mod tests;
