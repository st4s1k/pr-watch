use prw_core::table::TableDef;
use prw_store::door::MoveRow;
use serde_json::{json, Value};

use crate::filenames::FileNames;

const PER_PAGE: usize = 5;

pub struct Recent;

impl Recent {
    pub fn kind_of(event: &str, from: &str) -> &'static str {
        if from.is_empty() {
            return "new";
        }
        match event {
            "new_head" | "pushed" | "push" => "push",
            "change_asked" => "reply",
            "solved" => "resolved",
            "main_moved" | "rebased" => "main",
            "release" => "released",
            "check_failed" | "push_refused" | "refused" | "conflicts" => "failed",
            "fixed" => "recovered",
            _ => "other",
        }
    }

    pub fn said(row: &MoveRow, table: Option<&TableDef>) -> String {
        let word = |id: &str| {
            table
                .and_then(|table| table.state(id))
                .map_or_else(|| id.to_string(), |state| state.word.to_string())
        };
        let from = if row.from.is_empty() {
            "New".to_string()
        } else {
            word(&row.from)
        };
        format!("{}: {from} → {} ({})", row.key, word(&row.to), row.by)
    }

    pub fn page(timeline: &Value, repo: Option<&str>, page: usize) -> Value {
        let shown: Vec<&Value> = timeline
            .as_array()
            .into_iter()
            .flatten()
            .filter(|item| repo.is_none_or(|repo| Self::of_repo(item, repo)))
            .collect();
        let pages = shown.len().div_ceil(PER_PAGE).max(1);
        let at = page.clamp(1, pages);
        let items: Vec<Value> = shown
            .iter()
            .skip((at - 1) * PER_PAGE)
            .take(PER_PAGE)
            .map(|item| Self::line(item))
            .collect();
        json!({"items": items, "page": at, "pages": pages, "total": shown.len()})
    }

    fn of_repo(item: &Value, repo: &str) -> bool {
        item["repo"] == repo
            || item["text"]
                .as_str()
                .is_some_and(|text| text.starts_with(&format!("{repo} ")))
    }

    fn line(item: &Value) -> Value {
        let text = item["text"].as_str().unwrap_or_default();
        let short = FileNames::of(text);
        json!({
            "at": item["at"], "kind": item["kind"], "what": short, "full": (short != text).then_some(text),
            "url": item["url"], "author": item["author"],
        })
    }
}

#[cfg(test)]
#[path = "tests/recent.rs"]
mod tests;
