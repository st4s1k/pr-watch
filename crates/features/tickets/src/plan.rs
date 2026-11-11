//! `plan.md`, the plan a ticket's session writes in its folder (`skills-prw/prw-pr-implement` gives its shape), read for the
//! ticket's card: the lines `Repo:`, `Why this repo:`, `Also needs:` (a repo PR Watch does not watch), `Tests not run
//! here:` and `Not run by CI:`, `Also in: <repo>: <change>` (one per other watched repo), `Merges first: <repo>`, then
//! one item per acceptance criterion, `- [planned|test written|done] <criterion>`, with `  Test: <its test>` right under
//! it.
use std::path::Path;

use prw_core::paths;

const STATUSES: [&str; 3] = ["planned", "test written", "done"];

/// A criterion of the plan: its words, its test line, and its status (`planned`, `test written` or `done`).
#[derive(Debug, Default, PartialEq)]
pub struct Criterion {
    pub text: String,
    pub test: Option<String>,
    pub status: String,
}

/// What `plan.md` says. A line that is missing or empty is none; the first of each counts.
#[derive(Debug, Default, PartialEq)]
pub struct Plan {
    pub repo: Option<String>,
    pub why: Option<String>,
    pub needs: Option<String>,
    pub untested: Option<String>,
    pub not_by_ci: Option<String>,
    /// `(repo, change)` of each `Also in:` line.
    pub also: Vec<(String, String)>,
    pub first: Option<String>,
    pub criteria: Vec<Criterion>,
}

/// `- [done] text` as (status, text), when the status is one of the three.
fn item(line: &str) -> Option<(&str, &str)> {
    let rest = line.strip_prefix("- [")?;
    let (status, text) = rest.split_once("] ")?;
    (STATUSES.contains(&status) && !text.trim().is_empty()).then_some((status, text.trim()))
}

fn once(slot: &mut Option<String>, value: &str) {
    if slot.is_none() && !value.trim().is_empty() {
        *slot = Some(value.trim().to_string());
    }
}

/// The plan in `text`.
pub fn parse(text: &str) -> Plan {
    let mut plan = Plan::default();
    let mut last = false; // the line just above was a criterion: a `Test:` line under it is its test
    for line in text.lines().map(str::trim_end) {
        if let Some((status, words)) = item(line) {
            plan.criteria.push(Criterion {
                text: words.into(),
                test: None,
                status: status.into(),
            });
            last = true;
            continue;
        }
        if let (true, Some(test)) = (last, line.trim_start().strip_prefix("Test: ")) {
            if line.starts_with(char::is_whitespace) {
                if let Some(one) = plan.criteria.last_mut() {
                    one.test = Some(test.trim().to_string());
                }
                last = false;
                continue;
            }
        }
        last = false;
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        match name {
            "Repo" => once(&mut plan.repo, value),
            "Why this repo" => once(&mut plan.why, value),
            "Also needs" => once(&mut plan.needs, value),
            "Tests not run here" => once(&mut plan.untested, value),
            "Not run by CI" => once(&mut plan.not_by_ci, value),
            "Merges first" => once(&mut plan.first, value),
            "Also in" => {
                if let Some((repo, change)) = value.split_once(':') {
                    if !repo.trim().is_empty() && !change.trim().is_empty() {
                        plan.also.push((repo.trim().into(), change.trim().into()));
                    }
                }
            }
            _ => {}
        }
    }
    plan
}

/// The plan of `key` as its session wrote it, empty before.
pub fn of(state_dir: &Path, key: &str) -> Plan {
    std::fs::read_to_string(paths::ticket_work(state_dir, key).join("plan.md"))
        .map(|text| parse(&text))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plan_lines_and_criteria_are_read_and_the_first_of_each_counts() {
        let plan = parse(
            "Repo: api\nWhy this repo: it owns orders\nRepo: web\nAlso in: web: the Cancel button\n\
             Also in: nowhere:\nMerges first: api\nAlso needs: a queue\nTests not run here: needs Kafka\n\
             Not run by CI: the e2e suite\n- [planned] A cancelled order is refunded\n  Test: cancels_refund\n\
             - [done] A cancelled order closes\n- [started] not a criterion\nTest: not under a criterion\n",
        );
        assert_eq!(plan.repo.as_deref(), Some("api"));
        assert_eq!(plan.why.as_deref(), Some("it owns orders"));
        assert_eq!(plan.needs.as_deref(), Some("a queue"));
        assert_eq!(plan.untested.as_deref(), Some("needs Kafka"));
        assert_eq!(plan.not_by_ci.as_deref(), Some("the e2e suite"));
        assert_eq!(plan.first.as_deref(), Some("api"));
        assert_eq!(
            plan.also,
            [("web".to_string(), "the Cancel button".to_string())]
        );
        assert_eq!(plan.criteria.len(), 2);
        assert_eq!(plan.criteria[0].test.as_deref(), Some("cancels_refund"));
        assert_eq!(plan.criteria[1].test, None);
        assert_eq!(plan.criteria[1].status, "done");
    }
}
