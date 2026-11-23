//! The merged lists for the native window: the status answer's `merged` (others' PRs, `prs`, and yours, `mine`) as the
//! window draws them. The web page works the same out in `dashboard/ui/mergedlist/`. A list with nothing merged is left
//! out. Its heading says "Merged today" while a PR merged today; what merged before today folds under "N more from
//! yesterday" (or "before today") once something merged today, else it stands alone. `bulk` is Delete merged branches…:
//! the question's lines and the PRs it sends, one for each branch, none while no branch can go.
use prw_core::clock;
use serde_json::{json, Value};

use crate::mergedrow::MergedRow;

/// Why Delete merged branches… keeps a branch.
fn kept_because(state: &str) -> Option<&'static str> {
    match state {
        "used" => Some("an open PR is on it"),
        "fork" => Some("it lives in a fork"),
        _ => None,
    }
}

/// The two lists of the status answer.
pub struct MergedLists;

impl MergedLists {
    /// `{prs, mine}`: each a list or null. `repo` narrows both to one repo.
    pub fn window(answer: &Value, repo: Option<&str>, now: i64) -> Value {
        let of = |name: &str| {
            let rows: Vec<MergedRow> = answer["merged"][name]
                .as_array()
                .into_iter()
                .flatten()
                .map(MergedRow)
                .filter(|row| repo.is_none_or(|repo| row.repo() == repo))
                .collect();
            Self::list(&rows, now)
        };
        json!({"prs": of("prs"), "mine": of("mine")})
    }

    fn list(rows: &[MergedRow], now: i64) -> Value {
        if rows.is_empty() {
            return Value::Null;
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
        let json = |list: &[&MergedRow]| list.iter().map(|row| row.json(now)).collect::<Vec<_>>();
        json!({
            "heading": heading, "count": rows.len(), "rows": json(&shown), "older": json(&folded), "olderWord": fold,
            "bulk": Self::bulk(rows),
        })
    }

    /// Delete merged branches…: each branch it deletes and each it keeps, none while no branch can go.
    fn bulk(rows: &[MergedRow]) -> Value {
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
            return Value::Null;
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
        json!({
            "title": format!("Delete {count} merged {noun} on GitHub?"), "lines": lines,
            "yes": format!("Delete {count} {noun}"),
            "prs": deletes.iter().map(|row| json!({"repo": row.repo(), "pr": row.number()})).collect::<Vec<_>>(),
        })
    }
}

#[cfg(test)]
#[path = "tests/mergedlists.rs"]
mod tests;
