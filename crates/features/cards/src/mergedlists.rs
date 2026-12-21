use prw_answers::merged::{Bulk, MergedAnswer, MergedList, MergedPr, Sure};
use prw_types::{clock, PrNumber};
use serde_json::Value;

use crate::mergedrow::MergedRow;

fn kept_because(state: &str) -> Option<&'static str> {
    match state {
        "used" => Some("an open PR is on it"),
        "fork" => Some("it lives in a fork"),
        _ => None,
    }
}

pub struct MergedLists;

impl MergedLists {
    pub fn window(answer: &Value, repo: Option<&str>, now: i64) -> Value {
        serde_json::to_value(Self::window_typed(answer, repo, now)).unwrap_or(Value::Null)
    }

    pub fn window_typed(answer: &Value, repo: Option<&str>, now: i64) -> MergedAnswer {
        Self::of_typed(&answer["merged"], repo, now)
    }

    pub fn of_typed(merged: &Value, repo: Option<&str>, now: i64) -> MergedAnswer {
        let of = |name: &str| {
            let rows: Vec<MergedRow> = merged[name]
                .as_array()
                .into_iter()
                .flatten()
                .map(MergedRow)
                .filter(|row| repo.is_none_or(|repo| row.repo() == repo))
                .collect();
            Self::list_typed(&rows, now)
        };
        MergedAnswer {
            prs: of("prs"),
            mine: of("mine"),
        }
    }

    fn list_typed(rows: &[MergedRow], now: i64) -> Option<MergedList> {
        if rows.is_empty() {
            return None;
        }
        let (today, older): (Vec<&MergedRow>, Vec<&MergedRow>) = rows
            .iter()
            .partition(|row| clock::day_name(row.merged_at(), now) == "Today");
        let from_yesterday = older
            .iter()
            .all(|row| clock::day_name(row.merged_at(), now) == "Yesterday");
        let fold = (!today.is_empty() && !older.is_empty()).then(|| {
            format!(
                "{} more {}",
                older.len(),
                if from_yesterday {
                    "from yesterday"
                } else {
                    "before today"
                }
            )
        });
        let heading = if today.is_empty() {
            "Merged"
        } else {
            "Merged today"
        };
        let (shown, folded) = if today.is_empty() {
            (older, Vec::new())
        } else {
            (today, older)
        };
        let typed = |list: &[&MergedRow]| {
            list.iter()
                .map(|row| row.row_typed(now))
                .collect::<Vec<_>>()
        };
        Some(MergedList {
            heading: heading.into(),
            count: shown.len(),
            rows: typed(&shown),
            older: typed(&folded),
            older_word: fold,
            bulk: Self::bulk_typed(rows),
        })
    }

    fn bulk_typed(rows: &[MergedRow]) -> Option<Bulk> {
        let mut seen: Vec<String> = Vec::new();
        let (mut deletes, mut kept) = (Vec::<&MergedRow>::new(), Vec::<(&MergedRow, &str)>::new());
        for row in rows {
            let key = row.branch_key();
            let why = kept_because(row.state());
            if seen.contains(&key) || (row.state() != "there" && why.is_none()) {
                continue;
            }
            seen.push(key);
            match why {
                Some(why) => kept.push((row, why)),
                None => deletes.push(row),
            }
        }
        if deletes.is_empty() {
            return None;
        }
        let count = deletes.len();
        let noun = if count == 1 { "branch" } else { "branches" };
        let named = deletes
            .iter()
            .map(|row| match row.commits_word() {
                Some(more) => format!("{} ({more})", row.branch()),
                None => row.branch().to_string(),
            })
            .collect::<Vec<_>>()
            .join(" \u{b7} ");
        let mut lines = vec![named];
        if !kept.is_empty() {
            let why = kept
                .iter()
                .map(|(row, why)| format!("{}, {why}", row.branch()))
                .collect::<Vec<_>>()
                .join("; ");
            lines.push(format!("Kept: {why}."));
        }
        Some(Bulk {
            sure: Sure {
                title: format!("Delete {count} merged {noun} on GitHub?"),
                lines,
                yes: format!("Delete {count} {noun}"),
            },
            prs: deletes
                .iter()
                .map(|row| MergedPr {
                    repo: row.repo().into(),
                    pr: PrNumber::new(row.number()),
                })
                .collect(),
        })
    }
}

#[cfg(test)]
#[path = "tests/mergedlists.rs"]
mod tests;
