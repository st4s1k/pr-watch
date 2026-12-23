use prw_answers::mineparts::{FixedFile, FixedHead, FixedItem, ReviewFixed};
use prw_answers::myprs::{CardReview, Run};
use serde_json::Value;

use crate::minecriteria::Criteria;
use crate::mineentry::{list, text, truthy, Entry};
use crate::minefacts::Facts;
use crate::minefold::MineFold;
use crate::minesettled::SettledFold;
use crate::pageheader::PageHeader;
use crate::reviewrun::ReviewRun;

pub struct MineReview;

impl MineReview {
    pub fn of(pr: &Value, header: &PageHeader, now: i64) -> Option<CardReview> {
        let entry = Entry(pr);
        let facts = Facts::of(pr, header, now);
        if facts.running() {
            return Some(CardReview {
                running: true,
                facts: facts.typed(),
                run: Run {
                    steps: ReviewRun::steps(pr, now),
                    presses: ReviewRun::presses(pr, true),
                    session: ReviewRun::session(pr),
                },
                ..CardReview::default()
            });
        }
        let review = &pr["review"];
        let (summary, criteria) = (text(&review["summary"]), Criteria::of(review));
        let (criteria_typed, fixed) = (criteria.typed(), fixed(&entry));
        let settled = (!review.is_null())
            .then(|| SettledFold::of(pr, now))
            .flatten();
        let facts_typed = facts.typed();
        let rows = MineFold::review_rows(pr, now);
        let bare = summary.is_empty()
            && rows.is_empty()
            && criteria_typed.is_none()
            && fixed.is_none()
            && settled.is_none();
        if bare && facts_typed.mac.mode == "none" {
            return None;
        }
        let count = review_count(rows.len(), &criteria.count());
        Some(CardReview {
            running: false,
            count,
            summary: summary.to_string(),
            criteria: criteria_typed,
            facts: facts_typed,
            fixed,
            settled,
            rows,
            run: Run::default(),
        })
    }
}

fn review_count(findings: usize, criteria: &str) -> String {
    match (findings, criteria.is_empty()) {
        (0, true) => "Summary".to_string(),
        (0, false) => criteria.to_string(),
        (n, true) => crate::ready::plural(crate::ready::tally(n), "finding"),
        (n, false) => format!(
            "{} · {criteria}",
            crate::ready::plural(crate::ready::tally(n), "finding")
        ),
    }
}

fn fixed(pr: &Entry) -> Option<ReviewFixed> {
    let review = &pr["review"];
    let all = if truthy(&review["previousHead"]) {
        list(&review["fixed"])
    } else {
        &[]
    };
    if all.is_empty() {
        return None;
    }
    let place = |item: &Value| match text(&item["where"]) {
        "" => text(&item["file"]).to_string(),
        said => format!("@{said}"),
    };
    let mut files: Vec<String> = Vec::new();
    for item in all {
        let at = place(item);
        if !files.contains(&at) {
            files.push(at);
        }
    }
    let each: Vec<FixedFile> = files
        .iter()
        .map(|file| {
            let items: Vec<FixedItem> = all
                .iter()
                .filter(|item| place(item) == *file)
                .map(fix_item)
                .collect();
            FixedFile {
                head: file_head(file),
                items,
            }
        })
        .collect();
    let since: String = text(&review["previousHead"]).chars().take(7).collect();
    Some(ReviewFixed {
        summary: format!("Fixed since {since}: {}", all.len()),
        files: each,
    })
}

fn file_head(file: &str) -> FixedHead {
    if let Some(about) = file.strip_prefix('@') {
        return FixedHead {
            text: format!("The PR {about}"),
            ..FixedHead::default()
        };
    }
    if file.is_empty() {
        return FixedHead {
            text: "The PR".into(),
            ..FixedHead::default()
        };
    }
    let cut = file.rfind('/').map_or(0, |at| at + 1);
    FixedHead {
        text: String::new(),
        dir: file[..cut].to_string(),
        name: file[cut..].to_string(),
    }
}

fn fix_item(item: &Value) -> FixedItem {
    let line = if truthy(&item["line"]) {
        crate::mineitems::js_string(&item["line"])
    } else {
        String::new()
    };
    FixedItem {
        line,
        problem: text(&item["problem"]).to_string(),
    }
}

#[cfg(test)]
#[path = "tests/minereview.rs"]
mod tests;
