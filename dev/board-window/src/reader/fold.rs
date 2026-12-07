use super::items::dots_off;
use super::lanes::is_start;
use super::parts;
use super::shipping::{Ship, StageState};
use regex::Regex;
use std::sync::LazyLock;

static BUILT: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"  part (\d+) of \d+ built: "));
const CUT: usize = 60;

pub struct Fold<'a> {
    pub title: &'a str,
    pub parts: &'a [String],
}

impl Fold<'_> {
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

    pub fn building(&self, lines: &[String]) -> Option<String> {
        let parts = self.parts;
        if parts.len() < 2 {
            return None;
        }
        let from = lines.iter().rposition(|l| is_start(l)).map_or(0, |i| i + 1);
        let built = lines[from..]
            .iter()
            .filter_map(|l| BUILT.captures(l)?[1].parse::<usize>().ok())
            .max()?;
        if parts.len().saturating_sub(built) > 1 {
            return Some(parts::head_of(self.title));
        }
        let next = (built + 1).min(parts.len());
        let total = u32::try_from(parts.len()).ok()?;
        Some(parts::part_title(
            &parts::head_of(self.title),
            u32::try_from(next).ok()?,
            Some(total),
            &Self::part_words(&parts[next - 1]),
        ))
    }

    fn failed_paths(lines: &[String], commit: &str) -> Vec<String> {
        let says = format!("{commit} fails cargo: ");
        let Some((_, steps)) = lines.iter().rev().find_map(|l| l.split_once(says.as_str())) else {
            return vec![];
        };
        steps
            .split("; ")
            .filter_map(|step| step.split_once(": "))
            .flat_map(|(_, tests)| tests.split(", "))
            .filter_map(|test| test.split_whitespace().nth(1))
            .map(String::from)
            .collect()
    }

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
