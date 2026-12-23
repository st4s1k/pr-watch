use prw_answers::reviews::{Bands, ReviewBand as ReviewBandAnswer, ReviewRow as ReviewRowAnswer};

use crate::pageheader::PageHeader;
use crate::reviewrow::ReviewRow;
use crate::section::Section;
use crate::teammate::{RepoState, TeammateCard};

const CALM: &str = "nothing needs you";

#[cfg(any(test, feature = "mocks"))]
thread_local! {
    static WINDOW_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub struct ReviewBand;

impl ReviewBand {
    #[cfg(any(test, feature = "mocks"))]
    pub fn window_calls() -> usize {
        WINDOW_CALLS.get()
    }

    pub fn window(header: &PageHeader, repos: &[RepoState], now: i64) -> Bands {
        #[cfg(any(test, feature = "mocks"))]
        WINDOW_CALLS.set(WINDOW_CALLS.get() + 1);
        let prs: Vec<&TeammateCard> = repos.iter().flat_map(|repo| &repo.prs).collect();
        let bands: Vec<ReviewBandAnswer> = Section::ALL
            .iter()
            .filter_map(|&section| {
                let own: Vec<&TeammateCard> = prs
                    .iter()
                    .copied()
                    .filter(|pr| pr.section == section)
                    .collect();
                if own.is_empty() && section != Section::ReviewRequested {
                    return None;
                }
                let own = Self::in_order(section, own);
                Some(Self::band(section, &own, header, repos, now))
            })
            .collect();
        let watched = !repos.is_empty();
        Bands {
            bands,
            loading: Self::loading(header),
            none: (!watched)
                .then(|| "No repos watched yet. Add one with + on the Repos line.".into()),
        }
    }

    fn in_order(section: Section, mut own: Vec<&TeammateCard>) -> Vec<&TeammateCard> {
        let active = |pr: &&TeammateCard| std::cmp::Reverse(pr.active_at.unwrap_or(0));
        if section == Section::InReview {
            own.sort_by_key(|pr| (!pr.needs_you, active(pr)));
            return own;
        }
        own.sort_by_key(active);
        own
    }

    fn band(
        section: Section,
        own: &[&TeammateCard],
        header: &PageHeader,
        repos: &[RepoState],
        now: i64,
    ) -> ReviewBandAnswer {
        let id = section.id();
        let needs = own.iter().filter(|pr| pr.needs_you).count();
        let rows: Vec<ReviewRowAnswer> = own
            .iter()
            .map(|pr| ReviewRow::of(pr, section, header, repos, now))
            .collect();
        let said = if rows.is_empty() {
            CALM
        } else {
            section.said()
        };
        ReviewBandAnswer {
            name: id.into(),
            title: section.title().into(),
            count: rows.len(),
            needs,
            said: said.into(),
            empty: section.empty().into(),
            folded: section.folded(),
            rows,
        }
    }

    fn loading(header: &PageHeader) -> Option<String> {
        if !header.loading {
            return None;
        }
        let watcher = &header.watcher;
        let words = if watcher.checking {
            "Checking GitHub for the first time…"
        } else if watcher.manual {
            "No cards yet · press Check now"
        } else {
            "No cards yet · they come with the first check"
        };
        Some(words.into())
    }
}

#[cfg(test)]
#[path = "tests/reviewband.rs"]
mod tests;
