use serde_json::{json, Value};

use crate::minecriteria::Criteria;
use crate::mineentry::{list, text, truthy, Entry};
use crate::minefacts::Facts;
use crate::minefold::MineFold;
use crate::minesettled::SettledFold;
use crate::reviewrun::ReviewRun;

pub struct MineReview;

impl MineReview {
    pub fn json(pr: &Value, answer: &Value, now: i64) -> Value {
        let entry = Entry(pr);
        let facts = Facts::of(pr, answer, now);
        if facts.running() {
            return json!({
                "running": true, "facts": facts.json(),
                "steps": ReviewRun::steps(pr, now), "presses": ReviewRun::presses(pr, true),
                "session": ReviewRun::session(pr),
            });
        }
        let review = &pr["review"];
        let (summary, criteria) = (text(&review["summary"]), Criteria::of(review));
        let (criteria_json, fixed) = (criteria.json(), fixed(&entry));
        let settled = if review.is_null() {
            Value::Null
        } else {
            SettledFold::json(pr, now)
        };
        let facts_json = facts.json();
        let rows = MineFold::review_rows(pr, now);
        let bare = summary.is_empty()
            && rows.is_empty()
            && criteria_json.is_null()
            && fixed.is_null()
            && settled.is_null();
        if bare && facts_json["mac"]["mode"] == "none" {
            return Value::Null;
        }
        let count = review_count(rows.len(), &criteria.count());
        json!({
            "running": false, "count": count, "summary": summary, "criteria": criteria_json, "fixed": fixed,
            "facts": facts_json, "settled": settled, "rows": rows,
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

fn fixed(pr: &Entry) -> Value {
    let review = &pr["review"];
    let all = if truthy(&review["previousHead"]) {
        list(&review["fixed"])
    } else {
        &[]
    };
    if all.is_empty() {
        return Value::Null;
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
    let each: Vec<Value> = files
        .iter()
        .map(|file| {
            let items: Vec<&Value> = all.iter().filter(|item| place(item) == *file).collect();
            json!({"head": file_head(file), "items": items.iter().map(|item| fix_json(item)).collect::<Vec<_>>()})
        })
        .collect();
    let since: String = text(&review["previousHead"]).chars().take(7).collect();
    json!({
        "summary": format!("Fixed since {since}: {}", all.len()),
        "files": each,
    })
}

fn file_head(file: &str) -> Value {
    if let Some(about) = file.strip_prefix('@') {
        return json!({"text": format!("The PR {about}")});
    }
    if file.is_empty() {
        return json!({"text": "The PR"});
    }
    let cut = file.rfind('/').map_or(0, |at| at + 1);
    json!({"dir": &file[..cut], "name": &file[cut..]})
}

fn fix_json(item: &Value) -> Value {
    let line = if truthy(&item["line"]) {
        crate::mineitems::js_string(&item["line"])
    } else {
        String::new()
    };
    json!({"line": line, "problem": text(&item["problem"])})
}

#[cfg(test)]
#[path = "tests/minereview.rs"]
mod tests;
