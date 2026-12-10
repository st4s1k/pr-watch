use super::pick::Pick;
use crate::reader::parts::{
    head_of, list_line, part_said, parts_of, remaining_titles, total_of_item, Parts,
};
use crate::ship::short;
use regex::Regex;
use std::sync::LazyLock;

static PART: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"(?m)^#{2,3} Part (\d+)\b"));
static PATH: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"`([\w.-]+(?:/[\w.-]+)+\.\w+)"));

pub struct PlanFit {
    pub n: u32,
    pub total: u32,
    pub head: String,
    pub list: String,
}

pub type Touched<'a> = dyn FnMut(&str, &[String]) -> Option<Vec<String>> + 'a;

impl PlanFit {
    pub fn of(pick: &Pick) -> PlanFit {
        PlanFit {
            n: Parts::hand(&pick.text),
            total: parts_of(&pick.text).and_then(|p| p.total).unwrap_or(1),
            head: head_of(&pick.title),
            list: list_line(&pick.text),
        }
    }

    pub fn after_built(&mut self, subjects: &[String]) {
        let built = subjects
            .iter()
            .filter_map(|s| part_said(s))
            .filter(|(item, ..)| *item == self.head)
            .map(|(_, n, _)| n)
            .max()
            .unwrap_or(0);
        self.n = self.n.max(built + 1);
    }

    pub fn beside(file: &str) -> String {
        format!("{}.base", file.strip_suffix(".md").unwrap_or(file))
    }

    pub fn kept(sha: &str, list: &str, answer: &str) -> String {
        format!("{sha}\n{list}\n{answer}\n")
    }

    pub fn answer(beside: &str) -> String {
        Self::line(beside, 2)
    }

    pub fn line(text: &str, at: usize) -> String {
        text.lines().nth(at).unwrap_or("").trim().to_string()
    }

    fn heads(plan: &str) -> Vec<(usize, u32)> {
        PART.captures_iter(plan)
            .filter_map(|c| Some((c.get(0)?.start(), c[1].parse().ok()?)))
            .collect()
    }

    fn shared(plan: &str) -> &str {
        &plan[..Self::heads(plan).first().map_or(plan.len(), |(at, _)| *at)]
    }

    fn left<'p>(&self, plan: &'p str) -> Option<&'p str> {
        let at = Self::heads(plan).into_iter().find(|(_, k)| *k == self.n)?.0;
        Some(&plan[at..])
    }

    fn paths(text: &str) -> Vec<String> {
        let mut paths: Vec<String> = Vec::new();
        for found in PATH.captures_iter(text) {
            if !paths.iter().any(|p| *p == found[1]) {
                paths.push(found[1].to_string());
            }
        }
        paths
    }

    fn list_fits(&self, old: &str) -> bool {
        if old == self.list {
            return true;
        }
        let old_total = total_of_item(old);
        let new_total = total_of_item(&self.list);
        let old_left = remaining_titles(old, self.n);
        let new_left = remaining_titles(&self.list, self.n);
        if old_left.is_empty() && new_left.is_empty() {
            return old_total.is_some() && old_total == new_total;
        }
        old_total == new_total && old_left == new_left
    }

    pub fn misfit(&self, plan: &str, beside: &str, touched: &mut Touched) -> String {
        let Some(left) = self.left(plan) else {
            return format!("the plan has no section for part {}", self.n);
        };
        let sha = Self::line(beside, 0);
        if sha.is_empty() {
            return "no commit is kept beside the plan".to_string();
        }
        if !self.list_fits(&Self::line(beside, 1)) {
            return "the item's part list changed since the plan".to_string();
        }
        let paths = Self::paths(&format!("{}{left}", Self::shared(plan)));
        let Some(subjects) = touched(&sha, &paths) else {
            return format!("the plan's commit {} is not in this repo", short(&sha));
        };
        let other = subjects
            .iter()
            .find(|s| part_said(s).is_none_or(|(item, ..)| item != self.head));
        match other {
            Some(subject) if !paths.is_empty() => format!(
                "{} changed since the plan, in \"{subject}\"",
                paths.join(", ")
            ),
            _ => String::new(),
        }
    }
}

#[cfg(test)]
#[path = "tests/planfit.rs"]
mod tests;
