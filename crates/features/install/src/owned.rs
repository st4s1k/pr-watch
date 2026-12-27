use prw_core::cli::models::Models;
use prw_types::oldpaths::OldPaths;
use prw_types::paths::ENTRIES;
use prw_types::safefile::SafeFile;

const UNLISTED: [&str; 9] = [
    "pr-watch.db*",
    Models::CACHE_FILE,
    "config.json.before-*",
    "ui.json",
    "phone.json",
    "serve.lock",
    "unblocked.json",
    ".fetch.lock",
    "scratch",
];

const BESIDE: [&str; 3] = [".lock", ".broken", ".tmp"];

pub(crate) struct Owned;

impl Owned {
    pub(crate) fn has(name: &str) -> bool {
        Self::patterns().any(|pattern| OldPaths::glob(pattern, name))
            || BESIDE
                .iter()
                .any(|end| name.strip_suffix(end).is_some_and(Self::has))
            || SafeFile::temp(name).is_some_and(|temp| Self::has(temp.of))
    }

    fn patterns() -> impl Iterator<Item = &'static str> {
        let today = ENTRIES.iter().flat_map(|entry| entry.path.split(", "));
        today
            .chain(OldPaths::NAMES)
            .chain(UNLISTED)
            .filter_map(|listed| listed.split('/').next())
            .filter(|top| !top.starts_with('*'))
    }
}

#[cfg(test)]
#[path = "tests/owned.rs"]
mod tests;
