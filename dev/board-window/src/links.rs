// Where the board's links go (the maintainer, 2026-10-09, links: "ok"; the terminal board's links.ts): a release's page
// and a commit's, from pr-watch's address (`web`, read once from the clone's origin); a queue item's spec, a file on this Mac; an error's own
// record. Each is none when it cannot be told.
use crate::reader::donegit::git;
use regex::Regex;
use std::path::Path;
use std::sync::LazyLock;

/// A part of a path or a tag with every byte but letters, digits and - _ . ~ written as %XX
fn enc(part: &str) -> String {
    part.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// A release's page ("v1.72.3")
pub fn release(web: &str, tag: &str) -> Option<String> {
    (!web.is_empty() && !tag.is_empty()).then(|| format!("{web}/releases/tag/{}", enc(tag)))
}

/// A commit's page, by its hash, short or full
pub fn commit(web: &str, sha: &str) -> Option<String> {
    let hex = (4..=40).contains(&sha.len()) && sha.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    (!web.is_empty() && hex).then(|| format!("{web}/commit/{sha}"))
}

/// A file on this Mac, by its full path
pub fn file(path: &str) -> Option<String> {
    path.starts_with('/')
        .then(|| format!("file://{}", path.split('/').map(enc).collect::<Vec<_>>().join("/")))
}

/// A web page as given (an error's record), only http or https
pub fn page(url: &str) -> Option<String> {
    (url.starts_with("http://") || url.starts_with("https://")).then(|| url.to_string())
}

/// A row's link: its words and its page, when there is one
pub fn named(words: &str, url: Option<String>) -> Option<(String, String)> {
    url.map(|u| (words.to_string(), u))
}

static SCP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_.-]+@([A-Za-z0-9_.-]+):([^/].*)$").expect("a fixed pattern"));
static URL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:ssh|https?|git)://(?:[^@/]+@)?([A-Za-z0-9_.-]+)(?::\d+)?/(.+)$").expect("a fixed pattern"));
static OWNER_REPO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[^/\s]+/[^/\s]+$").expect("a fixed pattern"));

/// A repo's web address from its origin: git@host:owner/repo.git, ssh://git@host/owner/repo and https://host/owner/repo.git
/// all give https://host/owner/repo; "" for anything else
pub fn web_of(origin: &str) -> String {
    let url = origin.trim();
    let url = url.strip_suffix('/').unwrap_or(url);
    let url = url.strip_suffix(".git").unwrap_or(url);
    let Some(m) = SCP.captures(url).or_else(|| URL.captures(url)) else { return String::new() };
    if OWNER_REPO.is_match(&m[2]) {
        format!("https://{}/{}", &m[1], &m[2])
    } else {
        String::new()
    }
}

/// pr-watch's web address, from the origin of the clone `repo`; "" when git cannot tell (the links are then not drawn)
pub fn web(repo: &Path) -> String {
    git(repo, &["remote", "get-url", "origin"], "git remote").map_or(String::new(), |origin| web_of(&origin))
}

#[cfg(test)]
mod tests {
    use super::web_of;

    #[test]
    fn an_origin_of_any_form_gives_its_https_address_and_anything_else_none() {
        for origin in [
            "git@github.com:o/r.git",
            "git@github.com:o/r",
            "ssh://git@github.com/o/r",
            "https://github.com/o/r.git",
            "https://github.com/o/r/\n",
            "git://github.com/o/r",
        ] {
            assert_eq!(web_of(origin), "https://github.com/o/r", "{origin}");
        }
        assert_eq!(web_of("ssh://git@h:22/o/r"), "https://h/o/r");
        for odd in ["x", "", "/home/me/repo", "https://h/only", "https://h/o/r/extra", "git@h:/o/r"] {
            assert_eq!(web_of(odd), "", "{odd}");
        }
    }
}
