use prw_answers::recent::{Doer, RecentAnswer, RecentItem};
use prw_core::table::TableDef;
use prw_store::door::MoveRow;
use serde_json::Value;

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
        serde_json::to_value(Self::page_typed(timeline, repo, page)).unwrap_or(Value::Null)
    }

    pub fn page_typed(timeline: &Value, repo: Option<&str>, page: usize) -> RecentAnswer {
        let shown: Vec<&Value> = timeline
            .as_array()
            .into_iter()
            .flatten()
            .filter(|item| repo.is_none_or(|repo| Self::of_repo(item, repo)))
            .collect();
        let pages = shown.len().div_ceil(PER_PAGE).max(1);
        let at = page.clamp(1, pages);
        let items: Vec<RecentItem> = shown
            .iter()
            .skip((at - 1) * PER_PAGE)
            .take(PER_PAGE)
            .map(|item| Self::line(item))
            .collect();
        RecentAnswer {
            items,
            page: at,
            pages,
            total: shown.len(),
        }
    }

    fn of_repo(item: &Value, repo: &str) -> bool {
        item["repo"] == repo
            || item["text"]
                .as_str()
                .is_some_and(|text| text.starts_with(&format!("{repo} ")))
    }

    fn line(item: &Value) -> RecentItem {
        let text = item["text"].as_str().unwrap_or_default();
        let short = FileNames::of(text);
        let author = item["author"].is_object().then(|| Doer {
            login: item["author"]["login"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
            name: item["author"]["name"].as_str().map(str::to_string),
            said: item["author"]["said"].as_bool().unwrap_or(false),
        });
        RecentItem {
            at: item["at"].as_str().unwrap_or_default().to_string(),
            kind: item["kind"].as_str().unwrap_or_default().to_string(),
            what: short.clone(),
            full: (short != text).then(|| text.to_string()),
            url: item["url"].as_str().map(str::to_string),
            author,
        }
    }
}

#[cfg(test)]
#[path = "tests/recent.rs"]
mod tests;
