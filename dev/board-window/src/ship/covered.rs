// The coverage check before a push, after the cargo check (it was runner/ts/covered.ts; the tools runner's landing refuses a page test through `page_tests`): a
// feature commit (the feature runner's) ships fully covered by its own tests (the maintainer, 2026-10-26: "no feature build
// goes untested (fully)"). A commit that changes a dashboard/ui/ component must change or add a Rust test file
// (crates/*/tests/ or dev/board-window/tests/), and each changed component must be named by a changed test. A bug commit is
// refused a page test; the other lanes are not checked. A commit that fails starts a fix session (shipping.rs).
use super::{short, ShipWorld};
use regex::Regex;
use std::sync::LazyLock;

static UI_CODE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^dashboard/ui/.*\.js$").expect("a fixed pattern"));
static TEST_FILE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(crates/[^/]+|dev/board-window)/tests/.*\.rs$").expect("a fixed pattern")
}); // crates/prw/tests/testsuite/x.rs, tests/x.rs

/// The coverage check of a commit
pub struct Covered;

impl Covered {
    /// `text` names the file `name` (not as the end of a longer name: chat.js is not sidechat.js)
    fn names(text: &str, name: &str) -> bool {
        let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
        text.match_indices(name)
            .any(|(at, _)| !text[..at].chars().next_back().is_some_and(word))
    }

    /// The test files among `files` that draw a page: their text has browser:: (browser_group.rs only names the marker)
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

    /// What `sha` leaves uncovered for the runner of `lane` (LANE), one line each; none when it is covered or nothing applies
    pub fn check(w: &mut dyn ShipWorld, lane: &str, sha: &str) -> Vec<String> {
        if !matches!(lane, "" | "bugs") {
            return vec![];
        }
        let build = short(sha);
        let changed = w.changed(sha);
        let kept: Vec<String> = changed
            .into_iter()
            .filter(|f| w.file_at(sha, f).is_some())
            .collect(); // a file the commit removed has nothing to cover
        if lane == "bugs" {
            let pages = Self::page_tests(&kept, &mut |f| w.file_at(sha, f));
            if !pages.is_empty() {
                w.say(&format!("  {build} has a page test: {}", pages.join(" ")));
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
            w.say(&format!("  {build} changes code and no test file"));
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
        w.say(&if missing.is_empty() {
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
