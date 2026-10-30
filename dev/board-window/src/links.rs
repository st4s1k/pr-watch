// Where the board's links go (the maintainer, 2026-10-09, links: "ok"; the terminal board's links.ts): a release's page
// and a commit's, from pr-watch's address (`web` in the read); a queue item's spec, a file on this Mac; an error's own
// record. Each is none when it cannot be told.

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
