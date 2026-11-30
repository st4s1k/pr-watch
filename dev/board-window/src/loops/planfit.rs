use super::pick::Pick;
use crate::reader::parts::{head_of, list_line, part_said, parts_of, plan_sizes, Parts};
use crate::ship::short;
use regex::Regex;
use std::sync::LazyLock;

static PART: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^#{2,3} Part (\d+)\b").expect("a fixed pattern"));
static PATH: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"`([\w.-]+(?:/[\w.-]+)+\.\w+)").expect("a fixed pattern"));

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

    pub fn beside(file: &str) -> String {
        format!("{}.base", file.strip_suffix(".md").unwrap_or(file))
    }

    pub fn kept(sha: &str, list: &str, answer: &str) -> String {
        format!("{sha}\n{list}\n{answer}\n")
    }

    pub fn answer(beside: &str) -> String {
        Self::line(beside, 2)
    }

    fn line(text: &str, at: usize) -> String {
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

    fn own<'p>(&self, plan: &'p str) -> Option<&'p str> {
        let heads = Self::heads(plan);
        let at = heads.iter().position(|(_, k)| *k == self.n)?;
        let end = heads.get(at + 1).map_or(plan.len(), |(next, _)| *next);
        Some(&plan[heads[at].0..end])
    }

    pub fn size_of(&self, section: &str, item: &str) -> String {
        if self.total < 2 {
            return item.to_string();
        }
        plan_sizes(section)
            .remove(&self.n)
            .unwrap_or_else(|| item.to_string())
    }

    pub fn section(&self, plan: &str) -> String {
        if Self::heads(plan).is_empty() {
            return plan.to_string();
        }
        format!("{}{}", Self::shared(plan), self.own(plan).unwrap_or(""))
            .trim()
            .to_string()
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

    pub fn misfit(&self, plan: &str, beside: &str, touched: &mut Touched) -> String {
        let Some(own) = self.own(plan) else {
            return format!("the plan has no section for part {}", self.n);
        };
        let sha = Self::line(beside, 0);
        if sha.is_empty() {
            return "no commit is kept beside the plan".to_string();
        }
        if Self::line(beside, 1) != self.list {
            return "the item's part list changed since the plan".to_string();
        }
        let paths = Self::paths(&format!("{}{own}", Self::shared(plan)));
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
