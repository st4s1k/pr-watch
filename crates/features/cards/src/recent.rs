use prw_answers::recent::{Doer, RecentAnswer, RecentItem};
use prw_answers::slices::TimelineEntry;
use prw_core::table::TableDef;
use prw_store::door::MoveRow;
use prw_types::prkey::PrKey;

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
        format!(
            "{}: {from} → {} ({})",
            PrKey::shown_of(&row.key),
            word(&row.to),
            row.by
        )
    }

    pub fn page(timeline: &[TimelineEntry], repo: Option<&str>, page: usize) -> RecentAnswer {
        let shown: Vec<&TimelineEntry> = timeline
            .iter()
            .filter(|entry| repo.is_none_or(|repo| Self::of_repo(&entry.repo, &entry.text, repo)))
            .collect();
        let (pages, at) = Self::window(shown.len(), page);
        let items: Vec<RecentItem> = shown
            .iter()
            .skip((at - 1) * PER_PAGE)
            .take(PER_PAGE)
            .map(|entry| {
                Self::item(
                    &entry.at,
                    &entry.kind,
                    &entry.text,
                    entry.url.clone(),
                    entry.author.clone(),
                )
            })
            .collect();
        RecentAnswer {
            items,
            page: at,
            pages,
            total: shown.len(),
        }
    }

    fn window(total: usize, page: usize) -> (usize, usize) {
        let pages = total.div_ceil(PER_PAGE).max(1);
        (pages, page.clamp(1, pages))
    }

    fn of_repo(entry_repo: &str, text: &str, repo: &str) -> bool {
        entry_repo == repo || text.starts_with(&format!("{repo} "))
    }

    fn item(
        at: &str,
        kind: &str,
        text: &str,
        url: Option<String>,
        author: Option<Doer>,
    ) -> RecentItem {
        let short = FileNames::of(text);
        RecentItem {
            at: at.to_string(),
            kind: kind.to_string(),
            what: short.clone(),
            full: (short != text).then(|| text.to_string()),
            url,
            author,
        }
    }
}

#[cfg(test)]
#[path = "tests/recent.rs"]
mod tests;
