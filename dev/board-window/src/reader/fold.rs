// A fold (an item whose JSON names 2 or more part files) in flight: the part that builds, from the runner's "part N of M
// built: <words>" lines (prw-dev run part-built), and, after its check, the part that failed, from the failing tests the
// check names. Both give the row's words, or none: the row then stays as parts.rs makes it.
use super::items::dots_off;
use super::parts;
use super::shipping::{Ship, StageState};
use regex::Regex;
use std::sync::LazyLock;

static BUILT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"  part (\d+) of \d+ built: ").expect("a fixed pattern"));
const CUT: usize = 60;

/// An item whose JSON names `parts` (their files' texts), titled `title`
pub struct Fold<'a> {
    pub title: &'a str,
    pub parts: &'a [String],
}

impl Fold<'_> {
    /// A part file's words for the row: its "What you'll see:" line, else its first line (a leading "Why:" off), on one line and
    /// cut at 60 characters on a word with "…"
    pub fn part_words(md: &str) -> String {
        let line = md
            .lines()
            .find_map(|l| l.trim().strip_prefix("What you'll see:"))
            .or_else(|| {
                md.lines()
                    .map(str::trim)
                    .find(|l| !l.is_empty())
                    .map(|l| l.strip_prefix("Why:").unwrap_or(l))
            });
        let words = parts::words_of(line.unwrap_or(""));
        if words.chars().count() <= CUT {
            return words;
        }
        let head: String = words.chars().take(CUT + 1).collect();
        let fit = head.rsplit_once(' ').map_or(head.as_str(), |(a, _)| a);
        format!("{}…", fit.trim_end())
    }

    /// The row of a fold that builds: "<head>, part 3 of 7: <words>", from the highest part the runner said built since its last
    /// start; none for an item of fewer than 2 parts, or when no part was said yet
    pub fn building(&self, lines: &[String]) -> Option<String> {
        let parts = self.parts;
        if parts.len() < 2 {
            return None;
        }
        let from = lines
            .iter()
            .rposition(|l| l.contains(" start: "))
            .map_or(0, |i| i + 1);
        let built = lines[from..]
            .iter()
            .filter_map(|l| BUILT.captures(l)?[1].parse::<usize>().ok())
            .max()?;
        let next = (built + 1).min(parts.len());
        let total = u32::try_from(parts.len()).ok()?;
        Some(parts::part_title(
            &parts::head_of(self.title),
            u32::try_from(next).ok()?,
            Some(total),
            &Self::part_words(&parts[next - 1]),
        ))
    }

    /// The test paths the commit's "fails cargo: test <binary> <path> <binary> <path> ..." line names (the last such line of the
    /// runner's lines from its check on; the Ship's own `checked` is the check's first line)
    fn failed_paths(lines: &[String], commit: &str) -> Vec<String> {
        let says = format!("{commit} fails cargo: test ");
        let Some((_, names)) = lines.iter().rev().find_map(|l| l.split_once(says.as_str())) else {
            return vec![];
        };
        names
            .split_whitespace()
            .skip(1)
            .step_by(2)
            .map(String::from)
            .collect()
    }

    /// The row of a fold after its check: "<head>, 2 of 3 pass · part 2 fails: <test>" (one such for each part that fails, then
    /// "fails outside the parts: <test>" for a test no part names), or "<head>, 3 of 3 pass"; none for an item of fewer than 2
    /// parts, or a check that failed with no test named (fmt, clippy, a parse); `lines`: the runner's lines from the check on
    pub fn checked(&self, ship: &Ship, lines: &[String]) -> Option<String> {
        let parts = self.parts;
        if parts.len() < 2 {
            return None;
        }
        let head = parts::head_of(&dots_off(self.title));
        let all = parts.len();
        match ship.check {
            StageState::Done => return Some(format!("{head}, {all} of {all} pass")),
            StageState::Failed => {}
            _ => return None,
        }
        let paths = Self::failed_paths(lines, &ship.commit.chars().take(7).collect::<String>());
        if paths.is_empty() {
            return None;
        }
        let named = |md: &str, path: &str| {
            let name = path.rsplit("::").next().unwrap_or(path);
            md.split(|c: char| !(c.is_alphanumeric() || c == '_'))
                .any(|w| w == name)
        };
        let mut failing: Vec<(usize, Vec<&str>)> = vec![];
        let mut outside: Vec<&str> = vec![];
        for path in &paths {
            match parts.iter().position(|md| named(md, path)) {
                Some(k) => match failing.iter_mut().find(|(n, _)| *n == k) {
                    Some((_, p)) => p.push(path),
                    None => failing.push((k, vec![path])),
                },
                None => outside.push(path),
            }
        }
        failing.sort_by_key(|(k, _)| *k);
        let mut said = vec![format!("{head}, {} of {all} pass", all - failing.len())];
        said.extend(
            failing
                .iter()
                .map(|(k, p)| format!("part {} fails: {}", k + 1, p.join(", "))),
        );
        if !outside.is_empty() {
            said.push(format!("fails outside the parts: {}", outside.join(", ")));
        }
        Some(said.join(" · "))
    }
}
