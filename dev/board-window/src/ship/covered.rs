use super::release::ShipRelease;
use super::{short, ShipWorld};
use regex::Regex;
use std::sync::LazyLock;

static UI_CODE: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"^dashboard/ui/.*\.js$"));
static TEST_FILE: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"^(crates/[^/]+|dev/board-window)/tests/.*\.rs$"));

pub struct Covered;

impl Covered {
    fn names(text: &str, name: &str) -> bool {
        let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
        text.match_indices(name)
            .any(|(at, _)| !text[..at].chars().next_back().is_some_and(word))
    }

    pub fn page_tests(
        files: &[String],
        text: &mut dyn FnMut(&str) -> Option<String>,
    ) -> Vec<String> {
        let mut pages = vec![];
        for file in files
            .iter()
            .filter(|f| TEST_FILE.is_match(f) && !f.ends_with("/browser_group.rs"))
        {
            if text(file).unwrap_or_default().contains("browser::") {
                pages.push(file.clone());
            }
        }
        pages
    }

    pub fn check(
        w: &dyn ShipWorld,
        release: &dyn ShipRelease,
        lane: &str,
        sha: &str,
    ) -> Vec<String> {
        if !matches!(lane, "" | "bugs" | "tools") {
            return vec![];
        }
        let build = short(sha);
        let changed = w.changed(sha).unwrap_or_default();
        let kept: Vec<String> = changed
            .into_iter()
            .filter(|f| w.file_at(sha, f).is_some())
            .collect();
        if matches!(lane, "bugs" | "tools") {
            let pages = Self::page_tests(&kept, &mut |f| w.file_at(sha, f));
            if !pages.is_empty() {
                release.say(&format!("  {build} has a page test: {}", pages.join(" ")));
            }
            return pages
                .iter()
                .map(|f| format!("{f} (a page test in a bug or tools commit)"))
                .collect();
        }
        let parts: Vec<&String> = kept.iter().filter(|f| UI_CODE.is_match(f)).collect();
        if parts.is_empty() {
            return vec![];
        }
        let tests: Vec<&String> = kept.iter().filter(|f| TEST_FILE.is_match(f)).collect();
        if tests.is_empty() {
            release.say(&format!("  {build} changes code and no test file"));
            return vec!["no test file changed or added".to_string()];
        }
        let said: Vec<String> = tests
            .iter()
            .map(|f| w.file_at(sha, f).unwrap_or_default())
            .collect();
        let said = said.join("\n");
        let unnamed = |f: &&&String| !Self::names(&said, f.rsplit('/').next().unwrap_or(f));
        let missing: Vec<String> = parts
            .iter()
            .filter(unnamed)
            .map(|f| format!("{f} (no changed test names it)"))
            .collect();
        release.say(&if missing.is_empty() {
            format!("  {build} is covered by its own tests")
        } else {
            format!(
                "  {build} is not covered by its own tests: {}",
                missing.join(" ")
            )
        });
        missing
    }
}
