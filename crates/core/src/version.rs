//! Release numbers: `v1.2.3`, compared by their three numbers.
use std::cmp::Reverse;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version([u64; 3]);

impl Version {
    /// The numbers of `vX.Y.Z`; None for anything else (a branch, `v1.2.3+4`, `v1.2.3-beta`).
    pub fn parse(tag: &str) -> Option<Version> {
        let mut parts = tag.strip_prefix('v')?.split('.');
        let mut numbers = [0; 3];
        for slot in &mut numbers {
            *slot = parts.next()?.parse().ok()?;
        }
        parts.next().is_none().then_some(Version(numbers))
    }

    pub fn is_release(tag: &str) -> bool {
        Self::parse(tag).is_some()
    }

    /// True when `tag` is a release newer than `than`; every release is newer than a version that is no release.
    pub fn newer(tag: &str, than: &str) -> bool {
        match (Self::parse(tag), Self::parse(than)) {
            (Some(tag), Some(than)) => tag > than,
            (Some(_), None) => true,
            (None, _) => false,
        }
    }

    /// `tags` that are releases, newest first.
    pub fn newest_first(tags: impl IntoIterator<Item = String>) -> Vec<String> {
        let mut found: Vec<String> = tags
            .into_iter()
            .filter(|tag| Self::is_release(tag))
            .collect();
        found.sort_by_key(|tag| Reverse(Self::parse(tag)));
        found
    }

    /// The release a version string starts with (`v1.2.0+3` is after `v1.2.0`).
    pub fn lead(version: &str) -> Option<&str> {
        let end = version
            .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == 'v'))
            .unwrap_or(version.len());
        Self::is_release(&version[..end]).then_some(&version[..end])
    }
}
