// What ship-docs refuses, each as its own text, or none when the build passes. Pure: the lines, the pictures' words and the
// writing check's run come from the caller (world.rs).
// - The hand: a plain control has the arrow, as in a Mac app (DECISIONS.md "PR Watch feels like a Mac app"). On 2026-10-08 a
//   bug build took out eight `cursor: pointer` rules that four items had shipped, copied from their mockups:
//   tests/test_native.py finds the hand only after the release.
// - Real names: PR Watch's tracked files keep none, and a picture's words count (found 2026-10-13: redrawn pictures kept a
//   teammate's login, and real data in 11 built halves).
// - The writing: release notes follow the writing-std skill (the maintainer, 2026-10-08: "release notes should use writing-std
//   skill"). The check is the installed prw's, not the build's own: a change to it reaches ship-docs after a release and an
//   update. Past sections are not checked.
// They were runner/ts/handcheck.ts, namecheck.ts and writingcheck.ts.
use super::diff::Added;
use super::Ran;
use crate::pictures::realwords::{RealWords, Shown};
use crate::program::PROGRAM;
use crate::reader::log::PastLog;
use crate::Error;
use regex::Regex;
use std::sync::LazyLock;

static HAND: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)cursor\s*:\s*pointer").expect("a fixed pattern")); // what test_the_hand_is_for_links_only looks for
const VENDOR: &str = "dashboard/vendor/"; // other people's code
const HAND_RULES: &str = "ship-docs: this build sets the hand cursor (`cursor: pointer`). PR Watch feels like a Mac app: a plain control
has the arrow (DECISIONS.md), and tests/test_native.py fails on the hand after the release. A link has the hand
without it. Take these lines out, a mockup's `cursor: pointer` too, then run ship-docs again:
  ";
const AGAIN: &str = "Draw it again with {TOOLS}/{PROGRAM} run side-by-side: --blur-built blurs the built half's words, and a word in
the mockup half goes in ~/.pr-watch-dev/neutral-words.local.txt (\"real = neutral\"), so it is swapped. Then run ship-docs
again.";
const CHECK: &str = "prw writing check";
const WRITING_RULES: &str = "ship-docs: write the changelog section to the writing-std skill (skills-prw/writing-std/SKILL.md). Its first
bullet says what changes for the user, or \"Nothing changes for you\" for a test-only or internal fix. Keep one idea
per sentence, at most 25 words. Write commands, settings, files and versions exactly, in backticks. For example:

### Fixed a failing test of approving again after the lock
- **Fixed** Nothing changes for you, only a test. `test_an_approval_the_lock_dropped_…` failed since v1.92.0
  because it mistook the lock's removal (`DISMISS`) for the approval. It now tells them apart.

";

/// What ship-docs refuses, as one type
pub struct Refusal;

impl Refusal {
    /// What ship-docs says when the build adds the hand under dashboard/ (`added`: the lines it adds there), else none
    pub fn hand(mut added: Vec<Added>) -> Option<String> {
        added.sort(); // by file, then number, then text
        let lines: Vec<String> = added
            .iter()
            .filter(|(name, _, text)| !name.starts_with(VENDOR) && HAND.is_match(text))
            .map(|(name, number, text)| format!("{name}:{number}: {}", text.trim()))
            .collect();
        (!lines.is_empty()).then(|| format!("{HAND_RULES}{}", lines.join("\n  ")))
    }

    /// What ship-docs says when a picture of the build shows a real word, or cannot be read; else none. `shows`: the real words a
    /// picture shows, an error when it cannot read them; `tools`: the tools root
    pub fn name(
        pictures: &[String],
        shows: &mut dyn FnMut(&str) -> Result<Vec<Shown>, Error>,
        tools: &str,
    ) -> Option<String> {
        let mut told = Vec::new();
        let mut shown_any = false;
        for name in pictures {
            match shows(name) {
                Err(why) => told.push(format!("ship-docs: the words of {name} could not be read, so real names cannot be ruled out: {why}")),
                Ok(shown) if shown.is_empty() => {}
                Ok(shown) => {
                    told.push(format!("ship-docs: {}", RealWords::said(&shown, name)));
                    shown_any = true;
                }
            }
        }
        if shown_any {
            told.push(
                AGAIN
                    .replace("{PROGRAM}", PROGRAM)
                    .replace("{TOOLS}", tools),
            );
        }
        (!told.is_empty()).then(|| told.join("\n\n"))
    }

    /// What ship-docs says when the section breaks the writing check, or none when it passes. `ran`: how the check ran on the
    /// section, none when prw is not found. Exit 1 is long sentences (prw may also write a line to stderr)
    pub fn writing(ran: Option<&Ran>) -> Option<String> {
        let Some(ran) = ran else {
            return Some(format!("{WRITING_RULES}{CHECK} did not run: prw is not found, so the section cannot be checked."));
        };
        let (told, said) = match ran.status {
            0 => return None,
            1 => ("Split these sentences:".to_string(), ran.out.clone()),
            status => (
                format!("{CHECK} failed (exit {status}):"),
                format!("{}{}", ran.out, ran.err),
            ),
        };
        Some(format!(
            "{WRITING_RULES}{told}\n  {}",
            PastLog::split_lines(said.trim()).join("\n  ")
        ))
    }
}
