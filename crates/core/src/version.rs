use std::cmp::Reverse;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version([u64; 3]);

impl Version {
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

    pub fn newer(tag: &str, than: &str) -> bool {
        match (Self::parse(tag), Self::parse(than)) {
            (Some(tag), Some(than)) => tag > than,
            (Some(_), None) => true,
            (None, _) => false,
        }
    }

    pub fn newest_first(tags: impl IntoIterator<Item = String>) -> Vec<String> {
        let mut found: Vec<String> = tags
            .into_iter()
            .filter(|tag| Self::is_release(tag))
            .collect();
        found.sort_by_key(|tag| Reverse(Self::parse(tag)));
        found
    }

    pub fn lead(version: &str) -> Option<&str> {
        let end = version
            .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == 'v'))
            .unwrap_or(version.len());
        Self::is_release(&version[..end]).then_some(&version[..end])
    }
}
