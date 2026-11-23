//! Recent for the native window: the status answer's `timeline` (what happened, newest first) a page at a time, as the
//! page's Recent shows it: five a page, narrowed to the repo picked, each line's words with a path cut to its file's name
//! (`full` keeps the whole text for its hover). A page past the last gives the last.
use serde_json::{json, Value};

use crate::filenames::FileNames;

/// How many lines a page of Recent holds.
const PER_PAGE: usize = 5;

/// The lines of Recent.
pub struct Recent;

impl Recent {
    /// The kind of line a move of a PR is: the page's icon and colour for it (`new`, `push`, `reply`, `resolved`, `main`,
    /// `released`, `failed`, `recovered`; `other` for the rest). A PR first seen is new.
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

    /// `{items, page, pages, total}` for `page` (counted from 1) of the `timeline`, narrowed to `repo` when it is set.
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

    /// Whether a line is of `repo`: it says so, or its words start with the repo's name.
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
